use axum::{Router, routing::get};
use std::{env, error::Error, fmt, net::SocketAddr};
use tokio::{net::TcpListener, signal};

struct StartupError {
    context: String,
    source: Box<dyn Error>,
}

impl StartupError {
    fn new(context: impl Into<String>, source: impl Error + 'static) -> Self {
        Self {
            context: context.into(),
            source: Box::new(source),
        }
    }
}

impl fmt::Display for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.context)
    }
}

impl fmt::Debug for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Rust reports errors returned from main using Debug.
        write!(formatter, "{self}: {}", self.source)
    }
}

impl Error for StartupError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.source.as_ref())
    }
}

fn parse_bind_address(value: Result<String, env::VarError>) -> Result<SocketAddr, StartupError> {
    match value {
        Ok(value) => value.parse().map_err(|error| {
            StartupError::new(format!("Invalid HEALTH_BIND value {value:?}"), error)
        }),
        Err(env::VarError::NotPresent) => Ok(SocketAddr::from(([127, 0, 0, 1], 8080))),
        Err(error) => Err(StartupError::new("Could not read HEALTH_BIND", error)),
    }
}

async fn bind_listener(address: SocketAddr) -> Result<TcpListener, StartupError> {
    TcpListener::bind(address)
        .await
        .map_err(|error| StartupError::new(format!("Could not bind to {address}"), error))
}

fn health_routes() -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok\n" }))
        .route("/readyz", get(|| async { "ready\n" }))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let address = parse_bind_address(env::var("HEALTH_BIND"))?;
    let listener = bind_listener(address).await?;
    #[cfg(unix)]
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
        .map_err(|error| StartupError::new("Could not register SIGTERM handler", error))?;
    let local_address = listener.local_addr().map_err(|error| {
        StartupError::new(format!("Could not get local address for {address}"), error)
    })?;
    println!("Listening on {local_address}");
    axum::serve(listener, health_routes())
        .with_graceful_shutdown(async move {
            #[cfg(unix)]
            let result = tokio::select! {
                result = signal::ctrl_c() => result,
                _ = terminate.recv() => Ok(()),
            };
            #[cfg(not(unix))]
            let result = signal::ctrl_c().await;

            if let Err(error) = result {
                eprintln!("Shutdown signal listener failed: {error}");
            }
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{StartupError, bind_listener, health_routes, parse_bind_address};
    use axum::{body::Body, http::Request, http::StatusCode};
    use std::{env::VarError, error::Error, io, net::SocketAddr};
    use tower::ServiceExt;

    #[test]
    fn chain_report_includes_startup_cause_once() {
        let error = StartupError::new("Startup failed", io::Error::other("fixture cause"));
        let mut report = error.to_string();
        let mut source = error.source();
        while let Some(cause) = source {
            report.push_str(": ");
            report.push_str(&cause.to_string());
            source = cause.source();
        }

        assert_eq!(report, "Startup failed: fixture cause");
    }

    #[test]
    fn uses_default_address_when_health_bind_is_missing() {
        let address = parse_bind_address(Err(VarError::NotPresent)).expect("default address");
        assert_eq!(address, SocketAddr::from(([127, 0, 0, 1], 8080)));
    }

    #[test]
    fn accepts_valid_health_bind() {
        let address = parse_bind_address(Ok("0.0.0.0:9000".into())).expect("valid address");
        assert_eq!(address, SocketAddr::from(([0, 0, 0, 0], 9000)));
    }

    #[test]
    fn reports_invalid_health_bind_with_its_value_and_cause() {
        let error = parse_bind_address(Ok("bad-address".into())).expect_err("invalid address");
        let message = reported_error(&error);
        assert!(message.contains("HEALTH_BIND"));
        assert!(message.contains("bad-address"));
    }

    #[test]
    fn reports_non_unicode_health_bind_with_its_cause() {
        let error = parse_bind_address(Err(VarError::NotUnicode("fixture".into())))
            .expect_err("non-Unicode address");
        assert!(reported_error(&error).contains("HEALTH_BIND"));
    }

    #[tokio::test]
    async fn reports_occupied_bind_address_and_cause() {
        let occupied = std::net::TcpListener::bind("127.0.0.1:0").expect("occupy a local port");
        let address = occupied.local_addr().expect("occupied address");
        let error = bind_listener(address).await.expect_err("port is occupied");
        let cause = error
            .source()
            .and_then(|source| source.downcast_ref::<io::Error>());
        assert_eq!(
            cause.expect("bind I/O error").kind(),
            io::ErrorKind::AddrInUse
        );
        assert!(reported_error(&error).contains(&address.to_string()));
    }

    fn reported_error(error: &StartupError) -> String {
        let message = format!("{error:?}");
        let cause = error.source().expect("startup error has a cause");
        assert!(message.contains(&cause.to_string()));
        message
    }

    #[tokio::test]
    async fn serves_only_the_health_and_readiness_routes() {
        for (method, path, status) in [
            ("GET", "/healthz", StatusCode::OK),
            ("GET", "/readyz", StatusCode::OK),
            ("GET", "/missing", StatusCode::NOT_FOUND),
            ("POST", "/healthz", StatusCode::METHOD_NOT_ALLOWED),
        ] {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .expect("valid request fixture");
            let response = health_routes()
                .oneshot(request)
                .await
                .expect("router returns an HTTP response");
            assert_eq!(response.status(), status, "{method} {path}");
        }
    }
}

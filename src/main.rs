use axum::{Router, routing::get};
use std::{env, error::Error, net::SocketAddr};
use tokio::{net::TcpListener, signal};

fn health_routes() -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok\n" }))
        .route("/readyz", get(|| async { "ready\n" }))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let address: SocketAddr = match env::var("HEALTH_BIND") {
        Ok(value) => value.parse()?,
        Err(env::VarError::NotPresent) => SocketAddr::from(([127, 0, 0, 1], 8080)),
        Err(error) => return Err(error.into()),
    };
    let listener = TcpListener::bind(address).await?;
    #[cfg(unix)]
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())?;
    println!("Listening on {}", listener.local_addr()?);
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
    use super::health_routes;
    use axum::{body::Body, http::Request, http::StatusCode};
    use tower::ServiceExt;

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

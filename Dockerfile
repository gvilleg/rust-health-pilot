FROM rust:1.97.1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends musl-tools \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY src ./src
RUN rustup target add x86_64-unknown-linux-musl \
    && cargo build --release --locked --target x86_64-unknown-linux-musl

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /app/target/x86_64-unknown-linux-musl/release/rust-health-pilot /rust-health-pilot
ENV HEALTH_BIND=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/rust-health-pilot"]

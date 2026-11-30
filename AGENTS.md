# Rust health checker pilot

Use `cargo check --locked` for fast feedback. Run `bash scripts/gate.sh` on the candidate before independent review and exercise the image with `bash scripts/smoke-image.sh IMAGE` when Docker is available.

Keep this service internal, synthetic and free of external integrations. Application code forbids `unsafe`. Give any lint exception a narrow scope and a reason. Propagate startup errors with context and reserve assertions for test fixtures.

See README.md for the CI, registry and deployment prerequisites.

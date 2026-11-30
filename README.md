# Rust health checker pilot

This internal service provides process liveness at `/healthz` and HTTP listener readiness at `/readyz`. It has no external dependencies at runtime. It starts on `127.0.0.1:8080` locally. `HEALTH_BIND` selects another socket address. The container listens on port 8080 inside its network namespace.

Run these checks from a Linux worktree with Rustup and Docker available.

```bash
cargo check --locked
bash scripts/gate.sh
docker build --platform linux/amd64 --tag rust-health-pilot:local .
bash scripts/smoke-image.sh rust-health-pilot:local
```

Use focused checks during implementation and run the full gate for the candidate review. Review the service behavior and changes to the workflow, gate script, lints, and coverage. The workflow needs a separately configured and verified required check before it can enforce merge policy. Prove a failing candidate blocks merge and the repaired candidate clears it.

`k8s/deployment.yaml` is a starting point for a private amd64 pilot. It uses a local image and disables pulling by default. Before a cluster deployment, set an approved registry image digest and pull policy, confirm the namespace and pull/rollback path, and obtain deployment approval. The resource settings are starting estimates for measurement.

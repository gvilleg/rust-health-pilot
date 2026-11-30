#!/usr/bin/env bash
set -euo pipefail
image=${1:?Usage: bash scripts/smoke-image.sh IMAGE}
container=$(docker run --detach --read-only --cap-drop ALL \
    --security-opt no-new-privileges --memory 64m --cpus 0.2 \
    --publish 127.0.0.1::8080 "$image")
trap 'docker rm --force "$container" >/dev/null' EXIT

address=$(docker port "$container" 8080/tcp)
base="http://$address"
test "$(docker inspect --format '{{.Config.User}}' "$container")" = nonroot
test "$(curl --fail --silent --show-error --max-time 2 --retry 10 \
    --retry-connrefused --retry-delay 1 "$base/readyz")" = ready
test "$(curl --fail --silent --show-error --max-time 2 "$base/healthz")" = ok
test "$(curl --silent --show-error --max-time 2 --output /dev/null \
    --write-out '%{http_code}' "$base/missing")" = 404
test "$(curl --silent --show-error --max-time 2 --output /dev/null \
    --write-out '%{http_code}' --request POST "$base/healthz")" = 405
docker stop --timeout 5 "$container" >/dev/null
test "$(docker inspect --format '{{.State.ExitCode}}' "$container")" = 0
printf 'Image smoke passed\n'

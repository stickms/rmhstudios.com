#!/usr/bin/env bash
# Run ON THE VPS to learn whether its Docker engine can pull zstd-compressed image layers
# (application/vnd.oci.image.layer.v1.tar+zstd), which production images use when IMAGE_COMPRESSION is zstd.
#
#   1. Actions -> zstd-probe -> Run workflow   (publishes the tiny probe image; fails if it is not zstd)
#   2. on the VPS:   bash deploy/check-zstd-support.sh
#
# The pull IS the test: if this host can pull the probe, it can pull the real images. Needs the same GHCR login
# deploy.sh uses (GHCR_TOKEN / GITHUB_TOKEN with read:packages, GHCR_USER) unless the package is public.
# Exit 0 = zstd works, 1 = it does not (set the repo variable DEPLOY_IMAGE_COMPRESSION=gzip), 2 = could not tell.
set -uo pipefail
PROBE="${ZSTD_PROBE_IMAGE:-ghcr.io/stickms/rmhstudios-zstd-probe:latest}"
DOCKER="${DOCKER_BIN:-docker}"

echo "Docker server : $("$DOCKER" version --format '{{.Server.Version}}' 2>&1)"
echo "Storage driver: $("$DOCKER" info --format '{{.Driver}}' 2>&1)  (containerd image store: $("$DOCKER" info --format '{{ .DriverStatus }}' 2>&1 | grep -c containerd | sed 's/^0$/no/;s/^[1-9].*/yes/'))"

token="${GHCR_TOKEN:-${GITHUB_TOKEN:-}}"
if [ -n "$token" ]; then
  printf '%s' "$token" | "$DOCKER" login ghcr.io -u "${GHCR_USER:-stickms}" --password-stdin >/dev/null 2>&1 \
    || echo "WARNING: docker login to ghcr.io failed; trying an anonymous pull."
fi

"$DOCKER" rmi -f "$PROBE" >/dev/null 2>&1 || true   # force a real pull, not a cached one
log=$(mktemp); trap 'rm -f "$log"' EXIT
if "$DOCKER" pull "$PROBE" >"$log" 2>&1; then
  "$DOCKER" rmi -f "$PROBE" >/dev/null 2>&1 || true
  echo "OK: this host pulled a zstd-layer image. zstd production images are safe to deploy."
  exit 0
fi
cat "$log"
if grep -qiE 'zstd|unsupported media type|unknown media type|mediatype' "$log"; then
  echo "FAIL: this Docker engine cannot pull zstd layers. Upgrade Docker Engine to >= 23.0, or set the repo"
  echo "      variable DEPLOY_IMAGE_COMPRESSION=gzip (Settings -> Variables) and re-run the deploy."
  exit 1
fi
echo "INCONCLUSIVE: the pull failed for a reason that is not about compression (login, network, or the probe image"
echo "              has not been published: run the zstd-probe workflow first)."
exit 2

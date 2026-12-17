#!/usr/bin/env bash
# Build a local Flatpak OCI container layout.
# Usage: packaging/linux/flatpak-oci.sh [TARBALL]
set -euo pipefail
# shellcheck source=../env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../env.sh"
HERE="$ROOT/packaging/linux"

TARBALL=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --push) echo "OCI publishing is disabled in this build" >&2; exit 2 ;;
    -h | --help) sed -n '2,3p' "$0"; exit 0 ;;
    -*) echo "unknown argument: $1" >&2; exit 2 ;;
    *) TARBALL="$1"; shift ;;
  esac
done

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64) ;;
  aarch64 | arm64) ARCH=aarch64 ;;
  *) echo "unsupported architecture $ARCH" >&2; exit 2 ;;
esac

BASENAME="gridcraft-$VERSION-linux-$ARCH"
OUT_OCI="$DIST/$BASENAME-oci"

echo "==> Building Flatpak OCI layout for $BASENAME"
"$HERE/flatpak-bundle.sh" --oci --no-test "${TARBALL:-}"

[[ -d "$OUT_OCI" ]] || { echo "error: $OUT_OCI layout not generated" >&2; exit 1; }

echo "==> OCI layout ready at $OUT_OCI"

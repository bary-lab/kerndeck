#!/usr/bin/env sh
# KernDeck verified one-line installer (macOS arm64 & Linux x86_64).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bary-lab/kerndeck/main/install.sh | sh
# Environment overrides:
#   KERNDECK_VERSION=v6.4.0          (default: latest)
#   KERNDECK_INSTALL_DIR=/usr/local/bin (default: $HOME/.local/bin)

set -eu

REPO="bary-lab/kerndeck"
VERSION="${KERNDECK_VERSION:-latest}"
INSTALL_DIR="${KERNDECK_INSTALL_DIR:-$HOME/.local/bin}"

fail() {
  printf 'kerndeck install error: %s\n' "$1" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || fail "required command '$1' not found"
}

need_cmd curl
need_cmd tar
need_cmd mktemp

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS:$ARCH" in
  Darwin:arm64|Darwin:aarch64)
    TARGET="macos-arm64"
    ;;
  Linux:x86_64|Linux:amd64)
    TARGET="linux-x86_64"
    ;;
  *)
    fail "unsupported platform ${OS}/${ARCH} (prebuilt binaries: macos-arm64, linux-x86_64; build from source with: cargo install --git https://github.com/${REPO} kerndeck-cli)"
    ;;
esac

ARCHIVE="kerndeck-${TARGET}.tar.gz"
if [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

printf 'Downloading %s (%s)...\n' "$ARCHIVE" "$VERSION"
curl -fsSL --retry 3 --retry-delay 1 "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}" || fail "failed to download ${BASE_URL}/${ARCHIVE}"
curl -fsSL --retry 3 --retry-delay 1 "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt" || fail "failed to download SHA256SUMS.txt"

EXPECTED_SHA="$(awk -v f="$ARCHIVE" '$2 == f || $2 == ("*" f) { print $1; exit }' "${TMP_DIR}/SHA256SUMS.txt")"
[ -n "$EXPECTED_SHA" ] || fail "checksum entry for ${ARCHIVE} not found in SHA256SUMS.txt"

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL_SHA="$(sha256sum "${TMP_DIR}/${ARCHIVE}" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL_SHA="$(shasum -a 256 "${TMP_DIR}/${ARCHIVE}" | awk '{ print $1 }')"
else
  fail "neither sha256sum nor shasum found to verify download integrity"
fi

if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
  fail "SHA-256 mismatch for ${ARCHIVE} (expected ${EXPECTED_SHA}, got ${ACTUAL_SHA})"
fi
printf 'Verified SHA-256: %s\n' "$ACTUAL_SHA"

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"
[ -f "${TMP_DIR}/kerndeck" ] || fail "kerndeck binary missing inside ${ARCHIVE}"

mkdir -p "$INSTALL_DIR"
cp "${TMP_DIR}/kerndeck" "${INSTALL_DIR}/kerndeck"
chmod 755 "${INSTALL_DIR}/kerndeck"

printf 'Installed: %s/kerndeck\n' "$INSTALL_DIR"
"${INSTALL_DIR}/kerndeck" --version

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    printf '\nAdd %s to your PATH:\n  export PATH="%s:$PATH"\n' "$INSTALL_DIR" "$INSTALL_DIR"
    ;;
esac

#!/bin/sh
# Minimal DocMark CLI & LSP installer for Linux and macOS (POSIX sh, no Python).
#
# Usage:
#   curl -fsSL https://github.com/shunya-bit/DocMark/releases/latest/download/install.sh | sh
#
# Optional environment variables:
#   DOCMARK_VERSION      Pin a specific release tag, e.g. v0.1.0 (default: latest)
#   DOCMARK_INSTALL_DIR  Destination folder for the binaries (default: $HOME/.local/bin)
#   NO_COLOR             Set to any value to disable colored output

set -eu

REPO="shunya-bit/DocMark"
INSTALL_DIR="${DOCMARK_INSTALL_DIR:-$HOME/.local/bin}"

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  C_RESET="\033[0m"
  C_BOLD="\033[1m"
  C_DIM="\033[2m"
  C_ACCENT="\033[38;5;69m" # DocMark cobalt accent
  C_OK="\033[32m"
  C_ERR="\033[31m"
else
  C_RESET=""
  C_BOLD=""
  C_DIM=""
  C_ACCENT=""
  C_OK=""
  C_ERR=""
fi

header() {
  printf "%bdocmark %s installer%b\n" "$C_BOLD" "$1" "$C_RESET"
}

step() {
  printf "  %b[%s]%b %-10s %s\n" "$C_DIM" "$1" "$C_RESET" "$2" "$3"
}

step_ok() {
  printf "  %b[%s]%b %-10s %b%s%b\n" "$C_DIM" "$1" "$C_RESET" "$2" "$C_OK" "$3" "$C_RESET"
}

fail() {
  printf "  %b[err]%b %-10s %b%s%b\n" "$C_ERR" "$C_RESET" "failed" "$C_ERR" "$1" "$C_RESET" >&2
  exit 1
}

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os" in
  Linux)
    case "$arch" in
    x86_64 | amd64) echo "x86_64-unknown-linux-musl" ;;
    *) fail "unsupported Linux architecture: $arch (try: cargo install docmark-cli)" ;;
    esac
    ;;
  Darwin)
    case "$arch" in
    x86_64) echo "x86_64-apple-darwin" ;;
    arm64 | aarch64) echo "aarch64-apple-darwin" ;;
    *) fail "unsupported macOS architecture: $arch (try: cargo install docmark-cli)" ;;
    esac
    ;;
  *)
    fail "unsupported OS: $os (on Windows, use install.ps1)"
    ;;
  esac
}

download_quiet() {
  url="$1"
  out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$url" -o "$out"
  elif command -v wget >/dev/null 2>&1; then
    wget -q "$url" -O "$out"
  else
    fail "curl or wget is required"
  fi
}

download_with_bar() {
  url="$1"
  out="$2"
  bar="━━━━━━━━━━━━━━━━━━━━━━━━━━"
  if [ -t 1 ] && command -v curl >/dev/null 2>&1; then
    printf "  %b[2/4]%b %-10s %b%s%b" "$C_DIM" "$C_RESET" "download" "$C_DIM" "downloading..." "$C_RESET"
    if ! curl -fsSL "$url" -o "$out"; then
      printf "\n"
      fail "failed to download ${url}"
    fi
    printf "\r  %b[2/4]%b %-10s %b%s%b 100%%\n" "$C_DIM" "$C_RESET" "download" "$C_ACCENT" "$bar" "$C_RESET"
  else
    download_quiet "$url" "$out"
    printf "  [2/4] %-10s %s 100%%\n" "download" "$bar"
  fi
}

sha256_file() {
  file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  else
    fail "sha256sum or shasum is required to verify the download"
  fi
}

resolve_version() {
  if [ -n "${DOCMARK_VERSION:-}" ]; then
    echo "$DOCMARK_VERSION"
    return
  fi
  if command -v curl >/dev/null 2>&1; then
    tag="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" |
      sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' |
      head -n 1)"
  elif command -v wget >/dev/null 2>&1; then
    tag="$(wget -qO- "https://api.github.com/repos/${REPO}/releases/latest" |
      sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' |
      head -n 1)"
  else
    fail "curl or wget is required"
  fi
  if [ -z "$tag" ]; then
    fail "could not determine latest release (set DOCMARK_VERSION=v0.1.0 to pin)"
  fi
  echo "$tag"
}

main() {
  TAG="$(resolve_version)"
  VERSION="${TAG#v}"
  TARGET="$(detect_target)"
  ARCHIVE="docmark-${VERSION}-${TARGET}.tar.gz"
  BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"

  TMPDIR="$(mktemp -d)"
  trap 'rm -rf "$TMPDIR"' EXIT

  header "$TAG"
  step "1/4" "platform" "$TARGET"

  download_with_bar "${BASE_URL}/${ARCHIVE}" "${TMPDIR}/${ARCHIVE}"
  download_quiet "${BASE_URL}/checksums.txt" "${TMPDIR}/checksums.txt"

  EXPECTED="$(grep "  ${ARCHIVE}\$" "${TMPDIR}/checksums.txt" | awk '{print $1}' || true)"
  if [ -z "$EXPECTED" ]; then
    EXPECTED="$(grep " ${ARCHIVE}\$" "${TMPDIR}/checksums.txt" | awk '{print $1}' || true)"
  fi
  if [ -z "$EXPECTED" ]; then
    fail "checksum entry not found for ${ARCHIVE}"
  fi

  ACTUAL="$(sha256_file "${TMPDIR}/${ARCHIVE}")"
  if [ "$ACTUAL" != "$EXPECTED" ]; then
    fail "SHA-256 checksum mismatch for ${ARCHIVE}"
  fi
  step_ok "3/4" "verify" "sha256 ok"

  tar -C "$TMPDIR" -xzf "${TMPDIR}/${ARCHIVE}"
  mkdir -p "$INSTALL_DIR"
  SRC_DIR="${TMPDIR}/docmark-${VERSION}-${TARGET}"
  install -m 755 "${SRC_DIR}/docmark" "${INSTALL_DIR}/docmark"
  if [ -f "${SRC_DIR}/docmark-lsp" ]; then
    install -m 755 "${SRC_DIR}/docmark-lsp" "${INSTALL_DIR}/docmark-lsp"
    step "4/4" "install" "${INSTALL_DIR}/{docmark,docmark-lsp}"
  else
    step "4/4" "install" "${INSTALL_DIR}/docmark"
  fi

  printf "\n%bdone%b · run \`docmark --version\`\n" "$C_BOLD" "$C_RESET"

  case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    printf "\n%bnote:%b add %s to your PATH:\n" "$C_DIM" "$C_RESET" "$INSTALL_DIR"
    printf "  export PATH=\"%s:\$PATH\"\n" "$INSTALL_DIR"
    ;;
  esac
}

main "$@"

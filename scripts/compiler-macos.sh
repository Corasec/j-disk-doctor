#!/usr/bin/env bash
# Vérifie que jdd se compile pour macOS (D-105), depuis Linux, sans Mac :
# aarch64-apple-darwin (Mac à puce Apple) et x86_64-apple-darwin (Mac Intel).
#
# Zig fournit les en-têtes et les bibliothèques système du Mac nécessaires à
# l'édition des liens et au SQLite intégré (du C). Le binaire produit, et
# les tests, compilés aussi, ne sont **jamais lancés** ici : compiler ne veut
# pas dire marcher. L'essai réel se fait sur un Mac (docs/ESSAI-MACOS.md).
#
# Échoue si la compilation échoue ou si notre code donne un avertissement
# (la CI locale met -D warnings). L'avertissement « invoking xcrun … failed »
# est attendu : Zig remplace le kit de développement d'Apple, absent ici.
#
# Usage : scripts/compiler-macos.sh [cible…]
#   cibles : aarch64-apple-darwin x86_64-apple-darwin (défaut : les deux)
# Outils : ceux de scripts/compiler-binaires.sh (Zig, cargo-zigbuild, le Rust
# épinglé de scripts/rust-binaires.txt) et ses cibles macOS :
#   rustup target add --toolchain <version> aarch64-apple-darwin x86_64-apple-darwin
# Lancé par la CI locale complète (tâche `macos`).
set -euo pipefail
trap 'echo "échec : ligne $LINENO : $BASH_COMMAND" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"

OUTILS_ZIG="${OUTILS_ZIG:-$HOME/.local/share/jdd-zig}"
if [ -x "$OUTILS_ZIG/bin/cargo-zigbuild" ]; then
  export PATH="$OUTILS_ZIG/bin:$PATH"
  export CARGO_ZIGBUILD_PYTHON_PATH="$OUTILS_ZIG/bin/python3"
fi
command -v cargo-zigbuild >/dev/null || { echo "cargo-zigbuild est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }

RUST_BINAIRES="$(grep -v '^#' scripts/rust-binaires.txt | tr -d '[:space:]')"
CIBLES=("$@")
[ ${#CIBLES[@]} -gt 0 ] || CIBLES=(aarch64-apple-darwin x86_64-apple-darwin)
installees="$(rustup target list --installed --toolchain "$RUST_BINAIRES")"
for c in "${CIBLES[@]}"; do
  grep -qx "$c" <<<"$installees" || {
    echo "cible $c absente : rustup target add --toolchain $RUST_BINAIRES $c" >&2
    exit 1
  }
done

for c in "${CIBLES[@]}"; do
  echo "== $c"
  cargo "+$RUST_BINAIRES" zigbuild --release --locked --target "$c"
  binaire="${CARGO_TARGET_DIR:-target}/$c/release/jdd"
  case "$c" in
    aarch64-*) attendu="Mach-O 64-bit arm64 executable" ;;
    x86_64-*) attendu="Mach-O 64-bit x86_64 executable" ;;
  esac
  file "$binaire" | grep -qF "$attendu" || { echo "$binaire : pas un « $attendu »" >&2; file "$binaire" >&2; exit 1; }
  echo "   $attendu, $(du -h "$binaire" | cut -f1)"
  # Les tests aussi doivent compiler : un contributeur sur Mac lance
  # `cargo test` (docs/ESSAI-MACOS.md). Compilés, jamais lancés ici.
  cargo "+$RUST_BINAIRES" zigbuild --release --locked --tests --target "$c"
  echo "   tests compilés"
done

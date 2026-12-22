#!/usr/bin/env bash
# Compile jdd pour macOS (D-105, D-114), depuis Linux, sans Mac :
# aarch64-apple-darwin (Mac à puce Apple) et x86_64-apple-darwin (Mac Intel),
# et range chaque binaire en archive dans dist-macos/ :
#
#   jdd-<version>-<arch>-macos.tar.gz
#     └─ jdd-<version>-<arch>-macos/
#          jdd, LICENSE-MIT, LICENSE-APACHE, LICENCES-TIERCES.md, README.md
#
# Zig fournit les en-têtes et les bibliothèques système du Mac nécessaires à
# l'édition des liens et au SQLite intégré (du C). Le binaire produit, et
# les tests, compilés aussi (une architecture, en debug), ne sont **jamais
# lancés** ici : compiler ne veut
# pas dire marcher. L'essai réel se fait sur un Mac (docs/ESSAI-MACOS.md).
# **Ces archives ne sont pas publiées** tant que cet essai n'a pas réussi
# (D-105, D-114) : dist-macos/ est à part de dist/, que lit la publication.
#
# Contrôles (le script échoue sinon) : binaire Mach-O de la bonne
# architecture ; aucun chemin de la machine qui compile ; sur aarch64,
# signature « ad hoc » présente (posée par l'éditeur de liens de Zig ;
# macOS refuse de lancer un binaire arm64 sans signature ; un binaire x86_64
# n'en demande pas). Binaire et archive reproductibles comme ceux de Linux
# (scripts/commun-binaires.sh).
#
# Échoue aussi si notre code donne un avertissement (la CI locale met
# -D warnings). L'avertissement « invoking xcrun … failed » est attendu :
# Zig remplace le kit de développement d'Apple, absent ici.
#
# Usage : scripts/compiler-macos.sh [cible…]
#   cibles : aarch64-apple-darwin x86_64-apple-darwin (défaut : les deux)
# Outils : ceux de scripts/compiler-binaires.sh (Zig, cargo-zigbuild,
# cargo-about, le Rust épinglé de scripts/rust-binaires.txt), python3, et
# les cibles macOS de ce Rust :
#   rustup target add --toolchain <version> aarch64-apple-darwin x86_64-apple-darwin
# Lancé par la CI locale complète (tâche `macos`), qui garde les archives
# dans sa trace (.git/ci-locale/<commit>/macos/).
set -euo pipefail
# En cas d'échec : la ligne, la commande et son code de sortie (137 : tuée
# par le système, manque de mémoire par exemple ; 143 : arrêtée par un
# autre programme).
trap 'code=$?; echo "échec (code $code) : ligne $LINENO : $BASH_COMMAND" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"

OUTILS_ZIG="${OUTILS_ZIG:-$HOME/.local/share/jdd-zig}"
if [ -x "$OUTILS_ZIG/bin/cargo-zigbuild" ]; then
  export PATH="$OUTILS_ZIG/bin:$PATH"
  export CARGO_ZIGBUILD_PYTHON_PATH="$OUTILS_ZIG/bin/python3"
fi
command -v cargo-zigbuild >/dev/null || { echo "cargo-zigbuild est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }
command -v cargo-about >/dev/null || { echo "cargo-about est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }
command -v python3 >/dev/null || { echo "python3 est nécessaire" >&2; exit 1; }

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

RUSTC=(rustc "+$RUST_BINAIRES")
# Binaire et archive reproductibles (dates, chemins) : scripts/commun-binaires.sh.
# shellcheck source=scripts/commun-binaires.sh
source scripts/commun-binaires.sh

VERSION="$(cargo metadata --no-deps --format-version 1 --locked \
  | sed -n 's/.*"name":"j-disk-doctor","version":"\([^"]*\)".*/\1/p')"
[ -n "$VERSION" ] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }

mkdir -p dist-macos
echo "Mentions des licences des dépendances (cargo about, cibles macOS)…"
cargo about generate --locked --fail --target aarch64-apple-darwin --target x86_64-apple-darwin \
  about.hbs -o dist-macos/LICENCES-TIERCES.md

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
  sans_chemins_locaux "$binaire"
  signature="$(python3 -I scripts/signature-macos.py "$binaire")"
  echo "   signature : $signature"
  case "$c" in
    aarch64-*) [ "$signature" = "ad hoc" ] || { echo "$binaire : signature ad hoc absente (obligatoire sur arm64)" >&2; exit 1; } ;;
  esac
  archiver dist-macos "jdd-$VERSION-${c%%-*}-macos" "$binaire"
done
# Les tests aussi doivent compiler : un contributeur sur Mac lance
# `cargo test` (docs/ESSAI-MACOS.md). Compilés, jamais lancés ici. Une seule
# architecture suffit (le code propre au Mac est le même pour Apple et
# Intel : `target_os = "macos"`), et en mode debug : seule compte la
# compilation, pas l'optimisation (44 des 52 minutes de l'étape avant le
# 2026-12-22, variante b' validée par l'utilisateur).
echo "== tests (${CIBLES[0]}, debug)"
cargo "+$RUST_BINAIRES" zigbuild --locked --tests --target "${CIBLES[0]}"
echo "   tests compilés"
rm -f dist-macos/LICENCES-TIERCES.md

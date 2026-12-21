#!/usr/bin/env bash
# Compile les binaires publiés de jdd (D-94), les contrôle et les range en
# archives dans dist/ :
#
#   jdd-<version>-<arch>-linux-<gnu|musl>.tar.gz
#     └─ jdd-<version>-<arch>-linux-<gnu|musl>/
#          jdd, LICENSE-MIT, LICENSE-APACHE, LICENCES-TIERCES.md, README.md
#
# - gnu  : lié contre glibc 2.28 au plus (Debian 10, RHEL/Alma 8, Ubuntu
#          18.10 et plus récents) ; garde NSS (comptes LDAP/SSSD).
# - musl : statique, tourne partout (Alpine, conteneurs minimaux) ; ne voit
#          que les comptes de /etc/passwd.
#
# Contrôles (le script échoue sinon) : architecture du binaire ; gnu : aucun
# symbole au-delà de GLIBC_2.28 ; musl : aucun interpréteur dynamique.
# L'essai réel des binaires se fait ensuite avec scripts/essai-binaires.sh.
#
# Usage : scripts/compiler-binaires.sh [cible…]
#   cibles : x86_64-gnu x86_64-musl aarch64-gnu aarch64-musl (défaut : toutes)
#
# Outils (sans sudo, voir CONTRIBUTING.md § Prérequis) : cargo-zigbuild et
# Zig, d'après scripts/outils-binaires.txt (pris dans ~/.local/share/jdd-zig
# s'il existe, ou OUTILS_ZIG=<dossier>), cargo-about, et le Rust épinglé de
# scripts/rust-binaires.txt avec ses cibles (commande donnée plus bas si absent).
set -euo pipefail
# En cas d'échec : la ligne, la commande et son code de sortie (137 : tuée
# par le système, manque de mémoire par exemple ; 143 : arrêtée par un
# autre programme).
trap 'code=$?; echo "échec (code $code) : ligne $LINENO : $BASH_COMMAND" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"

GLIBC_MAX="2.28"
OUTILS_ZIG="${OUTILS_ZIG:-$HOME/.local/share/jdd-zig}"
if [ -x "$OUTILS_ZIG/bin/cargo-zigbuild" ]; then
  export PATH="$OUTILS_ZIG/bin:$PATH"
  # cargo-zigbuild trouve Zig dans le paquet Python `ziglang` de ce Python-là.
  export CARGO_ZIGBUILD_PYTHON_PATH="$OUTILS_ZIG/bin/python3"
fi
command -v cargo-zigbuild >/dev/null || { echo "cargo-zigbuild est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }
command -v cargo-about >/dev/null || { echo "cargo-about est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }
command -v readelf >/dev/null || { echo "readelf (binutils) est nécessaire" >&2; exit 1; }

# Version de Rust épinglée pour les binaires (scripts/rust-binaires.txt) :
# la toolchain de ce nom si rustup l'a, sinon le Rust actif s'il est de la
# même version ; refus sinon (le binaire ne serait plus reproductible).
RUST_BINAIRES="$(grep -v '^#' scripts/rust-binaires.txt | tr -d '[:space:]')"
[ -n "$RUST_BINAIRES" ] || { echo "scripts/rust-binaires.txt : version de Rust absente" >&2; exit 1; }
if command -v rustup >/dev/null && rustup toolchain list | grep -q "^$RUST_BINAIRES-"; then
  CARGO=(cargo "+$RUST_BINAIRES")
  RUSTC=(rustc "+$RUST_BINAIRES")
elif rustc --version | grep -q "^rustc $RUST_BINAIRES "; then
  CARGO=(cargo)
  RUSTC=(rustc)
else
  echo "Les binaires se compilent avec Rust $RUST_BINAIRES (scripts/rust-binaires.txt) ; ici : $(rustc --version)." >&2
  echo "Pour l'installer à côté, sans toucher au Rust par défaut :" >&2
  echo "  rustup toolchain install $RUST_BINAIRES --profile minimal --target x86_64-unknown-linux-musl,aarch64-unknown-linux-gnu,aarch64-unknown-linux-musl" >&2
  exit 1
fi
echo "Rust : $("${RUSTC[@]}" --version)"

VERSION="$(cargo metadata --no-deps --format-version 1 --locked \
  | sed -n 's/.*"name":"j-disk-doctor","version":"\([^"]*\)".*/\1/p')"
[ -n "$VERSION" ] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }

CIBLES=("$@")
[ ${#CIBLES[@]} -gt 0 ] || CIBLES=(x86_64-gnu x86_64-musl aarch64-gnu aarch64-musl)

# Binaire et archive reproductibles (dates, chemins) : scripts/commun-binaires.sh.
# shellcheck source=scripts/commun-binaires.sh
source scripts/commun-binaires.sh

mkdir -p dist
echo "Mentions des licences des dépendances (cargo about)…"
cargo about generate --locked --fail about.hbs -o dist/LICENCES-TIERCES.md

for cible in "${CIBLES[@]}"; do
  arch="${cible%-*}"
  libc="${cible#*-}"
  case "$arch" in
    x86_64) machine="X86-64" ;;
    aarch64) machine="AArch64" ;;
    *) echo "architecture inconnue : $cible" >&2; exit 1 ;;
  esac
  case "$libc" in
    gnu) triplet="$arch-unknown-linux-gnu"; zigcible="$triplet.$GLIBC_MAX" ;;
    musl) triplet="$arch-unknown-linux-musl"; zigcible="$triplet" ;;
    *) echo "bibliothèque C inconnue : $cible" >&2; exit 1 ;;
  esac

  echo "== $cible : compilation ($zigcible)"
  "${CARGO[@]}" zigbuild --release --locked --target "$zigcible"
  binaire="${CARGO_TARGET_DIR:-target}/$triplet/release/jdd"

  echo "== $cible : contrôles"
  readelf -h "$binaire" | grep -q "Machine:.*$machine" \
    || { echo "$binaire : architecture attendue $machine" >&2; exit 1; }
  sans_chemins_locaux "$binaire"
  if [ "$libc" = gnu ]; then
    # Plus haute version de glibc demandée par un symbole importé.
    demandee="$(readelf -W --version-info "$binaire" | grep -o 'GLIBC_[0-9.]*' \
      | sed 's/GLIBC_//' | sort -uV | tail -1)"
    if [ "$(printf '%s\n%s\n' "$demandee" "$GLIBC_MAX" | sort -V | tail -1)" != "$GLIBC_MAX" ]; then
      echo "$binaire demande glibc $demandee (au plus $GLIBC_MAX attendu)" >&2
      exit 1
    fi
    echo "   glibc demandée : $demandee au plus"
  else
    if readelf -l "$binaire" | grep -q INTERP || readelf -d "$binaire" | grep -q NEEDED; then
      echo "$binaire n'est pas statique" >&2
      exit 1
    fi
    echo "   statique : aucune bibliothèque ni interpréteur demandés"
  fi

  archiver dist "jdd-$VERSION-$arch-linux-$libc" "$binaire"
done
rm -f dist/LICENCES-TIERCES.md

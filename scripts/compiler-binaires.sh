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
# s'il existe, ou OUTILS_ZIG=<dossier>), cargo-about, et les cibles Rust :
#   rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-gnu aarch64-unknown-linux-musl
set -euo pipefail
trap 'echo "échec : ligne $LINENO : $BASH_COMMAND" >&2' ERR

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

VERSION="$(cargo metadata --no-deps --format-version 1 --locked \
  | sed -n 's/.*"name":"j-disk-doctor","version":"\([^"]*\)".*/\1/p')"
[ -n "$VERSION" ] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }

CIBLES=("$@")
[ ${#CIBLES[@]} -gt 0 ] || CIBLES=(x86_64-gnu x86_64-musl aarch64-gnu aarch64-musl)

# Dates des fichiers de l'archive fixées à celle du dernier commit : deux
# compilations du même commit donnent la même archive (à binaire égal).
SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}"
export SOURCE_DATE_EPOCH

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
  cargo zigbuild --release --locked --target "$zigcible"
  binaire="target/$triplet/release/jdd"

  echo "== $cible : contrôles"
  readelf -h "$binaire" | grep -q "Machine:.*$machine" \
    || { echo "$binaire : architecture attendue $machine" >&2; exit 1; }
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

  nom="jdd-$VERSION-$arch-linux-$libc"
  rm -rf "dist/$nom" "dist/$nom.tar.gz"
  mkdir "dist/$nom"
  install -m 755 "$binaire" "dist/$nom/jdd"
  install -m 644 LICENSE-MIT LICENSE-APACHE README.md dist/LICENCES-TIERCES.md "dist/$nom/"
  tar --sort=name --mtime="@$SOURCE_DATE_EPOCH" --owner=0 --group=0 --numeric-owner \
    -C dist -cf - "$nom" | gzip -n -9 > "dist/$nom.tar.gz"
  rm -rf "dist/$nom"
  echo "   dist/$nom.tar.gz ($(du -h "dist/$nom.tar.gz" | cut -f1))"
done
rm -f dist/LICENCES-TIERCES.md

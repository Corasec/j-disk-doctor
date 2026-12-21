#!/usr/bin/env bash
# Essaie les binaires publiés (archives de dist/, produites par
# scripts/compiler-binaires.sh) dans des conteneurs Docker jetables, sur
# plusieurs distributions (D-94) :
#
#   gnu  : almalinux:8 (glibc 2.28, le plancher annoncé), debian:12,
#          almalinux:9, ubuntu:latest
#   musl : alpine:latest, busybox:latest (presque rien d'installé)
#
# Dans chaque conteneur, sous le compte `nobody` (pas root, recherche du
# compte par le système) : `jdd --version`, `jdd --help`, puis un scan
# complet d'un petit dossier factice (JDD_RACINE_SCAN, XDG_* redirigés dans
# /tmp du conteneur), qui écrit l'index SQLite. Le binaire est monté en
# lecture seule ; rien ne touche la vraie machine, le conteneur disparaît à
# la fin (`--rm`).
#
# aarch64 : conteneurs `--platform linux/arm64`, émulés par qemu. Sans qemu
# enregistré sur la machine (binfmt_misc), ces essais sont sautés avec un
# message ; ESSAI_ARM=obligatoire les rend obligatoires (CI locale complète).
#
# Usage : scripts/essai-binaires.sh [archive.tar.gz…]   (défaut : dist/*.tar.gz)
# Images téléchargées au premier lancement : voir docs/AUDIT.md
# § « Téléchargements de l'audit (à supprimer) ».
set -euo pipefail
# En cas d'échec : la ligne, la commande et son code de sortie (137 : tuée
# par le système, manque de mémoire par exemple ; 143 : arrêtée par un
# autre programme).
trap 'code=$?; echo "échec (code $code) : ligne $LINENO : $BASH_COMMAND" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
command -v docker >/dev/null || { echo "docker est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }

ARCHIVES=("$@")
if [ ${#ARCHIVES[@]} -eq 0 ]; then
  shopt -s nullglob
  ARCHIVES=("$RACINE"/dist/jdd-*.tar.gz)
  shopt -u nullglob
fi
[ ${#ARCHIVES[@]} -gt 0 ] || { echo "aucune archive : lancer d'abord scripts/compiler-binaires.sh" >&2; exit 1; }

BROUILLON="$(mktemp -d)"
trap 'rm -rf "$BROUILLON"' EXIT

# Lancé dans le conteneur, par `sh` (dash, ash de busybox…) : POSIX seulement.
# shellcheck disable=SC2016
SCENARIO='
set -eu
d=$(mktemp -d)
mkdir -p "$d/racine/projet-a/cache" "$d/racine/Documents" "$d/maison"
echo "bonjour" > "$d/racine/Documents/note.txt"
head -c 200000 /dev/zero > "$d/racine/projet-a/cache/gros.bin"
export HOME="$d/maison" XDG_DATA_HOME="$d/data" XDG_CONFIG_HOME="$d/config" \
  XDG_CACHE_HOME="$d/cache" JDD_RACINE_SCAN="$d/racine"
/essai/jdd --version
/essai/jdd --help > /dev/null
# Sans variable de langue (le cas des conteneurs) : anglais (D-97).
/essai/jdd scan > "$d/sortie"
grep -q "Total: 2 files" "$d/sortie"
grep -q "Index saved" "$d/sortie"
test -s "$d/data/j-disk-doctor/index.sqlite"
# En français, même sans la locale installée : jdd ne lit que la variable.
LC_MESSAGES=fr_FR.UTF-8 /essai/jdd scan > "$d/sortie"
grep -q "Total : 2 fichiers" "$d/sortie"
grep -q "Index enregistré" "$d/sortie"
echo "scan et index : bons (anglais et français)"
'

arm_disponible() {
  [ -e /proc/sys/fs/binfmt_misc/qemu-aarch64 ]
}

echecs=0
for archive in "${ARCHIVES[@]}"; do
  nom="$(basename "$archive" .tar.gz)"      # jdd-<version>-<arch>-linux-<libc>
  libc="${nom##*-}"
  arch="$(echo "$nom" | sed -n 's/^jdd-[^-]*-\([^-]*\)-linux-.*$/\1/p')"
  version="$(echo "$nom" | sed -n 's/^jdd-\([^-]*\)-.*$/\1/p')"
  case "$arch" in
    x86_64) plateforme=linux/amd64 ;;
    aarch64) plateforme=linux/arm64 ;;
    *) echo "$archive : architecture inconnue" >&2; exit 1 ;;
  esac
  case "$libc" in
    gnu) images=(almalinux:8 debian:12 almalinux:9 ubuntu:latest) ;;
    musl) images=(alpine:latest busybox:latest) ;;
    *) echo "$archive : bibliothèque C inconnue" >&2; exit 1 ;;
  esac

  if [ "$arch" = aarch64 ] && ! arm_disponible; then
    if [ "${ESSAI_ARM:-}" = obligatoire ]; then
      echo "$nom : qemu-aarch64 absent, essai obligatoire (ESSAI_ARM)" >&2
      exit 1
    fi
    echo "== $nom : sauté (pas d'émulation aarch64 sur cette machine, voir CONTRIBUTING.md)"
    continue
  fi

  dossier="$BROUILLON/$nom"
  mkdir -p "$dossier"
  tar -xzf "$archive" -C "$BROUILLON"
  for f in jdd LICENSE-MIT LICENSE-APACHE LICENCES-TIERCES.md README.md; do
    [ -f "$dossier/$f" ] || { echo "$nom : $f manque dans l'archive" >&2; exit 1; }
  done

  for image in "${images[@]}"; do
    echo "== $nom sur $image ($plateforme)"
    if sortie="$(docker run --rm --quiet --platform "$plateforme" --user 65534:65534 \
        -v "$dossier:/essai:ro" "$image" sh -c "$SCENARIO" 2>&1)" \
        && grep -q "^jdd $version$" <<<"$sortie" \
        && ! grep -q "not found (required by" <<<"$sortie"; then
      # Second test : une glibc trop vieille pour un symbole « faible » ne
      # bloque pas le démarrage, elle l'annonce seulement : refusé aussi.
      sed 's/^/   /' <<<"$sortie"
    else
      sed 's/^/   /' <<<"$sortie"
      echo "   ÉCHEC" >&2
      echecs=$((echecs + 1))
    fi
  done
done

if [ "$echecs" -gt 0 ]; then
  echo "Essais en échec : $echecs" >&2
  exit 1
fi
echo "Tous les essais sont bons."

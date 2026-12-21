#!/usr/bin/env bash
# Essaie la lecture de Homebrew par l'onglet Applis (E9-8, D-112) sur un
# vrai Homebrew, celui de l'image officielle `homebrew/brew` (Linux).
#
# Dans un conteneur jetable (`--rm`), sous le compte `linuxbrew` de
# l'image : `brew install xz pv` (pv tire la dépendance ncurses) et
# `brew install --cask font-hack` (des polices : pas d'appli `.app` sous
# Linux). Puis les dossiers `Cellar`, `Caskroom` et `opt` sont copiés dans
# un dossier jetable de la machine, et le test ignoré
# `un_vrai_homebrew_est_lu_comme_attendu` (tests/applis_macos.rs) les lit
# comme une racine de système :
#   - Homebrew reconnu (gestionnaire « brew ») ;
#   - xz et pv listés, avec version et taille ; ncurses (dépendance) non ;
#   - font-hack listé comme cask, sous son nom affiché « Hack ».
#
# Les casks d'applis `.app` (macOS) ne s'installent pas sous Linux : leur
# lecture est vérifiée par les tests, d'après le code de Homebrew, et sur un
# Mac par docs/ESSAI-MACOS.md.
#
# Le conteneur télécharge les logiciels : il faut le réseau (jdd, lui, ne
# s'y connecte jamais, D-95). Pas lancé par la CI locale pour cette raison :
# à lancer quand on touche à la lecture de Homebrew.
#
# Usage : scripts/essai-homebrew.sh
# Image : homebrew/brew, dans docs/AUDIT.md § « Téléchargements de l'audit ».
set -euo pipefail

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
BROUILLON="$(mktemp -d)"
trap 'rm -rf "$BROUILLON"' EXIT

echo "== Installation dans le conteneur homebrew/brew"
docker run --rm homebrew/brew:latest bash -euc '
  export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ANALYTICS=1
  brew install -q xz pv >/dev/null 2>&1
  brew install -q --cask font-hack >/dev/null 2>&1
  brew list --versions >&2
  cd / && tar -cf - home/linuxbrew/.linuxbrew/Cellar home/linuxbrew/.linuxbrew/Caskroom \
    home/linuxbrew/.linuxbrew/opt
' > "$BROUILLON/homebrew.tar"
mkdir "$BROUILLON/racine"
tar -C "$BROUILLON/racine" -xf "$BROUILLON/homebrew.tar"
rm "$BROUILLON/homebrew.tar"

echo "== Lecture par jdd"
cd "$RACINE"
JDD_ESSAI_HOMEBREW="$BROUILLON/racine" LC_MESSAGES=fr_FR.UTF-8 \
  cargo test -q --test applis_macos -- --ignored --nocapture un_vrai_homebrew_est_lu_comme_attendu
echo "Essai Homebrew réussi."

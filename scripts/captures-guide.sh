#!/usr/bin/env bash
# Refait les captures d'écran du guide (docs/GUIDE.md, docs/GUIDE.en.md) :
# jdd lancé dans un vrai terminal (tmux), dans un conteneur, au nom d'une
# utilisatrice inventée (« ana », dossier factice de scripts/dossier-factice.sh,
# faux moteur Docker), en français puis en anglais ; chaque écran devient une
# image SVG dans docs/guide/captures/<langue>/.
#
# Rien de la machine qui lance le script n'apparaît sur les écrans : ana a
# son propre disque (tmpfs de 2 Go, sinon l'alerte montrerait la place libre
# du disque de la machine) ; le
# dossier personnel, les projets et les images sont inventés. Les paquets
# de l'onglet Applis sont ceux de l'image du conteneur (Ubuntu 24.04).
#
# Usage : scripts/captures-guide.sh
# Prérequis : Docker ; l'image locale jdd-captures, construite au premier
# lancement depuis jdd-essai-partage (scripts/essai-root.sh) plus git.
set -euo pipefail
trap 'echo "!!! ÉCHEC : « $BASH_COMMAND » a échoué (ligne $LINENO)" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"
IMAGE=jdd-captures
LARGEUR=120 HAUTEUR=32

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  docker image inspect jdd-essai-partage >/dev/null 2>&1 \
    || { echo "image jdd-essai-partage absente : lancer d'abord scripts/essai-root.sh" >&2; exit 1; }
  DOCKER_BUILDKIT=1 docker build -q -t "$IMAGE" - >/dev/null <<'EOF'
FROM jdd-essai-partage
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends git >/dev/null \
 && rm -rf /var/lib/apt/lists/* && useradd -m -s /bin/bash ana
EOF
fi

echo "== binaires"
cargo build -q --release --locked
cargo build -q --release --locked --example images_factices
BIN="$(mktemp -d)"; SORTIE="$(mktemp -d)"
trap 'rm -rf "$BIN" "$SORTIE"' EXIT
cp target/release/jdd target/release/examples/images_factices "$BIN/"
chmod -R a+rX "$BIN"; chmod 777 "$SORTIE"

echo "== écrans (${LARGEUR}×${HAUTEUR}, français puis anglais)"
docker run --rm --hostname machine-ana --tmpfs /home/ana:size=2g,exec,mode=755 -e LARGEUR=$LARGEUR -e HAUTEUR=$HAUTEUR \
  -v "$RACINE:/depot:ro" -v "$BIN:/opt/jdd:ro" -v "$SORTIE:/sortie" \
  "$IMAGE" bash /depot/scripts/captures-guide-scenes.sh

echo "== images"
for langue in fr en; do
  mkdir -p "docs/guide/captures/$langue"
  rm -f "docs/guide/captures/$langue"/*.svg
  for e in "$SORTIE/$langue"/*.ansi; do
    nom="$(basename "$e" .ansi)"
    python3 -I scripts/ansi-vers-svg.py "$e" "docs/guide/captures/$langue/$nom.svg" $LARGEUR $HAUTEUR
  done
  # Les sorties des commandes sans interface, en texte (pour le guide).
  cp "$SORTIE/$langue"/cli-*.txt "docs/guide/captures/$langue/"
  echo "   $langue : $(ls "docs/guide/captures/$langue" | wc -l) images"
done
if [ -n "${GARDER_TEXTE:-}" ]; then  # pour relire les écrans en texte
  mkdir -p "$GARDER_TEXTE"
  for e in "$SORTIE"/*/*.ansi; do
    sed 's/\x1b\[[0-9;]*[A-Za-z]//g' "$e" > "$GARDER_TEXTE/$(basename "$(dirname "$e")")-$(basename "$e" .ansi).txt"
  done
fi

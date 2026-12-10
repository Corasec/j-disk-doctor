#!/usr/bin/env bash
# Essais qui demandent root (vrais montages : tests/vidage_montages.rs),
# lancés dans un conteneur Docker jetable : rien ne se monte sur la vraie
# machine, le conteneur disparaît à la fin (`--rm`).
#
# - Le binaire de test est compilé ici, puis lancé dans le conteneur
#   (lecture seule) ; l'image doit avoir une glibc au moins aussi récente
#   que la machine (par défaut ubuntu:24.04 ; IMAGE=… pour en changer).
# - `--cap-add SYS_ADMIN` et `apparmor=unconfined` : le droit de faire des
#   montages, à l'intérieur du conteneur seulement.
# - La CI fait la même chose sans Docker, avec `sudo` (.github/workflows/ci.yml).
#
# Usage : scripts/essai-root.sh
# Image téléchargée au premier lancement : voir docs/AUDIT.md
# § « Téléchargements de l'audit (à supprimer) ».
set -euo pipefail

command -v docker >/dev/null || { echo "docker est nécessaire (CONTRIBUTING.md § Prérequis)"; exit 1; }
command -v jq >/dev/null || { echo "jq est nécessaire (CONTRIBUTING.md § Prérequis)"; exit 1; }
IMAGE="${IMAGE:-ubuntu:24.04}"

# `--message-format=json` : cargo dit où il a rangé le binaire de test.
BINAIRE="$(cargo test --test vidage_montages --no-run --message-format=json \
  | jq -r 'select(.profile.test == true and .target.name == "vidage_montages") | .executable')"
[ -x "$BINAIRE" ] || { echo "binaire de test introuvable"; exit 1; }

docker run --rm --cap-add SYS_ADMIN --security-opt apparmor=unconfined \
  -v "$BINAIRE:/essai:ro" "$IMAGE" /essai --ignored --test-threads=1

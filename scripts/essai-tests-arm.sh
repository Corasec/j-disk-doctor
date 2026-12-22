#!/usr/bin/env bash
# Lance toute la suite de tests sur aarch64 (AUDIT P-24) : les binaires de
# test sont compilés pour aarch64 musl (zigbuild, comme les binaires
# publiés), puis lancés un par un dans une Alpine arm64, sous qemu, au nom
# d'un compte ordinaire (`ana`).
#
# Manuel, hors CI : environ 15 min sous qemu, et la cible pèse ~13 Go. À
# lancer avant une version, ou après un changement qui touche au système
# (appels bas niveau, tailles, alignement, ordre des octets).
#
# Usage : scripts/essai-tests-arm.sh [MOTIF]
#   MOTIF : ne lance que les binaires de test dont le nom le contient
#   (« snapshot », « vidage »…).
# Variables :
#   CIBLE_ARM   dossier de compilation (défaut : target/essai-arm) ; à
#               supprimer ensuite pour rendre la place (rm -rf target/essai-arm)
#   SORTIE_ARM  où écrire les journaux (défaut : un dossier jetable, affiché)
#
# Prérequis (CONTRIBUTING.md § Prérequis et § Portabilité) : Docker, qemu
# pour arm64 (paquet qemu-user-static ou binfmt de Docker), cargo-zigbuild et
# Zig (comme scripts/compiler-binaires.sh), et la cible Rust
# aarch64-unknown-linux-musl pour la version de scripts/rust-binaires.txt.
#
# Rien de la machine n'est modifié hors du dossier de compilation et de
# l'image locale `jdd-essai-arm` (docker image rm jdd-essai-arm).

set -euo pipefail
trap 'echo "!!! ÉCHEC : « $BASH_COMMAND » a échoué (ligne $LINENO)" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"
MOTIF="${1:-}"
CIBLE="aarch64-unknown-linux-musl"
IMAGE="jdd-essai-arm"
export CARGO_TARGET_DIR="$(realpath -m "${CIBLE_ARM:-target/essai-arm}")"
SORTIE="${SORTIE_ARM:-$(mktemp -d)}"
mkdir -p "$SORTIE"

# --- Outils
OUTILS_ZIG="${OUTILS_ZIG:-$HOME/.local/share/jdd-zig}"
if [ -x "$OUTILS_ZIG/bin/cargo-zigbuild" ]; then
  export PATH="$OUTILS_ZIG/bin:$PATH"
  export CARGO_ZIGBUILD_PYTHON_PATH="$OUTILS_ZIG/bin/python3"
fi
command -v cargo-zigbuild >/dev/null || { echo "cargo-zigbuild est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }
command -v docker >/dev/null || { echo "Docker est nécessaire" >&2; exit 1; }
RUST_BINAIRES="$(grep -v '^#' scripts/rust-binaires.txt | tr -d '[:space:]')"

# --- L'image : Alpine arm64 avec git (des tests créent des dépôts). Construite
# par BuildKit, qui ne retague pas l'image de base : l'alpine:latest locale
# (amd64) reste ce qu'elle est.
echo "== image $IMAGE (arm64)"
DOCKER_BUILDKIT=1 docker build -q --platform linux/arm64 -t "$IMAGE" - >/dev/null <<'EOF'
FROM alpine:3.21
RUN apk add --no-cache git && adduser -D ana
EOF
[ "$(docker run --rm --platform linux/arm64 "$IMAGE" uname -m)" = aarch64 ] \
  || { echo "l'image ne tourne pas en aarch64 : qemu pour arm64 manque (CONTRIBUTING.md § Portabilité)" >&2; exit 1; }

# --- Compilation des tests (debug, comme cargo test)
echo "== compilation des tests ($CIBLE, Rust $RUST_BINAIRES) dans $CARGO_TARGET_DIR"
cargo "+$RUST_BINAIRES" zigbuild --locked --tests --target "$CIBLE" \
  --message-format=json-render-diagnostics > "$SORTIE/compilation.json"
python3 -I - "$SORTIE/compilation.json" "$MOTIF" > "$SORTIE/binaires.txt" <<'EOF'
import json, os, sys
motif = sys.argv[2]
for ligne in open(sys.argv[1]):
    try: m = json.loads(ligne)
    except ValueError: continue
    e = m.get("executable")
    if m.get("reason") == "compiler-artifact" and e and m["profile"].get("test") \
            and motif in os.path.basename(e):
        print(e)
EOF
total=$(wc -l < "$SORTIE/binaires.txt")
[ "$total" -gt 0 ] || { echo "aucun binaire de test (motif « $MOTIF »)" >&2; exit 1; }

# --- Lancement. Le dépôt, la cible et les sources des crates sont montés aux
# mêmes chemins, en lecture seule : les tests trouvent leurs données
# (tests/donnees, CARGO_MANIFEST_DIR) et `age`, compilé en debug, lit ses
# textes dans ses sources.
SOURCES_CRATES="${CARGO_HOME:-$HOME/.cargo}/registry/src"
echo "== $total binaires de test, journaux dans $SORTIE"
debut=$SECONDS
docker run --rm --platform linux/arm64 \
  -v "$RACINE:$RACINE:ro" -v "$CARGO_TARGET_DIR:$CARGO_TARGET_DIR:ro" \
  -v "$SOURCES_CRATES:$SOURCES_CRATES:ro" -v "$SORTIE:/sortie" \
  -e DEPOT="$RACINE" "$IMAGE" sh -c '
    chown ana /sortie
    echecs=0
    while read -r e; do
      nom=$(basename "$e")
      if su ana -c "cd \"$DEPOT\" && HOME=/home/ana LC_MESSAGES=fr_FR.UTF-8 RUST_TEST_THREADS=4 \"$e\" -q" \
           > "/sortie/$nom.log" 2>&1; then
        echo "ok    $nom"
      else
        echo "ÉCHEC $nom"; echecs=$((echecs + 1))
      fi
    done < /sortie/binaires.txt
    echo "$echecs" > /sortie/echecs' | tee "$SORTIE/bilan.txt"
echecs=$(cat "$SORTIE/echecs")
echo "== $echecs échec(s) sur $total binaires de test, en $(( (SECONDS - debut) / 60 )) min (journaux : $SORTIE)"
[ "$echecs" = 0 ]

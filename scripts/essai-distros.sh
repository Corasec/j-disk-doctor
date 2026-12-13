#!/usr/bin/env bash
# Essaie `jdd snapshot --list` sur de vraies distributions (D-103), dans des
# conteneurs Docker jetables : chaque gestionnaire de paquets est vérifié
# sur un vrai système, pas seulement sur un faux.
#
# Dans chaque conteneur (root du conteneur seulement) : `jq` est installé à
# la main, ce qui tire une dépendance ; un compte ordinaire `ana` reçoit un
# dépôt git dont l'adresse contient un faux jeton. Puis, sous ce compte,
# `jdd snapshot --list` doit :
#   - noter `jq` sous le bon gestionnaire (apt, dnf, zypper, pacman, apk) ;
#   - ne pas noter la dépendance (paquets installés à la main seulement) ;
#   - noter le dépôt, avec son adresse **sans** le jeton.
#
# Le binaire est le binaire musl statique (tourne partout), monté en lecture
# seule. Rien ne touche la vraie machine ; les conteneurs disparaissent à la
# fin (`--rm`). Les conteneurs téléchargent `jq` et `git` : il faut le
# réseau (jdd, lui, ne s'y connecte jamais, D-95). Pas lancé par la CI
# locale pour cette raison.
#
# Usage : scripts/essai-distros.sh [binaire-musl]
#   défaut : compile x86_64-musl avec scripts/compiler-binaires.sh et prend
#   celui de dist/.
# Images : voir docs/AUDIT.md § « Téléchargements de l'audit ».
set -euo pipefail

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
BROUILLON="$(mktemp -d)"
trap 'rm -rf "$BROUILLON"' EXIT

if [ $# -ge 1 ]; then
  BINAIRE="$(realpath "$1")"
else
  "$RACINE/scripts/compiler-binaires.sh" x86_64-musl > "$BROUILLON/compilation.log" 2>&1 \
    || { tail -20 "$BROUILLON/compilation.log"; exit 1; }
  archive="$(ls -t "$RACINE"/dist/jdd-*-x86_64-linux-musl.tar.gz | head -1)"
  tar -C "$BROUILLON" -xzf "$archive"
  BINAIRE="$(ls "$BROUILLON"/jdd-*/jdd)"
fi

# image | commande d'installation | gestionnaire attendu | une dépendance de jq
DISTRIBUTIONS=(
  "debian:12|apt-get update -qq && apt-get install -y -qq jq git >/dev/null|apt|libjq1"
  "ubuntu:24.04|apt-get update -qq && apt-get install -y -qq jq git >/dev/null|apt|libjq1"
  "almalinux:9|dnf install -y -q jq git >/dev/null|dnf|oniguruma"
  "fedora:latest|dnf install -y -q jq git util-linux >/dev/null|dnf|oniguruma"
  "opensuse/tumbleweed:latest|zypper -q -n install jq git >/dev/null|zypper|libjq1"
  "archlinux:latest|pacman -Sy --noconfirm --quiet jq git >/dev/null|pacman|oniguruma"
  "alpine:latest|apk add -q jq git >/dev/null|apk|oniguruma"
)

# Ce qui tourne dans le conteneur, en root : installer, créer `ana` et son
# dépôt, puis lancer jdd sous son compte.
cat > "$BROUILLON/dedans.sh" <<'DEDANS'
set -eu
sh -c "$INSTALLER"
# `useradd` presque partout ; `adduser` de BusyBox sur Alpine. Un UID libre
# (Ubuntu a déjà un compte 1000).
if command -v useradd >/dev/null; then useradd -m -u 1500 ana; else adduser -D -u 1500 ana; fi
cat > /tmp/compte.sh <<'COMPTE'
set -eu
export HOME=/home/ana
mkdir -p ~/projets/projet-a && cd ~/projets/projet-a
git init -q && git -c user.name=Test -c user.email=test@example.invalid commit -q --allow-empty -m debut
git remote add origin https://jeton-secret@example.invalid/ana/projet-a.git
LC_MESSAGES=fr_FR.UTF-8 /jdd snapshot --list
COMPTE
chmod 644 /tmp/compte.sh
# `runuser` (util-linux : Fedora n'a pas `su`), sinon `su` (BusyBox).
if command -v runuser >/dev/null; then runuser -u ana -- sh /tmp/compte.sh; else su ana -s /bin/sh -c 'sh /tmp/compte.sh'; fi
DEDANS

echecs=0
for ligne in "${DISTRIBUTIONS[@]}"; do
  IFS='|' read -r image installer gestionnaire dependance <<< "$ligne"
  printf '%-28s ' "$image"
  if ! sortie="$(docker run --rm --quiet -v "$BINAIRE:/jdd:ro" -v "$BROUILLON/dedans.sh:/dedans.sh:ro" \
      -e INSTALLER="$installer" "$image" sh /dedans.sh 2>&1)"; then
    echo "ÉCHEC (conteneur)"; echo "$sortie" | tail -15; echecs=$((echecs + 1)); continue
  fi
  ligne_paquets="$(echo "$sortie" | grep -E "^  $gestionnaire \(" || true)"
  probleme=""
  echo "$ligne_paquets" | grep -qE "(: |, )jq(,|$)" || probleme="jq absent de la ligne « $gestionnaire »"
  echo "$ligne_paquets" | grep -qE "(: |, )$dependance(,|$)" && probleme="dépendance $dependance notée"
  echo "$sortie" | grep -q "jeton-secret" && probleme="jeton visible"
  echo "$sortie" | grep -q "~/projets/projet-a  https://example.invalid/ana/projet-a.git" \
    || probleme="${probleme:-dépôt absent ou adresse inattendue}"
  if [ -n "$probleme" ]; then
    echo "ÉCHEC : $probleme"; echo "$sortie" | head -30; echecs=$((echecs + 1))
  else
    nombre="$(echo "$ligne_paquets" | sed -E 's/^  [a-z]+ \(([0-9 ]+)\).*/\1/')"
    echo "ok ($gestionnaire : $nombre paquets à la main, jq noté, $dependance écarté, dépôt sans jeton)"
  fi
done

[ "$echecs" -eq 0 ] && echo "Toutes les distributions : ok." || { echo "$echecs distribution(s) en échec."; exit 1; }

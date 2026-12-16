#!/usr/bin/env bash
# Essaie `jdd snapshot --secrets` contre l'outil `age` officiel (E8-4,
# D-16) : le `secrets.age` écrit par jdd doit s'ouvrir sans jdd, avec
# `age -d` (implémentation de référence, en Go, paquet `age` de Debian), et
# rendre les secrets intacts, avec leurs droits.
#
# Dans un conteneur Debian 12 jetable (`--rm`) : un compte `ana` reçoit une
# fausse clé SSH et des réglages ; sous ce compte, `jdd snapshot --secrets`
# est lancé dans un pseudo-terminal (`script`), qui lui tape la phrase de
# passe ; puis `age -d` déchiffre, de même dans un pseudo-terminal. Vérifié :
#   - l'archive contient secrets.age, et la clé n'y est pas en clair ;
#   - `age -d secrets.age | tar xzf -` (la commande du LISEZMOI) rend la
#     clé, son contenu, ses droits (600, dossier 700) ;
#   - une mauvaise phrase de passe est refusée par `age`.
#
# Le binaire est le binaire musl statique, monté en lecture seule. Rien ne
# touche la vraie machine. Le conteneur télécharge `age` : il faut le
# réseau (jdd, lui, ne s'y connecte jamais, D-95). Pas lancé par la CI
# locale pour cette raison.
#
# Usage : scripts/essai-age.sh [binaire-musl]
#   défaut : compile x86_64-musl avec scripts/compiler-binaires.sh.
# Image : debian:12, déjà dans docs/AUDIT.md § « Téléchargements de l'audit ».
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

cat > "$BROUILLON/dedans.sh" <<'DEDANS'
set -eu
apt-get update -qq && apt-get install -y -qq age >/dev/null
useradd -m -u 1500 ana
cat > /tmp/compte.sh <<'COMPTE'
set -eu
export HOME=/home/ana LC_MESSAGES=fr_FR.UTF-8
mkdir -p ~/.ssh ~/.config/git && chmod 700 ~/.ssh
echo 'CLE-FACTICE-0123456789' > ~/.ssh/id_ed25519 && chmod 600 ~/.ssh/id_ed25519
echo 'Host *' > ~/.ssh/config
printf '[user]\n\tname = Ana\n' > ~/.config/git/config
# Taper dans un pseudo-terminal : `script` le donne à la commande comme
# terminal de contrôle, et lui passe ce qu'il lit sur son entrée. Les pauses
# laissent la commande demander avant que l'on tape.
taper() { # commande, puis les lignes à taper
  local commande="$1"; shift
  { sleep 1; for l in "$@"; do printf '%s\r' "$l"; sleep 1; done; sleep 8; } \
    | script -qec "$commande" /dev/null
}
cd /tmp
taper "/jdd snapshot --secrets -o /tmp/essai.tar.gz" "cheval agrafe pile" "cheval agrafe pile" > /tmp/jdd.txt 2>&1 || true
grep -q "secret.* chiffré.* dans secrets.age" /tmp/jdd.txt || { echo "JDD ÉCHEC"; cat /tmp/jdd.txt; exit 1; }
echo "ARCHIVE droits $(stat -c %a /tmp/essai.tar.gz)"
tar -tzf /tmp/essai.tar.gz | sed 's/^/ARCHIVE /'
tar -xzOf /tmp/essai.tar.gz --exclude secrets.age | grep -q CLE-FACTICE && echo "EN CLAIR"
mkdir /tmp/restaure && cd /tmp/restaure && tar -xzf /tmp/essai.tar.gz
# La commande du LISEZMOI, par l'outil age officiel.
taper "age -d secrets.age | tar xzf -" "cheval agrafe pile" > /tmp/age.txt 2>&1 || true
echo "CLE $(cat configs/home/.ssh/id_ed25519 2>/dev/null || echo absente)"
echo "DROITS cle $(stat -c %a configs/home/.ssh/id_ed25519 2>/dev/null) dossier $(stat -c %a configs/home/.ssh 2>/dev/null)"
echo "LISTE $(ls manifeste-secrets.toml 2>/dev/null || echo absente)"
mkdir /tmp/mauvaise && cd /tmp/mauvaise && tar -xzf /tmp/essai.tar.gz secrets.age
taper "age -d -o clair secrets.age" "cheval agrafe pila" > /tmp/mauvaise.txt 2>&1 || true
[ -s clair ] && echo "MAUVAISE acceptée" || echo "MAUVAISE refusée : $(grep -i 'incorrect\|failed' /tmp/mauvaise.txt | head -1 | sed 's/\x1b\[[0-9;]*[A-Za-z]//g' | tr -d '\r')"
age --version | sed 's/^/AGE /'
COMPTE
chmod 644 /tmp/compte.sh
runuser -u ana -- sh /tmp/compte.sh
DEDANS

sortie="$(docker run --rm --quiet -v "$BINAIRE:/jdd:ro" -v "$BROUILLON/dedans.sh:/dedans.sh:ro" \
  debian:12 sh /dedans.sh 2>&1)" || { echo "ÉCHEC (conteneur)"; echo "$sortie" | tail -30; exit 1; }
echo "$sortie" | grep -E "^(ARCHIVE|CLE|DROITS|LISTE|MAUVAISE|AGE|EN CLAIR)"
probleme=""
echo "$sortie" | grep -qx "ARCHIVE droits 600" || probleme="archive absente ou pas en 600"
echo "$sortie" | grep -qx "ARCHIVE secrets.age" || probleme="${probleme:-secrets.age absent}"
echo "$sortie" | grep -qE "^ARCHIVE .*\.ssh" && probleme=${probleme:-"~/.ssh en clair dans l'archive"}
echo "$sortie" | grep -qx "EN CLAIR" && probleme=${probleme:-"clé en clair dans l'archive"}
echo "$sortie" | grep -qx "CLE CLE-FACTICE-0123456789" || probleme="${probleme:-age -d ne rend pas la clé}"
echo "$sortie" | grep -qx "DROITS cle 600 dossier 700" || probleme="${probleme:-droits de la clé perdus}"
echo "$sortie" | grep -qx "LISTE manifeste-secrets.toml" || probleme="${probleme:-liste des secrets absente}"
echo "$sortie" | grep -q "^MAUVAISE refusée" || probleme="${probleme:-mauvaise phrase acceptée}"
if [ -n "$probleme" ]; then echo "ÉCHEC : $probleme"; echo "$sortie" | tail -40; exit 1; fi
echo "age officiel : ok (secrets.age de jdd ouvert par age -d, clé intacte, droits gardés, mauvaise phrase refusée)."

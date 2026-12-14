#!/usr/bin/env bash
# Essaie la restauration d'un snapshot d'une distribution à une autre
# (E8-5, E8-6, D-17), dans des conteneurs Docker jetables (`--rm`).
#
# Pour chaque paire « origine → cible » :
#   1. dans l'origine, un compte `ana` a des réglages (git, .bashrc), un
#      dépôt git (cloné depuis un dépôt nu du dossier partagé, sans réseau)
#      et `jq` installé à la main ; `jdd snapshot` écrit l'archive dans le
#      dossier partagé ;
#   2. dans la cible, un compte `ana` (sudo sans mot de passe, le temps de
#      l'essai) a un `.bashrc` différent ; `jdd restore --plan` montre le
#      plan, puis la restauration est lancée dans un pseudo-terminal
#      (`script`), qui répond « tout » puis « oui » aux questions des
#      gestionnaires de paquets : par `jdd restore` lui-même (E8-7), puis,
#      dans un conteneur neuf, par le script de `jdd restore --script`,
#      lancé par le `sh` de la distribution (dash, bash, BusyBox).
# Vérifié dans la cible : réglages posés, ancien .bashrc à la corbeille
# (avec son .trashinfo), dépôt recloné, `jq` installé si même famille et
# listé « à la main » sinon, aucune étape sautée.
#
# Paires : debian:12 → ubuntu:24.04 (apt), debian:12 → archlinux (autre
# famille, git installé par pacman), debian:12 → alpine (BusyBox, apk),
# fedora → almalinux:9 (dnf).
#
# Le binaire est le binaire musl statique, monté en lecture seule. Rien ne
# touche la vraie machine. Les conteneurs installent des paquets : il faut
# le réseau (jdd, lui, ne s'y connecte jamais, D-95). Pas lancé par la CI
# locale pour cette raison.
#
# Usage : [SEULES=<motif>] [PAR=jdd|script] scripts/essai-restauration.sh [binaire-musl]
#   PAR : seulement la restauration par jdd, ou par le script (les deux par
#   défaut).
#   SEULES : seulement les paires dont le texte correspond (`SEULES=alpine`).
# Images : voir docs/AUDIT.md § « Téléchargements de l'audit ».
set -euo pipefail

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
BROUILLON="$(mktemp -d)"
# Le dossier partagé contient des fichiers du compte `ana` des conteneurs :
# supprimés par un conteneur (root), puis le reste.
menage() {
  [ -d "$BROUILLON/partage" ] && docker run --rm --quiet -v "$BROUILLON/partage:/partage" debian:12 \
    sh -c 'rm -rf /partage/* /partage/.[!.]*' 2>/dev/null
  rm -rf "$BROUILLON"
}
trap menage EXIT

if [ $# -ge 1 ]; then
  BINAIRE="$(realpath "$1")"
else
  "$RACINE/scripts/compiler-binaires.sh" x86_64-musl > "$BROUILLON/compilation.log" 2>&1 \
    || { tail -20 "$BROUILLON/compilation.log"; exit 1; }
  archive="$(ls -t "$RACINE"/dist/jdd-*-x86_64-linux-musl.tar.gz | head -1)"
  tar -C "$BROUILLON" -xzf "$archive"
  BINAIRE="$(ls "$BROUILLON"/jdd-*/jdd)"
fi

# Installer des paquets, en root, selon la distribution.
cat > "$BROUILLON/installer.sh" <<'INSTALLER'
if command -v apt-get >/dev/null; then apt-get update -qq && apt-get install -y -qq "$@" >/dev/null
elif command -v dnf >/dev/null; then dnf install -y -q "$@" >/dev/null
elif command -v pacman >/dev/null; then pacman -Sy --noconfirm --quiet "$@" >/dev/null
elif command -v apk >/dev/null; then apk add -q "$@" >/dev/null
fi
INSTALLER

# L'origine : jq et git installés à la main, puis le snapshot d'ana.
cat > "$BROUILLON/origine.sh" <<'ORIGINE'
set -eu
sh /installer.sh jq git
# Fedora minimale : ni runuser ni su.
command -v runuser >/dev/null || command -v su >/dev/null || sh /installer.sh util-linux
if command -v useradd >/dev/null; then useradd -m -u 1500 ana; else adduser -D -u 1500 ana; fi
rm -rf /partage/depot.git /partage/snap.tar.gz
git init -q --bare /partage/depot.git && chown -R 1500 /partage/depot.git
cat > /tmp/compte.sh <<'COMPTE'
set -eu
export HOME=/home/ana LC_MESSAGES=fr_FR.UTF-8
mkdir -p ~/.config/git ~/projets
printf '[user]\n\tname = Ana\n\temail = ana@example.invalid\n' > ~/.config/git/config
echo "alias ll='ls -l'  # snapshot" > ~/.bashrc
git clone -q file:///partage/depot.git ~/projets/projet-a 2>/dev/null
cd ~/projets/projet-a && git commit -q --allow-empty -m debut && git push -q origin HEAD 2>/dev/null
cd /tmp && /jdd snapshot -o /partage/snap.tar.gz > /dev/null
echo "SNAPSHOT ok"
COMPTE
if command -v runuser >/dev/null; then runuser -u ana -- sh /tmp/compte.sh; else su ana -s /bin/sh -c 'sh /tmp/compte.sh'; fi
chmod 644 /partage/snap.tar.gz
ORIGINE

# La cible : sudo et script seulement ; ni jq ni git.
cat > "$BROUILLON/cible.sh" <<'CIBLE'
set -eu
if command -v apk >/dev/null; then sh /installer.sh sudo util-linux-misc
elif command -v dnf >/dev/null; then sh /installer.sh sudo util-linux
else sh /installer.sh sudo; fi
if command -v useradd >/dev/null; then useradd -m -u 1500 ana; else adduser -D -u 1500 ana; fi
echo 'ana ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/ana
echo "$PAR" > /tmp/par
cat > /tmp/compte.sh <<'COMPTE'
set -u
export HOME=/home/ana LC_MESSAGES=fr_FR.UTF-8
echo "ancien" > ~/.bashrc
cd /tmp
/jdd restore /partage/snap.tar.gz --plan | sed 's/^/PLAN /'
if [ "$(cat /tmp/par)" = jdd ]; then
  LANCER="/jdd restore /partage/snap.tar.gz"
else
  /jdd restore /partage/snap.tar.gz --script /tmp/r.sh > /dev/null
  LANCER="sh /tmp/r.sh"
fi
# « t » (tout), puis des « y » pour les questions des gestionnaires (apt,
# pacman, dnf) pendant 5 min, puis « s » : une étape en échec est sautée
# (la question après un échec attend r, s ou q), et comptée. 15 min au plus.
{ sleep 2; printf 't\n'; i=0; while [ $i -lt 150 ]; do sleep 2; printf 'y\n'; i=$((i + 1)); done
  while sleep 2; do printf 's\n'; done; } \
  | timeout 900 script -qec "$LANCER" /dev/null > /tmp/sortie.txt 2>&1
tr -d '\r' < /tmp/sortie.txt | grep -E "^(Restauration finie|Arrêté|Échec|  posés)" | uniq | sed 's/^/SCRIPT /'
echo "CONFIG $(grep -c 'name = Ana' ~/.config/git/config 2>/dev/null)"
echo "BASHRC $(cat ~/.bashrc)"
echo "CORBEILLE $(cat ~/.local/share/Trash/files/.bashrc 2>/dev/null) $(ls -A ~/.local/share/Trash/info/ 2>/dev/null | tr '\n' ' ')"
# La fin de la sortie du script, pour comprendre un échec.
tr -d '\r' < /tmp/sortie.txt | grep -vE "^Échec\. \[r\]|ETA|\[=* *\] [0-9]+/[0-9]+" | tail -40 | sed 's/^/SORTIE /'
echo "DEPOT $(git -C ~/projets/projet-a log --oneline 2>/dev/null | wc -l)"
echo "JQ $(command -v jq >/dev/null && echo installe || echo absent)"
COMPTE
chmod 644 /tmp/compte.sh
if command -v runuser >/dev/null; then runuser -u ana -- sh /tmp/compte.sh; else su ana -s /bin/sh -c 'sh /tmp/compte.sh'; fi
CIBLE

# origine | cible | jq attendu (installe : même famille ; absent : à la
# main) | étapes sautées attendues | paquets « non installés » attendus.
# Fedora → Alma : les paquets de base de l'image Fedora sont notés comme
# demandés ; `coreutils` est en conflit avec `coreutils-single` d'Alma :
# l'installation groupée échoue, puis un par un, tous passent sauf lui,
# et l'étape est sautée.
PAIRES=(
  "debian:12|ubuntu:24.04|installe|0|"
  "debian:12|archlinux:latest|absent|0|"
  "debian:12|alpine:latest|absent|0|"
  "fedora:latest|almalinux:9|installe|1|coreutils"
)

mkdir -p "$BROUILLON/partage" && chmod 777 "$BROUILLON/partage"
echecs=0
# Qui restaure : jdd lui-même (`jdd restore`, E8-7), le script
# (`jdd restore --script`), ou les deux (par défaut), chacun dans un
# conteneur neuf. PAR=jdd ou PAR=script pour un seul.
for par in ${PAR:-jdd script}; do
for paire in "${PAIRES[@]}"; do
  IFS='|' read -r origine cible jq sautees rates <<< "$paire"
  if [ -n "${SEULES:-}" ] && ! grep -qE "$SEULES" <<< "$paire"; then continue; fi
  printf '%-7s %-34s ' "$par" "$origine → $cible"
  monter=(-v "$BINAIRE:/jdd:ro" -v "$BROUILLON/installer.sh:/installer.sh:ro" -v "$BROUILLON/partage:/partage")
  if ! sortie="$(docker run --rm --quiet "${monter[@]}" -v "$BROUILLON/origine.sh:/o.sh:ro" "$origine" sh /o.sh 2>&1)" \
      || ! grep -q "SNAPSHOT ok" <<< "$sortie"; then
    echo "ÉCHEC (snapshot)"; echo "$sortie" | tail -15; echecs=$((echecs + 1)); continue
  fi
  if ! sortie="$(docker run --rm --quiet "${monter[@]}" -e PAR="$par" -v "$BROUILLON/cible.sh:/c.sh:ro" "$cible" sh /c.sh 2>&1)"; then
    echo "ÉCHEC (conteneur)"; echo "$sortie" | tail -20; echecs=$((echecs + 1)); continue
  fi
  probleme=""
  grep -qE "^SCRIPT Restauration finie\. Étapes faites : [0-9]+, sautées : $sautees\.$" <<< "$sortie" \
    || probleme="script pas fini avec $sautees étape(s) sautée(s)"
  if [ -n "$rates" ]; then
    grep -qx "SORTIE   Non installés : $rates" <<< "$sortie" || probleme="${probleme:-non installés : $rates attendu}"
  fi
  grep -qx "CONFIG 1" <<< "$sortie" || probleme="${probleme:-réglages de git absents}"
  grep -qx "BASHRC alias ll='ls -l'  # snapshot" <<< "$sortie" || probleme="${probleme:-.bashrc pas posé}"
  grep -qE "^CORBEILLE ancien( .*)? \.bashrc\.trashinfo( |$)" <<< "$sortie" || probleme="${probleme:-ancien .bashrc pas à la corbeille}"
  grep -qx "DEPOT 1" <<< "$sortie" || probleme="${probleme:-dépôt pas recloné}"
  grep -qx "JQ $jq" <<< "$sortie" || probleme="${probleme:-jq : $jq attendu}"
  if [ "$jq" = absent ]; then
    grep -qE "^PLAN   paquets .* d'une autre distribution .*: .*\bjq\b" <<< "$sortie" \
      || probleme="${probleme:-jq pas listé à la main}"
  fi
  if [ -n "$probleme" ]; then
    echo "ÉCHEC : $probleme"; { echo "$sortie" | grep -E "^SORTIE"; echo "$sortie" | grep -E "^(PLAN|SCRIPT|CONFIG|BASHRC|CORBEILLE|DEPOT|JQ)" | uniq; } | head -80
    echecs=$((echecs + 1))
  else
    etapes="$(grep -oE "Étapes faites : [0-9]+" <<< "$sortie")"
    echo "ok ($etapes, sautées $sautees${rates:+ (non installé : $rates)}, réglages posés, ancien .bashrc à la corbeille, dépôt recloné, jq $jq)"
  fi
done
done

[ "$echecs" -eq 0 ] && echo "Toutes les paires : ok." || { echo "$echecs paire(s) en échec."; exit 1; }

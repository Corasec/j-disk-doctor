#!/usr/bin/env bash
# Essaie `jdd snapshot --list` sur de vraies distributions (D-103), dans des
# conteneurs Docker jetables : chaque gestionnaire de paquets est vérifié
# sur un vrai système, pas seulement sur un faux.
#
# Debian, Ubuntu, Alma 9 (dnf 4), Fedora (dnf 5), openSUSE (zypper), Arch,
# Alpine (musl), Void (xbps), Gentoo (portage). rpm-ostree ne tourne pas
# dans un conteneur : essayé seulement sur un faux système (tests).
#
# Dans chaque conteneur (root du conteneur seulement) : `jq` est installé à
# la main, ce qui tire une dépendance ; un compte ordinaire `ana` reçoit un
# dépôt git dont l'adresse contient un faux jeton. Puis, sous ce compte,
# `jdd snapshot --list` doit :
#   - noter `jq` sous le bon gestionnaire (apt, dnf, zypper, pacman, apk) ;
#   - ne pas noter la dépendance (paquets installés à la main seulement) ;
#   - noter le dépôt, avec son adresse **sans** le jeton ;
#   - garder les réglages de git (~/.config/git) sans le fichier
#     d'identifiants qu'il contient (secret, à part), classer ~/.ssh en
#     secret, et laisser « à décider » un réglage inconnu ;
#   - dans /etc (modifié en root avant) : noter le réglage de bash ou de sh
#     du système (/etc/bash.bashrc, /etc/bashrc, /etc/bash/bashrc ou
#     /etc/profile selon la distribution), livré par un paquet et modifié
#     (empreinte d'origine lue dans la base du gestionnaire ; Void : xbps
#     non lu, c'est dit), et un fichier ajouté dans /etc/sysctl.d ; ne pas
#     citer /etc/shadow ni les trousseaux gnupg de pacman et portage ;
#   - puis `jdd snapshot` doit écrire l'archive (droits 600), que le `tar`
#     de la distribution (GNU ou BusyBox) ouvre : réglages de git et
#     fichiers de /etc (configs/etc/) dedans, identifiants et ~/.ssh
#     absents.
#
# Le binaire est le binaire musl statique (tourne partout), monté en lecture
# seule. Rien ne touche la vraie machine ; les conteneurs disparaissent à la
# fin (`--rm`). Les conteneurs téléchargent `jq` et `git` : il faut le
# réseau (jdd, lui, ne s'y connecte jamais, D-95). Pas lancé par la CI
# locale pour cette raison.
#
# Usage : [SEULES=<motif>] scripts/essai-distros.sh [binaire-musl]
#   SEULES : seulement les images dont le nom correspond (`SEULES='void|gentoo'`).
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

# image | commande d'installation | gestionnaire attendu | nom de jq noté |
# une dépendance de jq, à ne pas noter
DISTRIBUTIONS=(
  "debian:12|apt-get update -qq && apt-get install -y -qq jq git >/dev/null|apt|jq|libjq1"
  "ubuntu:24.04|apt-get update -qq && apt-get install -y -qq jq git >/dev/null|apt|jq|libjq1"
  "almalinux:9|dnf install -y -q jq git >/dev/null|dnf|jq|oniguruma"
  "fedora:latest|dnf install -y -q jq git util-linux >/dev/null|dnf|jq|oniguruma"
  "opensuse/tumbleweed:latest|zypper -q -n install jq git >/dev/null|zypper|jq|libjq1"
  "archlinux:latest|pacman -Sy --noconfirm --quiet jq git >/dev/null|pacman|jq|oniguruma"
  "alpine:latest|apk add -q jq git >/dev/null|apk|jq|oniguruma"
  "ghcr.io/void-linux/void-glibc-full:latest|xbps-install -Syu xbps >/dev/null && xbps-install -Sy jq git >/dev/null|xbps|jq|oniguruma"
  # Gentoo : l'arbre portage, puis jq (paquet binaire du binhost officiel
  # s'il y en a un, sinon compilé : quelques minutes). git n'est pas
  # installé (le compiler serait long) : le dépôt est alors fait à la main.
  "gentoo/stage3:latest|emerge-webrsync -q >/dev/null 2>&1 && emerge -q --getbinpkg app-misc/jq >/dev/null 2>&1|portage|app-misc/jq|dev-libs/oniguruma"
)

# Ce qui tourne dans le conteneur, en root : installer, créer `ana` et son
# dépôt, puis lancer jdd sous son compte.
cat > "$BROUILLON/dedans.sh" <<'DEDANS'
set -eu
sh -c "$INSTALLER"
# `useradd` presque partout ; `adduser` de BusyBox sur Alpine. Un UID libre
# (Ubuntu a déjà un compte 1000).
if command -v useradd >/dev/null; then useradd -m -u 1500 ana; else adduser -D -u 1500 ana; fi
# /etc : un fichier livré par un paquet modifié, un fichier ajouté là où
# les règles suivent.
# (Sur Debian et Ubuntu, /etc/profile est copié par un script
# d'installation : à aucun paquet.)
for f in /etc/bash.bashrc /etc/bashrc /etc/bash/bashrc /etc/profile; do
  [ -f "$f" ] && echo "# essai jdd" >> "$f"
done
mkdir -p /etc/sysctl.d && echo "vm.swappiness = 10" > /etc/sysctl.d/90-essai.conf
cat > /tmp/compte.sh <<'COMPTE'
set -eu
export HOME=/home/ana
mkdir -p ~/projets/projet-a && cd ~/projets/projet-a
if command -v git >/dev/null; then
  git init -q && git -c user.name=Test -c user.email=test@example.invalid commit -q --allow-empty -m debut
  git remote add origin https://jeton-secret@example.invalid/ana/projet-a.git
else
  # Sans git : ce que jdd lit d'un dépôt (adresse, branche).
  mkdir -p .git
  printf '[remote "origin"]\n\turl = https://jeton-secret@example.invalid/ana/projet-a.git\n' > .git/config
  echo 'ref: refs/heads/main' > .git/HEAD
fi
mkdir -p ~/.config/git ~/.ssh ~/.config/appli-a
printf '[user]\n\tname = Ana\n' > ~/.config/git/config
echo 'https://ana:jeton@example.invalid' > ~/.config/git/credentials
echo 'Host *' > ~/.ssh/config
echo 'a=1' > ~/.config/appli-a/reglages.ini
LC_MESSAGES=fr_FR.UTF-8 /jdd snapshot --list
cd /tmp && LC_MESSAGES=fr_FR.UTF-8 /jdd snapshot -o /tmp/essai.tar.gz >/dev/null
echo "ARCHIVE droits $(stat -c %a /tmp/essai.tar.gz)"
tar -tzf /tmp/essai.tar.gz | sed 's/^/ARCHIVE /'
COMPTE
chmod 644 /tmp/compte.sh
# `runuser` (util-linux : Fedora n'a pas `su`), sinon `su` (BusyBox).
if command -v runuser >/dev/null; then runuser -u ana -- sh /tmp/compte.sh; else su ana -s /bin/sh -c 'sh /tmp/compte.sh'; fi
DEDANS

echecs=0
for ligne in "${DISTRIBUTIONS[@]}"; do
  IFS='|' read -r image installer gestionnaire paquet dependance <<< "$ligne"
  if [ -n "${SEULES:-}" ] && ! grep -qE "$SEULES" <<< "$image"; then continue; fi
  printf '%-42s ' "$image"
  if ! sortie="$(docker run --rm --quiet -v "$BINAIRE:/jdd:ro" -v "$BROUILLON/dedans.sh:/dedans.sh:ro" \
      -e INSTALLER="$installer" "$image" sh /dedans.sh 2>&1)"; then
    echo "ÉCHEC (conteneur)"; echo "$sortie" | tail -15; echecs=$((echecs + 1)); continue
  fi
  ligne_paquets="$(echo "$sortie" | grep -E "^  $gestionnaire \(" || true)"
  probleme=""
  echo "$ligne_paquets" | grep -qE "(: |, )$paquet(,|$)" || probleme="$paquet absent de la ligne « $gestionnaire »"
  echo "$ligne_paquets" | grep -qE "(: |, )$dependance(,|$)" && probleme="dépendance $dependance notée"
  echo "$sortie" | grep -q "jeton-secret" && probleme="jeton visible"
  echo "$sortie" | grep -q "~/projets/projet-a  https://example.invalid/ana/projet-a.git" \
    || probleme="${probleme:-dépôt absent ou adresse inattendue}"
  echo "$sortie" | grep -q "^  Réglages de git : ~/.config/git (1 élément à part)" \
    || probleme="${probleme:-réglages de git absents}"
  echo "$sortie" | grep -qE "^  (Clés SSH : ~/.ssh|Identifiants de services : ~/.config/git/credentials)" \
    || probleme="${probleme:-secrets absents}"
  echo "$sortie" | grep -qE "^  ~/.config/appli-a  \(" || probleme="${probleme:-réglage inconnu pas « à décider »}"
  echo "$sortie" | grep -qx "ARCHIVE droits 600" || probleme="${probleme:-archive absente ou pas en 600}"
  echo "$sortie" | grep -qx "ARCHIVE configs/home/.config/git/config" || probleme=${probleme:-"réglages de git absents de l'archive"}
  echo "$sortie" | grep -qx "ARCHIVE manifeste.toml" || probleme=${probleme:-"manifeste absent de l'archive"}
  echo "$sortie" | grep -qE "^ARCHIVE .*(credentials|\.ssh)" && probleme="secret dans l'archive"
  echo "$sortie" | grep -q "^  Réglages du système : .*/etc/sysctl.d/90-essai.conf" \
    || probleme="${probleme:-fichier ajouté de /etc/sysctl.d absent}"
  echo "$sortie" | grep -qx "ARCHIVE configs/etc/sysctl.d/90-essai.conf" \
    || probleme=${probleme:-"configs/etc absent de l'archive"}
  echo "$sortie" | grep -q "/etc/shadow" && probleme="/etc/shadow cité"
  echo "$sortie" | grep -qE "/etc/(pacman\.d|portage)/gnupg" && probleme="trousseau gnupg cité"
  if [ "$gestionnaire" = xbps ]; then
    echo "$sortie" | grep -q "^  /etc : aucune base de paquets lue" || probleme="${probleme:-xbps : « non lu » pas dit}"
  else
    echo "$sortie" | grep -qE "^  Fichiers de /etc modifiés : .*/etc/(bash\.bashrc|bashrc|bash/bashrc|profile)" \
      || probleme="${probleme:-réglage de bash modifié pas vu}"
  fi
  if [ -n "$probleme" ]; then
    echo "ÉCHEC : $probleme"; echo "$sortie" | head -30; echecs=$((echecs + 1))
  else
    nombre="$(echo "$ligne_paquets" | sed -E 's/^  [a-z]+ \(([0-9 ]+)\).*/\1/')"
    modifies="$(echo "$sortie" | grep -c "^  Fichiers de /etc modifiés : " || true)"
    non_suivis="$(echo "$sortie" | sed -nE 's/^\/etc : ([0-9 ]+) autres? fichiers? hors paquets.*/\1/p')"
    illisibles="$(echo "$sortie" | grep -c "illisible sous votre compte" || true)"
    echo "ok ($gestionnaire : à la main $nombre, $paquet noté, $dependance écarté, dépôt sans jeton, configs, archive ; /etc : $modifies ligne(s) de modifiés, ${non_suivis:-0} non suivi(s), $illisibles illisible(s))"
  fi
done

[ "$echecs" -eq 0 ] && echo "Toutes les distributions : ok." || { echo "$echecs distribution(s) en échec."; exit 1; }

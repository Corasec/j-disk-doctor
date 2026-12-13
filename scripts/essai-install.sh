#!/usr/bin/env bash
# Essaie install.sh (D-95) dans des conteneurs Docker jetables, contre une
# Release factice locale (JDD_SOURCE) : pas besoin de GitHub ni des vrais
# binaires (un faux `jdd`, script qui affiche sa version), donc rapide et
# lançable sur toutes les branches.
#
# Distributions : debian:12 (dash, curl absent : cp seulement, la source
# est locale), almalinux:8, ubuntu:latest, alpine:latest et busybox:latest
# (ash de busybox). Sous le compte `nobody`, puis en root pour --systeme.
#
# Scénario (chaque étape vérifiée, le conteneur échoue sinon) :
#   installation, variante détectée, licences, fichier d'installation ;
#   « déjà à jour » ; mise à jour vers 0.1.1 ; somme abîmée refusée sans
#   rien changer ; architecture inconnue refusée ; glibc trop vieille →
#   musl ; PATH sans ~/.local/bin signalé ; désinstallation qui garde
#   l'index et les préférences, puis qui les efface ; root sans --systeme
#   refusé ; --systeme en root. Ces deux scénarios en français
#   (LC_MESSAGES=fr_FR.UTF-8) ; un troisième, en anglais (aucune variable
#   de langue, comme dans les conteneurs), avec les noms anglais des
#   options : aide, installation, à jour, somme abîmée, désinstallation.
#
# Usage : scripts/essai-install.sh [image…]
# Images téléchargées au premier lancement : voir docs/AUDIT.md
# § « Téléchargements de l'audit (à supprimer) ».
set -euo pipefail
trap 'echo "échec : ligne $LINENO : $BASH_COMMAND" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
command -v docker >/dev/null || { echo "docker est nécessaire (CONTRIBUTING.md § Prérequis)" >&2; exit 1; }

IMAGES=("$@")
[ ${#IMAGES[@]} -gt 0 ] || IMAGES=(debian:12 almalinux:8 ubuntu:latest alpine:latest busybox:latest)

BROUILLON="$(mktemp -d)"
chmod 755 "$BROUILLON"   # lisible par `nobody` dans le conteneur
trap 'rm -rf "$BROUILLON"' EXIT

# --- Release factice -----------------------------------------------------------
# source/download/v<version>/{jdd-<version>-<arch>-linux-<libc>.tar.gz, SHA256SUMS}
# source/latest/download/… : copie de la 0.1.0 (le scénario la remplace).
# 0.1.9 : SHA256SUMS faux (archive modifiée après coup).
SOURCE="$BROUILLON/source"
fabriquer_version() { # version
  local v="$1" d="$SOURCE/download/v$1"
  mkdir -p "$d"
  for arch in x86_64 aarch64; do
    for libc in gnu musl; do
      local nom="jdd-$v-$arch-linux-$libc"
      mkdir -p "$BROUILLON/$nom"
      # Un faux jdd : sa version, et `planifier --arreter` qui retire les
      # minuteries comme le vrai (E9-2).
      {
        echo '#!/bin/sh'
        echo 'if [ "${1:-}" = planifier ]; then'
        echo '  rm -f "${XDG_CONFIG_HOME:-$HOME/.config}"/systemd/user/jdd-*; exit 0'
        echo 'fi'
        echo "echo \"jdd $v\""
      } > "$BROUILLON/$nom/jdd"
      chmod 755 "$BROUILLON/$nom/jdd"
      for f in LICENSE-MIT LICENSE-APACHE README.md; do cp "$RACINE/$f" "$BROUILLON/$nom/"; done
      echo "factice" > "$BROUILLON/$nom/LICENCES-TIERCES.md"
      tar -C "$BROUILLON" -czf "$d/$nom.tar.gz" "$nom"
      rm -rf "${BROUILLON:?}/$nom"
    done
  done
  (cd "$d" && sha256sum jdd-*.tar.gz > SHA256SUMS)
}
fabriquer_version 0.1.0
fabriquer_version 0.1.1
fabriquer_version 0.1.9
# Archive changée après le calcul des sommes : doit être refusée.
for f in "$SOURCE"/download/v0.1.9/*.tar.gz; do echo "ajout" >> "$f"; done
mkdir -p "$SOURCE/latest"
cp -r "$SOURCE/download/v0.1.0" "$SOURCE/latest/download"
cp "$RACINE/install.sh" "$BROUILLON/install.sh"

# --- Scénario sous un compte ordinaire (nobody) -----------------------------------------
# Lancé par `sh` dans le conteneur : POSIX seulement.
# shellcheck disable=SC2016
SCENARIO='
set -eu
LC_MESSAGES=fr_FR.UTF-8; export LC_MESSAGES
etape() { echo "-- $*"; }
echec() { echo "ÉCHEC : $*"; exit 1; }
HOME=$(mktemp -d); export HOME
unset XDG_DATA_HOME XDG_CONFIG_HOME
S=/essai/install.sh
JDD_SOURCE=$(mktemp -d); export JDD_SOURCE
cp -r /essai/source/. "$JDD_SOURCE"
BIN="$HOME/.local/bin"
INST="$HOME/.local/share/j-disk-doctor/installation"
attendu=gnu; ls /lib/ld-musl-* >/dev/null 2>&1 && attendu=musl
command -v getconf >/dev/null 2>&1 && getconf GNU_LIBC_VERSION >/dev/null 2>&1 || attendu=musl

etape "installation, PATH sans ~/.local/bin signalé"
sortie=$(sh "$S" 2>&1) || { echo "$sortie"; echec "installation"; }
echo "$sortie" | grep -q "pas dans le PATH" || echec "PATH non signalé"
PATH="$BIN:$PATH"
[ "$(jdd --version)" = "jdd 0.1.0" ] || echec "version installée"
grep -q "^variante=$attendu$" "$INST" || echec "variante (attendu $attendu) : $(cat "$INST")"
for f in LICENSE-MIT LICENSE-APACHE LICENCES-TIERCES.md README.md; do
  [ -f "$HOME/.local/share/doc/j-disk-doctor/$f" ] || echec "$f absent"
done

etape "déjà à jour"
sortie=$(sh "$S" --mise-a-jour)
echo "$sortie" | grep -q "déjà installé" || echec "déjà à jour"

etape "mise à jour vers 0.1.1"
rm -rf "$JDD_SOURCE/latest/download"
cp -r "$JDD_SOURCE/download/v0.1.1" "$JDD_SOURCE/latest/download"
sh "$S" --mise-a-jour > /dev/null
[ "$(jdd --version)" = "jdd 0.1.1" ] || echec "mise à jour"
grep -q "^version=0.1.1$" "$INST" || echec "fichier d installation après mise à jour"

etape "somme abîmée refusée, rien changé"
if sortie=$(sh "$S" --version 0.1.9 2>&1); then echec "somme abîmée acceptée"; fi
echo "$sortie" | grep -q "SHA-256 .* ne correspond pas" || { echo "$sortie"; echec "message de somme"; }
[ "$(jdd --version)" = "jdd 0.1.1" ] || echec "binaire changé malgré la somme"

etape "architecture inconnue refusée"
if JDD_ARCH=riscv64 sh "$S" > /dev/null 2>&1; then echec "riscv64 accepté"; fi

etape "glibc trop vieille : musl"
if [ "$attendu" = gnu ]; then
  # Sortie lue en entier d abord : `| grep -q` fermerait le tube au premier
  # résultat et interromprait install.sh avant la fin.
  sortie=$(JDD_GLIBC=2.17 sh "$S" --version 0.1.0)
  echo "$sortie" | grep -q "variante musl" || echec "glibc 2.17"
  grep -q "^variante=musl$" "$INST" || echec "variante après glibc 2.17"
  sh "$S" > /dev/null
fi

etape "désinstallation : index et préférences gardés"
mkdir -p "$HOME/.local/share/j-disk-doctor" "$HOME/.config/j-disk-doctor"
echo index > "$HOME/.local/share/j-disk-doctor/index.sqlite"
echo prefs > "$HOME/.config/j-disk-doctor/preferences.toml"
mkdir -p "$HOME/.config/systemd/user"
touch "$HOME/.config/systemd/user/jdd-verifier.timer" "$HOME/.config/systemd/user/jdd-scan.timer"
sortie=$(sh "$S" --desinstaller --garder-donnees)
echo "$sortie" | grep -q "Gardés" || echec "message gardés"
echo "$sortie" | grep -q "Minuteries de jdd retirées" || { echo "$sortie"; echec "minuteries"; }
[ ! -e "$HOME/.config/systemd/user/jdd-scan.timer" ] || echec "minuterie encore là"
[ ! -e "$BIN/jdd" ] || echec "binaire encore là"
[ ! -e "$HOME/.local/share/doc/j-disk-doctor" ] || echec "doc encore là"
[ ! -e "$INST" ] || echec "fichier d installation encore là"
[ -f "$HOME/.local/share/j-disk-doctor/index.sqlite" ] || echec "index effacé"
[ -f "$HOME/.config/j-disk-doctor/preferences.toml" ] || echec "préférences effacées"

etape "désinstallation sans installation"
if sh "$S" --desinstaller > /dev/null 2>&1; then echec "désinstallation à vide acceptée"; fi

etape "réinstallation puis désinstallation avec effacement"
sh "$S" > /dev/null
sh "$S" --desinstaller --effacer-donnees > /dev/null
[ ! -e "$HOME/.local/share/j-disk-doctor" ] || echec "données encore là"
[ ! -e "$HOME/.config/j-disk-doctor" ] || echec "préférences encore là"
echo "tout est bon ($attendu)"
'

# --- Scénario en root : --systeme --------------------------------------------------------
# shellcheck disable=SC2016
SCENARIO_ROOT='
set -eu
LC_MESSAGES=fr_FR.UTF-8; export LC_MESSAGES
echec() { echo "ÉCHEC : $*"; exit 1; }
HOME=$(mktemp -d); export HOME
JDD_SOURCE=/essai/source; export JDD_SOURCE
echo "-- root sans --systeme refusé"
if sh /essai/install.sh > /dev/null 2>&1; then echec "root sans --systeme accepté"; fi
echo "-- --systeme en root"
sh /essai/install.sh --systeme > /dev/null
[ "$(/usr/local/bin/jdd --version)" = "jdd 0.1.0" ] || echec "/usr/local/bin/jdd"
[ -f /usr/local/share/doc/j-disk-doctor/LICENSE-MIT ] || echec "doc système"
sh /essai/install.sh --desinstaller --garder-donnees > /dev/null
[ ! -e /usr/local/bin/jdd ] || echec "binaire système encore là"
echo "tout est bon (root)"
'

# --- Scénario en anglais (nobody) : messages et noms anglais des options -----------
# shellcheck disable=SC2016
SCENARIO_ANGLAIS='
set -eu
unset LC_ALL LC_MESSAGES LANG
echec() { echo "ÉCHEC : $*"; exit 1; }
HOME=$(mktemp -d); export HOME
unset XDG_DATA_HOME XDG_CONFIG_HOME
S=/essai/install.sh
JDD_SOURCE=$(mktemp -d); export JDD_SOURCE
cp -r /essai/source/. "$JDD_SOURCE"
echo "-- help in English"
sh "$S" --help | grep -q "^Usage: sh install.sh" || echec "aide anglaise"
if sortie=$(sh "$S" --bogus 2>&1); then echec "option inconnue acceptée"; fi
echo "$sortie" | grep -q "^Error: unknown option: --bogus" || echec "erreur anglaise : $sortie"
echo "-- install, PATH warning"
sortie=$(sh "$S" 2>&1) || { echo "$sortie"; echec "installation"; }
echo "$sortie" | grep -q "^Installing jdd 0.1.0" || echec "installation en anglais : $sortie"
echo "$sortie" | grep -q "is not in the PATH" || echec "PATH en anglais"
echo "-- --update: already installed"
sh "$S" --update | grep -q "is already installed" || echec "--update"
echo "-- damaged sum refused"
if sortie=$(sh "$S" --version 0.1.9 2>&1); then echec "somme abîmée acceptée"; fi
echo "$sortie" | grep -q "SHA-256 sum .* does not match" || echec "somme en anglais : $sortie"
echo "-- --uninstall --keep-data"
mkdir -p "$HOME/.config/j-disk-doctor"
sortie=$(sh "$S" --uninstall --keep-data)
echo "$sortie" | grep -q "^Kept:" || echec "désinstallation en anglais : $sortie"
[ ! -e "$HOME/.local/bin/jdd" ] || echec "binaire encore là"
[ -d "$HOME/.config/j-disk-doctor" ] || echec "préférences effacées"
echo "tout est bon (anglais)"
'

echecs=0
for image in "${IMAGES[@]}"; do
  for compte in 65534:65534 0:0 anglais; do
    case "$compte" in
      0:0) scenario="$SCENARIO_ROOT"; qui=root ;;
      anglais) scenario="$SCENARIO_ANGLAIS"; qui="nobody, anglais"; compte=65534:65534 ;;
      *) scenario="$SCENARIO"; qui=nobody ;;
    esac
    echo "== install.sh sur $image ($qui)"
    if sortie="$(docker run --rm --quiet --user "$compte" -v "$BROUILLON:/essai:ro" \
        "$image" sh -c "$scenario" 2>&1)" && grep -q "^tout est bon" <<<"$sortie"; then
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
echo "Tous les essais d'install.sh sont bons."

#!/bin/sh
# Installe, met à jour ou désinstalle J Disk Doctor (`jdd`) depuis les
# Releases GitHub. Lisez-le avant de le lancer : il ne fait que ce qui est
# écrit ici, sans sudo sauf pour la copie avec --systeme.
#
#   sh install.sh                    installer la dernière version
#   sh install.sh --mise-a-jour      passer à la dernière version
#   sh install.sh --desinstaller     désinstaller
#   sh install.sh --aide             toutes les options
#
# Étapes : architecture (uname -m) et variante (glibc 2.28 ou plus : gnu ;
# sinon musl, statique) ; téléchargement de l'archive et de SHA256SUMS ;
# somme SHA-256 vérifiée (obligatoire) ; attestation de provenance vérifiée
# si `gh` est installé et connecté ; copie dans ~/.local/bin (ou
# /usr/local/bin avec --systeme) ; licences dans le dossier doc.
# `jdd` lui-même ne se connecte jamais au réseau : ce script est la seule
# partie qui télécharge.
#
# Licence MIT OU Apache-2.0. https://github.com/Corasec/j-disk-doctor
set -eu

DEPOT="Corasec/j-disk-doctor"
# Essais (scripts/essai-install.sh) : JDD_SOURCE=<dossier> remplace GitHub
# par une copie locale des Releases (<dossier>/latest/download/… et
# <dossier>/download/v<x.y.z>/…) ; JDD_ARCH et JDD_GLIBC simulent une autre
# machine.
SOURCE="${JDD_SOURCE:-https://github.com/$DEPOT/releases}"
GLIBC_MIN="2.28"

DONNEES="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
FICHIER_INSTALLATION="$DONNEES/j-disk-doctor/installation"

dire() { printf '%s\n' "$*"; }
erreur() { printf 'Erreur : %s\n' "$*" >&2; exit 1; }

aide() {
  cat <<'FIN'
Installe, met à jour ou désinstalle J Disk Doctor (jdd).

Utilisation : sh install.sh [ACTION] [OPTIONS]

Actions :
  (aucune)              installer (la dernière version, sauf --version)
  --mise-a-jour         passer à la dernière version, même variante et même
                        emplacement que l'installation en place
  --desinstaller        retirer jdd ; l'index et les préférences sont gardés,
                        sauf réponse « o » à la question (ou --effacer-donnees)

Options :
  --version X.Y.Z       une version précise plutôt que la dernière
  --gnu | --musl        forcer la variante (sinon détectée : gnu si glibc 2.28
                        ou plus récente, musl sinon)
  --systeme             installer dans /usr/local/bin pour tous les comptes
                        (sudo pour la copie seulement)
  --effacer-donnees     avec --desinstaller : effacer aussi index, journal et
                        préférences, sans question
  --garder-donnees      avec --desinstaller : les garder, sans question
  --aide                cette aide
FIN
}

# --- Arguments ---------------------------------------------------------------

ACTION=installer
VERSION_DEMANDEE=""
VARIANTE_FORCEE=""
SYSTEME=non
DONNEES_CHOIX=""
while [ $# -gt 0 ]; do
  case "$1" in
    --mise-a-jour) ACTION=mise-a-jour ;;
    --desinstaller) ACTION=desinstaller ;;
    --version)
      [ $# -ge 2 ] || erreur "--version demande un numéro (par exemple 0.1.0)"
      VERSION_DEMANDEE="${2#v}"
      shift ;;
    --version=*) VERSION_DEMANDEE="${1#--version=}"; VERSION_DEMANDEE="${VERSION_DEMANDEE#v}" ;;
    --gnu) VARIANTE_FORCEE=gnu ;;
    --musl) VARIANTE_FORCEE=musl ;;
    --systeme) SYSTEME=oui ;;
    --effacer-donnees) DONNEES_CHOIX=effacer ;;
    --garder-donnees) DONNEES_CHOIX=garder ;;
    -h|--aide|--help) aide; exit 0 ;;
    *) erreur "option inconnue : $1 (voir sh install.sh --aide)" ;;
  esac
  shift
done
if [ -n "$VERSION_DEMANDEE" ]; then
  case "$VERSION_DEMANDEE" in
    *[!0-9.]*|"") erreur "numéro de version invalide : $VERSION_DEMANDEE" ;;
  esac
fi

# Le script ne tourne jamais tout entier en root : avec --systeme, seule la
# copie passe par sudo. En root sans --systeme, ~/.local/bin serait celui
# de root, ce qui n'est presque jamais voulu.
if [ "$(id -u)" = 0 ] && [ "$SYSTEME" = non ] && [ "$ACTION" != desinstaller ]; then
  erreur "lancé en root. Lancez-le sous votre compte (sans sudo) ; pour une installation pour tous les comptes : sh install.sh --systeme"
fi

# --- Outils --------------------------------------------------------------------

a() { command -v "$1" >/dev/null 2>&1; }

telecharger() { # chemin relatif à SOURCE, fichier de destination
  case "$SOURCE" in
    /*) [ -f "$SOURCE/$1" ] || return 1; cp "$SOURCE/$1" "$2" ;;
    *)
      if a curl; then
        curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$SOURCE/$1"
      elif a wget; then
        wget -q -O "$2" "$SOURCE/$1"
      else
        erreur "curl ou wget est nécessaire pour télécharger"
      fi ;;
  esac
}

somme_ok() { # dossier, ligne de SHA256SUMS de l'archive
  if a sha256sum; then
    (cd "$1" && printf '%s\n' "$2" | sha256sum -c - >/dev/null 2>&1)
  elif a shasum; then
    (cd "$1" && printf '%s\n' "$2" | shasum -a 256 -c - >/dev/null 2>&1)
  else
    erreur "sha256sum (ou shasum) est nécessaire pour vérifier le téléchargement"
  fi
}

# Version A >= version B ? (numéros « x.y » ou « x.y.z »)
version_au_moins() {
  printf '%s\n%s\n' "$2" "$1" | awk -F. '
    NR == 1 { for (i = 1; i <= 3; i++) b[i] = $i + 0 }
    NR == 2 { for (i = 1; i <= 3; i++) a[i] = $i + 0 }
    END {
      for (i = 1; i <= 3; i++) {
        if (a[i] > b[i]) exit 0
        if (a[i] < b[i]) exit 1
      }
      exit 0
    }'
}

SUDO=""
preparer_sudo() {
  if [ "$SYSTEME" = oui ] && [ "$(id -u)" != 0 ]; then
    a sudo || erreur "--systeme demande sudo"
    SUDO=sudo
    dire "La copie dans /usr/local passe par sudo :"
  fi
}

# Lit une valeur du fichier d'installation (lignes « clé=valeur » ; jamais
# exécuté comme du shell).
lire_installation() {
  sed -n "s/^$1=//p" "$FICHIER_INSTALLATION" | head -n 1
}

# --- Ce qu'il faut installer -----------------------------------------------------

detecter_arch() {
  m="${JDD_ARCH:-$(uname -m)}"
  case "$m" in
    x86_64|amd64) ARCH=x86_64 ;;
    aarch64|arm64) ARCH=aarch64 ;;
    *) erreur "architecture $m non prise en charge (binaires publiés : x86_64 et aarch64). Il reste la compilation depuis les sources : voir CONTRIBUTING.md" ;;
  esac
}

detecter_variante() {
  if [ -n "$VARIANTE_FORCEE" ]; then
    VARIANTE="$VARIANTE_FORCEE"
    return
  fi
  if ls /lib/ld-musl-* >/dev/null 2>&1 || { a ldd && ldd --version 2>&1 | grep -qi musl; }; then
    VARIANTE=musl
    dire "Système musl détecté : variante musl."
    return
  fi
  # JDD_GLIBC : essais seulement (simuler une autre glibc).
  glibc="${JDD_GLIBC:-$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc //p')}"
  if [ -z "$glibc" ]; then
    VARIANTE=musl
    dire "Version de la glibc introuvable : variante musl (statique, tourne partout)."
  elif version_au_moins "$glibc" "$GLIBC_MIN"; then
    VARIANTE=gnu
  else
    VARIANTE=musl
    dire "glibc $glibc, plus ancienne que $GLIBC_MIN : variante musl (statique)."
    dire "  Elle ne voit que les comptes de /etc/passwd (pas LDAP ni SSSD)."
  fi
}

# Télécharge SHA256SUMS de la version voulue (ou de la dernière) et en tire
# le numéro de version.
lire_sommes() { # dossier temporaire
  if [ -n "$VERSION_DEMANDEE" ]; then
    chemin="download/v$VERSION_DEMANDEE"
  else
    chemin="latest/download"
  fi
  telecharger "$chemin/SHA256SUMS" "$1/SHA256SUMS" \
    || erreur "impossible de lire $SOURCE/$chemin/SHA256SUMS (version inexistante, ou pas de réseau ?)"
  VERSION="$(sed -n 's/^[0-9a-f]\{64\}  jdd-\([0-9][0-9.]*\)-.*/\1/p' "$1/SHA256SUMS" | head -n 1)"
  [ -n "$VERSION" ] || erreur "SHA256SUMS illisible"
  CHEMIN_VERSION="download/v$VERSION"
}

# --- Installation ------------------------------------------------------------------

installer() {
  detecter_arch
  if [ "$ACTION" = mise-a-jour ]; then
    VARIANTE="$(lire_installation variante)"
    BINAIRE="$(lire_installation binaire)"
    [ "$(lire_installation systeme)" = oui ] && SYSTEME=oui
    [ -n "$VARIANTE_FORCEE" ] && VARIANTE="$VARIANTE_FORCEE"
    case "$VARIANTE" in gnu|musl) ;; *) erreur "fichier d'installation abîmé (variante=$VARIANTE)" ;; esac
    case "$BINAIRE" in /*/jdd) ;; *) erreur "fichier d'installation abîmé (binaire=$BINAIRE)" ;; esac
  else
    detecter_variante
    if [ "$SYSTEME" = oui ]; then
      BINAIRE=/usr/local/bin/jdd
    else
      BINAIRE="$HOME/.local/bin/jdd"
    fi
  fi
  if [ "$SYSTEME" = oui ]; then
    DOC=/usr/local/share/doc/j-disk-doctor
  else
    DOC="$DONNEES/doc/j-disk-doctor"
  fi

  TEMP="$(mktemp -d)"
  trap 'rm -rf "$TEMP"' EXIT
  trap 'exit 130' INT TERM HUP
  lire_sommes "$TEMP"

  if [ "$ACTION" = mise-a-jour ]; then
    en_place="$(lire_installation version)"
    if [ "$en_place" = "$VERSION" ] && [ -x "$BINAIRE" ]; then
      dire "jdd $VERSION est déjà installé ($BINAIRE) : rien à faire."
      return
    fi
    dire "Mise à jour de jdd $en_place vers $VERSION ($ARCH, $VARIANTE)."
  else
    dire "Installation de jdd $VERSION ($ARCH, $VARIANTE)."
  fi

  nom="jdd-$VERSION-$ARCH-linux-$VARIANTE"
  ligne="$(grep "  $nom.tar.gz\$" "$TEMP/SHA256SUMS" || true)"
  [ -n "$ligne" ] || erreur "$nom.tar.gz absent de cette version"
  telecharger "$CHEMIN_VERSION/$nom.tar.gz" "$TEMP/$nom.tar.gz" \
    || erreur "téléchargement de $nom.tar.gz impossible"

  somme_ok "$TEMP" "$ligne" \
    || erreur "la somme SHA-256 de $nom.tar.gz ne correspond pas : fichier abîmé ou modifié, rien n'a été installé"
  dire "Somme SHA-256 vérifiée."

  case "$SOURCE" in
    /*) ;; # copie locale (essais) : pas d'attestation
    *)
      if a gh && gh auth status >/dev/null 2>&1; then
        gh attestation verify "$TEMP/$nom.tar.gz" --repo "$DEPOT" >/dev/null 2>&1 \
          || erreur "attestation de provenance refusée pour $nom.tar.gz : rien n'a été installé"
        dire "Attestation de provenance vérifiée (gh)."
      else
        dire "Attestation non vérifiée (gh absent ou non connecté). Pour le faire : gh attestation verify $nom.tar.gz --repo $DEPOT"
      fi ;;
  esac

  tar -xzf "$TEMP/$nom.tar.gz" -C "$TEMP"
  [ -f "$TEMP/$nom/jdd" ] || erreur "archive incomplète"

  preparer_sudo
  dossier="$(dirname "$BINAIRE")"
  $SUDO mkdir -p "$dossier" "$DOC"
  # Copie à côté puis renommage : jamais de binaire à moitié écrit, et un
  # jdd ouvert continue avec l'ancien jusqu'à sa fermeture.
  $SUDO cp "$TEMP/$nom/jdd" "$BINAIRE.nouveau"
  $SUDO chmod 755 "$BINAIRE.nouveau"
  $SUDO mv -f "$BINAIRE.nouveau" "$BINAIRE"
  for f in LICENSE-MIT LICENSE-APACHE LICENCES-TIERCES.md README.md; do
    $SUDO cp "$TEMP/$nom/$f" "$DOC/$f"
    $SUDO chmod 644 "$DOC/$f"
  done

  mkdir -p "$(dirname "$FICHIER_INSTALLATION")"
  cat > "$FICHIER_INSTALLATION" <<FIN
# Écrit par install.sh de J Disk Doctor : sert à --mise-a-jour et --desinstaller.
version=$VERSION
variante=$VARIANTE
binaire=$BINAIRE
doc=$DOC
systeme=$SYSTEME
FIN

  obtenu="$("$BINAIRE" --version 2>&1 || true)"
  [ "$obtenu" = "jdd $VERSION" ] || erreur "jdd installé mais ne démarre pas comme prévu : $obtenu"
  dire "jdd $VERSION installé : $BINAIRE"

  case ":$PATH:" in
    *":$dossier:"*)
      trouve="$(command -v jdd || true)"
      if [ -n "$trouve" ] && [ "$trouve" != "$BINAIRE" ]; then
        dire "Attention : un autre jdd passe avant celui-ci dans le PATH : $trouve"
        dire "  (ancien « cargo install » ? cargo uninstall j-disk-doctor le retire)"
      fi ;;
    *)
      dire "Attention : $dossier n'est pas dans le PATH. À ajouter :"
      case "${SHELL:-}" in
        */zsh) dire "  echo 'export PATH=\"$dossier:\$PATH\"' >> ~/.zshrc" ;;
        */fish) dire "  fish_add_path $dossier" ;;
        *) dire "  echo 'export PATH=\"$dossier:\$PATH\"' >> ~/.bashrc" ;;
      esac
      dire "  puis ouvrir un nouveau terminal." ;;
  esac
  [ "$ACTION" = mise-a-jour ] || dire "Lancez « jdd » pour commencer."
}

# --- Désinstallation ----------------------------------------------------------------

taille() { du -sh "$1" 2>/dev/null | cut -f1; }

desinstaller() {
  if [ ! -f "$FICHIER_INSTALLATION" ]; then
    dire "Aucune installation faite par ce script ($FICHIER_INSTALLATION absent)."
    dire "Un jdd installé autrement : $(command -v jdd || echo 'aucun dans le PATH')"
    dire "  (cargo install : cargo uninstall j-disk-doctor)"
    exit 1
  fi
  BINAIRE="$(lire_installation binaire)"
  DOC="$(lire_installation doc)"
  [ "$(lire_installation systeme)" = oui ] && SYSTEME=oui
  case "$BINAIRE" in */jdd) ;; *) erreur "fichier d'installation abîmé (binaire=$BINAIRE)" ;; esac
  case "$DOC" in */doc/j-disk-doctor) ;; *) erreur "fichier d'installation abîmé (doc=$DOC)" ;; esac

  preparer_sudo
  $SUDO rm -f "$BINAIRE"
  for f in LICENSE-MIT LICENSE-APACHE LICENCES-TIERCES.md README.md; do
    $SUDO rm -f "$DOC/$f"
  done
  $SUDO rmdir "$DOC" 2>/dev/null || true
  rm -f "$FICHIER_INSTALLATION"
  dire "jdd retiré ($BINAIRE)."

  # Index, journal et préférences : gardés sauf demande. La corbeille n'est
  # jamais touchée : ce que jdd y a mis reste restaurable depuis le bureau.
  restes=""
  for d in "$DONNEES/j-disk-doctor" "$CONFIG/j-disk-doctor"; do
    if [ -d "$d" ]; then
      restes="$restes $d"
    fi
  done
  if [ -z "$restes" ]; then
    return
  fi
  dire "Restent l'index, le journal et les préférences de jdd :"
  for d in $restes; do dire "  $d ($(taille "$d"))"; done
  choix="$DONNEES_CHOIX"
  if [ -z "$choix" ] && { : </dev/tty; } 2>/dev/null; then
    printf 'Effacer aussi ces dossiers ? [o/N] ' >/dev/tty
    read -r reponse </dev/tty || reponse=""
    case "$reponse" in o|O|oui|Oui|OUI) choix=effacer ;; *) choix=garder ;; esac
  fi
  if [ "$choix" = effacer ]; then
    for d in $restes; do
      case "$d" in */j-disk-doctor) rm -rf "$d" ;; esac
    done
    dire "Effacés. (Ce que jdd a mis à la corbeille y reste.)"
  else
    dire "Gardés : une prochaine installation les retrouvera."
  fi
}

# --- Point d'entrée -----------------------------------------------------------------------

case "$ACTION" in
  installer) installer ;;
  mise-a-jour)
    [ -f "$FICHIER_INSTALLATION" ] \
      || erreur "aucune installation faite par ce script ($FICHIER_INSTALLATION absent) : lancez sh install.sh"
    installer ;;
  desinstaller) desinstaller ;;
esac

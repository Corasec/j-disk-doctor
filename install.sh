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
# Installs, updates or uninstalls J Disk Doctor (jdd). Read it before
# running it: it only does what is written here, without sudo except for
# the copy with --system.
#
#   sh install.sh                    install the latest version
#   sh install.sh --update           move to the latest version
#   sh install.sh --uninstall        uninstall
#   sh install.sh --help             every option
#
# Messages en français si LC_ALL, LC_MESSAGES ou LANG (le premier non vide)
# commence par « fr », en anglais sinon, comme jdd. Les options existent
# sous les deux noms (--mise-a-jour et --update…).
#
# Étapes : système (Linux ou macOS, uname -s), architecture (uname -m) et,
# sous Linux, variante (glibc 2.28 ou plus : gnu ; sinon musl, statique) ;
# téléchargement de l'archive et de SHA256SUMS ;
# somme SHA-256 vérifiée (obligatoire) ; copie dans ~/.local/bin (ou
# /usr/local/bin avec --systeme) ; licences dans le dossier doc.
# `jdd` lui-même ne se connecte jamais au réseau : ce script est la seule
# partie qui télécharge.
#
# Licence MIT OU Apache-2.0. https://github.com/Corasec/j-disk-doctor
set -eu

DEPOT="Corasec/j-disk-doctor"
# Essais (scripts/essai-install.sh) : JDD_SOURCE=<dossier> remplace GitHub
# par une copie locale des Releases (<dossier>/latest/download/… et
# <dossier>/download/v<x.y.z>/…) ; JDD_OS, JDD_ARCH et JDD_GLIBC simulent
# une autre machine.
SOURCE="${JDD_SOURCE:-https://github.com/$DEPOT/releases}"
GLIBC_MIN="2.28"

DONNEES="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
FICHIER_INSTALLATION="$DONNEES/j-disk-doctor/installation"

# Langue des messages : comme jdd, le premier de LC_ALL, LC_MESSAGES, LANG
# qui n'est pas vide ; « fr… » donne le français, tout le reste l'anglais.
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in
  fr|fr_*|fr.*) FR=oui ;;
  *) FR=non ;;
esac
# Le texte dans la langue des messages : t "en français" "in English".
t() { if [ "$FR" = oui ]; then printf '%s' "$1"; else printf '%s' "$2"; fi; }

dire() { printf '%s\n' "$*"; }
erreur() { printf '%s %s\n' "$(t 'Erreur :' 'Error:')" "$*" >&2; exit 1; }

aide() {
  if [ "$FR" = non ]; then
    cat <<'FIN'
Installs, updates or uninstalls J Disk Doctor (jdd).

Usage: sh install.sh [ACTION] [OPTIONS]

Actions:
  (none)                install (the latest version, unless --version)
  --update              move to the latest version, same variant and same
                        place as the current installation
  --uninstall           remove jdd; the index and settings are kept, unless
                        you answer "y" to the question (or --delete-data)

Options:
  --version X.Y.Z       a given version rather than the latest
  --gnu | --musl        Linux: force the variant (otherwise detected: gnu if
                        glibc 2.28 or newer, musl otherwise)
  --system              install into /usr/local/bin for all accounts
                        (sudo for the copy only)
  --delete-data         with --uninstall: also delete the index, log and
                        settings, without asking
  --keep-data           with --uninstall: keep them, without asking
  --help                this help

The French names of the options also work (--mise-a-jour, --desinstaller,
--systeme, --effacer-donnees, --garder-donnees, --aide).
FIN
    return
  fi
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
  --gnu | --musl        Linux : forcer la variante (sinon détectée : gnu si
                        glibc 2.28 ou plus récente, musl sinon)
  --systeme             installer dans /usr/local/bin pour tous les comptes
                        (sudo pour la copie seulement)
  --effacer-donnees     avec --desinstaller : effacer aussi index, journal et
                        préférences, sans question
  --garder-donnees      avec --desinstaller : les garder, sans question
  --aide                cette aide

Les noms anglais des options marchent aussi (--update, --uninstall,
--system, --delete-data, --keep-data, --help).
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
    --mise-a-jour|--update) ACTION=mise-a-jour ;;
    --desinstaller|--uninstall) ACTION=desinstaller ;;
    --version)
      [ $# -ge 2 ] || erreur "$(t "--version demande un numéro (par exemple 0.1.0)" "--version needs a number (for example 0.1.0)")"
      VERSION_DEMANDEE="${2#v}"
      shift ;;
    --version=*) VERSION_DEMANDEE="${1#--version=}"; VERSION_DEMANDEE="${VERSION_DEMANDEE#v}" ;;
    --gnu) VARIANTE_FORCEE=gnu ;;
    --musl) VARIANTE_FORCEE=musl ;;
    --systeme|--system) SYSTEME=oui ;;
    --effacer-donnees|--delete-data) DONNEES_CHOIX=effacer ;;
    --garder-donnees|--keep-data) DONNEES_CHOIX=garder ;;
    -h|--aide|--help) aide; exit 0 ;;
    *) erreur "$(t "option inconnue : $1 (voir sh install.sh --aide)" "unknown option: $1 (see sh install.sh --help)")" ;;
  esac
  shift
done
if [ -n "$VERSION_DEMANDEE" ]; then
  case "$VERSION_DEMANDEE" in
    *[!0-9.]*|"") erreur "$(t "numéro de version invalide : $VERSION_DEMANDEE" "invalid version number: $VERSION_DEMANDEE")" ;;
  esac
fi

# Le script ne tourne jamais tout entier en root : avec --systeme, seule la
# copie passe par sudo. En root sans --systeme, ~/.local/bin serait celui
# de root, ce qui n'est presque jamais voulu.
if [ "$(id -u)" = 0 ] && [ "$SYSTEME" = non ] && [ "$ACTION" != desinstaller ]; then
  erreur "$(t "lancé en root. Lancez-le sous votre compte (sans sudo) ; pour une installation pour tous les comptes : sh install.sh --systeme" "run as root. Run it under your own account (without sudo); to install for all accounts: sh install.sh --system")"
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
        erreur "$(t "curl ou wget est nécessaire pour télécharger" "curl or wget is needed to download")"
      fi ;;
  esac
}

somme_ok() { # dossier, ligne de SHA256SUMS de l'archive
  if a sha256sum; then
    (cd "$1" && printf '%s\n' "$2" | sha256sum -c - >/dev/null 2>&1)
  elif a shasum; then
    (cd "$1" && printf '%s\n' "$2" | shasum -a 256 -c - >/dev/null 2>&1)
  else
    erreur "$(t "sha256sum (ou shasum) est nécessaire pour vérifier le téléchargement" "sha256sum (or shasum) is needed to check the download")"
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
    a sudo || erreur "$(t "--systeme demande sudo" "--system needs sudo")"
    SUDO=sudo
    dire "$(t "La copie dans /usr/local passe par sudo :" "The copy into /usr/local goes through sudo:")"
  fi
}

# Lit une valeur du fichier d'installation (lignes « clé=valeur » ; jamais
# exécuté comme du shell).
lire_installation() {
  sed -n "s/^$1=//p" "$FICHIER_INSTALLATION" | head -n 1
}

# --- Ce qu'il faut installer -----------------------------------------------------

# Linux ou macOS. Ailleurs (BSD…), aucun binaire publié.
detecter_systeme() {
  s="${JDD_OS:-$(uname -s)}"
  case "$s" in
    Linux) MAC=non ;;
    Darwin) MAC=oui ;;
    *) erreur "$(t "système $s non pris en charge (binaires publiés : Linux, et macOS plus tard). Il reste la compilation depuis les sources : voir CONTRIBUTING.md" "system $s not supported (published binaries: Linux, and macOS later). You can still build from the sources: see CONTRIBUTING.md")" ;;
  esac
}

detecter_arch() {
  m="${JDD_ARCH:-$(uname -m)}"
  case "$m" in
    x86_64|amd64) ARCH=x86_64 ;;
    aarch64|arm64) ARCH=aarch64 ;;
    *) erreur "$(t "architecture $m non prise en charge (binaires publiés : x86_64 et aarch64). Il reste la compilation depuis les sources : voir CONTRIBUTING.md" "architecture $m not supported (published binaries: x86_64 and aarch64). You can still build from the sources: see CONTRIBUTING.md")" ;;
  esac
}

detecter_variante() {
  # macOS : une seule variante. --gnu et --musl ne concernent que Linux.
  if [ "$MAC" = oui ]; then
    [ -z "$VARIANTE_FORCEE" ] || erreur "$(t "--$VARIANTE_FORCEE ne concerne que Linux" "--$VARIANTE_FORCEE only applies to Linux")"
    VARIANTE=macos
    return
  fi
  if [ -n "$VARIANTE_FORCEE" ]; then
    VARIANTE="$VARIANTE_FORCEE"
    return
  fi
  if ls /lib/ld-musl-* >/dev/null 2>&1 || { a ldd && ldd --version 2>&1 | grep -qi musl; }; then
    VARIANTE=musl
    dire "$(t "Système musl détecté : variante musl." "musl system detected: musl variant.")"
    return
  fi
  # JDD_GLIBC : essais seulement (simuler une autre glibc).
  glibc="${JDD_GLIBC:-$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc //p')}"
  if [ -z "$glibc" ]; then
    VARIANTE=musl
    dire "$(t "Version de la glibc introuvable : variante musl (statique, tourne partout)." "glibc version not found: musl variant (static, runs everywhere).")"
  elif version_au_moins "$glibc" "$GLIBC_MIN"; then
    VARIANTE=gnu
  else
    VARIANTE=musl
    dire "$(t "glibc $glibc, plus ancienne que $GLIBC_MIN : variante musl (statique)." "glibc $glibc, older than $GLIBC_MIN: musl variant (static).")"
    dire "$(t "  Elle ne voit que les comptes de /etc/passwd (pas LDAP ni SSSD)." "  It only sees the accounts of /etc/passwd (not LDAP or SSSD).")"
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
    || erreur "$(t "impossible de lire $SOURCE/$chemin/SHA256SUMS (version inexistante, ou pas de réseau ?)" "cannot read $SOURCE/$chemin/SHA256SUMS (version that does not exist, or no network?)")"
  VERSION="$(sed -n 's/^[0-9a-f]\{64\}  jdd-\([0-9][0-9.]*\)-.*/\1/p' "$1/SHA256SUMS" | head -n 1)"
  [ -n "$VERSION" ] || erreur "$(t "SHA256SUMS illisible" "SHA256SUMS unreadable")"
  CHEMIN_VERSION="download/v$VERSION"
}

# --- Installation ------------------------------------------------------------------

installer() {
  detecter_systeme
  detecter_arch
  if [ "$ACTION" = mise-a-jour ]; then
    VARIANTE="$(lire_installation variante)"
    BINAIRE="$(lire_installation binaire)"
    [ "$(lire_installation systeme)" = oui ] && SYSTEME=oui
    [ -n "$VARIANTE_FORCEE" ] && VARIANTE="$VARIANTE_FORCEE"
    case "$MAC/$VARIANTE" in non/gnu|non/musl|oui/macos) ;; *) erreur "$(t "fichier d'installation abîmé" "damaged installation file") (variante=$VARIANTE)" ;; esac
    case "$BINAIRE" in /*/jdd) ;; *) erreur "$(t "fichier d'installation abîmé" "damaged installation file") (binaire=$BINAIRE)" ;; esac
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
      dire "$(t "jdd $VERSION est déjà installé ($BINAIRE) : rien à faire." "jdd $VERSION is already installed ($BINAIRE): nothing to do.")"
      return
    fi
    dire "$(t "Mise à jour de jdd $en_place vers $VERSION ($ARCH, $VARIANTE)." "Updating jdd $en_place to $VERSION ($ARCH, $VARIANTE).")"
  else
    dire "$(t "Installation de jdd $VERSION ($ARCH, $VARIANTE)." "Installing jdd $VERSION ($ARCH, $VARIANTE).")"
  fi

  if [ "$MAC" = oui ]; then
    nom="jdd-$VERSION-$ARCH-macos"
  else
    nom="jdd-$VERSION-$ARCH-linux-$VARIANTE"
  fi
  ligne="$(grep "  $nom.tar.gz\$" "$TEMP/SHA256SUMS" || true)"
  if [ -z "$ligne" ] && [ "$MAC" = oui ]; then
    # Les binaires macOS ne sont publiés qu'après leur essai sur un Mac.
    erreur "$(t "pas de binaire macOS dans la version $VERSION. Compiler depuis les sources (Rust nécessaire, voir CONTRIBUTING.md) : cargo install --locked --git https://github.com/$DEPOT" "no macOS binary in version $VERSION. Build from the sources (Rust needed, see CONTRIBUTING.md): cargo install --locked --git https://github.com/$DEPOT")"
  fi
  [ -n "$ligne" ] || erreur "$(t "$nom.tar.gz absent de cette version" "$nom.tar.gz missing from this version")"
  telecharger "$CHEMIN_VERSION/$nom.tar.gz" "$TEMP/$nom.tar.gz" \
    || erreur "$(t "téléchargement de $nom.tar.gz impossible" "cannot download $nom.tar.gz")"

  somme_ok "$TEMP" "$ligne" \
    || erreur "$(t "la somme SHA-256 de $nom.tar.gz ne correspond pas : fichier abîmé ou modifié, rien n'a été installé" "the SHA-256 sum of $nom.tar.gz does not match: damaged or modified file, nothing was installed")"
  dire "$(t "Somme SHA-256 vérifiée." "SHA-256 sum checked.")"

  tar -xzf "$TEMP/$nom.tar.gz" -C "$TEMP"
  [ -f "$TEMP/$nom/jdd" ] || erreur "$(t "archive incomplète" "incomplete archive")"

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
  [ "$obtenu" = "jdd $VERSION" ] || erreur "$(t "jdd installé mais ne démarre pas comme prévu : $obtenu" "jdd installed but does not start as expected: $obtenu")"
  dire "$(t "jdd $VERSION installé : $BINAIRE" "jdd $VERSION installed: $BINAIRE")"

  case ":$PATH:" in
    *":$dossier:"*)
      trouve="$(command -v jdd || true)"
      if [ -n "$trouve" ] && [ "$trouve" != "$BINAIRE" ]; then
        dire "$(t "Attention : un autre jdd passe avant celui-ci dans le PATH : $trouve" "Warning: another jdd comes before this one in the PATH: $trouve")"
        dire "$(t "  (ancien « cargo install » ? cargo uninstall j-disk-doctor le retire)" "  (an old \"cargo install\"? cargo uninstall j-disk-doctor removes it)")"
      fi ;;
    *)
      dire "$(t "Attention : $dossier n'est pas dans le PATH. À ajouter :" "Warning: $dossier is not in the PATH. To add it:")"
      case "${SHELL:-}" in
        */zsh) dire "  echo 'export PATH=\"$dossier:\$PATH\"' >> ~/.zshrc" ;;
        */fish) dire "  fish_add_path $dossier" ;;
        *) dire "  echo 'export PATH=\"$dossier:\$PATH\"' >> ~/.bashrc" ;;
      esac
      dire "$(t "  puis ouvrir un nouveau terminal." "  then open a new terminal.")" ;;
  esac
  [ "$ACTION" = mise-a-jour ] || dire "$(t "Lancez « jdd » pour commencer." "Run \"jdd\" to start.")"
}

# --- Désinstallation ----------------------------------------------------------------

taille() { du -sh "$1" 2>/dev/null | cut -f1; }

desinstaller() {
  if [ ! -f "$FICHIER_INSTALLATION" ]; then
    dire "$(t "Aucune installation faite par ce script ($FICHIER_INSTALLATION absent)." "No installation made by this script ($FICHIER_INSTALLATION missing).")"
    dire "$(t "Un jdd installé autrement : " "A jdd installed another way: ")$(command -v jdd || t 'aucun dans le PATH' 'none in the PATH')"
    dire "$(t "  (cargo install : cargo uninstall j-disk-doctor)" "  (cargo install: cargo uninstall j-disk-doctor)")"
    exit 1
  fi
  BINAIRE="$(lire_installation binaire)"
  DOC="$(lire_installation doc)"
  [ "$(lire_installation systeme)" = oui ] && SYSTEME=oui
  case "$BINAIRE" in */jdd) ;; *) erreur "$(t "fichier d'installation abîmé" "damaged installation file") (binaire=$BINAIRE)" ;; esac
  case "$DOC" in */doc/j-disk-doctor) ;; *) erreur "$(t "fichier d'installation abîmé" "damaged installation file") (doc=$DOC)" ;; esac

  # Les minuteries de `jdd schedule` (E9-2) : retirées par jdd lui-même,
  # avant le binaire qu'elles lancent. Sinon, on dit où elles restent.
  minuteries="$CONFIG/systemd/user"
  if [ -f "$minuteries/jdd-check.timer" ] || [ -f "$minuteries/jdd-scan.timer" ]; then
    "$BINAIRE" schedule --stop >/dev/null 2>&1 || true
    if [ -f "$minuteries/jdd-check.timer" ] || [ -f "$minuteries/jdd-scan.timer" ]; then
      dire "$(t "Attention : des minuteries de jdd restent dans $minuteries (jdd-check, jdd-scan) ; retirez-les : systemctl --user disable --now jdd-check.timer jdd-scan.timer, puis supprimez leurs fichiers." "Warning: jdd timers remain in $minuteries (jdd-check, jdd-scan); remove them: systemctl --user disable --now jdd-check.timer jdd-scan.timer, then delete their files.")"
    else
      dire "$(t "Minuteries de jdd retirées (jdd schedule --stop)." "jdd timers removed (jdd schedule --stop).")"
    fi
  fi
  # Sur macOS, ce sont des tâches launchd (D-109).
  agents="$HOME/Library/LaunchAgents"
  if [ -f "$agents/jdd.check.plist" ] || [ -f "$agents/jdd.scan.plist" ]; then
    "$BINAIRE" schedule --stop >/dev/null 2>&1 || true
    if [ -f "$agents/jdd.check.plist" ] || [ -f "$agents/jdd.scan.plist" ]; then
      dire "$(t "Attention : des tâches de jdd restent dans $agents (jdd.check, jdd.scan) ; retirez-les : launchctl bootout gui/\$(id -u)/jdd.check ; launchctl bootout gui/\$(id -u)/jdd.scan, puis supprimez leurs fichiers." "Warning: jdd tasks remain in $agents (jdd.check, jdd.scan); remove them: launchctl bootout gui/\$(id -u)/jdd.check ; launchctl bootout gui/\$(id -u)/jdd.scan, then delete their files.")"
    else
      dire "$(t "Tâches launchd de jdd retirées (jdd schedule --stop)." "jdd launchd tasks removed (jdd schedule --stop).")"
    fi
  fi

  preparer_sudo
  $SUDO rm -f "$BINAIRE"
  for f in LICENSE-MIT LICENSE-APACHE LICENCES-TIERCES.md README.md; do
    $SUDO rm -f "$DOC/$f"
  done
  $SUDO rmdir "$DOC" 2>/dev/null || true
  rm -f "$FICHIER_INSTALLATION"
  dire "$(t "jdd retiré ($BINAIRE)." "jdd removed ($BINAIRE).")"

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
  dire "$(t "Restent l'index, le journal et les préférences de jdd :" "jdd's index, log and settings remain:")"
  for d in $restes; do dire "  $d ($(taille "$d"))"; done
  choix="$DONNEES_CHOIX"
  if [ -z "$choix" ] && { : </dev/tty; } 2>/dev/null; then
    printf '%s ' "$(t 'Effacer aussi ces dossiers ? [o/N]' 'Also delete these folders? [y/N]')" >/dev/tty
    read -r reponse </dev/tty || reponse=""
    # « o » ou « y » dans les deux langues : une réponse par habitude ne se
    # perd pas.
    case "$reponse" in o|O|oui|Oui|OUI|y|Y|yes|Yes|YES) choix=effacer ;; *) choix=garder ;; esac
  fi
  if [ "$choix" = effacer ]; then
    for d in $restes; do
      case "$d" in */j-disk-doctor) rm -rf "$d" ;; esac
    done
    dire "$(t "Effacés. (Ce que jdd a mis à la corbeille y reste.)" "Deleted. (What jdd moved to the trash stays there.)")"
  else
    dire "$(t "Gardés : une prochaine installation les retrouvera." "Kept: a later installation will find them again.")"
  fi
}

# --- Point d'entrée -----------------------------------------------------------------------

case "$ACTION" in
  installer) installer ;;
  mise-a-jour)
    [ -f "$FICHIER_INSTALLATION" ] \
      || erreur "$(t "aucune installation faite par ce script ($FICHIER_INSTALLATION absent) : lancez sh install.sh" "no installation made by this script ($FICHIER_INSTALLATION missing): run sh install.sh")"
    installer ;;
  desinstaller) desinstaller ;;
esac

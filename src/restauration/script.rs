//! Le script de restauration (`jdd restore <archive> --script <fichier>`,
//! D-17) : un `sh` POSIX lisible, qui fait le plan étape par étape avec les
//! mêmes questions que jdd (oui, sauter, tout, quitter ; après un échec :
//! réessayer, sauter, quitter), sur une machine sans jdd ou pour le relire
//! avant.
//!
//! - Il vérifie d'abord que l'archive est bien celle du plan (empreinte
//!   SHA-256, `sha256sum` de coreutils ou de BusyBox), puis l'ouvre dans un
//!   dossier temporaire, supprimé à la fin.
//! - Les fichiers de configuration sont posés sans rien écraser : absent,
//!   posé ; identique, laissé ; différent, l'ancien part d'abord à la
//!   corbeille (norme XDG : `~/.local/share/Trash`, restaurable depuis le
//!   gestionnaire de fichiers).
//! - Il refuse de tourner en root ; les étapes qui en ont besoin passent
//!   par `sudo` (ou `doas`), qui demande le mot de passe.

use std::fmt::Write as _;

use super::{Etape, Plan};
use crate::commande::texte_shell;

/// Les fonctions communes du script. Les textes (`$T_…`) sont définis avant,
/// dans la langue de l'interface.
pub const PRELUDE: &str = r#"
jdd_dire() { printf '%s\n' "$*"; }

# Un chemin absolu, encodé pour un .trashinfo (RFC 2396 : tout octet hors
# des caractères sûrs devient %XX).
jdd_encoder() {
  printf '%s' "$1" | od -An -v -tx1 | tr -s ' \n' '\n\n' | while read -r h; do
    [ -n "$h" ] || continue
    case $h in
      2d|2e|2f|5f|7e|3[0-9]|4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a])
        printf "\\$(printf '%03o' "0x$h")" ;;
      *) printf '%%%s' "$h" | tr 'a-f' 'A-F' ;;
    esac
  done
}

# Met un fichier, un dossier ou un lien à la corbeille de l'utilisateur
# (norme XDG), d'où il se restaure.
jdd_corbeille() {
  c="${XDG_DATA_HOME:-$HOME/.local/share}/Trash"
  mkdir -p "$c/files" "$c/info" || return 1
  base=$(basename "$1"); nom=$base; i=1
  # `set -C` : le .trashinfo est créé seulement s'il n'existe pas déjà.
  until ( set -C; printf '[Trash Info]\nPath=%s\nDeletionDate=%s\n' \
          "$(jdd_encoder "$1")" "$(date +%Y-%m-%dT%H:%M:%S)" > "$c/info/$nom.trashinfo" ) 2>/dev/null; do
    i=$((i + 1)); nom="$base.$i"
  done
  mv "$1" "$c/files/$nom" || { rm -f "$c/info/$nom.trashinfo"; return 1; }
  CORBEILLE=$((CORBEILLE + 1))
  jdd_dire "  $T_A_LA_CORBEILLE $1"
}

# Pose l'arbre $1 dans $2 sans rien écraser : absent, posé ; identique,
# laissé ; différent, l'ancien à la corbeille, puis posé. Un dossier absent
# est copié d'un coup, avec ses droits (~/.ssh en 700).
jdd_poser_arbre() {
  [ -d "$1" ] || return 0
  echec=0; saute=
  ( cd "$1" && find . ! -name . ) > "$X/liste" || return 1
  while IFS= read -r r; do
    r=${r#./}
    case $r in "$saute"*) [ -n "$saute" ] && continue ;; esac
    s="$1/$r"; d="$2/$r"
    if [ -L "$s" ]; then
      cible=$(readlink "$s")
      if [ -L "$d" ] && [ "$(readlink "$d")" = "$cible" ]; then IDENTIQUES=$((IDENTIQUES + 1)); continue; fi
      if [ -e "$d" ] || [ -L "$d" ]; then jdd_corbeille "$d" || { echec=1; continue; }; fi
      ln -s "$cible" "$d" && POSES=$((POSES + 1)) || echec=1
    elif [ -d "$s" ]; then
      [ -d "$d" ] && [ ! -L "$d" ] && continue
      if [ -e "$d" ] || [ -L "$d" ]; then jdd_corbeille "$d" || { echec=1; continue; }; fi
      if cp -RPp "$s" "$d"; then
        POSES=$((POSES + $(find "$d" ! -type d | wc -l))); saute="$r/"
      else echec=1; fi
    else
      if [ -f "$d" ] && [ ! -L "$d" ] && cmp -s "$s" "$d"; then IDENTIQUES=$((IDENTIQUES + 1)); continue; fi
      if [ -e "$d" ] || [ -L "$d" ]; then jdd_corbeille "$d" || { echec=1; continue; }; fi
      cp -p "$s" "$d" && POSES=$((POSES + 1)) || echec=1
    fi
  done < "$X/liste"
  jdd_dire "  $T_POSES $POSES, $T_IDENTIQUES $IDENTIQUES, $T_CORBEILLE $CORBEILLE"
  [ "$echec" = 0 ]
}
poser_arbre() { POSES=0; IDENTIQUES=0; CORBEILLE=0; jdd_poser_arbre "$@"; }

# Un programme est-il là ? nvm et sdk sont des fonctions du shell, chargées
# depuis leur dossier.
jdd_outil() {
  case $1 in
    nvm) [ -s "${NVM_DIR:-$HOME/.nvm}/nvm.sh" ] && . "${NVM_DIR:-$HOME/.nvm}/nvm.sh" >/dev/null 2>&1 ;;
    sdk) [ -s "${SDKMAN_DIR:-$HOME/.sdkman}/bin/sdkman-init.sh" ] && . "${SDKMAN_DIR:-$HOME/.sdkman}/bin/sdkman-init.sh" >/dev/null 2>&1 ;;
  esac
  command -v "$1" >/dev/null 2>&1
}
jdd_manque() { jdd_dire "  $T_MANQUE $1"; }
jdd_sans_sudo() { jdd_dire "$T_SANS_SUDO"; return 1; }

jdd_quitter() {
  jdd_dire ""
  jdd_dire "$T_QUITTE $FAITES, $T_SAUTEES $SAUTEES."
  exit 1
}

# Une étape : son titre, ce qu'elle fait, la question, puis la reprise
# après un échec.
jdd_etape() {
  n=$1; titre=$2; toujours=$3; shift 3
  printf '\n%s %s/%s · %s\n' "$T_ETAPE" "$n" "$TOTAL" "$titre"
  for ligne in "$@"; do printf '  %s\n' "$ligne"; done
  if [ "$TOUT" = 0 ] || [ "$toujours" = 1 ]; then
    while :; do
      printf '%s' "$T_QUESTION"
      read -r r < /dev/tty || r=q
      case $r in
        o|O|y|Y) break ;;
        n|N) SAUTEES=$((SAUTEES + 1)); return 0 ;;
        t|T|a|A) TOUT=1; break ;;
        q|Q) jdd_quitter ;;
      esac
    done
  fi
  while :; do
    if "etape_$n"; then FAITES=$((FAITES + 1)); return 0; fi
    while :; do
      printf '%s' "$T_ECHEC"
      read -r r < /dev/tty || r=q
      case $r in
        r|R) continue 2 ;;
        s|S) SAUTEES=$((SAUTEES + 1)); return 0 ;;
        q|Q) jdd_quitter ;;
      esac
    done
  done
}

# sudo, sinon doas.
jdd_sudo() {
  if command -v sudo >/dev/null 2>&1; then SUDO=sudo
  elif command -v doas >/dev/null 2>&1; then SUDO=doas
  else SUDO=jdd_sans_sudo; fi
}

jdd_debut() {
  if [ "$(id -u)" = 0 ]; then jdd_dire "$T_ROOT"; exit 1; fi
  if [ ! -t 0 ] && [ ! -r /dev/tty ]; then jdd_dire "$T_SANS_TERMINAL"; exit 1; fi
  jdd_sudo
  [ -r "$ARCHIVE" ] || { jdd_dire "$T_ARCHIVE_ABSENTE $ARCHIVE"; exit 1; }
  if command -v sha256sum >/dev/null 2>&1; then
    empreinte=$(sha256sum < "$ARCHIVE" | cut -d' ' -f1)
    [ "$empreinte" = "$EMPREINTE" ] || { jdd_dire "$T_AUTRE_ARCHIVE"; exit 1; }
  else
    jdd_dire "$T_SANS_SHA256"
  fi
  X=$(mktemp -d) || exit 1
  trap 'rm -rf "$X"' EXIT
  trap 'exit 130' INT TERM HUP
  tar -xzf "$ARCHIVE" -C "$X" || { jdd_dire "$T_ARCHIVE_ILLISIBLE"; exit 1; }
  TOUT=0; FAITES=0; SAUTEES=0
}
"#;

/// Les textes du script, dans la langue de l'interface.
fn textes() -> Vec<(&'static str, String)> {
    let t = crate::textes::t();
    [
        ("T_ETAPE", t.script_etape()),
        ("T_QUESTION", t.script_question()),
        ("T_ECHEC", t.script_echec()),
        ("T_QUITTE", t.script_quitte()),
        ("T_SAUTEES", t.script_sautees()),
        ("T_ROOT", t.script_root()),
        ("T_SANS_TERMINAL", t.script_sans_terminal()),
        ("T_SANS_SUDO", t.script_sans_sudo()),
        ("T_ARCHIVE_ABSENTE", t.script_archive_absente()),
        ("T_AUTRE_ARCHIVE", t.script_autre_archive()),
        ("T_SANS_SHA256", t.script_sans_sha256()),
        ("T_ARCHIVE_ILLISIBLE", t.script_archive_illisible()),
        ("T_A_LA_CORBEILLE", t.script_a_la_corbeille()),
        ("T_POSES", t.script_poses()),
        ("T_IDENTIQUES", t.script_identiques()),
        ("T_CORBEILLE", t.script_corbeille()),
        ("T_MANQUE", t.script_manque()),
        ("T_ABSENTS", t.script_absents()),
        ("T_DEJA_LA", t.script_deja_la()),
        ("T_UN_PAR_UN", t.script_un_par_un()),
        ("T_RATES", t.script_rates()),
        ("T_FINI", t.script_fini()),
    ]
    .into_iter()
    .map(|(nom, texte)| (nom, texte.to_string()))
    .collect()
}

fn q(mot: &str) -> String {
    texte_shell(&[mot.to_string()])
}

/// Le texte du script. `archive` : le chemin absolu de l'archive (valeur
/// par défaut de `$1`) ; `empreinte` : son SHA-256 en hexadécimal.
pub fn ecrire(plan: &Plan, archive: &str, empreinte: &str) -> String {
    let t = crate::textes::t();
    let mut s = String::from("#!/bin/sh\n");
    for ligne in t.script_entete(&super::afficher::entete(plan)).lines() {
        let _ = writeln!(s, "{}", format!("# {ligne}").trim_end());
    }
    s.push_str("set -u\n\n");
    for (nom, texte) in textes() {
        let _ = writeln!(s, "{nom}={}", q(&texte));
    }
    let _ = writeln!(s, "ARCHIVE=${{1:-{}}}", q(archive));
    let _ = writeln!(s, "EMPREINTE={}", q(empreinte));
    let _ = writeln!(s, "TOTAL={}", plan.etapes.len());
    s.push_str(PRELUDE);
    for (i, etape) in plan.etapes.iter().enumerate() {
        let _ = write!(s, "\netape_{}() {{\n", i + 1);
        for ligne in etape.code.lines() {
            let _ = writeln!(s, "  {ligne}");
        }
        s.push_str("}\n");
    }
    s.push_str("\njdd_debut\n");
    for (i, etape) in plan.etapes.iter().enumerate() {
        let _ = writeln!(s, "{}", appel(i + 1, etape));
    }
    let a_la_main = super::afficher::a_la_main(plan);
    if !a_la_main.is_empty() {
        let _ = writeln!(s, "jdd_dire ''");
        for ligne in a_la_main.lines() {
            let _ = writeln!(s, "jdd_dire {}", q(ligne));
        }
    }
    let _ = writeln!(
        s,
        "jdd_dire ''\njdd_dire \"$T_FINI $FAITES, $T_SAUTEES $SAUTEES.\""
    );
    s
}

/// Le texte qui lance une seule étape, pour l'exécution par jdd (E8-7) :
/// les textes, le prélude, `$X` (le dossier où jdd a ouvert l'archive),
/// puis le code de l'étape dans une fonction (son `return 1` en sort).
pub fn pour_une_etape(etape: &Etape, ouverte: &str) -> String {
    let mut s = String::from("set -u\n");
    for (nom, texte) in textes() {
        let _ = writeln!(s, "{nom}={}", q(&texte));
    }
    let _ = writeln!(s, "X={}", q(ouverte));
    s.push_str(PRELUDE);
    s.push_str("\njdd_sudo\netape() {\n");
    for ligne in etape.code.lines() {
        let _ = writeln!(s, "  {ligne}");
    }
    s.push_str("}\netape\n");
    s
}

/// L'appel d'une étape : `jdd_etape 3 'Titre' 0 'ligne' 'ligne'`.
fn appel(n: usize, etape: &Etape) -> String {
    let t = crate::textes::t();
    let mut titre = t.restauration_titre(&etape.sorte).to_string();
    if etape.sudo {
        titre = format!("{titre} (sudo)");
    }
    let mut appel = format!(
        "jdd_etape {n} {} {}",
        q(&titre),
        u8::from(etape.toujours_demander)
    );
    for ligne in &etape.montre {
        let _ = write!(appel, " {}", q(ligne));
    }
    appel
}

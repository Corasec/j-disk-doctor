#!/usr/bin/env bash
# Essai de bout en bout de jdd dans un vrai terminal (tmux), sur un dossier
# personnel factice (voir CONTRIBUTING.md § Essai dans un vrai terminal).
#
# - Environnement vide (`env -i`) : HOME et les dossiers XDG pointent vers un
#   dossier jetable ; rien de la vraie machine n'est lu en dehors du binaire,
#   rien n'est écrit ailleurs.
# - JDD_RACINE_SCAN : l'interface ne scanne que le dossier factice.
# - Aucune exécution du panier ni de commande (x) ; les onglets Docker et
#   Applis sont seulement affichés (lecture des paquets du système).
# - Chaque scénario tourne dans son propre processus, avec son propre dossier
#   jetable et son propre serveur tmux : les scénarios peuvent tourner en
#   même temps sans se gêner. Tout est supprimé quoi qu'il arrive.
#
# Usage : scripts/essai-terminal.sh [options] [chemin/vers/jdd]
#         (par défaut target/release/jdd ; `cargo build --release` avant)
#   --liste          affiche les scénarios et sort
#   --seul MOTIF     ne lance que les scénarios dont le nom contient MOTIF
#                    (option répétable, ou motifs séparés par des virgules)
#   -j N             N scénarios en même temps (4 par défaut ; 1 : l'un après
#                    l'autre)
#   --ecrans         affiche aussi les écrans capturés des scénarios réussis
#                    (ceux d'un scénario en échec sont toujours affichés ;
#                    une ligne « >>> … » d'un scénario l'est toujours aussi)
#
# Chaque scénario capture l'écran à chaque étape et vérifie un texte attendu.
# Ajouter les scénarios des nouvelles fonctions à la fin, chacun dans une
# fonction `scenario_<nom>` précédée de « # --- Scénario : <titre> ».
set -Eeuo pipefail
# Une commande qui échoue arrête le script (set -e) : on dit laquelle, sinon
# l'arrêt est muet. `-E` : le piège vaut aussi dans les fonctions.
trap 'echo "!!! ÉCHEC : « $BASH_COMMAND » a échoué (ligne $LINENO)"' ERR

SCRIPT="$(realpath "${BASH_SOURCE[0]}")"
usage() { sed -n '15,25p' "$SCRIPT" | sed 's/^# \{0,1\}//'; }
SEUL=(); PARALLELE=4; LISTE=0; ECRANS=0; INTERNE=""; BINAIRE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --liste) LISTE=1 ;;
    --seul) [ $# -ge 2 ] || { echo "--seul attend un motif"; exit 2; }
            shift; IFS=, read -ra motifs <<< "$1"; SEUL+=("${motifs[@]}") ;;
    -j) [ $# -ge 2 ] || { echo "-j attend un nombre"; exit 2; }
        shift; PARALLELE="$1" ;;
    -j[0-9]*) PARALLELE="${1#-j}" ;;
    --ecrans) ECRANS=1 ;;
    --scenario) shift; INTERNE="$1" ;;   # usage interne : un seul scénario
    -h|--help) usage; exit 0 ;;
    -*) echo "option inconnue : $1"; usage; exit 2 ;;
    *) BINAIRE="$1" ;;
  esac
  shift
done
[[ "$PARALLELE" =~ ^[1-9][0-9]*$ ]] || { echo "-j attend un nombre (1 ou plus) : $PARALLELE"; exit 2; }

J="$(realpath "${BINAIRE:-target/release/jdd}")"
F="$(dirname "$J")/examples/images_factices"
# Les données des tests (réponse enregistrée d'un moteur Docker).
DONNEES_TESTS="$(realpath "$(dirname "${BASH_SOURCE[0]}")/../tests/donnees")"

# Un serveur tmux à part, sa socket dans le dossier jetable du scénario (-S),
# sans la configuration de l'utilisateur (-f /dev/null) : les réglages de
# l'essai (set-clipboard) ne touchent pas à ses propres sessions tmux.
tmux() { command tmux -S "$T/tmux.sock" -f /dev/null "$@"; }

ecran() { echo "----- $1"; tmux capture-pane -p -t "$SESSION"; }
# L'écran avec ses couleurs et attributs : déplacer la sélection ne change
# souvent que la vidéo inverse. (Vide si la session est déjà fermée.)
ecran_brut() { tmux capture-pane -e -p -t "$SESSION" 2>/dev/null || true; }
maintenant_ms() { local t="${EPOCHREALTIME/[.,]/}"; echo $((t / 1000)); }
# Après un envoi : attendre que l'écran change, $2 ms au plus (la pause fixe
# d'autrefois : une touche sans effet visible attend toujours autant), puis
# qu'il reste stable 100 ms (une réaction peut se dessiner en deux fois).
# $1 : l'écran d'avant l'envoi.
reagir() {
  local fin=$(( $(maintenant_ms) + $2 )) ecran_lu precedent
  while :; do
    sleep 0.02
    ecran_lu=$(ecran_brut)
    [ "$ecran_lu" = "$1" ] || break
    [ "$(maintenant_ms)" -lt "$fin" ] || return 0
  done
  fin=$(( $(maintenant_ms) + 1000 ))
  while [ "$(maintenant_ms)" -lt "$fin" ]; do
    precedent=$ecran_lu; sleep 0.1; ecran_lu=$(ecran_brut)
    [ "$ecran_lu" != "$precedent" ] || return 0
  done
}
touches() { local avant; avant=$(ecran_brut); tmux send-keys -t "$SESSION" "$@"; reagir "$avant" 600; }
# Une séquence envoyée telle quelle (souris), puis la réaction ($2 ms au plus).
envoyer() { local avant; avant=$(ecran_brut); tmux send-keys -t "$SESSION" -l "$1"; reagir "$avant" "$2"; }
attendre() { # un texte doit apparaître à l'écran ($2 s au plus, 10 par défaut)
  for _ in $(seq 1 $(( ${2:-10} * 5 ))); do
    tmux capture-pane -p -t "$SESSION" | grep -qF "$1" && return 0
    sleep 0.2
  done
  echo "!!! ÉCHEC : « $1 » n'est pas apparu"; ecran "état"; exit 1
}

# Un dossier personnel factice, avec des noms inventés.
preparer() {
  rm -rf "${T:?}"/*
  mkdir -p "$T"/{home,config,donnees,cache,etat}
  H="$T/home"
  mkdir -p "$H/archives/2019" "$H/photos" "$H/VMs/debian/disques"
  head -c 2097152 /dev/zero > "$H/archives/2019/sauvegarde.tar"
  head -c 1048576 /dev/zero > "$H/VMs/debian/disques/disque.qcow2"
  echo "plage" > "$H/photos/plage.jpg"
}

lancer_jdd() { # [largeur hauteur], 120×30 par défaut ; ACCUEIL : le texte
  # attendu au lancement (« aucun scan » ; en anglais, « no scan yet »)
  tmux new-session -d -s "$SESSION" -x "${1:-120}" -y "${2:-30}" \
    env -i HOME="$H" PATH="${CHEMINS:-/usr/bin:/bin}" TERM=xterm-256color COLORTERM=truecolor LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" \
    JDD_RACINE_SCAN="$H" ${ENV_JDD:-} "$J"
  attendre "${ACCUEIL:-aucun scan}"
}

arreter_jdd() { touches q; sleep 0.5; tmux kill-session -t "$SESSION" 2>/dev/null || true; }

# Les jdd lancés par les essais encore en vie sous le dossier $1 (repérés par
# leur JDD_RACINE_SCAN) : un jdd orphelin tournerait en boucle sans terminal.
# Les autres scénarios ont leurs propres jdd en même temps : `if`, et non
# `grep && echo`, pour qu'un jdd d'un autre scénario ne compte pas comme un échec.
jdd_restants() { local p; for p in $(pgrep -f -x "$J" || true); do
  if tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -q "^JDD_RACINE_SCAN=$1/"; then echo "$p"; fi
done; }

# L'onglet Applis s'affiche avant d'avoir mesuré les installations manuelles
# (/opt…), qui demandaient 14 s à froid sur la machine très remplie de la CI
# (AUDIT L6-7) : 10 s au plus, la durée notée pour la suivre.
attendre_applis() {
  local debut=$SECONDS
  attendre "Paquets ("
  echo ">>> Applis lues en $((SECONDS - debut)) s"
}

# --- Aides propres à certains scénarios ---------------------------------------
ligne_bas() { tmux capture-pane -p -t "$SESSION" | tail -1; }
souris() { envoyer "$(printf '\e[<%s;40;12M' "$1")" 300; }
molette_en() { envoyer "$(printf '\e[<65;%s;%sM' "$1" "$2")" 400; }
ouvert_explique() { # $1 : nom de l'écran en cas d'échec
  # La fiche peut passer à la ligne entre la date et la précision.
  tmux capture-pane -p -t "$SESSION" | grep -qE "\(à un|Ouvert +inconnu|Ouvert inconnu" \
    || { echo "!!! ÉCHEC : date d'ouverture non qualifiée ($1)"; ecran "état"; exit 1; }
  if tmux capture-pane -p -t "$SESSION" | grep -qF "peu fiable"; then
    echo "!!! ÉCHEC : « peu fiable » affiché ($1)"; ecran "état"; exit 1
  fi
}
couleurs_a_l_ecran() { tmux capture-pane -p -e -t "$SESSION" | grep -cE $'\e\\[[0-9;]*(38|48);[25];' || true; }
inverse_sur() { # le bouton $1 est-il en vidéo inverse ?
  # Les codes de style juste avant le texte (\e[…m) : l'un d'eux contient-il 7 ?
  local ligne avant
  ligne="$(tmux capture-pane -e -p -t "$SESSION" | grep -F "$1" | head -1)"
  [ -n "$ligne" ] || return 1
  avant="${ligne%%"$1"*}"
  grep -oE $'(\e\\[[0-9;]*m)+$' <<< "$avant" | grep -qE '[[;]7[;m]'
}
pas_de_francais() { # $1 : nom de l'écran ; des mots du cadre restés en français ?
  if tmux capture-pane -p -t "$SESSION" | grep -qE "Panier|panier|quitter|aucun scan|Aucun scan|réglages|corbeille|Lancer un scan|Fiche|Taille|Dossier de|Couleur|«|»"; then
    echo "!!! ÉCHEC : du français dans l'interface en anglais ($1)"; ecran "état"; exit 1
  fi
}
pas_d_anglais() { ! tmux capture-pane -p -t "$SESSION" | grep -qE "Error code|os error|parse error|Permission denied" \
  || { echo "!!! ÉCHEC : texte d'erreur anglais à l'écran ($1)"; exit 1; }; }
clic_texte() { # clic gauche au milieu de la première occurrence d'un texte
  local pos
  pos=$(tmux capture-pane -p -t "$SESSION" | python3 -c '
import sys
t = sys.argv[1]
for y, l in enumerate(sys.stdin.read().split("\n")):
    x = l.find(t)
    if x >= 0:
        print(x + 1 + len(t) // 2, y + 1)
        break' "$1")
  [ -n "$pos" ] || { echo "!!! ÉCHEC : « $1 » introuvable pour le clic"; exit 1; }
  set -- $pos
  envoyer "$(printf '\e[<0;%s;%sM\e[<0;%s;%sm' "$1" "$2" "$1" "$2")" 600
}
env_jdd() { env -i HOME="$H" PATH=/usr/bin:/bin LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 XDG_CONFIG_HOME="$T/config" \
  XDG_DATA_HOME="$T/donnees" XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" "$@"; }
lancer_jdd_dans_un_shell() {
  tmux new-session -d -s "$SESSION" -x 120 -y 30 \
    env -i HOME="$H" PATH="/usr/bin:/bin" TERM=xterm-256color COLORTERM=truecolor LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" \
    JDD_RACINE_SCAN="$H" ${ENV_JDD:-} \
    sh -c '"$0"; echo "sortie=$?"; stty -a > "$1"; echo JDD-FINI; exec sleep 600' "$J" "$T/stty.txt"
  attendre "aucun scan"
}
etat() { tmux display -p -t "$SESSION" "$1"; }
terminal_rendu() { # $1 : nom de l'étape
  attendre "JDD-FINI"
  [ "$(etat '#{alternate_on}')" = 0 ] || { echo "!!! ÉCHEC ($1) : écran secondaire encore pris"; exit 1; }
  [ "$(etat '#{mouse_any_flag}')" = 0 ] || { echo "!!! ÉCHEC ($1) : souris encore captée"; exit 1; }
  grep -qE '(^| )icanon' "$T/stty.txt" && grep -qE '(^| )echo( |$)' "$T/stty.txt" \
    || { echo "!!! ÉCHEC ($1) : clavier encore en mode brut"; cat "$T/stty.txt"; exit 1; }
}
jdd_de_l_essai() { jdd_restants "$T"; }
git_restants() { pgrep -f "$T/bin/git" || true; }
pid_jdd_essai() { jdd_restants "$T"; }
lancer_dans_bash() { # largeur hauteur
  tmux new-session -d -s "$SESSION" -x "$1" -y "$2" \
    env -i HOME="$H" PATH="/usr/bin:/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 PS1='$ ' \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" JDD_RACINE_SCAN="$H" \
    bash --norc --noprofile -i
  sleep 0.3
  tmux send-keys -t "$SESSION" "clear; '$J'; echo \"jdd sorti : \$?\"" Enter
  attendre "aucun scan"
}
reprendre() { # après une suspension : fg, puis l'interface doit répondre
  attendre "Stopped"
  tmux send-keys -t "$SESSION" "clear; fg" Enter; sleep 0.8
  touches j
  tmux capture-pane -p -t "$SESSION" | grep -qF "Panier" \
    || { echo "!!! ÉCHEC : l'interface ne revient pas après fg ($1)"; ecran "état"; exit 1; }
}
shell_seul() { # largeur hauteur : un bash interactif, sans jdd
  tmux new-session -d -s "$SESSION" -x "$1" -y "$2" \
    env -i HOME="$H" PATH="/usr/bin:/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 PS1='$ ' \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" JDD_RACINE_SCAN="$H" \
    bash --norc --noprofile -i
  sleep 0.3
}

# --- Scénario : exclusions des scans (E1-9)
scenario_exclusions() {
  preparer
  lancer_jdd
  touches r;                  attendre "Scan terminé";          ecran "exclusions 1. premier scan"
  touches e;                  attendre "sera exclu";            ecran "exclusions 2. e sur archives"
  touches ,;                  attendre "Exclusions des scans";  ecran "exclusions 3. fenêtre Réglages"
  touches Escape
  touches r;                  attendre "Scan terminé";          ecran "exclusions 4. second scan"
  touches M;                  attendre "1 dossier exclu";       ecran "exclusions 4b. M : le message en entier"
  touches Escape
  touches End; touches Space; attendre "contenu est inconnu";   ecran "exclusions 5. Espace sur le dossier exclu"
  attendre "Taille inconnue"
  arreter_jdd
  grep -qF 'exclusions = ["~/archives"]' "$T/config/j-disk-doctor/preferences.toml" \
    || { echo "!!! ÉCHEC : exclusion absente des préférences"; exit 1; }
  echo "----- exclusions : OK"
}

# --- Scénario : tailles d'écran (petit portable, écran moyen, grand écran)
# Chaque taille : onglets et barre du bas lisibles, noms entiers dans les listes.
scenario_tailles() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    # Petit dossier en cache : moins d'une milliseconde, jamais « 0 ms » (AUDIT V-1)
    ! tmux capture-pane -p -t "$SESSION" | grep -qE "Scan terminé en 0 ms" || { echo "!!! ÉCHEC ($taille) : 0 ms"; ecran "état"; exit 1; }
    attendre "9 Appli";                        # tous les onglets ont un nom
    attendre "▸ archives "                     # nom entier dans l'Explorateur
    ligne_bas | grep -qF "q quitter" || { echo "!!! ÉCHEC ($taille) : q quitter absent"; ecran "état"; exit 1; }
    touches 3;  attendre "sauvegarde.tar "     # nom entier dans Gros fichiers
    touches 8;  ligne_bas | grep -qF "? aide · q quitter" || { echo "!!! ÉCHEC ($taille) : barre du Journal"; ecran "état"; exit 1; }
    # Docker et Applis : sans moteur Docker dans cet environnement vide ; les
    # paquets du système sont lus (lecture seule), rien n'en est gardé.
    touches 6;  attendre "Docker"
    touches 9;  attendre_applis
    touches ?;  attendre "Navigation"
    ecran "tailles ${taille/ /×}"
    arreter_jdd
    echo "----- tailles ${taille/ /×} : OK"
  done
}

# --- Scénario : molette dans le panier, défilement horizontal (E9-4)
# De vrais événements de souris (codes SGR, comme les envoie le terminal) :
# 65 molette bas, 64 molette haut, 67 molette horizontale droite, 66 gauche.
scenario_molette_panier() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/lot"
    # 25 fichiers de plus de 1 Mo, du plus gros (gros-25) au plus petit (gros-01),
    # assez différents pour que leur ordre ne dépende pas des blocs du disque,
    # et un nom très long, le plus gros de tous, coupé dans la colonne.
    for i in $(seq -w 1 25); do head -c $((1100000 + 10#$i * 20000)) /dev/zero > "$H/lot/gros-$i.bin"; done
    head -c 3000000 /dev/zero > "$H/lot/un-fichier-au-nom-vraiment-tres-long-pour-essayer-le-defilement.bin"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 3;  attendre "gros-25"
    if [ "$taille" = "80 24" ]; then
      attendre "▸ noms coupés"
      souris 67;  attendre "◂";                 ecran "molette 1. molette horizontale ${taille/ /×}"
      souris 66;  souris 66
      tmux capture-pane -p -t "$SESSION" | tail -1 | grep -qF "◂" \
        && { echo "!!! ÉCHEC : le décalage n'est pas revenu au début"; ecran "état"; exit 1; }
    fi
    for _ in $(seq 1 27); do tmux send-keys -t "$SESSION" Space Down; sleep 0.05; done
    touches p;  attendre "27 éléments"   # + la sauvegarde de « preparer »
    if [ "$taille" = "80 24" ]; then
      tmux capture-pane -p -t "$SESSION" | grep -qF "~/lot/gros-01.bin" \
        && { echo "!!! ÉCHEC : le panier devrait dépasser l'écran"; ecran "état"; exit 1; }
    fi
    for _ in $(seq 1 9); do souris 65; done
    attendre "~/lot/gros-01.bin";                     ecran "molette 2. panier en bas ${taille/ /×}"
    for _ in $(seq 1 9); do souris 64; done
    attendre "~/archives/2019/sauvegarde.tar"   # revenu en haut
    touches Escape
    arreter_jdd
    echo "----- molette ${taille/ /×} : OK"
  done
}

# --- Scénario : copier la commande (E3-10)
# Sans session graphique (environnement vide), la copie passe par OSC 52 :
# tmux, avec set-clipboard on, range le texte reçu dans son tampon.
scenario_copier_commande() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/go/pkg/mod/exemple.com/module-a"
    head -c 1048576 /dev/zero > "$H/go/pkg/mod/exemple.com/module-a/archive.zip"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    tmux set-option -s set-clipboard on
    touches r;  attendre "Scan terminé"
    touches 4;  attendre "Modules Go"
    touches C;  attendre "Copie demandée";              ecran "copier ${taille/ /×}"
    copie="$(tmux show-buffer)"
    [ "$copie" = "go clean -modcache" ] \
      || { echo "!!! ÉCHEC : copié « $copie »"; exit 1; }
    touches 8;  touches C; attendre "Rien à copier"
    arreter_jdd
    # Terminal VTE (GNOME Terminal…), qui ignore OSC 52 (E3-12) : le
    # message le dit franchement ; M le montre en entier.
    # shellcheck disable=SC2086
    ACCUEIL="dernier scan" ENV_JDD="VTE_VERSION=7600" lancer_jdd $taille
    touches 4;  attendre "Modules Go"
    touches C;  attendre "Copie sans doute ignorée"
    touches M;  attendre "GNOME Terminal";  ecran "copier VTE ${taille/ /×}"
    arreter_jdd
    echo "----- copier ${taille/ /×} : OK"
  done
}

# --- Scénario : commande de recréation (E5-12)
# Onglet Dev, un node_modules avec package-lock.json : la fiche montre
# « ↻ npm ci », C copie « cd <projet> && npm ci » (OSC 52, tampon de tmux).
scenario_recreation() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/projet-a/node_modules/paquet"
    echo '{}' > "$H/projet-a/package.json"
    echo '{}' > "$H/projet-a/package-lock.json"
    head -c 200000 /dev/zero > "$H/projet-a/node_modules/paquet/index.js"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    tmux set-option -s set-clipboard on
    touches r;  attendre "Scan terminé"
    touches 5;  attendre "projet-a"
    touches Right; touches Down
    attendre "node_modules"
    attendre "npm ci";                          ecran "recréer 1. fiche ${taille/ /×}"
    touches C;  attendre "Copie demandée"
    copie="$(tmux show-buffer)"
    [ "$copie" = "cd $H/projet-a && npm ci" ] \
      || { echo "!!! ÉCHEC : copié « $copie »"; exit 1; }
    arreter_jdd
    echo "----- recréer ${taille/ /×} : OK"
  done
}

# --- Scénario : simulation du panier (E4-8)
# Espace sur la première ligne de l'Explorateur (archives, la plus grosse),
# panier, s : la fenêtre de simulation ; rien n'a bougé, pas de corbeille.
scenario_simulation() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches Space; attendre "ajouté au panier"
    touches p;  attendre "[Simuler]"
    touches s;  attendre "rien n'a été touché"; ecran "simulation ${taille/ /×}"
    attendre "1 partirait"
    # AUDIT P-1 : rien de partagé ici (copie ordinaire), aucune ligne.
    if [ "$(stat -f -c %T "$T")" != btrfs ] && [ "$(stat -f -c %T "$T")" != xfs ]; then
      tmux capture-pane -p -t "$SESSION" | grep -qF "partagés avec" \
        && { echo "!!! ÉCHEC ($taille) : partage annoncé sans blocs partagés"; ecran "état"; exit 1; }
    fi
    touches Escape; attendre "[Simuler]"
    arreter_jdd
    [ -f "$H/archives/2019/sauvegarde.tar" ] || { echo "!!! ÉCHEC : fichier déplacé"; exit 1; }
    [ ! -e "$T/donnees/Trash" ] || { echo "!!! ÉCHEC : corbeille créée"; exit 1; }
    echo "----- simulation ${taille/ /×} : OK"
  done
}

# --- Scénario : images similaires (E7-5)
# Images factices dessinées par `examples/images_factices.rs` (aucune image
# réelle) : i dans l'onglet Doublons, le groupe, Espace, puis la simulation du
# panier, qui redécode les deux images. Rien n'est déplacé.
scenario_images() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    "$F" "$H"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;     attendre "Scan terminé"
    touches 7;     attendre "Images similaires"
    touches i;     attendre "Images similaires (1)"; ecran "images ${taille/ /×} 1. recherche faite"
    touches Down;  touches Right; attendre "99 %"
    touches Space; ecran "images ${taille/ /×} 2. au panier"
    touches p;     attendre "plage-recue"
    touches s;     attendre "1 partirait"; ecran "images ${taille/ /×} 3. simulation"
    touches Escape; touches Escape
    arreter_jdd
    [ -f "$H/Téléchargements/plage-recue.jpg" ] || { echo "!!! ÉCHEC : image déplacée"; exit 1; }
    [ ! -e "$T/donnees/Trash" ] || { echo "!!! ÉCHEC : corbeille créée"; exit 1; }
    find "$T/donnees" -name empreintes.sqlite | grep -q . \
      || { echo "!!! ÉCHEC : mémoire des empreintes absente"; exit 1; }
    echo "----- images ${taille/ /×} : OK"
  done
}

# --- Scénario : caches d'applis à toute profondeur, fiche détaillée (E3-6)
# Une appli Electron inventée, installée en flatpak (~/.var/app) : ses caches,
# dont un dans la partition d'un compte, apparaissent dans l'onglet Caches ;
# la répartition de ~/.var (fiche, puis g) montre la part des caches et des
# données d'applis.
scenario_caches_applis() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    A="$H/.var/app/org.exemple.AppliA/config/appli-a"
    mkdir -p "$A/GPUCache" "$A/Partitions/compte-1/Cache" "$A/IndexedDB"
    head -c 1500000 /dev/zero > "$A/GPUCache/data_0"
    head -c 1000000 /dev/zero > "$A/Partitions/compte-1/Cache/f_0001"
    head -c 600000 /dev/zero > "$A/IndexedDB/base.log"
    head -c 500000 /dev/zero > "$A/reglages.json"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    attendre ".var";                attendre "Répartition"
    touches g;  attendre "Répartition de l'espace"
    attendre "Caches";              attendre "Données d'applis"; ecran "config 1. répartition de .var ${taille/ /×}"
    touches Escape
    touches 4;  attendre "Electron"
    attendre "2 dossiers";                                      ecran "config 2. onglet Caches ${taille/ /×}"
    arreter_jdd
    echo "----- config ${taille/ /×} : OK"
  done
}

# --- Scénario : restes d'applis désinstallées (E3-6, partie C)
# Un dossier de configuration et un de cache au nom d'une appli inventée,
# que rien n'installe : sous-onglet Restes de l'onglet 9, fiche, Espace sur
# un dossier ; rien ne part sans qu'on le coche, rien n'est déplacé.
scenario_restes_applis() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$T/config/appli-inventee-z" "$T/cache/appli-inventee-z"
    head -c 2000000 /dev/urandom > "$T/config/appli-inventee-z/base.db"
    head -c 1200000 /dev/urandom > "$T/cache/appli-inventee-z/vignettes"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches 9;  attendre_applis
    touches Tab; touches Tab; touches Tab
    attendre "Restes (";            attendre "appli-inventee-z"
    attendre "Supposé";                                     ecran "restes 1. sous-onglet ${taille/ /×}"
    touches Space   # sur le reste lui-même : rien ne part d'office
    tmux capture-pane -p -t "$SESSION" | head -1 | grep -qF "Panier vide" \
      || { echo "!!! ÉCHEC : Espace sur le reste a rempli le panier"; ecran "état"; exit 1; }
    touches Right; touches Down; touches Space
    touches p;  attendre "appli-inventee-z";                ecran "restes 2. panier ${taille/ /×}"
    touches Escape
    arreter_jdd
    [ -f "$T/config/appli-inventee-z/base.db" ] || { echo "!!! ÉCHEC : dossier déplacé"; exit 1; }
    echo "----- restes ${taille/ /×} : OK"
  done
}

# --- Scénario : Homebrew dans l'onglet Applis (E9-8, D-112)
# Une formule Homebrew demandée, dans ~/.linuxbrew (Homebrew installé dans le
# dossier personnel) : listée avec `t` (tous les paquets : une formule n'a pas
# de lanceur), origine « brew », mesurée après l'inventaire ; le système lu
# est un faux système vide (JDD_RACINE_SYSTEME), sans les vrais paquets de la
# machine. Rien n'est lancé.
scenario_applis_homebrew() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/.linuxbrew/Cellar/outil-inventee-h/2.1/bin"
    printf '{"installed_on_request":true}' > "$H/.linuxbrew/Cellar/outil-inventee-h/2.1/INSTALL_RECEIPT.json"
    head -c 3000000 /dev/urandom > "$H/.linuxbrew/Cellar/outil-inventee-h/2.1/bin/outil"
    mkdir -p "$T/systeme-vide"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    ENV_JDD="JDD_RACINE_SYSTEME=$T/systeme-vide" lancer_jdd $taille
    touches 9;  attendre_applis
    touches t;  attendre "outil-inventee-h"
    attendre "brew";  attendre "2,9 Mo";                    ecran "homebrew 1. paquets ${taille/ /×}"
    attendre "brew uninstall"       # la fiche : la commande pour l'enlever
    arreter_jdd
    [ -f "$H/.linuxbrew/Cellar/outil-inventee-h/2.1/bin/outil" ] || { echo "!!! ÉCHEC : fichier touché"; exit 1; }
    echo "----- homebrew ${taille/ /×} : OK"
  done
}

# --- Scénario : molette dans les listes Dev et la Treemap
# La molette (code SGR 65, vers le bas) sur la liste déplace la sélection :
# dans Dev, du plus gros projet au suivant ; dans la Treemap, du plus gros
# bloc au suivant.
scenario_molette_listes() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    for p in projet-a projet-b; do mkdir -p "$H/$p/node_modules/x"; echo '{}' > "$H/$p/package.json"; done
    head -c 1200000 /dev/zero > "$H/projet-a/node_modules/x/a.js"
    head -c 3200000 /dev/zero > "$H/projet-b/node_modules/x/b.js"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 5;  attendre "projet-a"
    molette_en 12 7                       # sur la case de la première ligne
    if [ "$taille" != "80 24" ]; then attendre "~/projet-a"; fi
    ecran "molette 1. Dev ${taille/ /×}"
    touches 2;  attendre "projet-b · 3,1 Mo"
    molette_en 20 6;  attendre "archives · 2,0 Mo"; ecran "molette 2. Treemap ${taille/ /×}"
    arreter_jdd
    echo "----- molette des listes ${taille/ /×} : OK"
  done
}

# --- Scénario : rescan ciblé (E1-7)
# Après le scan, un fichier de 3 Mo apparaît dans archives/2019 : R sur ce
# dossier le relit seul ; on reste à la même place, la fiche le dit, le
# dossier parent est à jour, et l'index est remplacé proprement (aucun
# fichier temporaire laissé).
scenario_rescan() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;     attendre "Scan terminé"
    touches Enter; attendre "2019"                         # dans archives
    head -c 3145728 /dev/zero > "$H/archives/2019/nouvelle.tar"
    touches R;     attendre "rescanné";                    ecran "rescan 1. R sur 2019 ${taille/ /×}"
    attendre "3,0 Mo de plus"
    if [ "$taille" != "80 24" ]; then
      attendre "↻ Rescanné"                                # la fiche (absente à 80 colonnes)
      tmux capture-pane -p -t "$SESSION" | tail -1 | grep -qF "R rescanner" \
        || { echo "!!! ÉCHEC ($taille) : R absent de la barre du bas"; ecran "état"; exit 1; }
    fi
    touches Left;  attendre "5,0 Mo";                      ecran "rescan 2. archives à jour ${taille/ /×}"
    arreter_jdd
    if ls "$T/donnees/j-disk-doctor/" | grep -q "tmp"; then
      echo "!!! ÉCHEC : fichier temporaire laissé à côté de l'index"; exit 1
    fi
    echo "----- rescan ${taille/ /×} : OK"
  done
}

# --- Scénario : r sur l'index d'un scan privilégié (E1-11)
# Un premier scan, marqué ensuite « privilégié » dans l'index (comme après
# sudo jdd scan --privileged ; aucun essai en root ici). Relancé, r demande
# d'abord : Échap garde l'index, Tab puis Entrée scanne quand même.
scenario_scan_privilegie() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    arreter_jdd
    python3 -I - "$T/donnees/j-disk-doctor/index.sqlite" <<'PY'
import sqlite3, sys
c = sqlite3.connect(sys.argv[1])
c.execute("UPDATE meta SET valeur = '1' WHERE cle = 'privilegie'")
c.commit()
PY
    # shellcheck disable=SC2086
    ACCUEIL="dernier scan" lancer_jdd $taille
    touches r;  attendre "Remplacer le scan privilégié ?"
    attendre "sudo jdd scan --privileged"
    ecran "scan privilégié 1. question ${taille/ /×}"
    touches Escape
    sleep 0.3
    if tmux capture-pane -p -t "$SESSION" | grep -qF "Remplacer le scan"; then
      echo "!!! ÉCHEC ($taille) : Échap n'a pas fermé la question"; ecran "état"; exit 1
    fi
    touches r;  attendre "Remplacer le scan privilégié ?"
    touches Tab Enter
    attendre "Scan terminé";  ecran "scan privilégié 2. scanné quand même ${taille/ /×}"
    arreter_jdd
    echo "----- scan_privilegie ${taille/ /×} : OK"
  done
}

# --- Scénario : historique des scans, sous-onglet Évolution (E1-8)
# Deux scans complets, 30 Mo de plus entre les deux dans archives/2019 :
# Journal, Tab → Évolution (graphique, liste, fiche « A grossi ») ; ↓ choisit
# le premier scan ; la molette revient au plus récent ; Maj+Tab → Actions.
scenario_evolution() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    hauteur=${taille#* }
    touches r;  attendre "Scan terminé"
    head -c 31457280 /dev/zero > "$H/archives/2019/nouvelle-archive.tar"
    sleep 1.1   # deux scans dans la même seconde auraient la même date
    touches r;  attendre "Scan terminé"
    touches 8;  attendre "Évolution (2 scans)"
    touches Tab
    attendre "[Évolution (2 scans)]";  attendre "Espace occupé"
    attendre "A grossi";               attendre "archives/2019"
    ecran "évolution 1. ${taille/ /×}"
    touches Down; attendre "Premier scan noté"
    envoyer "$(printf '\e[<64;5;%sM' $((hauteur - 3)))" 400
    attendre "A grossi";               ecran "évolution 2. molette ${taille/ /×}"
    touches BTab; attendre "[Actions"
    arreter_jdd
    [ -f "$T/donnees/j-disk-doctor/historique.sqlite" ] \
      || { echo "!!! ÉCHEC : historique absent"; exit 1; }
    echo "----- évolution ${taille/ /×} : OK"
  done
}

# --- Scénario : date d'ouverture selon le montage (E1-10)
# La fiche Gros fichiers et celle de l'Explorateur (mode Détails) disent ce que
# vaut la date d'ouverture sur la partition du dossier factice : « à un jour
# près » (relatime, le plus courant) ou « inconnu » (noatime) ; jamais l'ancien
# « peu fiable ». L'aide (?) l'explique en fin de page.
scenario_atime() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 3;  attendre "sauvegarde.tar";  attendre "Ouvert"
    ouvert_explique "Gros fichiers ${taille/ /×}"
    ecran "atime 1. Gros fichiers ${taille/ /×}"
    touches 1;  touches Enter;  attendre "2019";  touches Enter;  attendre "sauvegarde.tar"
    touches d;  attendre "Ouvert"
    ouvert_explique "Explorateur ${taille/ /×}"
    ecran "atime 2. Explorateur ${taille/ /×}"
    touches '?';  attendre "Aide"
    touches End;    attendre "antivirus"
    # À 80×24, le titre de la section est juste au-dessus de la fin.
    if ! tmux capture-pane -p -t "$SESSION" | grep -qF "Bon à savoir"; then
      for _ in 1 2 3 4 5 6; do touches Up; done
      attendre "Bon à savoir"
    fi
    ecran "atime 3. aide ${taille/ /×}"
    touches Escape
    arreter_jdd
    echo "----- atime ${taille/ /×} : OK"
  done
}

# --- Scénario : répartition de l'espace par catégorie (E2-7)
# La fiche du dossier personnel factice montre ses plus grosses parts ; g ouvre
# la répartition complète (usages reconnus puis types de fichiers), qui défile
# au clavier et à la molette ; Échap la ferme ; g marche aussi dans la Treemap.
scenario_repartition() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # Un cache reconnu par sa règle (~/.npm/_cacache), où que soit XDG_CACHE_HOME.
    mkdir -p "$H/.npm/_cacache/content-v2"
    head -c 1572864 /dev/zero > "$H/.npm/_cacache/content-v2/paquet.tgz"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    hauteur=${taille#* }
    touches r;  attendre "Scan terminé"
    touches BSpace;  attendre "Répartition"
    ecran "répartition 1. fiche ${taille/ /×}"
    touches g;  attendre "Répartition de l'espace"
    attendre "Archives";  attendre "Caches";  attendre "Images disque";  attendre "%"
    ecran "répartition 2. fenêtre ${taille/ /×}"
    touches End;  sleep 0.3
    envoyer "$(printf '\e[<64;10;%sM' $((hauteur / 2)))" 400
    attendre "Répartition de l'espace"
    touches Escape
    if tmux capture-pane -p -t "$SESSION" | grep -qF "Répartition de l'espace"; then
      echo "!!! ÉCHEC : la fenêtre ne se ferme pas (${taille/ /×})"; ecran "état"; exit 1
    fi
    touches 2;  touches g;  attendre "Répartition de l'espace"
    ecran "répartition 3. depuis la Treemap ${taille/ /×}"
    touches Escape
    arreter_jdd
    echo "----- répartition ${taille/ /×} : OK"
  done
}

# --- Scénario : commande officielle notée au journal (E3-11)
# Un cache de modules Go factice et un faux « go » qui ne fait rien (dans le
# dossier jetable, en tête du PATH de jdd) : x, confirmation, la commande
# tourne dans le terminal, Entrée ramène à jdd ; le Journal montre la ligne
# « $ go clean -modcache » sous l'action. Le cache n'est pas touché.
scenario_journal_commandes() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/go/pkg/mod/exemple.org/module@v1" "$T/bin"
    head -c 1048576 /dev/zero > "$H/go/pkg/mod/exemple.org/module@v1/a.zip"
    printf '#!/bin/sh\necho "faux go : $*"\nexit 0\n' > "$T/bin/go"; chmod +x "$T/bin/go"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    CHEMINS="$T/bin:/usr/bin:/bin" lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 4;  attendre "Go"
    touches x;  attendre "go clean -modcache"
    touches Tab;  touches Enter
    attendre "Entrée pour revenir";  touches Enter
    attendre "Commande terminée";    touches Enter
    touches 8;  attendre "$ go clean -modcache"
    ecran "journal-commande 1. Journal ${taille/ /×}"
    arreter_jdd
    [ -f "$H/go/pkg/mod/exemple.org/module@v1/a.zip" ] || { echo "!!! ÉCHEC : cache touché"; exit 1; }
    echo "----- journal-commande ${taille/ /×} : OK"
  done
}

# --- Scénario : thème (E9-1)
# Au lancement, jdd demande au terminal (ici tmux) la couleur de son fond :
# le lancement ne doit pas attendre, et rien de la réponse ne doit s'afficher.
# Réglages : automatique → sombre → clair → sans couleur, gardé pour la
# session suivante ; sans couleur, l'écran n'a plus aucune séquence de
# couleur. Puis NO_COLOR=1 : sans couleur d'emblée, et les Réglages le disent.
scenario_theme() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    debut=$(date +%s%N)
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_jdd $taille
    echo "lancement en $(( ($(date +%s%N) - debut) / 1000000 )) ms"
    if tmux capture-pane -p -t "$SESSION" | grep -qE 'rgb:|\[\?[0-9]+;'; then
      echo "!!! ÉCHEC : la réponse du terminal s'affiche"; ecran "état"; exit 1
    fi
    [ "$(couleurs_a_l_ecran)" -gt 0 ] || { echo "!!! ÉCHEC : pas de couleur en automatique"; exit 1; }
    touches ,;      attendre "automatique (";   ecran "theme 1. Réglages ${taille/ /×}"
    touches Enter;  attendre "‹ sombre ›"
    touches Enter;  attendre "‹ clair ›";        ecran "theme 2. clair ${taille/ /×}"
    touches Enter;  attendre "‹ sans couleur ›"
    [ "$(couleurs_a_l_ecran)" -eq 0 ] || { echo "!!! ÉCHEC : il reste des couleurs"; exit 1; }
    arreter_jdd
    grep -q 'theme = "sans_couleur"' "$T/config/j-disk-doctor/preferences.toml" \
      || { echo "!!! ÉCHEC : thème non enregistré"; exit 1; }
    # shellcheck disable=SC2086
    lancer_jdd $taille
    [ "$(couleurs_a_l_ecran)" -eq 0 ] || { echo "!!! ÉCHEC : couleurs à la session suivante"; exit 1; }
    arreter_jdd
    preparer
    # shellcheck disable=SC2086
    ENV_JDD="NO_COLOR=1" lancer_jdd $taille
    [ "$(couleurs_a_l_ecran)" -eq 0 ] || { echo "!!! ÉCHEC : NO_COLOR ignorée"; exit 1; }
    touches ,;      attendre "NO_COLOR";         ecran "theme 3. NO_COLOR ${taille/ /×}"
    arreter_jdd
    echo "----- theme ${taille/ /×} : OK"
  done
}

# --- Scénario : alerte « disque presque plein » (E9-2)
# Un seuil que tout disque franchit (préférences) : la barre du bas le dit
# dès l'ouverture, M le montre en entier ; les Réglages montrent le seuil et
# le changent. Interface ouverte, `jdd scan --scheduled` se retire.
scenario_alerte() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$T/config/j-disk-doctor"
    printf '[alerte]\npourcent_libre = 100\ngo_libres = 100000\n' \
      > "$T/config/j-disk-doctor/preferences.toml"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    ACCUEIL="presque plein" lancer_jdd $taille
    ecran "alerte 1. lancement ${taille/ /×}"
    touches M;      attendre "plus que";        ecran "alerte 2. message ${taille/ /×}"
    touches Escape
    # Le scan planifié voit l'interface ouverte (même dossier de données).
    planifie="$(env -i HOME="$H" PATH=/usr/bin:/bin LC_MESSAGES=fr_FR.UTF-8 \
      XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" JDD_RACINE_SCAN="$H" \
      "$J" scan --scheduled)"
    case "$planifie" in
      *"l'interface de jdd est ouverte"*) ;;
      *) echo "!!! ÉCHEC : scan planifié pas sauté : $planifie"; exit 1 ;;
    esac
    [ ! -e "$T/donnees/j-disk-doctor/index.sqlite" ] \
      || { echo "!!! ÉCHEC : le scan planifié a écrit l'index"; exit 1; }
    touches ,;      attendre "Alerte disque plein"
    attendre "‹ 100 % ›";                       ecran "alerte 3. Réglages ${taille/ /×}"
    # Sans exclusion, la dernière ligne est celle des Go ; juste au-dessus,
    # le pourcentage (100 %, hors de la liste : la suivante est 5 %).
    touches End;    touches Up
    touches Enter;  attendre "‹ 5 % ›";         ecran "alerte 4. seuil changé ${taille/ /×}"
    arreter_jdd
    grep -q 'pourcent_libre = 5' "$T/config/j-disk-doctor/preferences.toml" \
      || { echo "!!! ÉCHEC : seuil non enregistré"; exit 1; }
    # Fermée, l'interface ne retient plus le scan planifié.
    env -i HOME="$H" PATH=/usr/bin:/bin LC_MESSAGES=fr_FR.UTF-8 \
      XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" JDD_RACINE_SCAN="$H" \
      "$J" scan --scheduled > /dev/null
    [ -e "$T/donnees/j-disk-doctor/index.sqlite" ] \
      || { echo "!!! ÉCHEC : scan planifié non fait, interface fermée"; exit 1; }
    echo "----- alerte ${taille/ /×} : OK"
  done
}

# --- Scénario : langue de l'interface (E9-7, socle)
# Environnement en anglais (LC_MESSAGES) : tailles en « MB », réglage
# « automatic (English) » ; passer au français dans les Réglages change les
# tailles aussitôt, et le choix est retrouvé à la session suivante.
scenario_langue() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # Un cache et un projet Node (sans git), pour les onglets Caches et Dev.
    mkdir -p "$H/go/pkg/mod/exemple.com/module-a" "$H/projet-a/node_modules/lodash"
    head -c 1048576 /dev/zero > "$H/go/pkg/mod/exemple.com/module-a/archive.zip"
    echo '{}' > "$H/projet-a/package.json"
    head -c 1048576 /dev/zero > "$H/projet-a/node_modules/lodash/index.js"
    # Un faux « docker » en tête du PATH, qui répond l'inventaire des tests
    # (jamais le moteur de la machine).
    mkdir -p "$T/bin"
    cp "$DONNEES_TESTS/docker-system-df.json" "$T/bin/reponse.json"
    printf '#!/bin/sh\nif [ "$1" = system ]; then cat "%s"; fi\n' "$T/bin/reponse.json" > "$T/bin/docker"
    chmod +x "$T/bin/docker"
    # Un faux « go » : la commande officielle des modules Go est proposée
    # (jamais lancée ici : la fenêtre est fermée par Échap).
    printf '#!/bin/sh\nexit 0\n' > "$T/bin/go"; chmod +x "$T/bin/go"
    # Deux copies d'un même fichier, pour l'onglet Doublons.
    mkdir -p "$H/Documents" "$H/Downloads"
    python3 -c 'import sys; sys.stdout.write("copie\n" * 262144)' > "$H/Documents/rapport.pdf"
    cp "$H/Documents/rapport.pdf" "$H/Downloads/rapport.pdf"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    ACCUEIL="no scan yet" CHEMINS="$T/bin:/usr/bin:/bin" ENV_JDD="LC_MESSAGES=en_US.UTF-8" lancer_jdd $taille
    # Le cadre (E9-7, feat/anglais-cadre) : accueil, barres, aide, réglages.
    attendre "Start a scan";  attendre "Basket empty"; attendre "quit"
    ecran "langue 1. accueil anglais ${taille/ /×}"
    pas_de_francais "accueil"
    touches r;      attendre "Scan finished";      attendre "2.0 MB"
    attendre "last scan";     attendre "Card";       attendre "Space: add to the basket"
    ecran "langue 2. anglais ${taille/ /×}"
    pas_de_francais "après le scan"
    touches "?";    attendre "open this help"
    ecran "langue 3. aide ${taille/ /×}"
    # feat/anglais-explorateur : Gros fichiers et Treemap.
    touches 3;      attendre "Large files ·";       attendre "[all]"
    ecran "langue 3b. gros fichiers ${taille/ /×}"
    pas_de_francais "gros fichiers"
    touches 2;      attendre "Colour:"
    ecran "langue 3c. treemap ${taille/ /×}"
    pas_de_francais "treemap"
    # feat/anglais-caches-dev : Caches, puis les trois sous-onglets de Dev.
    touches 4;      attendre "1 regenerable cache"; attendre "reclaimable"
    # feat/anglais-regles : nom de la règle fournie et famille en anglais.
    attendre "Go modules"
    ecran "langue 3d. caches ${taille/ /×}"
    pas_de_francais "caches"
    # fix/audit-anglais : le message de la copie (C), lu en entier (M).
    touches C;      attendre "Copy requested"
    touches M;      attendre "Copy requested (OSC 52)"
    ecran "langue 3d1. copie ${taille/ /×}"
    if tmux capture-pane -p -t "$SESSION" | grep -qE "Envoyée|collage"; then
      echo "!!! ÉCHEC : message de copie en français"; ecran "état"; exit 1
    fi
    touches Escape
    # feat/anglais-journal : la confirmation de la commande officielle.
    touches x;      attendre "Run the official command?"; attendre "[Run the command]"
    attendre "You lose: Nothing"
    ecran "langue 3d2. commande officielle ${taille/ /×}"
    pas_de_francais "commande officielle"
    if tmux capture-pane -p -t "$SESSION" | grep -qE "Rien|Modules Go|retéléchargés"; then
      echo "!!! ÉCHEC : texte de règle en français (commande officielle)"; ecran "état"; exit 1
    fi
    touches Escape
    touches 5;      attendre "Projects (";          attendre "Regen."
    attendre "Not a git repository"
    ecran "langue 3e. dev projets ${taille/ /×}"
    pas_de_francais "dev projets"
    touches BTab;   attendre "No tool found"
    ecran "langue 3f. dev outils ${taille/ /×}"
    pas_de_francais "dev outils"
    touches Tab Tab; attendre "Nothing to suggest"
    pas_de_francais "dev inutilisés"
    # feat/anglais-docker-applis : Docker (faux moteur), puis Applis (les
    # paquets du système, lus sans rien en garder).
    touches 6;      attendre "★ kept";             attendre "suggested"
    ecran "langue 3g. docker ${taille/ /×}"
    pas_de_francais "docker"
    touches Tab;    attendre "Containers ("
    pas_de_francais "docker conteneurs"
    touches 9;      attendre "Packages (";         attendre "Games"
    attendre "Leftovers"
    ecran "langue 3h. applis ${taille/ /×}"
    pas_de_francais "applis"
    # feat/anglais-journal : Journal (Actions, puis Évolution).
    touches 8;      attendre "No action yet.";     attendre "[See the trash]"
    ecran "langue 3i. journal ${taille/ /×}"
    pas_de_francais "journal"
    touches Tab;    attendre "History (1 scan)"
    attendre "The history will show after the next full scan."
    ecran "langue 3j. évolution ${taille/ /×}"
    pas_de_francais "évolution"
    # feat/anglais-doublons : accueil, recherche, fiche, petits fichiers.
    touches 7;      attendre "Find duplicates";    attendre "Small duplicate files (f)"
    attendre "Never automatic."
    ecran "langue 3k. doublons accueil ${taille/ /×}"
    pas_de_francais "doublons accueil"
    touches Enter;  attendre "Search finished";    attendre "1 group ·"
    touches Down;   attendre "★ kept"
    ecran "langue 3l. doublons ${taille/ /×}"
    pas_de_francais "doublons"
    touches f;      attendre "Also look for small duplicate files?"; attendre "[Start]"
    ecran "langue 3m. petits fichiers ${taille/ /×}"
    touches Escape
    # feat/anglais-panier : panier, simulation, confirmation (Échap : rien
    # ne part), vue Corbeille.
    touches Space;  attendre "1 copy added"
    touches p;      attendre "[Empty the basket]"; attendre "1 item ·"
    ecran "langue 3n. panier ${taille/ /×}"
    pas_de_francais "panier"
    touches s;      attendre "would go to the trash"; attendre "[Back to the basket]"
    ecran "langue 3o. simulation ${taille/ /×}"
    touches Escape; attendre "[Empty the basket]"
    touches Enter;  attendre "to the trash?";      attendre "[Move to the trash]"
    ecran "langue 3p. confirmation ${taille/ /×}"
    touches Escape; attendre "[Empty the basket]"
    touches Escape
    touches c;      attendre "The trash is empty."; attendre "[Restore]"
    ecran "langue 3q. corbeille ${taille/ /×}"
    pas_de_francais "corbeille"
    touches Escape
    touches 1;      attendre "2.0 MB"
    touches ,;      attendre "automatic (English)"; attendre "Scan exclusions"
    ecran "langue 4. réglages ${taille/ /×}"
    touches Down;   touches Enter;                  attendre "‹ français ›"
    attendre "Réglages"
    ecran "langue 5. réglage ${taille/ /×}"
    touches Escape; attendre "2,0 Mo";             attendre "dernier scan"
    arreter_jdd
    grep -q 'langue = "fr"' "$T/config/j-disk-doctor/preferences.toml" \
      || { echo "!!! ÉCHEC : langue non enregistrée"; exit 1; }
    # Session suivante, sans l'index (lancer_jdd attend « aucun scan ») :
    # toujours en français malgré l'environnement en anglais.
    rm -rf "$T/donnees/j-disk-doctor"
    # shellcheck disable=SC2086
    ENV_JDD="LC_MESSAGES=en_US.UTF-8" lancer_jdd $taille
    touches r;      attendre "Scan terminé";       attendre "2,0 Mo"
    arreter_jdd
    echo "----- langue ${taille/ /×} : OK"
  done
}

# --- Scénario : risques reconnus par l'onglet Dev dans l'Explorateur (AUDIT A-2, A-3, A-4)
# Un projet Node (dépôt git) en tête de liste : son node_modules est « ● régén. »,
# son .git « ▲ vérif. », ce qui est dans .git n'a pas de case ; ~/.var sans
# Firefox garde sa case.
scenario_risques_dev() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/site/node_modules/lodash" "$H/.var/app/org.exemple.Lecteur/cache"
    echo '{}' > "$H/site/package.json"
    head -c 3145728 /dev/zero > "$H/site/node_modules/lodash/index.js"
    git -C "$H/site" init -q && git -C "$H/site" add package.json \
      && git -C "$H/site" -c user.name=ana -c user.email=ana@exemple.invalid \
         -c commit.gpgsign=false commit -q -m premier
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;     attendre "Scan terminé"
    touches Home;  touches Enter;   attendre "▸ node_modules"
    ligne_nm() { tmux capture-pane -p -t "$SESSION" | grep -F "▸ node_modules"; }
    ligne_nm | grep -qF "● régén." || { echo "!!! ÉCHEC ($taille) : node_modules sans risque"; ecran "état"; exit 1; }
    attendre "dépendances"
    ecran "risques 1. node_modules ${taille/ /×}"
    touches Down;  attendre "historique git"
    tmux capture-pane -p -t "$SESSION" | grep -F "▸ .git" | grep -qF "▲ vérif." \
      || { echo "!!! ÉCHEC ($taille) : .git sans « ▲ vérif. »"; ecran "état"; exit 1; }
    ecran "risques 2. .git ${taille/ /×}"
    touches Enter; attendre "▸ objects"
    tmux capture-pane -p -t "$SESSION" | grep -F "▸ objects" | grep -qF "[ ]" \
      && { echo "!!! ÉCHEC ($taille) : une partie de .git a une case"; ecran "état"; exit 1; }
    touches BSpace; touches BSpace; attendre "▸ .var"
    tmux capture-pane -p -t "$SESSION" | grep -F "▸ .var" | grep -qF "[ ]" \
      || { echo "!!! ÉCHEC ($taille) : .var sans case (pas de Firefox)"; ecran "état"; exit 1; }
    arreter_jdd
    echo "----- risques ${taille/ /×} : OK"
  done
}

# --- Scénario : premiers pas (AUDIT A-1, A-6)
# Avant le scan, chaque onglet invite à scanner (plus de « à venir ») ; dans la
# confirmation, le bouton choisi est en vidéo inverse (code 7), « Annuler »
# d'abord, puis l'action après Tab.
scenario_premiers_pas() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086
    lancer_jdd $taille
    for o in "2:La carte de l" "3:Les plus gros fichiers" "4:Les caches reconnus" "5:Les projets et outils" "7:La recherche de doublons"; do
      touches "${o%%:*}"; attendre "${o#*:}"
      tmux capture-pane -p -t "$SESSION" | grep -qF "à venir" \
        && { echo "!!! ÉCHEC ($taille) : « à venir » dans l'onglet ${o%%:*}"; ecran "état"; exit 1; }
    done
    ecran "premiers pas 1. onglet Doublons sans scan ${taille/ /×}"
    touches 1; touches r; attendre "Scan terminé"
    touches Home; touches Space; touches p; attendre "Exécuter"
    touches Enter; attendre "[Annuler]"
    inverse_sur "[Annuler]" || { echo "!!! ÉCHEC ($taille) : « Annuler » choisi mais pas en inverse"; ecran "état"; exit 1; }
    inverse_sur "[Mettre" && { echo "!!! ÉCHEC ($taille) : l'action en inverse sans être choisie"; ecran "état"; exit 1; }
    ecran "premiers pas 2. confirmation ${taille/ /×}"
    touches Tab
    inverse_sur "[Mettre" || { echo "!!! ÉCHEC ($taille) : après Tab, l'action n'est pas en inverse"; ecran "état"; exit 1; }
    touches Escape; touches Escape
    arreter_jdd
    echo "----- premiers pas ${taille/ /×} : OK"
  done
}

# --- Scénario : après une restauration (AUDIT A-5), corbeille hors de Gros fichiers (A-11)
# La corbeille personnelle est cette fois dans le dossier factice (XDG_DATA_HOME
# dans HOME, comme par défaut) : elle est scannée, mais Gros fichiers n'en
# montre rien ; ce qui est restauré réapparaît sans relancer jdd.
scenario_restauration() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/.local/share/Trash/files" "$H/.local/share/Trash/info"
    head -c 1572864 /dev/zero > "$H/.local/share/Trash/files/vieille-image.iso"
    printf '[Trash Info]\nPath=%s\nDeletionDate=2026-11-02T10:15:00\n' "$H/vieille-image.iso" \
      > "$H/.local/share/Trash/info/vieille-image.iso.trashinfo"
    # shellcheck disable=SC2086
    ENV_JDD="XDG_DATA_HOME=$H/.local/share" lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 3;  attendre "sauvegarde.tar"
    tmux capture-pane -p -t "$SESSION" | grep -qF "vieille-image" \
      && { echo "!!! ÉCHEC ($taille) : un fichier de la corbeille dans Gros fichiers"; ecran "état"; exit 1; }
    ecran "restauration 1. Gros fichiers sans la corbeille ${taille/ /×}"
    touches 1; touches Home; attendre "▸ archives"
    touches Space; touches p; attendre "Exécuter"
    touches Enter; attendre "[Annuler]"; touches Tab; touches Enter; attendre "Compte rendu"
    touches Escape
    touches 3
    for _ in $(seq 1 50); do
      tmux capture-pane -p -t "$SESSION" | grep -qF "sauvegarde.tar" || break; sleep 0.2
    done
    tmux capture-pane -p -t "$SESSION" | grep -qF "sauvegarde.tar" \
      && { echo "!!! ÉCHEC ($taille) : sauvegarde.tar encore listé après la corbeille"; ecran "état"; exit 1; }
    touches 8; touches c; attendre "~/archives"
    # La corbeille est triée par date : l'élément du jour est en haut.
    touches Home; touches r
    # La confirmation s'écrit dans la fenêtre corbeille (AUDIT C-13)
    attendre "restauré dans"
    ecran "restauration 1b. confirmée dans la fenêtre ${taille/ /×}"
    touches Escape
    touches 3;  attendre "sauvegarde.tar"
    ecran "restauration 2. de retour dans Gros fichiers ${taille/ /×}"
    touches 1;  attendre "▸ archives"
    arreter_jdd
    echo "----- restauration ${taille/ /×} : OK"
  done
}

# --- Scénario : sous-totaux des Caches (AUDIT A-7)
# ~/.cache contient le cache de pip, listé à part : la ligne de ~/.cache ne le
# compte plus (« le reste ») et sa fiche le dit.
scenario_sous_totaux() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/.cache/pip/http" "$H/.cache/appli-a"
    head -c 1572864 /dev/zero > "$H/.cache/pip/http/paquet.whl"
    head -c 1048576 /dev/zero > "$H/.cache/appli-a/donnees"
    # shellcheck disable=SC2086
    ENV_JDD="XDG_CACHE_HOME=$H/.cache" lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 4;  attendre "Cache de pip"
    touches Down; attendre "Sans les"
    ecran "caches 1. le reste de ~/.cache ${taille/ /×}"
    if [ "$taille" != "80 24" ]; then attendre "(le reste)"; fi
    arreter_jdd
    echo "----- caches ${taille/ /×} : OK"
  done
}

# --- Scénario : Journal sur petit écran (AUDIT A-8)
# Deux node_modules de projets différents à la corbeille : dans le Journal, on
# distingue les deux projets à chaque taille (coupe au milieu, colonne Élément
# élargie, date courte à 80 colonnes).
scenario_journal_80() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    for p in site-vitrine vieux-prototype; do
      mkdir -p "$H/Projets/$p/node_modules/lib"; echo '{}' > "$H/Projets/$p/package.json"
    done
    head -c 1258291 /dev/zero > "$H/Projets/site-vitrine/node_modules/lib/index.js"
    head -c 1153433 /dev/zero > "$H/Projets/vieux-prototype/node_modules/lib/index.js"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches Home; touches Enter; attendre "▸ site-vitrine"
    touches Home; touches Enter; attendre "▸ node_modules"; touches Space
    touches BSpace; attendre "▸ vieux-prototype"; touches Down; touches Enter
    attendre "▸ node_modules"; touches Space
    touches p; attendre "2 éléments"; touches Enter; attendre "[Annuler]"
    touches Tab; touches Enter; attendre "Compte rendu"; touches Escape
    touches 8;  attendre "~/Projets/site"
    attendre "~/Projets/vieu"
    if [ "$taille" = "80 24" ]; then
      tmux capture-pane -p -t "$SESSION" | grep -qE "/20[0-9]{2} " \
        && { echo "!!! ÉCHEC : date longue à 80 colonnes"; ecran "état"; exit 1; }
    fi
    ecran "journal ${taille/ /×}"
    arreter_jdd
    echo "----- journal ${taille/ /×} : OK"
  done
}

# --- Scénario : colonnes à 80 (AUDIT A-9, A-10)
# Un nom de projet long ne se colle pas à la colonne Git ; dans les Réglages,
# le titre des exclusions passe à la ligne au lieu d'être coupé.
scenario_colonnes_80() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    P="$H/Projets/un-nom-de-projet-vraiment-tres-long-pour-la-colonne"
    mkdir -p "$P/node_modules/lib"; echo '{}' > "$P/package.json"
    head -c 1048576 /dev/zero > "$P/node_modules/lib/index.js"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 5;  attendre "▸ un-nom-de"
    if tmux capture-pane -p -t "$SESSION" | grep -E "▸ un-nom-de" | grep -qE "[^ ]—"; then
      echo "!!! ÉCHEC : nom collé à la colonne Git"; ecran "état"; exit 1
    fi
    ecran "colonnes 1. Dev ${taille/ /×}"
    touches ,;  attendre "Exclusions des scans"
    attendre "Explorateur)"
    ecran "colonnes 2. Réglages ${taille/ /×}"
    arreter_jdd
    echo "----- colonnes ${taille/ /×} : OK"
  done
}

# --- Scénario : textes (AUDIT C-9, D-3)
# L'accueil des Doublons annonce le seuil des dossiers, replié sans rien couper ;
# le compteur de l'Aide commence à la ligne 1.
scenario_textes() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 7;  attendre "10 Mo et plus"
    attendre "[Images similaires]"
    ecran "textes 1. Doublons ${taille/ /×}"
    touches ?;  attendre "Navigation"
    if [ "$taille" != "200 50" ]; then attendre " lignes 1–"; fi
    ecran "textes 2. Aide ${taille/ /×}"
    arreter_jdd
    echo "----- textes ${taille/ /×} : OK"
  done
}

# --- Scénario : marges des fenêtres (AUDIT C-5, C-6, C-7, C-11)
# L'avertissement du panier, replié, garde sa marge ; une colonne vide borde la
# fenêtre ; l'aide ne touche pas le cadre.
scenario_marges() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches Home; touches Space; touches p; attendre "⚠ La corbeille"
    ligne=$(tmux capture-pane -p -t "$SESSION" | grep -A1 "⚠ La corbeille" | tail -1)
    case "$ligne" in
      *"│ │ "[!\ ]*|*"│ "[!\ │]*) ;;
      *) echo "!!! ÉCHEC : suite de l'avertissement sans marge : $ligne"; ecran "état"; exit 1 ;;
    esac
    tmux capture-pane -p -t "$SESSION" | grep "┌ Panier" | grep -qE "[^ ]┌ Panier" \
      && { echo "!!! ÉCHEC : rien ne sépare la fenêtre de ce qui est dessous"; ecran "état"; exit 1; }
    ecran "marges 1. panier ${taille/ /×}"
    touches Escape; touches ?; attendre "│ Navigation"
    ecran "marges 2. aide ${taille/ /×}"
    arreter_jdd
    echo "----- marges ${taille/ /×} : OK"
  done
}

# --- Scénario : comptes (AUDIT C-4, C-8)
# Un dossier qui ne contient qu'un lien et un tube nommé : pas de « (2 petits
# fichiers) ». Doublons puis images cherchés : le résumé dit encore
# « récupérables » quand la place le permet.
scenario_comptes() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    "$F" "$H"
    mkdir -p "$H/speciaux"; ln -s ../photos "$H/speciaux/lien"; mkfifo "$H/speciaux/tube"
    head -c 2097152 /dev/urandom > "$H/photos/copie-a.bin"; cp "$H/photos/copie-a.bin" "$H/archives/copie-b.bin"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 1; touches End
    for _ in $(seq 1 30); do   # remonter jusqu'à « speciaux » (titre de la fiche)
      tmux capture-pane -p -t "$SESSION" | grep -q "││ speciaux " && break; touches Up
    done
    attendre "Dossier de 0 fichier"
    touches Enter; attendre "› speciaux"
    tmux capture-pane -p -t "$SESSION" | grep -q "petits fichiers)" \
      && { echo "!!! ÉCHEC : lien et tube comptés comme petits fichiers"; ecran "état"; exit 1; }
    ecran "comptes 1. lien et tube ${taille/ /×}"
    touches 7;  touches Enter; attendre "Relancer"
    touches i;  attendre "Images similaires (1)"
    if [ "$taille" != "80 24" ]; then attendre "récupérables"; fi
    ecran "comptes 2. résumé des doublons ${taille/ /×}"
    arreter_jdd
    echo "----- comptes ${taille/ /×} : OK"
  done
}

# --- Scénario : grands écrans (AUDIT C-10, couleurs de la Treemap)
# Le panier vide reste une petite fenêtre ; dans la Treemap, le node_modules
# d'un projet porte le symbole et le libellé de son risque.
scenario_grands_ecrans() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    P="$H/Projets/site"; mkdir -p "$P/node_modules/lib" "$P/src"; echo '{}' > "$P/package.json"
    head -c 2097152 /dev/zero > "$P/node_modules/lib/index.js"
    head -c 1048576 /dev/zero > "$P/src/app.js"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches p;  attendre "Dans chaque onglet"
    hauteur=$(tmux capture-pane -p -t "$SESSION" | awk '/┌ Panier/{d=NR} d && /└─*┘/ && !f{f=NR} END{print f-d+1}')
    [ "$hauteur" -le 12 ] || { echo "!!! ÉCHEC : panier vide de $hauteur lignes"; ecran "état"; exit 1; }
    ecran "grands écrans 1. panier vide ${taille/ /×}"
    touches Escape; touches 1; touches Home
    for nom in Projets site; do
      for _ in $(seq 1 30); do
        tmux capture-pane -p -t "$SESSION" | grep -q "││ $nom " && break; touches Down
      done
      touches Enter
    done
    touches 2;  attendre "node_modules/"
    touches Home; attendre "node_modules · 2,0 Mo"
    attendre "● régén."
    ecran "grands écrans 2. Treemap ${taille/ /×}"
    # C-12 : à 200 colonnes, la barre de la plus grosse ligne de l'Explorateur
    # s'étend dans la place libre au lieu de laisser un vide à droite.
    touches 1; touches BSpace; touches BSpace; touches Home
    if [ "$taille" = "200 50" ]; then
      tmux capture-pane -p -t "$SESSION" | grep -qE "█{30}" \
        || { echo "!!! ÉCHEC : barre de proportion pas élargie"; ecran "état"; exit 1; }
    fi
    ecran "grands écrans 3. Explorateur ${taille/ /×}"
    arreter_jdd
    echo "----- grands écrans ${taille/ /×} : OK"
  done
}

# --- Scénario : Treemap détaillée et couleur par contenu (E2-2)
# En mode détaillé, un grand bloc montre son contenu ; m passe à la couleur
# par contenu (légende, ligne du bas) ; un clic sur un sous-bloc entre dans
# son dossier et le choisit.
scenario_treemap_detaillee() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/Videos/2024" "$H/Videos/2023" "$H/Documents/factures"
    head -c 3145728 /dev/zero > "$H/Videos/2024/vacances.mkv"
    head -c 2097152 /dev/zero > "$H/Videos/2023/anniversaire.mp4"
    head -c 1048576 /dev/zero > "$H/Documents/factures/releve.pdf"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 2;  attendre "Videos/"
    touches d;  attendre "2024/"
    ecran "treemap 1. détaillée ${taille/ /×}"
    touches m;  attendre "par contenu"
    attendre "■ "
    # Le violet des médias (vraies couleurs) colore le bloc des vidéos.
    tmux capture-pane -e -p -t "$SESSION" | grep -qF $'\e[48;2;123;77;186m' \
      || { echo "!!! ÉCHEC : pas de bloc coloré comme des médias"; ecran "état"; exit 1; }
    ecran "treemap 2. couleur par contenu ${taille/ /×}"
    clic_texte "2024/"
    attendre "› Videos"
    attendre "2024 · 3,0 Mo"
    ecran "treemap 3. clic sur un sous-bloc ${taille/ /×}"
    arreter_jdd
    echo "----- treemap détaillée ${taille/ /×} : OK"
  done
}

# --- Scénario : la corbeille depuis tous les onglets (AUDIT D-4)
# c ouvre la corbeille dans chaque onglet ; dans la Treemap, m change la
# couleur ; « c corbeille » est dans la barre du bas quand il y a la place.
scenario_corbeille_partout() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$T/donnees/Trash/files" "$T/donnees/Trash/info"
    echo "vieux" > "$T/donnees/Trash/files/vieille-note.txt"
    printf '[Trash Info]\nPath=%s\nDeletionDate=2026-11-02T10:15:00\n' "$H/vieille-note.txt" \
      > "$T/donnees/Trash/info/vieille-note.txt.trashinfo"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    for onglet in 1 2 3 4 5 6 7 8 9; do
      touches "$onglet"; touches c; attendre "~/vieille-note.txt"
      touches Escape
    done
    ecran "corbeille 1. ouverte depuis l'onglet 9 puis fermée ${taille/ /×}"
    touches 3; touches c; attendre "~/vieille-note.txt"
    ecran "corbeille 2. depuis Gros fichiers ${taille/ /×}"
    touches Escape
    touches 2; touches m; attendre "par contenu"
    ecran "corbeille 3. m dans la Treemap ${taille/ /×}"
    # Peu de touches dans Caches : la corbeille y tient dès 120 colonnes
    # (dans la Treemap, elle s'efface la première pour laisser la place).
    touches 4; attendre "r scan"
    if [ "$taille" != "80 24" ]; then
      tmux capture-pane -p -t "$SESSION" | tail -1 | grep -qF "c corbeille" \
        || { echo "!!! ÉCHEC : « c corbeille » absent de la barre du bas"; ecran "état"; exit 1; }
    fi
    ecran "corbeille 4. barre du bas de Caches ${taille/ /×}"
    arreter_jdd
    echo "----- corbeille partout ${taille/ /×} : OK"
  done
}

# --- Scénario : vider une arborescence très profonde (AUDIT P-21)
# 1500 dossiers imbriqués dans la corbeille, jdd lancé sous la limite
# courante de 1024 fichiers ouverts (défaut de systemd) : jdd relève sa
# limite au lancement et vide tout.
scenario_vidage_profond() {
  local vrai_j="$J"
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$T/donnees/Trash/files" "$T/donnees/Trash/info" "$T/bin"
    python3 -I -c '
import os, sys
fd = os.open(sys.argv[1], os.O_RDONLY)
os.mkdir("profond", dir_fd=fd)
for i in range(1500):
    n = os.open("profond" if i == 0 else "d", os.O_RDONLY, dir_fd=fd); os.close(fd); fd = n
    os.mkdir("d", dir_fd=fd)
f = os.open("f", os.O_WRONLY | os.O_CREAT, 0o600, dir_fd=fd); os.write(f, b"x")' "$T/donnees/Trash/files"
    printf '[Trash Info]\nPath=%s\nDeletionDate=2026-11-02T10:15:00\n' "$H/profond" \
      > "$T/donnees/Trash/info/profond.trashinfo"
    printf '#!/bin/sh\nulimit -Sn 1024 || exit 1\nulimit -Sn > "%s"\nexec "%s" "$@"\n' "$T/limite" "$vrai_j" > "$T/bin/jdd-1024"
    chmod +x "$T/bin/jdd-1024"
    J="$T/bin/jdd-1024"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    [ "$(cat "$T/limite" 2>/dev/null)" = 1024 ] \
      || { echo "!!! ÉCHEC ($taille) : jdd pas lancé sous la limite de 1024"; exit 1; }
    touches c;      attendre "~/profond"
    touches v;      attendre "Vider la corbeille : 1 élément"
    touches Tab Enter
    for _ in $(seq 150); do [ -e "$T/donnees/Trash/files/profond" ] || break; sleep 0.2; done
    [ -e "$T/donnees/Trash/files/profond" ] \
      && { echo "!!! ÉCHEC ($taille) : profond toujours dans la corbeille"; ecran "état"; exit 1; }
    ecran "vidage profond 1. corbeille vidée ${taille/ /×}"
    tmux capture-pane -p -t "$SESSION" | grep -q "trop profondément" \
      && { echo "!!! ÉCHEC ($taille) : jdd n'a pas relevé sa limite"; ecran "état"; exit 1; }
    J="$vrai_j"
    arreter_jdd
    echo "----- vidage profond ${taille/ /×} : OK"
  done
}

# --- Scénario : dossiers ignorés par git dans un projet jamais poussé (AUDIT D-1)
# target/ (ignoré) part avec un avertissement ; src/ (le code) est refusé ; le
# panier garde « ⚠ » sur la ligne ; la fiche Dev dit ce qui peut partir.
scenario_git_ignores() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/appli/src" "$H/appli/target/debug"
    printf '[package]\nname = "appli"\n' > "$H/appli/Cargo.toml"
    printf 'target/\n' > "$H/appli/.gitignore"
    head -c 1572864 /dev/zero > "$H/appli/src/donnees.bin"
    head -c 3145728 /dev/zero > "$H/appli/target/debug/appli"
    git -C "$H/appli" init -q -b main && git -C "$H/appli" add . \
      && git -C "$H/appli" -c user.name=ana -c user.email=ana@exemple.invalid \
         -c commit.gpgsign=false commit -q -m premier
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;     attendre "Scan terminé"
    touches Home;  touches Enter;   attendre "▸ target"
    touches Home;  touches Space;   attendre "ajouté au panier"
    touches M;     attendre "⚠ Ignoré par git"
    ecran "git 1. target au panier ${taille/ /×}"
    touches Escape
    touches Down;  touches Space;   attendre "ne peut pas aller"
    ecran "git 2. src refusé ${taille/ /×}"
    touches p;     attendre "target : Ignoré par git"
    tmux capture-pane -p -t "$SESSION" | grep -F "appli/target" | grep -qF "⚠" \
      || { echo "!!! ÉCHEC ($taille) : ligne du panier sans ⚠"; ecran "état"; exit 1; }
    ecran "git 3. panier ${taille/ /×}"
    touches Escape
    touches 5;     attendre "appli"
    attendre "Espace : au panier,"
    # Replié dans la fiche : à 80×24, la suite est sous le bord.
    [ "$taille" = "80 24" ] || attendre "ignorés par git"
    ecran "git 4. fiche Dev ${taille/ /×}"
    arreter_jdd
    echo "----- git panier ${taille/ /×} : OK"
  done
}

# --- Scénario : petits fichiers en double (AUDIT D-2)
# f prévient de la durée ([Lancer] choisi) ; la relecture trouve les trois
# exemplaires d'une facture de 300 Ko (pas celui du dossier caché) ; la fiche
# de la section dit ce qui n'a pas été relu ; Espace met les deux copies au
# panier, l'exemplaire ★ reste.
scenario_petits_doublons() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/Documents" "$H/Téléchargements" "$H/Bureau" "$H/.cache/lecteur"
    head -c 307200 /dev/urandom > "$H/Documents/facture-mars.pdf"
    cp "$H/Documents/facture-mars.pdf" "$H/Téléchargements/facture-mars.pdf"
    cp "$H/Documents/facture-mars.pdf" "$H/Bureau/facture-mars (copie).pdf"
    cp "$H/Documents/facture-mars.pdf" "$H/.cache/lecteur/facture-mars.pdf"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;      attendre "Scan terminé"
    touches 7;      attendre "Petits fichiers en double (f)"
    touches f;      attendre "plusieurs minutes"
    inverse_sur "[Lancer]" || { echo "!!! ÉCHEC ($taille) : [Lancer] n'est pas choisi"; ecran "état"; exit 1; }
    inverse_sur "[Annuler]" && { echo "!!! ÉCHEC ($taille) : [Annuler] en inverse"; ecran "état"; exit 1; }
    ecran "petits 1. fenêtre ${taille/ /×}"
    touches Enter;  attendre "Petits fichiers en double (1)"
    attendre "Dossiers non relus"
    ecran "petits 2. section et fiche ${taille/ /×}"
    touches Down;   touches Space;   attendre "Panier : 600,0 Ko (2)"
    ecran "petits 3. copies au panier ${taille/ /×}"
    touches Right;  attendre "★"
    tmux capture-pane -p -t "$SESSION" | grep -F "★" | grep -qF "Documents/facture-mars.pdf" \
      || { echo "!!! ÉCHEC ($taille) : l'exemplaire gardé n'est pas celui de Documents"; ecran "état"; exit 1; }
    ecran "petits 4. groupe déplié ${taille/ /×}"
    arreter_jdd
    echo "----- petits fichiers ${taille/ /×} : OK"
  done
}

# --- Scénario : fichiers abîmés, erreurs en français (AUDIT L3-2, L3-4, L3-5)
# Chaque panne dit sa cause en français et quoi faire, sans texte anglais.
scenario_fichiers_abimes() {
  preparer
  D="$T/donnees/j-disk-doctor"; mkdir -p "$D"
  echo "pas une base" > "$D/index.sqlite"
  lancer_jdd 200 30
  attendre "un nouveau scan (r) le remplace";  ecran "abîmés 1. index abîmé";  pas_d_anglais "index"
  touches r;  attendre "Scan terminé"
  echo "pas une base" > "$D/journal.sqlite"
  touches 8;  attendre "jdd n'y touche pas";  ecran "abîmés 2. journal abîmé";  pas_d_anglais "journal"
  arreter_jdd
  preparer
  mkdir -p "$T/config/j-disk-doctor/regles"
  printf '[[regle]]\nid = "x"\n' > "$T/config/j-disk-doctor/regles/mes.toml"
  lancer_jdd 200 30
  attendre "ligne 1 : champ « nom » manquant";  ecran "abîmés 3. règle incomplète";  pas_d_anglais "règle"
  arreter_jdd
  preparer
  chmod 500 "$T/donnees"
  lancer_jdd 200 30
  touches r;  attendre "droits insuffisants";  ecran "abîmés 4. dossier de données non modifiable";  pas_d_anglais "droits"
  arreter_jdd
  chmod 700 "$T/donnees"
  echo "----- fichiers abîmés : OK"
}

# --- Scénario : messages visibles et lisibles en entier (AUDIT L3-1, L3-3)
# Un refus posé pendant que le panier est ouvert se voit dans la barre du
# bas ; M l'ouvre en entier, Échap rend le panier ; un clic sur un message
# coupé l'ouvre aussi.
scenario_messages() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    echo "pas une base" > "$T/donnees/j-disk-doctor/journal.sqlite"
    touches 3;  touches Space;  touches p;  attendre "Exécuter…"
    touches Enter;  touches Tab;  touches Enter;  sleep 0.5
    bas=$(tmux capture-pane -p -t "$SESSION" | tail -1)
    echo "$bas" | grep -qE "Journal inaccessible|M message| M" \
      || { echo "!!! ÉCHEC : refus invisible sous le panier ($taille) : $bas"; exit 1; }
    ecran "messages $taille 1. refus visible sous le panier"
    touches M;  attendre "renommez-le";  ecran "messages $taille 2. M : le message en entier"
    touches Escape;  attendre "Exécuter…"
    touches Escape
    if tmux capture-pane -p -t "$SESSION" | tail -1 | grep -q "lire en entier"; then
      clic_texte "lire en entier";  attendre "renommez-le";  ecran "messages $taille 3. clic sur le message coupé"
      touches Escape
    fi
    arreter_jdd
    echo "----- messages $taille : OK"
  done
}

# --- Scénario : compte rendu d'un échec (AUDIT L3-6)
# Le dossier devient non modifiable entre le panier et l'exécution : le
# compte rendu nomme le dossier, sans proposer « libérer » ni de rescan.
scenario_compte_rendu() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    touches 3;  touches Space;  attendre "Panier :"
    chmod 555 "$H/archives/2019"
    touches p;  touches Enter;  touches Tab;  touches Enter
    attendre "n'est pas modifiable";  ecran "compte rendu $taille"
    ! tmux capture-pane -p -t "$SESSION" | grep -qE "ibérer|rescannés" \
      || { echo "!!! ÉCHEC ($taille) : « libérer » ou rescan proposé alors que rien n'est parti"; exit 1; }
    chmod 755 "$H/archives/2019"
    arreter_jdd
    echo "----- compte rendu $taille : OK"
  done
}

# --- Scénario : sans terminal, ligne de commande en français (AUDIT L3-7, L3-8)
scenario_ligne_de_commande() {
  preparer
  # `setsid` : jdd sans terminal du tout, comme une tâche planifiée.
  sortie=$(env_jdd setsid -w "$J" < /dev/null 2>&1) && code=0 || code=$?
  echo "----- sans terminal (code $code) : $sortie"
  [ "$code" = 1 ] && echo "$sortie" | grep -q "^Erreur : aucun terminal.*jdd scan" \
    || { echo "!!! ÉCHEC : lancement sans terminal mal expliqué"; exit 1; }
  sortie=$(env_jdd "$J" scan --vite 2>&1) && code=0 || code=$?
  echo "----- option inconnue (code $code) : $sortie"
  [ "$code" = 2 ] && echo "$sortie" | grep -q "^Erreur : argument inconnu : --vite" \
    || { echo "!!! ÉCHEC : option inconnue mal expliquée"; exit 1; }
  sortie=$(env_jdd "$J" scan "$T/absent" 2>&1) && code=0 || code=$?
  echo "----- dossier absent (code $code) : $sortie"
  [ "$code" = 1 ] && echo "$sortie" | grep -q "^Erreur : .*introuvable" && ! echo "$sortie" | grep -qE "Caused by|os error" \
    || { echo "!!! ÉCHEC : dossier absent mal expliqué"; exit 1; }
  # Dans un vrai terminal, mais la sortie redirigée vers un fichier.
  tmux new-session -d -s "$SESSION" -x 100 -y 20 \
    env -i HOME="$H" PATH=/usr/bin:/bin TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 XDG_CONFIG_HOME="$T/config" \
    XDG_DATA_HOME="$T/donnees" sh -c '"$0" > "$1"; echo "code=$?"; exec sleep 600' "$J" "$T/sortie.txt"
  attendre "code=1";  ecran "sortie redirigée"
  attendre "la sortie n'est pas un terminal"
  tmux kill-session -t "$SESSION"
  echo "----- sans terminal, ligne de commande : OK"
}

# --- Scénario : phrase de passe de jdd snapshot --secrets (E8-4, D-16)
# Dans un vrai terminal : la phrase ne s'affiche pas, une phrase trop courte
# ou deux saisies différentes sont redemandées, Ctrl+C abandonne sans rien
# écrire ; le clavier est rendu dans son état (écho, mode ligne) dans tous
# les cas. L'archive écrite contient secrets.age et aucun secret en clair.
# PATH réduit à stty et sleep : l'inventaire n'interroge ni docker, ni git, ni
# dconf de la machine qui fait l'essai (rien d'elle à l'écran ni dans les traces).
snapshot_dans_un_shell() { # largeur hauteur
  # Un faux système vide (JDD_RACINE_SYSTEME) : rien du vrai /etc ni des
  # vrais paquets à l'écran.
  mkdir -p "$T/bin" "$T/systeme-vide"
  ln -sf "$(command -v stty)" "$T/bin/stty"; ln -sf "$(command -v sleep)" "$T/bin/sleep"
  tmux new-session -d -s "$SESSION" -x "$1" -y "$2" \
    env -i HOME="$H" PATH="$T/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
    XDG_CONFIG_HOME="$H/.config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" JDD_RACINE_SYSTEME="$T/systeme-vide" \
    /bin/sh -c 'cd "$2" && "$0" snapshot --secrets -o essai.tar.gz; echo "code=$?"; stty -a > "$1"; echo JDD-FINI; exec sleep 600' \
    "$J" "$T/stty.txt" "$T/sortie"
  attendre "Phrase de passe (rien ne s'affiche)"
}
clavier_rendu() { # $1 : nom de l'étape
  attendre "JDD-FINI"
  grep -qE '(^| )icanon' "$T/stty.txt" && grep -qE '(^| )echo( |$)' "$T/stty.txt" && grep -qE '(^| )isig' "$T/stty.txt" \
    || { echo "!!! ÉCHEC ($1) : clavier pas rendu (écho, mode ligne, signaux)"; cat "$T/stty.txt"; exit 1; }
}
scenario_snapshot_secrets() {
  preparer
  mkdir -p "$H/.ssh" "$H/.config" "$T/sortie"
  echo "CLE-FACTICE-XYZ" > "$H/.ssh/id_ed25519"; chmod 700 "$H/.ssh"; chmod 600 "$H/.ssh/id_ed25519"
  echo "alias ll='ls -l'" > "$H/.bashrc"
  local phrase="cheval agrafe pile" taille
  for taille in "80 24" "120 32" "200 50"; do
    rm -f "$T/sortie"/*
    snapshot_dans_un_shell $taille
    ecran "secrets $taille : demande de la phrase"
    envoyer "court" 300; touches Enter; attendre "Trop courte : au moins 8"
    envoyer "$phrase" 300; touches Enter; attendre "Encore une fois"
    envoyer "autre phrase !" 300; touches Enter; attendre "Les deux saisies diffèrent"
    envoyer "$phrase" 300; touches Enter; attendre "Encore une fois"
    envoyer "$phrase" 300; touches Enter
    attendre "Snapshot écrit" 60; clavier_rendu "secrets écrits $taille"
    ecran "secrets $taille : archive écrite"
    attendre "secret chiffré dans secrets.age"
    if tmux capture-pane -p -S - -t "$SESSION" | grep -qE "agrafe|court$|autre phrase"; then
      echo "!!! ÉCHEC : la phrase de passe s'est affichée"; exit 1
    fi
    tar -tzf "$T/sortie/essai.tar.gz" | grep -qx "secrets.age" \
      || { echo "!!! ÉCHEC : pas de secrets.age dans l'archive"; exit 1; }
    if tar -xzOf "$T/sortie/essai.tar.gz" --exclude secrets.age | grep -q "CLE-FACTICE"; then
      echo "!!! ÉCHEC : la clé est en clair dans l'archive"; exit 1
    fi
    tmux kill-session -t "$SESSION"
  done
  # Ctrl+C pendant la saisie : rien n'est écrit, le clavier est rendu.
  rm -f "$T/sortie"/*
  snapshot_dans_un_shell 80 24
  envoyer "cheval" 300; touches C-c
  attendre "Phrase de passe abandonnée : rien n'a été écrit."; attendre "code=1"
  clavier_rendu "Ctrl+C"; ecran "secrets : Ctrl+C"
  [ -z "$(ls -A "$T/sortie")" ] || { echo "!!! ÉCHEC : un fichier a été écrit après Ctrl+C"; ls -la "$T/sortie"; exit 1; }
  tmux kill-session -t "$SESSION"
  echo "----- jdd snapshot --secrets : OK"
}

# --- Scénario : plan et script de restauration (E8-5, E8-6, D-17)
# Une archive faite à la main (noms inventés : rien de la machine ne
# s'affiche) : un .bashrc et un dépôt git, cloné depuis un dépôt nu local.
# jdd restore montre le plan aux trois tailles ; le script écrit est lancé
# dans un vrai terminal : « o » pose le .bashrc (l'ancien à la corbeille),
# « q » arrête ; relancé, le .bashrc est identique et le dépôt est cloné.
archive_factice() {
  git init -q --bare "$T/depot.git"
  git clone -q "file://$T/depot.git" "$T/travail" 2>/dev/null
  git -C "$T/travail" -c user.name=Test -c user.email=test@example.invalid commit -q --allow-empty -m debut
  git -C "$T/travail" push -q origin HEAD 2>/dev/null
  mkdir -p "$T/archive/configs/home"
  echo "alias ll='ls -l'  # snapshot" > "$T/archive/configs/home/.bashrc"
  cat > "$T/archive/manifeste.toml" <<EOF
format = 1
cree = 1800000000
machine = "portable-a"

[systeme]
id = "debian"
nom = "Debian 12 (essai)"
architecture = "$(uname -m)"

[[fichiers]]
archive = "configs/home/.bashrc"
vers = "~/.bashrc"
genre = "fichier"
droits = "0644"
taille = 30

[[depots_git]]
chemin = "~/projets/projet-a"
distant = "file://$T/depot.git"
EOF
  tar -C "$T/archive" -czf "$T/snap.tar.gz" manifeste.toml configs
}
restauration_dans_un_shell() { # largeur hauteur commande
  tmux new-session -d -s "$SESSION" -x "$1" -y "$2" \
    env -i HOME="$H" PATH="/usr/bin:/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" XDG_CACHE_HOME="$T/cache" \
    /bin/sh -c 'cd "$1" && eval "$2"; echo "code=$?"; echo JDD-FINI; exec sleep 600' sh "$T" "$3"
}
scenario_restauration_plan() {
  preparer
  archive_factice
  echo "ancien" > "$H/.bashrc"
  local taille
  for taille in "80 24" "120 32" "200 50"; do
    restauration_dans_un_shell $taille "\"$J\" restore snap.tar.gz --plan"
    attendre "JDD-FINI"; ecran "restore $taille : plan"
    attendre "1. Fichiers de configuration (rien n'est écrasé)"
    attendre "2. Dépôts git (un dossier déjà là est laissé)"
    attendre "Rien n'a été lancé."
    tmux kill-session -t "$SESSION"
  done
  sortie=$(env_jdd "$J" restore "$T/snap.tar.gz" --script "$T/r.sh" 2>&1) \
    || { echo "!!! ÉCHEC : --script : $sortie"; exit 1; }
  echo "$sortie" | grep -q "Script écrit : .*r.sh (2 étapes)" || { echo "!!! ÉCHEC : $sortie"; exit 1; }
  sortie=$(env_jdd "$J" restore "$T/snap.tar.gz" --script "$T/r.sh" 2>&1) && { echo "!!! ÉCHEC : script remplacé"; exit 1; }
  echo "$sortie" | grep -q "existe déjà : il n'est pas remplacé" || { echo "!!! ÉCHEC : $sortie"; exit 1; }
  # Première fois : « o » pour les fichiers, « q » avant le dépôt.
  restauration_dans_un_shell 80 24 "sh r.sh"
  attendre "Étape 1/2 · Fichiers de configuration"; attendre "[q]uitter :"
  envoyer "o" 200; touches Enter
  attendre "posés : 1, déjà identiques : 0, anciens à la corbeille : 1"
  attendre "Étape 2/2 · Dépôts git"
  envoyer "q" 200; touches Enter
  attendre "Arrêté. Étapes faites : 1, sautées : 0."; ecran "script : arrêté avant le dépôt"
  tmux kill-session -t "$SESSION"
  grep -q "# snapshot" "$H/.bashrc" || { echo "!!! ÉCHEC : .bashrc pas posé"; exit 1; }
  [ "$(cat "$T/donnees/Trash/files/.bashrc")" = ancien ] || { echo "!!! ÉCHEC : ancien .bashrc pas à la corbeille"; exit 1; }
  grep -q "^Path=$H/.bashrc$" "$T/donnees/Trash/info/.bashrc.trashinfo" || { echo "!!! ÉCHEC : .trashinfo"; exit 1; }
  # Deuxième fois, « t » : le .bashrc est identique, le dépôt est cloné.
  restauration_dans_un_shell 120 32 "sh r.sh"
  attendre "[q]uitter :"
  envoyer "t" 200; touches Enter
  attendre "Restauration finie. Étapes faites : 2, sautées : 0." 30
  attendre "posés : 0, déjà identiques : 1, anciens à la corbeille : 0"
  ecran "script : relancé, tout"
  tmux kill-session -t "$SESSION"
  [ "$(git -C "$H/projets/projet-a" log --oneline | wc -l)" = 1 ] || { echo "!!! ÉCHEC : dépôt pas cloné"; exit 1; }
  # Une autre archive à la place : le script refuse.
  echo x >> "$T/snap.tar.gz"
  restauration_dans_un_shell 80 24 "sh r.sh"
  attendre "Ce n'est pas l'archive pour laquelle ce script a été écrit"; attendre "code=1"
  tmux kill-session -t "$SESSION"
  echo "----- jdd restore : OK"
}

# --- Scénario : restauration par jdd lui-même (E8-7, D-17)
# La même archive : « o » pose le .bashrc (l'ancien à la corbeille de jdd,
# au journal), « q » arrête avant le dépôt ; relancé, la reprise saute les
# fichiers, « t » clone le dépôt. Sans terminal : rien n'est lancé. Le
# journal montre ensuite la ligne « snapshot » et la mise à la corbeille.
scenario_restauration_execution() {
  preparer
  archive_factice
  echo "ancien" > "$H/.bashrc"
  sortie=$(env_jdd "$J" restore "$T/snap.tar.gz" < /dev/null 2>&1) && { echo "!!! ÉCHEC : lancé sans terminal"; exit 1; }
  echo "$sortie" | grep -q "pas de terminal pour poser les questions : rien n'a été lancé" \
    || { echo "!!! ÉCHEC : $sortie"; exit 1; }
  restauration_dans_un_shell 80 24 "\"$J\" restore snap.tar.gz"
  attendre "Étape 1/2 · Fichiers de configuration"; attendre "[q]uitter :"
  envoyer "o" 200; touches Enter
  attendre "posés : 1, déjà identiques : 0, anciens à la corbeille : 1"
  attendre "Étape 2/2 · Dépôts git"
  envoyer "q" 200; touches Enter
  attendre "Arrêté. Étapes faites : 1, sautées : 0."; attendre "code=1"
  ecran "jdd restore : arrêté avant le dépôt"
  tmux kill-session -t "$SESSION"
  grep -q "# snapshot" "$H/.bashrc" || { echo "!!! ÉCHEC : .bashrc pas posé"; exit 1; }
  [ "$(cat "$T/donnees/Trash/files/.bashrc")" = ancien ] || { echo "!!! ÉCHEC : ancien .bashrc pas à la corbeille"; exit 1; }
  ls "$T/donnees/j-disk-doctor/restaurations/"*.toml > /dev/null || { echo "!!! ÉCHEC : reprise pas notée"; exit 1; }
  # Relancé : la reprise saute les fichiers, « t » clone le dépôt.
  restauration_dans_un_shell 120 32 "\"$J\" restore snap.tar.gz"
  attendre "Reprise : 1 étape sur 2 déjà faite lors d'un lancement précédent"
  attendre "Étape 1/2 · Fichiers de configuration (rien n'est écrasé) : déjà faite le"
  attendre "[q]uitter :"
  envoyer "t" 200; touches Enter
  attendre "Restauration finie. Étapes faites : 1, sautées : 0." 30
  attendre "Déjà faite avant : 1."; attendre "code=0"
  ecran "jdd restore : reprise"
  tmux kill-session -t "$SESSION"
  [ "$(git -C "$H/projets/projet-a" log --oneline | wc -l)" = 1 ] || { echo "!!! ÉCHEC : dépôt pas cloné"; exit 1; }
  # Reprise oubliée, à 200×50 : le .bashrc est identique, le dossier du
  # dépôt déjà là est laissé.
  rm -f "$T/donnees/j-disk-doctor/restaurations/"*.toml
  restauration_dans_un_shell 200 50 "\"$J\" restore snap.tar.gz"
  attendre "[q]uitter :"
  envoyer "t" 200; touches Enter
  attendre "Restauration finie. Étapes faites : 2, sautées : 0." 30
  attendre "posés : 0, déjà identiques : 1, anciens à la corbeille : 0"
  attendre "Déjà là, laissé : ~/projets/projet-a"
  ecran "jdd restore 200 50 : tout déjà là"
  tmux kill-session -t "$SESSION"
  # Le journal, dans l'interface : la mise à la corbeille et les étapes.
  lancer_jdd 120 32
  touches 8
  attendre "snapshot"; attendre "corbeille"
  ecran "journal : restauration"
  arreter_jdd
  echo "----- jdd restore (exécution) : OK"
}

# --- Scénario : /etc dans le snapshot (fin de E8-2, D-16)
# Un faux système (JDD_RACINE_SYSTEME) : une base dpkg dont un fichier de
# /etc est modifié, un dépôt ajouté, un fstab modifié, un fichier hors
# paquets. --list aux trois tailles ; l'archive contient configs/etc/ sans
# le fstab ; jdd restore dépose les fichiers dans ~/etc-de-portable-a/,
# jamais dans /etc.
systeme_factice() {
  local s="$T/systeme" origine
  mkdir -p "$s/etc/apt/sources.list.d" "$s/var/lib/dpkg/info"
  origine=$(printf 'origine\n' | md5sum | cut -d' ' -f1)
  printf 'Package: paquet-a\nStatus: install ok installed\nVersion: 1\nConffiles:\n /etc/appli-a.conf %s\n /etc/fstab %s\n\n' \
    "$origine" "$origine" > "$s/var/lib/dpkg/status"
  printf '/etc/appli-a.conf\n/etc/fstab\n' > "$s/var/lib/dpkg/info/paquet-a.list"
  : > "$s/var/lib/dpkg/info/paquet-a.md5sums"
  echo "reglage = modifie" > "$s/etc/appli-a.conf"
  echo "UUID=inventee / ext4 defaults 0 1" > "$s/etc/fstab"
  echo "deb https://depot-a.example stable main" > "$s/etc/apt/sources.list.d/depot-a.list"
  echo "fabrique" > "$s/etc/genere.cache"
  printf 'ID=debian\nPRETTY_NAME="Debian (essai)"\n' > "$s/etc/os-release"
  echo "portable-a" > "$s/etc/hostname"
}
scenario_snapshot_etc() {
  preparer
  systeme_factice
  # Un PATH vide : ni docker ni autre vrai programme (rien de la machine).
  mkdir -p "$T/sortie" "$T/vide"
  local taille
  for taille in "80 24" "120 32" "200 50"; do
    restauration_dans_un_shell $taille "PATH=\"$T/vide\" JDD_RACINE_SYSTEME=\"$T/systeme\" \"$J\" snapshot --list"
    attendre "JDD-FINI" 60; ecran "snapshot --list $taille : /etc"
    attendre "Dépôts de paquets ajoutés : /etc/apt/sources.list.d/depot-a.list"
    attendre "Fichiers de /etc modifiés : /etc/appli-a.conf"
    attendre "2 autres fichiers hors paquets, non suivis"
    if tmux capture-pane -p -S - -t "$SESSION" | grep -q fstab; then
      echo "!!! ÉCHEC : le fstab est cité"; exit 1
    fi
    tmux kill-session -t "$SESSION"
  done
  sortie=$(cd "$T/sortie" && env_jdd JDD_RACINE_SYSTEME="$T/systeme" PATH="$T/vide" "$J" snapshot -o snap.tar.gz 2>&1) \
    || { echo "!!! ÉCHEC : snapshot : $sortie"; exit 1; }
  tar -tzf "$T/sortie/snap.tar.gz" | grep -qx "configs/etc/appli-a.conf" || { echo "!!! ÉCHEC : configs/etc absent"; exit 1; }
  if tar -tzf "$T/sortie/snap.tar.gz" | grep -q "fstab"; then echo "!!! ÉCHEC : fstab dans l'archive"; exit 1; fi
  restauration_dans_un_shell 120 32 "\"$J\" restore sortie/snap.tar.gz --plan"
  attendre "JDD-FINI" 30; ecran "restore --plan : /etc à part"
  attendre "Fichiers de /etc, déposés à part (rien n'est écrit dans /etc)"
  attendre "diff -ru ~/etc-de-portable-a /etc"
  tmux kill-session -t "$SESSION"
  # Réponses une à une : « n » aux paquets (rien d'installé sur la vraie
  # machine), « o » à /etc.
  restauration_dans_un_shell 80 24 "\"$J\" restore sortie/snap.tar.gz"
  attendre "Étape 1/2 · Paquets de la distribution" 30; attendre "[q]uitter :"
  envoyer "n" 200; touches Enter
  attendre "Étape 2/2 · Fichiers de /etc, déposés à part"
  envoyer "o" 200; touches Enter
  attendre "posés : 2, déjà identiques : 0, anciens à la corbeille : 0"
  attendre "code=0" 30; ecran "jdd restore : /etc à part"
  tmux kill-session -t "$SESSION"
  [ "$(cat "$H/etc-de-portable-a/appli-a.conf")" = "reglage = modifie" ] || { echo "!!! ÉCHEC : appli-a.conf pas déposé"; exit 1; }
  [ -f "$H/etc-de-portable-a/apt/sources.list.d/depot-a.list" ] || { echo "!!! ÉCHEC : dépôt pas déposé"; exit 1; }
  [ "$(stat -c %a "$H/etc-de-portable-a")" = 700 ] || { echo "!!! ÉCHEC : dossier pas en 700"; exit 1; }
  echo "----- jdd snapshot /etc : OK"
}

# --- Scénario : terminal rendu en bon état (AUDIT L2-1, L2-4)
# jdd tourne dans un petit shell qui, à sa sortie, note les réglages du
# terminal (`stty`) ; tmux dit si l'écran secondaire et la souris sont encore
# pris. Un fil d'arrière-plan qui plante (JDD_ESSAI_PLANTAGE) ne doit pas
# rendre le terminal pendant que l'interface continue ; SIGTERM doit laisser
# le terminal comme avant ; un terminal fermé doit arrêter jdd (sans quoi il
# tournait en boucle, invisible, un cœur à 100 %).
scenario_terminal_rendu() {
  preparer
  ENV_JDD="JDD_ESSAI_PLANTAGE=1" lancer_jdd_dans_un_shell
  touches r;  attendre "arrêté brutalement";  ecran "plantage 1. le fil du scan plante"
  attendre "à signaler"
  [ "$(etat '#{alternate_on}')" = 1 ] || { echo "!!! ÉCHEC : terminal rendu alors que l'interface continue"; exit 1; }
  [ "$(etat '#{mouse_any_flag}')" = 1 ] || { echo "!!! ÉCHEC : souris rendue alors que l'interface continue"; exit 1; }
  touches ?;  attendre "Navigation";          ecran "plantage 2. l'interface répond encore"
  touches q;  terminal_rendu "q après le plantage"
  tmux kill-session -t "$SESSION"
  echo "----- plantage d'un fil : OK"
  preparer
  lancer_jdd_dans_un_shell
  touches r;  attendre "Scan terminé"
  kill -TERM "$(pgrep -P "$(etat '#{pane_pid}')")"
  terminal_rendu "SIGTERM"
  attendre "sortie=0";  ecran "signal SIGTERM"
  tmux kill-session -t "$SESSION"
  echo "----- SIGTERM : OK"
  # Terminal fermé (tmux ferme la session) : avec SIGHUP, et avec SIGHUP
  # ignoré (`trap '' HUP`, hérité par jdd) pour que seule l'attente du
  # clavier puisse voir la fermeture.
  for piege in "" "trap '' HUP;"; do
    preparer
    tmux new-session -d -s "$SESSION" -x 100 -y 30 \
      env -i HOME="$H" PATH="/usr/bin:/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
      XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
      XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" JDD_RACINE_SCAN="$H" \
      sh -c "$piege exec \"\$0\"" "$J"
    attendre "aucun scan"
    [ -n "$(jdd_de_l_essai)" ] || { echo "!!! ÉCHEC : jdd introuvable avant la fermeture"; exit 1; }
    tmux kill-session -t "$SESSION"
    for _ in $(seq 1 20); do [ -z "$(jdd_de_l_essai)" ] && break; sleep 0.2; done
    [ -z "$(jdd_de_l_essai)" ] || { echo "!!! ÉCHEC : jdd encore en vie après la fermeture du terminal (${piege:-SIGHUP})"; exit 1; }
    echo "----- terminal fermé ${piege:+(SIGHUP ignoré) }: OK"
  done
}

# --- Scénario : git qui ne répond pas (AUDIT L8-2, L8-3)
# Un faux « git » qui ne rend jamais la main, en tête du PATH de jdd. Espace
# sur un dossier d'un dépôt : l'interface rend la main au bout du délai
# (30 s) avec un refus clair ; à la sortie, aucun git ne reste en vie (ni
# celui du panier, ni celui de l'onglet Dev lancé après le scan). Une seule
# taille, la plus étroite : 30 s d'attente par essai.
scenario_git_muet() {
  preparer
  mkdir -p "$H/projet/.git" "$H/projet/build" "$T/bin"
  head -c 3145728 /dev/zero > "$H/projet/build/sortie.bin"
  printf '#!/bin/sh\nwhile :; do sleep 1; done\n' > "$T/bin/git"; chmod +x "$T/bin/git"
  CHEMINS="$T/bin:/usr/bin:/bin" lancer_jdd 80 24
  touches r;      attendre "Scan terminé"
  touches Enter;  attendre "build"
  debut=$(date +%s)
  touches Space
  for _ in $(seq 1 45); do
    tmux capture-pane -p -t "$SESSION" | grep -qF "ne peut pas aller au panier" && break; sleep 1
  done
  attendu=$(( $(date +%s) - debut ))
  tmux capture-pane -p -t "$SESSION" | grep -qF "ne peut pas aller au panier" \
    || { echo "!!! ÉCHEC : pas de refus après 45 s"; ecran "état"; exit 1; }
  [ "$attendu" -ge 25 ] || { echo "!!! ÉCHEC : refus trop tôt ($attendu s), est-ce bien le délai ?"; exit 1; }
  echo "refus au bout de $attendu s"
  touches M;      attendre "après 30 s (dépôt très gros";  ecran "git muet 1. le refus en entier (80×24)"
  touches Escape
  grep -q 'Panier vide' <(tmux capture-pane -p -t "$SESSION") \
    || { echo "!!! ÉCHEC : l'élément est entré au panier"; exit 1; }
  arreter_jdd
  # Sortie pendant que l'onglet Dev interroge git (lancé après le scan) : il
  # doit être arrêté avec jdd. jdd est lancé depuis un shell, comme chez
  # l'utilisateur : lancé directement par tmux, il serait le processus de
  # contrôle du terminal, et sa sortie enverrait SIGHUP à git, ce qui
  # cacherait le défaut. (Index retiré : le lancement attend « aucun scan ».)
  rm -rf "${T:?}/donnees/"*
  tmux new-session -d -s "$SESSION" -x 80 -y 24 \
    env -i HOME="$H" PATH="$T/bin:/usr/bin:/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" JDD_RACINE_SCAN="$H" \
    sh -c '"$0"; echo "jdd sorti"; sleep 600' "$J"
  attendre "aucun scan"
  touches r;  attendre "Scan terminé"
  for _ in $(seq 1 25); do [ -n "$(git_restants)" ] && break; sleep 0.2; done
  [ -n "$(git_restants)" ] || { echo "!!! ÉCHEC : aucun git lancé par l'onglet Dev"; exit 1; }
  touches q;  attendre "jdd sorti"
  sleep 0.5
  [ -z "$(git_restants)" ] || { echo "!!! ÉCHEC : git encore en vie après la sortie : $(git_restants)"; exit 1; }
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  echo "----- git muet : OK"
}

# --- Scénario : suspension et signaux venus de l'extérieur (AUDIT L8-1, L8-6)
# jdd lancé depuis un vrai bash interactif (contrôle des tâches) : Ctrl+Z,
# SIGTSTP et SIGSTOP venus de l'extérieur suspendent l'outil (« Stopped ») ;
# après `fg`, l'interface répond de nouveau au clavier. SIGINT venu de
# l'extérieur : sortie propre, le shell revient sur l'écran normal. Lancé
# par `sh -c` (sans contrôle des tâches), Ctrl+Z est refusé avec un message.
scenario_suspension() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    lancer_dans_bash $taille
    touches C-z;  reprendre "Ctrl+Z ${taille/ /×}"
    ecran "suspension 1. retour après Ctrl+Z puis fg ${taille/ /×}"
    kill -TSTP "$(pid_jdd_essai)";  reprendre "SIGTSTP"
    kill -STOP "$(pid_jdd_essai)";  reprendre "SIGSTOP"
    # (« jdd sorti » s'affiche dès la première suspension : on suit le processus.)
    touches q
    for _ in $(seq 1 20); do [ -z "$(pid_jdd_essai)" ] && break; sleep 0.2; done
    [ -z "$(pid_jdd_essai)" ] || { echo "!!! ÉCHEC : q sans effet après les reprises"; ecran "état"; exit 1; }
    tmux kill-session -t "$SESSION"
    echo "----- suspension ${taille/ /×} : OK"
  done
  preparer
  lancer_dans_bash 100 30
  kill -INT "$(pid_jdd_essai)"
  attendre "jdd sorti : 0"
  if tmux capture-pane -p -t "$SESSION" | grep -qF "Explorer"; then
    echo "!!! ÉCHEC : après SIGINT, l'écran de l'interface est resté"; ecran "état"; exit 1
  fi
  ecran "suspension 2. après SIGINT venu de l'extérieur"
  tmux kill-session -t "$SESSION"
  echo "----- SIGINT : OK"
  # Sans contrôle des tâches : refusé, l'interface continue.
  preparer
  tmux new-session -d -s "$SESSION" -x 80 -y 24 \
    env -i HOME="$H" PATH="/usr/bin:/bin" TERM=xterm-256color LANG=C.UTF-8 LC_MESSAGES=fr_FR.UTF-8 \
    XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/donnees" \
    XDG_CACHE_HOME="$T/cache" XDG_STATE_HOME="$T/etat" JDD_RACINE_SCAN="$H" \
    sh -c '"$0"; echo "jdd sorti"; sleep 600' "$J"
  attendre "aucun scan"
  touches C-z;  touches M;  attendre "Ctrl+Z sans effet"
  ecran "suspension 3. Ctrl+Z refusé sans contrôle des tâches (80×24)"
  touches Escape;  touches q;  attendre "jdd sorti"
  tmux kill-session -t "$SESSION"
  echo "----- Ctrl+Z sans contrôle des tâches : OK"
}

# --- Scénario : restes d'une écriture interrompue, dossier en cause nommé
# (AUDIT L8-4, L8-8) Les restes d'un `kill -9` pendant l'écriture de l'index
# (fichier temporaire à côté de l'index, brouillon dans TMPDIR), d'un
# processus disparu et vieux de deux heures, sont retirés par le scan
# suivant ; un reste récent est laissé. Puis un TMPDIR inutilisable : le
# message nomme le dossier temporaire (pas le disque de l'utilisateur).
scenario_restes_ecriture() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mort=$(sh -c 'echo $$')   # un numéro de processus fini
    mkdir -p "$T/donnees/j-disk-doctor" "$T/tmp/jdd-$mort-Ab9x" "$T/tmp-ro"
    echo x > "$T/donnees/j-disk-doctor/index.sqlite.tmp-$mort"
    echo x > "$T/donnees/j-disk-doctor/index.sqlite.tmp-$((mort + 1))"
    echo x > "$T/tmp/jdd-$mort-Ab9x/index.sqlite"
    touch -d "2 hours ago" "$T/donnees/j-disk-doctor/index.sqlite.tmp-$mort" \
      "$T/tmp/jdd-$mort-Ab9x/index.sqlite" "$T/tmp/jdd-$mort-Ab9x"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    ENV_JDD="TMPDIR=$T/tmp" lancer_jdd $taille
    touches r;  attendre "Scan terminé"
    arreter_jdd
    [ ! -e "$T/donnees/j-disk-doctor/index.sqlite.tmp-$mort" ] \
      || { echo "!!! ÉCHEC : fichier temporaire abandonné non retiré"; exit 1; }
    [ ! -e "$T/tmp/jdd-$mort-Ab9x" ] || { echo "!!! ÉCHEC : brouillon abandonné non retiré"; exit 1; }
    [ -e "$T/donnees/j-disk-doctor/index.sqlite.tmp-$((mort + 1))" ] \
      || { echo "!!! ÉCHEC : un reste récent a été retiré"; exit 1; }
    # TMPDIR sans droit d'écriture.
    chmod 500 "$T/tmp-ro"
    rm -f "$T/donnees/j-disk-doctor/index.sqlite"
    # shellcheck disable=SC2086 # deux arguments voulus : largeur et hauteur
    ENV_JDD="TMPDIR=$T/tmp-ro" lancer_jdd $taille
    touches r;  attendre "Échec du scan"
    touches M;  attendre "dossier temporaire"
    ecran "restes 1. TMPDIR inutilisable, dossier nommé ${taille/ /×}"
    touches Escape
    arreter_jdd
    chmod 700 "$T/tmp-ro"
    echo "----- restes et dossier nommé ${taille/ /×} : OK"
  done
}

# --- Scénario : terminaux qui ne savent pas dessiner, langue non UTF-8 (AUDIT L4-5)
scenario_terminaux() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    shell_seul $taille
    # TERM=dumb : refus avant de dessiner, retour au shell avec un conseil.
    tmux send-keys -t "$SESSION" "clear; TERM=dumb '$J'; echo \"jdd sorti : \$?\"" Enter
    attendre "jdd sorti : 1"
    attendre "TERM=dumb"
    ecran "terminaux 1. TERM=dumb refusé ${taille/ /×}"
    # Langue en latin-1 : l'interface s'ouvre, avertit, et l'avertissement
    # reste dans le shell en quittant.
    tmux send-keys -t "$SESSION" "clear; LANG=fr_FR.ISO-8859-1 '$J'; echo \"jdd sorti : \$?\"" Enter
    attendre "aucun scan"
    attendre "pas en UTF-8"
    touches M; attendre "LC_ALL=C.UTF-8 jdd"
    ecran "terminaux 2. langue latin-1 avertie ${taille/ /×}"
    touches Escape; touches q
    attendre "jdd sorti : 0"
    attendre "jdd : langue du système LANG=fr_FR.ISO-8859-1"
    # Locale C : rien à dire.
    tmux send-keys -t "$SESSION" "clear; LANG=C '$J'; echo \"jdd sorti : \$?\"" Enter
    attendre "aucun scan"
    if tmux capture-pane -p -t "$SESSION" | grep -qF "UTF-8"; then
      echo "!!! ÉCHEC : avertissement de langue sous LANG=C"; ecran "état"; exit 1
    fi
    touches q; attendre "jdd sorti : 0"
    tmux kill-session -t "$SESSION" 2>/dev/null || true
    echo "----- terminaux ${taille/ /×} : OK"
  done
}

# --- Scénario : blocs du panier partagés (AUDIT P-1)
# Une copie « reflink » de la sauvegarde hors du dossier scanné : ses blocs sont
# partagés, comme avec un instantané. Archives au panier : la simulation puis
# la confirmation disent que ces blocs ne seront peut-être pas libérés. Rien
# n'est déplacé. Seulement sur btrfs ou XFS (scripts/essai-root.sh) ; ailleurs,
# sauté (sur ext4, la ligne n'apparaît pas : contrôlé par scenario_simulation).
scenario_instantanes() {
  echo essai > "$T/essai-a"
  if ! cp --reflink=always "$T/essai-a" "$T/essai-b" 2>/dev/null; then
    echo ">>> blocs partagés du panier : sauté, $(stat -f -c %T "$T") ne partage pas ses blocs (essayé par scripts/essai-root.sh)"
    return 0
  fi
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    cp --reflink=always "$H/archives/2019/sauvegarde.tar" "$T/copie.tar"
    sync
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;     attendre "Scan terminé"
    touches Space; attendre "ajouté au panier"
    touches p;     attendre "[Simuler]"
    touches s;     attendre "partagés avec un instantané"
    ecran "instantanés 1. simulation ${taille/ /×}"
    touches Enter; attendre "Mettre à la corbeille"
    attendre "partagés avec un instantané"
    ecran "instantanés 2. confirmation ${taille/ /×}"
    touches Escape; attendre "[Simuler]"
    arreter_jdd
    [ -f "$H/archives/2019/sauvegarde.tar" ] || { echo "!!! ÉCHEC : fichier déplacé"; exit 1; }
    echo "----- blocs partagés du panier ${taille/ /×} : OK"
  done
}

# --- Scénario : instantanés btrfs non montés (AUDIT P-3)
# Un sous-volume « volume » (3 Mo) et un instantané de lui, non monté, dans le
# dossier personnel factice (modifiable, pour que le dossier jetable se vide ;
# reconnu comme instantané par son origine, le cas « lecture seule » est vérifié
# par tests/instantanes.rs). Le scan ne le parcourt pas :
# 6,0 Mo indexés (et non 9) ; sa ligne dit « ⊘ snapshot », sa fiche pourquoi,
# et Espace ne le met pas au panier. Seulement sur btrfs (scripts/essai-root.sh).
scenario_instantanes_non_montes() {
  if [ "$(stat -f -c %T "$T")" != btrfs ] || ! command -v btrfs >/dev/null; then
    echo ">>> instantanés non montés : sauté, pas de btrfs ici (essayé par scripts/essai-root.sh)"
    return 0
  fi
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    btrfs -q subvolume create "$H/volume" >/dev/null
    head -c 3145728 /dev/urandom > "$H/volume/donnees.bin"
    btrfs -q subvolume snapshot "$H/volume" "$H/zz-instantane" >/dev/null
    sync
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;     attendre "Scan terminé"
    attendre "6,0 Mo indexés"
    touches End;   attendre "⊘ snapshot"
    ecran "instantanés non montés 1. ligne ${taille/ /×}"
    if [ "${taille%% *}" != 80 ]; then attendre "Instantané (snapshot) btrfs"; fi
    touches Space; attendre "jamais au panier"
    tmux capture-pane -p -t "$SESSION" | grep -qF "Panier :" \
      && { echo "!!! ÉCHEC ($taille) : un instantané est entré au panier"; ecran "état"; exit 1; }
    arreter_jdd
    echo "----- instantanés non montés ${taille/ /×} : OK"
  done
}

# --- Scénario : image disque de Docker Desktop (AUDIT P-17)
# Docker.raw contient tout Docker Desktop, volumes compris : en tête de Gros
# fichiers, il est marqué protégé et n'entre pas au panier.
scenario_docker_desktop() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/.docker/desktop/vms/0/data"
    head -c 8388608 /dev/zero > "$H/.docker/desktop/vms/0/data/Docker.raw"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;      attendre "Scan terminé"
    touches 3;      attendre "Docker.raw"
    touches Home;   attendre "■"
    touches Space;  attendre "ne peut pas aller"
    ecran "docker desktop 1. Gros fichiers ${taille/ /×}"
    tmux capture-pane -p -t "$SESSION" | grep -qF "Panier vide" \
      || { echo "!!! ÉCHEC ($taille) : Docker.raw est entré au panier"; ecran "état"; exit 1; }
    tmux capture-pane -p -t "$SESSION" | grep -qE "\[.\] Docker\.raw" \
      && { echo "!!! ÉCHEC ($taille) : Docker.raw a une case à cocher"; ecran "état"; exit 1; }
    arreter_jdd
    echo "----- docker desktop ${taille/ /×} : OK"
  done
}

# --- Scénario : Docker et Podman ensemble (AUDIT P-18, P-19)
# Deux faux moteurs en tête du PATH (jamais ceux de la machine) : docker
# répond l'inventaire des tests ; podman, les réponses d'un vrai Podman 6.2
# (tests/donnees/podman) et, comme lui, refuse « system df -v --format ».
# « m » passe de l'un à l'autre ; les volumes de Podman ont leur taille.
scenario_docker_podman() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$T/bin"
    printf '#!/bin/sh\nif [ "$1" = system ]; then cat "%s"; fi\n' "$DONNEES_TESTS/docker-system-df.json" > "$T/bin/docker"
    P="$DONNEES_TESTS/podman"
    cat > "$T/bin/podman" <<FIN
#!/bin/sh
case "\$1" in
  images) cat "$P/images.json" ;;
  ps) cat "$P/ps.json" ;;
  container) cat "$P/inspect.json" ;;
  volume) cat "$P/volumes.json" ;;
  system) [ "\$3" = --format ] && { echo "Error: cannot combine --format and --verbose flags" >&2; exit 125; }
          cat "$P/system-df.txt" ;;
esac
FIN
    chmod +x "$T/bin/docker" "$T/bin/podman"
    # shellcheck disable=SC2086
    CHEMINS="$T/bin:/usr/bin:/bin" lancer_jdd $taille
    touches 6;      attendre "Docker · docker (m : podman)"; attendre "postgres"
    ecran "docker podman 1. Docker ${taille/ /×}"
    touches m;      attendre "Docker · podman (m : docker)"; attendre "localhost/appli"
    ecran "docker podman 2. Podman ${taille/ /×}"
    touches Tab Tab; attendre "cache-projet"; attendre "2,9 Mo"
    ecran "docker podman 3. volumes de Podman ${taille/ /×}"
    touches m;      attendre "Docker · docker (m : podman)"
    arreter_jdd
    echo "----- docker podman ${taille/ /×} : OK"
  done
}

# --- Scénario : moteur distant (AUDIT P-20)
# DOCKER_HOST désigne une autre machine : l'onglet le dit en tête, et la
# confirmation du nettoyage dit où la place se libère. Faux docker (jamais
# le moteur de la machine) ; rien n'est lancé (Échap).
scenario_docker_distant() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$T/bin"
    printf '#!/bin/sh\nif [ "$1" = system ]; then cat "%s"; fi\n' "$DONNEES_TESTS/docker-system-df.json" > "$T/bin/docker"
    chmod +x "$T/bin/docker"
    # shellcheck disable=SC2086
    CHEMINS="$T/bin:/usr/bin:/bin" ENV_JDD="DOCKER_HOST=ssh://ana@serveur.example" lancer_jdd $taille
    touches 6;      attendre "Moteur distant"; attendre "serveur.example"; attendre "postgres"
    ecran "docker distant 1. onglet ${taille/ /×}"
    touches Down Down Down Space x; attendre "agissent sur"; attendre "image rm"
    ecran "docker distant 2. confirmation ${taille/ /×}"
    touches Escape
    arreter_jdd
    echo "----- docker distant ${taille/ /×} : OK"
  done
}

# --- Scénario : clés déplacées (AUDIT P-11)
# « rangement » contient un dossier GnuPG (trustdb.gpg, pubring.kbx), sans
# variable qui le désigne : reconnu à son contenu après le scan. « coffre »
# est le coffre de pass par PASSWORD_STORE_DIR. Aucun des deux n'entre au
# panier, et la fiche dit pourquoi.
scenario_cles_deplacees() {
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    mkdir -p "$H/rangement/gpg" "$H/coffre/banque"
    : > "$H/rangement/gpg/trustdb.gpg"; : > "$H/rangement/gpg/pubring.kbx"
    head -c 6291456 /dev/zero > "$H/rangement/photos.tar"
    head -c 5242880 /dev/zero > "$H/coffre/banque/compte.gpg"
    # shellcheck disable=SC2086
    ENV_JDD="PASSWORD_STORE_DIR=$H/coffre" lancer_jdd $taille
    touches r;      attendre "Scan terminé"
    touches 1; touches Home; attendre "▸ rangement"
    touches Space;  attendre "Pas de panier"; attendre "(Clés GPG)"
    ecran "clés 1. dossier qui contient des clés GnuPG ${taille/ /×}"
    touches Enter;  attendre "gpg"
    touches End;    touches Space; attendre "Pas de panier"
    touches BSpace; attendre "▸ rangement"
    touches Down;   attendre "■ protégé"
    touches Space;  attendre "Pas de panier"
    ecran "clés 2. coffre pass par sa variable ${taille/ /×}"
    tmux capture-pane -p -t "$SESSION" | grep -qF "Panier :" \
      && { echo "!!! ÉCHEC ($taille) : des clés sont entrées au panier"; ecran "état"; exit 1; }
    arreter_jdd
    echo "----- clés déplacées ${taille/ /×} : OK"
  done
}

# --- Scénario : corbeille d'un sous-volume btrfs imbriqué (AUDIT P-8, P-9)
# « projets » est un sous-volume non monté à part : son rapport va dans
# projets/.Trash-<uid> (un renommage n'en sort pas). La vue Corbeille le
# montre (corbeilles notées au Journal) et le restaure. Le sous-volume
# lui-même au panier : la simulation dit pourquoi il ne partira pas. Seulement
# sur btrfs (scripts/essai-root.sh) ; ailleurs, sauté.
scenario_corbeille_sous_volume() {
  if [ "$(stat -f -c %T "$T")" != btrfs ] || ! command -v btrfs >/dev/null; then
    echo ">>> corbeille d'un sous-volume : sauté, pas de btrfs ici (essayé par scripts/essai-root.sh)"
    return 0
  fi
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    btrfs -q subvolume create "$H/projets" >/dev/null
    head -c 5242880 /dev/urandom > "$H/projets/rapport.pdf"
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;      attendre "Scan terminé"
    touches 1; touches Home; attendre "▸ projets"
    touches Enter;  attendre "rapport.pdf"
    touches Space;  attendre "Panier :"
    touches p;      attendre "Exécuter"
    touches Enter;  attendre "[Annuler]"; touches Tab; touches Enter; attendre "Compte rendu"
    touches Escape
    [ -f "$H/projets/rapport.pdf" ] && { echo "!!! ÉCHEC ($taille) : rapport.pdf pas parti"; exit 1; }
    ls "$H/projets"/.Trash-*/files/rapport.pdf >/dev/null \
      || { echo "!!! ÉCHEC ($taille) : rapport.pdf pas dans la corbeille du sous-volume"; exit 1; }
    touches c;      attendre "~/projets/rapport.pdf"
    ecran "sous-volume 1. vue Corbeille ${taille/ /×}"
    touches Home; touches r; attendre "restauré dans"
    touches Escape
    [ -f "$H/projets/rapport.pdf" ] || { echo "!!! ÉCHEC ($taille) : rapport.pdf pas restauré"; exit 1; }
    # Le sous-volume lui-même : la simulation le refuse, avec la raison.
    touches 1; touches BSpace; touches Home; attendre "▸ projets"
    touches Space;  attendre "Panier :"
    touches p;      attendre "[Simuler]"
    touches s;      attendre "sous-volume btrfs"
    ecran "sous-volume 2. simulation ${taille/ /×}"
    touches Escape
    arreter_jdd
    [ -f "$H/projets/rapport.pdf" ] || { echo "!!! ÉCHEC ($taille) : le sous-volume a bougé"; exit 1; }
    echo "----- corbeille d'un sous-volume ${taille/ /×} : OK"
  done
}

# --- Scénario : copies qui partagent leurs blocs (D-105)
# Une copie « reflink » d'une vidéo et une vraie copie d'un rapport. Le groupe
# de la vidéo finit la liste avec « partagé, gain 0 », sa fiche dit pourquoi ;
# Espace sur lui n'ajoute rien ; « Tout au panier » (A) ne prend que la vraie
# copie. Seulement sur un système de fichiers qui partage ses blocs (btrfs,
# XFS) : scripts/essai-root.sh le lance dans un conteneur ; ailleurs, sauté.
scenario_copies_partagees() {
  # Un reflink ne se fait qu'à l'intérieur d'un même système de fichiers.
  echo essai > "$T/essai-a"
  if ! cp --reflink=always "$T/essai-a" "$T/essai-b" 2>/dev/null; then
    echo ">>> copies partagées : sauté, $(stat -f -c %T "$T") ne partage pas ses blocs (essayé par scripts/essai-root.sh)"
    return 0
  fi
  for taille in "80 24" "120 32" "200 50"; do
    preparer
    head -c 3145728 /dev/urandom > "$H/photos/vacances.mkv"
    cp --reflink=always "$H/photos/vacances.mkv" "$H/archives/vacances.mkv"
    head -c 2097152 /dev/urandom > "$H/photos/rapport.pdf"
    cp --reflink=never "$H/photos/rapport.pdf" "$H/archives/2019/rapport.pdf"
    sync
    # shellcheck disable=SC2086
    lancer_jdd $taille
    touches r;      attendre "Scan terminé"
    touches 7;      touches Enter; attendre "Relancer"
    attendre "partagé, gain 0"
    ecran "partage 1. liste ${taille/ /×}"
    touches End;    attendre "reflink"
    ecran "partage 2. fiche du groupe partagé ${taille/ /×}"
    touches Space;  attendre "Ces copies partagent"
    tmux capture-pane -p -t "$SESSION" | grep -qF "Panier :" \
      && { echo "!!! ÉCHEC ($taille) : une copie partagée est entrée au panier"; ecran "état"; exit 1; }
    touches A;      attendre "Panier : 2,0 Mo (1)"
    ecran "partage 3. tout au panier ${taille/ /×}"
    arreter_jdd
    echo "----- copies partagées ${taille/ /×} : OK"
  done
}

# --- Lancement -------------------------------------------------------------------

# Les scénarios, dans l'ordre du fichier, avec leur titre.
scenarios_et_titres() {
  awk '/^# --- Scénario : / { t = $0; sub(/^# --- Scénario : /, "", t) }
       /^scenario_[a-z0-9_]+\(\) \{/ { n = $0; sub(/^scenario_/, "", n); sub(/\(\).*/, "", n); print n "\t" t }' "$SCRIPT"
}

if [ -n "$INTERNE" ]; then
  # Un seul scénario, dans ce processus : son dossier jetable (sous celui du
  # lancement s'il y en a un), son serveur tmux, sa session.
  declare -F "scenario_$INTERNE" >/dev/null || { echo "scénario inconnu : $INTERNE"; exit 2; }
  # Chemin aussi long qu'un `mktemp -d` seul (/tmp/jddXXXX/XXXXXX contre
  # /tmp/tmp.XXXXXXXXXX) : certains messages le citent, et leur passage à la
  # ligne, vérifié par les scénarios, en dépend.
  if [ -n "${JDD_ESSAI_DOSSIER:-}" ]; then T="$(mktemp -d -p "$JDD_ESSAI_DOSSIER" XXXXXX)"; else T="$(mktemp -d)"; fi
  SESSION="jdd-essai-$$"
  # chmod : certains scénarios retirent des droits ; un échec au milieu ne
  # doit pas empêcher le ménage.
  nettoyer() { tmux kill-server 2>/dev/null || true; chmod -R u+rwx "$T" 2>/dev/null || true; rm -rf "$T"; }
  trap nettoyer EXIT
  # Arrêté par le lancement (Ctrl+C) : sortir, donc faire le ménage.
  trap 'exit 143' TERM; trap 'exit 129' HUP; trap 'exit 130' INT
  "scenario_$INTERNE"
  # Aucun jdd de ce scénario ne doit lui survivre.
  for _ in $(seq 1 10); do [ -z "$(jdd_restants "$T")" ] && break; sleep 0.2; done
  restants=$(jdd_restants "$T")
  [ -z "$restants" ] || { echo "!!! ÉCHEC : jdd encore en vie après le scénario : $restants"; exit 1; }
  exit 0
fi

mapfile -t TOUS < <(scenarios_et_titres)
if [ "$LISTE" = 1 ]; then
  for ligne in "${TOUS[@]}"; do printf '%-20s %s\n' "${ligne%%$'\t'*}" "${ligne#*$'\t'}"; done
  exit 0
fi
CHOISIS=()
for ligne in "${TOUS[@]}"; do
  nom="${ligne%%$'\t'*}"
  if [ ${#SEUL[@]} -eq 0 ]; then CHOISIS+=("$nom"); continue; fi
  for m in "${SEUL[@]}"; do [[ "$nom" == *"$m"* ]] && { CHOISIS+=("$nom"); break; }; done
done
[ ${#CHOISIS[@]} -gt 0 ] || { echo "aucun scénario ne correspond à : ${SEUL[*]} (voir --liste)"; exit 2; }

command -v tmux >/dev/null || { echo "tmux est nécessaire (CONTRIBUTING.md § Prérequis)"; exit 1; }
[ -x "$J" ] || { echo "binaire introuvable : $J (cargo build --release)"; exit 1; }
# Préparation commune, une seule fois (et non dans chaque scénario en même temps).
if [[ " ${CHOISIS[*]} " == *" images "* ]] && [ ! -x "$F" ]; then
  cargo build -q --release --example images_factices
fi

R="$(mktemp -d "${TMPDIR:-/tmp}/jddXXXX")"
export JDD_ESSAI_DOSSIER="$R"
# Ctrl+C ou arrêt : les scénarios en cours sont arrêtés (chacun fait son
# propre ménage), puis le dossier commun est supprimé.
fin_du_lancement() {
  local p; p=$(jobs -pr)
  [ -z "$p" ] || { kill -TERM $p 2>/dev/null || true; wait 2>/dev/null || true; }
  rm -rf "$R"
}
trap fin_du_lancement EXIT
trap 'exit 130' INT TERM

echo "----- ${#CHOISIS[@]} scénario(s), $PARALLELE à la fois"
debut_tout=$SECONDS
# Une enveloppe par scénario note son code et sa durée. Arrêtée, elle
# transmet l'arrêt au scénario et attend qu'il ait fait son ménage (un
# processus lancé en arrière-plan par un script ignore Ctrl+C : c'est le
# lancement qui reçoit SIGINT, et qui arrête les enveloppes par SIGTERM).
lancer_un() {
  ( debut=$SECONDS; code=0; enfant=""
    trap '[ -z "$enfant" ] || kill -TERM "$enfant" 2>/dev/null; wait; exit 143' TERM
    bash "$SCRIPT" --scenario "$1" "$J" > "$R/$1.log" 2>&1 < /dev/null &
    enfant=$!
    wait "$enfant" || code=$?
    echo "$code $((SECONDS - debut))" > "$R/$1.fin" ) &
}
ECHECS=(); FAITS=0; suivant=0; en_cours=0
rendre_compte() { # les scénarios finis depuis le dernier passage
  local nom code duree
  for nom in "${CHOISIS[@]}"; do
    [ -f "$R/$nom.fin" ] && [ ! -f "$R/$nom.vu" ] || continue
    touch "$R/$nom.vu"; read -r code duree < "$R/$nom.fin"
    FAITS=$((FAITS + 1)); en_cours=$((en_cours - 1))
    if [ "$code" = 0 ]; then
      echo "OK     $nom ($duree s)  [$FAITS/${#CHOISIS[@]}]"
      if [ "$ECRANS" = 1 ]; then sed 's/^/  │ /' "$R/$nom.log"
      else grep '^>>> ' "$R/$nom.log" | sed 's/^/  │ /' || true; fi
    else
      echo "ÉCHEC  $nom ($duree s, code $code)  [$FAITS/${#CHOISIS[@]}]"
      sed 's/^/  │ /' "$R/$nom.log"
      ECHECS+=("$nom")
    fi
  done
}
while [ "$suivant" -lt ${#CHOISIS[@]} ] || [ "$en_cours" -gt 0 ]; do
  while [ "$suivant" -lt ${#CHOISIS[@]} ] && [ "$en_cours" -lt "$PARALLELE" ]; do
    lancer_un "${CHOISIS[$suivant]}"; suivant=$((suivant + 1)); en_cours=$((en_cours + 1))
  done
  wait -n 2>/dev/null || true
  rendre_compte
done

# Garde finale : aucun jdd des essais ne doit survivre.
restants=$(jdd_restants "$R")
[ -z "$restants" ] || { echo "!!! ÉCHEC : jdd encore en vie après les essais : $restants"; exit 1; }
duree=$((SECONDS - debut_tout))
if [ ${#ECHECS[@]} -gt 0 ]; then
  echo "!!! ${#ECHECS[@]} scénario(s) en échec sur ${#CHOISIS[@]} ($duree s) : ${ECHECS[*]}"
  exit 1
fi
echo "----- tous les scénarios sont passés (${#CHOISIS[@]}, $duree s)"

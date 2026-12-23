#!/usr/bin/env bash
# Lancé DANS le conteneur par scripts/captures-guide.sh : fabrique le dossier
# factice d'« ana », puis fait les écrans du guide dans un vrai terminal
# (tmux), en français puis en anglais. Chaque écran est rangé, avec ses
# couleurs (séquences ANSI), dans /sortie/<langue>/<nom>.ansi.
#
# Rien de la machine qui compile n'entre ici : le dossier personnel est
# inventé, le moteur Docker est faux (réponses des tests).
set -euo pipefail

LARGEUR="${LARGEUR:-120}"
HAUTEUR="${HAUTEUR:-32}"
J=/opt/jdd/jdd
H=/home/ana
SESSION=guide

# --- Le dossier factice, au nom d'ana (refait pour chaque langue) ---------
preparer_dossier() {
  find "$H" -mindepth 1 -maxdepth 1 -exec rm -rf {} +
  local NEUF=/tmp/ana-neuf
  rm -rf "$NEUF"
  su ana -c "cd /depot && scripts/dossier-factice.sh $NEUF" >/dev/null
  # dossier-factice.sh veut un dossier vide : on le fait à côté, puis on le
  # met à sa place (en root : le dossier « illisible » l'est aussi pour ana).
  cp -a "$NEUF/." "$H/" && chown -R ana:ana "$H" && rm -rf "$NEUF"
  su ana -c "/opt/jdd/images_factices $H" >/dev/null 2>&1 || true
  # Le dossier d'origine est cité dans des fichiers texte (dépôts git,
  # description de la corbeille) : il devient /home/ana.
  grep -rlI --exclude-dir=dossier-illisible -- "$NEUF" "$H" 2>/dev/null | xargs -r sed -i "s#$NEUF#$H#g"
}

# --- Un faux moteur Docker, en tête du PATH --------------------------------
mkdir -p /opt/faux
cp /depot/tests/donnees/docker-system-df.json /opt/faux/reponse.json
printf '#!/bin/sh\nif [ "$1" = system ]; then cat /opt/faux/reponse.json; fi\n' > /opt/faux/docker
chmod +x /opt/faux/docker

ecran() { # nom
  sleep 0.4
  su ana -c "tmux capture-pane -e -p -t $SESSION" > "$SORTIE/$1.ansi"
}
touches() { su ana -c "tmux send-keys -t $SESSION $(printf '%q ' "$@")"; sleep 0.25; }
attendre() { # texte [secondes]
  local fin=$(( SECONDS + ${2:-20} ))
  while ! su ana -c "tmux capture-pane -p -t $SESSION" | grep -qF -- "$1"; do
    [ $SECONDS -lt $fin ] || { echo "!!! « $1 » jamais affiché ($LANGUE)"; su ana -c "tmux capture-pane -p -t $SESSION"; exit 1; }
    sleep 0.2
  done
}
lancer() { # locale
  su ana -c "tmux kill-server" 2>/dev/null || true
  su ana -c "tmux new-session -d -s $SESSION -x $LARGEUR -y $HAUTEUR \
    env -i HOME=$H USER=ana PATH=/opt/faux:/usr/bin:/bin TERM=xterm-256color COLORTERM=truecolor \
    LANG=C.UTF-8 LC_MESSAGES=$1 JDD_RACINE_SCAN=$H $J"
}

for LANGUE in fr en; do
  SORTIE="/sortie/$LANGUE"; mkdir -p "$SORTIE"
  # Chaque langue part de zéro : dossier refait, ni index, ni journal, ni
  # préférences.
  preparer_dossier
  if [ "$LANGUE" = fr ]; then
    lancer fr_FR.UTF-8; A_ACCUEIL="aucun scan"; A_SCAN="Scan terminé"
  else
    lancer en_US.UTF-8; A_ACCUEIL="no scan yet"; A_SCAN="Scan finished"
  fi
  attendre "$A_ACCUEIL";                         ecran 01-accueil
  touches r;  attendre "$A_SCAN" 60;  sleep 1;   ecran 02-explorateur
  touches 2;  sleep 1.5;                         ecran 03-treemap
  touches 3;  sleep 1;                           ecran 04-gros-fichiers
  touches 4;  sleep 1;                           ecran 05-caches
  touches 5;  sleep 2;                           ecran 06-dev
  touches 6;  sleep 1.5;                         ecran 07-docker
  touches 7;  sleep 0.5; touches Enter; sleep 4; ecran 08-doublons
  touches 9;  sleep 2;  touches t; sleep 1;     ecran 09-applis
  touches Tab Tab Tab; sleep 1;                  ecran 10-applis-restes
  # Le panier, pour de vrai, sur le cache de npm du dossier factice : panier,
  # simulation, confirmation, compte rendu, corbeille, journal.
  touches 4;  sleep 0.5; touches Home Space;     sleep 0.5
  touches p;  sleep 0.8;                         ecran 11-panier
  touches s;  sleep 1.5;                         ecran 12-simulation
  touches Escape; sleep 0.8
  touches Enter; sleep 0.8;                      ecran 13-confirmation
  touches Tab Enter; sleep 2;                    ecran 14-compte-rendu
  touches Escape; sleep 0.8
  touches c;  sleep 1;                           ecran 15-corbeille
  touches Escape; sleep 0.8
  # Un second scan complet : l'onglet Évolution a de quoi comparer.
  touches 1;  sleep 0.5; touches r; sleep 3
  touches 8;  sleep 0.8;                         ecran 16-journal
  touches Tab; sleep 0.8;                        ecran 17-evolution
  touches '?'; sleep 0.8;                        ecran 18-aide
  touches 1;  sleep 0.8
  touches ,;  sleep 0.8;                         ecran 19-reglages
  touches Escape; sleep 0.8
  su ana -c "tmux kill-server" 2>/dev/null || true
  # Les commandes sans interface : sorties en texte.
  LC=$([ "$LANGUE" = fr ] && echo fr_FR.UTF-8 || echo en_US.UTF-8)
  sans_ui() { su ana -c "cd $H && env -i HOME=$H USER=ana PATH=/opt/faux:/usr/bin:/bin LANG=C.UTF-8 LC_MESSAGES=$LC JDD_RACINE_SCAN=$H $J $*" 2>&1; }
  sans_ui snapshot --list > "$SORTIE/cli-snapshot-list.txt" || true
  sans_ui snapshot -o $H > "$SORTIE/cli-snapshot.txt" || true
  ARCHIVE=$(ls $H/jdd-snapshot-*.tar.gz | head -1)
  sans_ui restore "$ARCHIVE" --plan > "$SORTIE/cli-restore-plan.txt" || true
done
# Les écrans à celui qui a lancé le script (sinon il ne peut pas les effacer).
chown -R "$(stat -c %u:%g /sortie)" /sortie

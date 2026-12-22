#!/usr/bin/env bash
# Essai réel de `jdd schedule` sous un vrai systemd (AUDIT P-12), dans un
# conteneur Docker jetable : rien ne touche aux minuteries de la machine.
#
# Le shell de l'utilisateur déplace ses dossiers (XDG_CONFIG_HOME,
# XDG_DATA_HOME) ; le gestionnaire systemd de sa session, lui, ne les a pas
# (il ne lit ni ~/.bashrc ni ~/.profile). On vérifie que :
#   1. `jdd schedule` installe des minuteries que systemd trouve et active ;
#   2. le scan planifié, lancé par systemd, écrit son index là où
#      l'interface le lit ($XDG_DATA_HOME/j-disk-doctor), pas ailleurs ;
#   3. la vérification de l'espace libre passe ;
#   4. `jdd schedule --stop` retire tout ;
#   5. connecté par SSH sans « linger », jdd dit que les minuteries ne
#      tournent qu'avec une session ouverte (AUDIT P-16) ; avec, rien.
#
# L'image `jdd-essai-systemd` (Ubuntu 24.04 + systemd, session utilisateur
# par D-Bus) est construite au premier lancement (téléchargement de paquets,
# noté dans docs/AUDIT.md § Téléchargements), puis gardée par Docker.
# Le conteneur est `--privileged` : systemd doit gérer ses cgroups.
#
# Usage : scripts/essai-systemd.sh [binaire jdd]   (défaut : compilé ici)
# Pas lancé par la CI locale : à lancer à la main quand on touche à
# `src/planification.rs` (CONTRIBUTING § Portabilité).
set -euo pipefail
cd "$(dirname "$0")/.."

JDD="${1:-}"
if [ -z "$JDD" ]; then
  JDD="$(cargo build --release --message-format=json \
    | jq -r 'select(.target.name == "jdd" and .executable != null) | .executable')"
fi
[ -x "$JDD" ] || { echo "binaire jdd introuvable : $JDD" >&2; exit 1; }
JDD="$(realpath "$JDD")"

echo "== Image des essais systemd"
docker build -q -t jdd-essai-systemd - >/dev/null <<'FIN'
FROM ubuntu:24.04
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      systemd systemd-sysv dbus dbus-user-session libpam-systemd \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m essai
CMD ["/sbin/init"]
FIN

NOM="jdd-essai-systemd-$$"
nettoyer() { docker rm -f "$NOM" >/dev/null 2>&1 || true; }
trap nettoyer EXIT
docker run -d --name "$NOM" --privileged --cgroupns=host \
  -v /sys/fs/cgroup:/sys/fs/cgroup:rw --tmpfs /run --tmpfs /run/lock \
  -v "$JDD:/usr/local/bin/jdd:ro" jdd-essai-systemd >/dev/null

# Démarrage de systemd, puis la session de l'utilisateur (linger : son
# gestionnaire tourne sans connexion).
for _ in $(seq 1 60); do
  etat="$(docker exec "$NOM" systemctl is-system-running 2>/dev/null || true)"
  case "$etat" in running|degraded) break ;; esac
  sleep 0.5
done
echo "   systemd : $etat"
docker exec "$NOM" loginctl enable-linger essai
UID_ESSAI="$(docker exec "$NOM" id -u essai)"
for _ in $(seq 1 60); do
  docker exec "$NOM" test -S "/run/user/$UID_ESSAI/bus" && break
  sleep 0.5
done

# Une commande de l'utilisateur, avec SON shell : dossiers déplacés.
H=/home/essai
utilisateur() {
  docker exec -u essai -w "$H" \
    -e HOME="$H" -e USER=essai -e LANG=C.UTF-8 -e LC_MESSAGES=fr_FR.UTF-8 \
    -e XDG_RUNTIME_DIR="/run/user/$UID_ESSAI" \
    -e DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$UID_ESSAI/bus" \
    -e XDG_CONFIG_HOME="$H/reglages" -e XDG_DATA_HOME="$H/donnees" \
    "$NOM" "$@"
}
echec() { echo "!!! ÉCHEC : $*"; exit 1; }

# Un petit dossier à scanner, pour que le scan planifié soit court : le
# gestionnaire de la session le transmet aux services.
utilisateur mkdir -p "$H/factice/photos"
utilisateur sh -c "head -c 2097152 /dev/zero > $H/factice/photos/vacances.tar"
utilisateur systemctl --user set-environment JDD_RACINE_SCAN="$H/factice"

echo "== 1. jdd schedule"
utilisateur jdd schedule
utilisateur systemctl --user is-enabled jdd-check.timer jdd-scan.timer \
  || echec "minuteries non activées"
utilisateur systemctl --user list-timers --all | grep -q jdd-scan.timer \
  || echec "jdd-scan.timer inconnu de systemd"
utilisateur grep -q "^Environment=\"XDG_DATA_HOME=$H/donnees\"" \
  "$H/.config/systemd/user/jdd-scan.service" \
  || echec "XDG_DATA_HOME absent de l'unité (ou unité hors de ~/.config/systemd/user)"

echo "== 2. scan planifié lancé par systemd"
utilisateur systemctl --user start jdd-scan.service || {
  utilisateur journalctl --user -u jdd-scan.service --no-pager | tail -20
  echec "jdd-scan.service a échoué"
}
utilisateur test -f "$H/donnees/j-disk-doctor/index.sqlite" \
  || echec "index absent de \$XDG_DATA_HOME/j-disk-doctor"
utilisateur test ! -e "$H/.local/share/j-disk-doctor/index.sqlite" \
  || echec "index écrit dans ~/.local/share : l'interface ne le verrait pas"
echo "   index écrit dans \$XDG_DATA_HOME/j-disk-doctor"

echo "== 3. vérification de l'espace libre lancée par systemd"
utilisateur systemctl --user start jdd-check.service || {
  utilisateur journalctl --user -u jdd-check.service --no-pager | tail -20
  echec "jdd-check.service a échoué"
}

echo "== 4. jdd schedule --stop"
utilisateur jdd schedule --stop
utilisateur sh -c "! ls $H/.config/systemd/user/jdd-* $H/reglages/systemd/user/jdd-* 2>/dev/null" \
  || echec "des unités restent"
if utilisateur systemctl --user is-enabled jdd-check.timer >/dev/null 2>&1; then
  echec "jdd-check.timer encore activée"
fi

echo "== 5. connecté par SSH, avec puis sans linger"
avec_ssh() { utilisateur env SSH_CONNECTION="192.0.2.1 50000 192.0.2.2 22" jdd schedule; }
avec_ssh | grep -q "loginctl enable-linger" \
  && echec "linger activé : la phrase ne devait pas apparaître"
utilisateur jdd schedule --stop >/dev/null
# Sans linger, le gestionnaire de la session ne tourne que pendant une
# connexion : on le démarre comme le ferait une connexion SSH.
docker exec "$NOM" loginctl disable-linger essai
docker exec "$NOM" systemctl start "user@$UID_ESSAI.service"
avec_ssh | grep -q "loginctl enable-linger" \
  || echec "sans linger, en SSH : la phrase manque"
utilisateur jdd schedule --stop >/dev/null

echo "OK : jdd schedule sous systemd, dossiers XDG déplacés dans le shell"

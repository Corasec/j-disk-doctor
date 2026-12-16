#!/usr/bin/env bash
# Relevé des ressources de la machine pendant les compilations et les tests
# (CONTRIBUTING.md § Ressources de la machine). Linux seulement (/proc).
#
# Usage :
#   scripts/surveiller-machine.sh --conseil [CHAINES]
#       Propose une valeur de CARGO_BUILD_JOBS d'après les cœurs et la
#       mémoire disponible, pour CHAINES compilations Rust lancées en même
#       temps (1 par défaut ; 3 pour `scripts/ci-locale.sh --complete`).
#   scripts/surveiller-machine.sh JOURNAL [SEUIL_MO]
#       Toutes les 10 s, ajoute à JOURNAL une ligne : heure, mémoire
#       disponible, échange utilisé, charge, capteur le plus chaud. Si la
#       mémoire disponible passe sous SEUIL_MO (par défaut : 10 % de la
#       mémoire, au moins 1500 Mo), arrête les compilations de l'utilisateur
#       (cargo, rustc, zig) **avant** que le noyau ou systemd-oomd ne tue
#       le terminal entier. À lancer en arrière-plan, à arrêter à la fin
#       (Ctrl+C ou kill). Attention : il arrête aussi les autres
#       compilations Rust de l'utilisateur lancées pendant ce temps.
set -u

mo() { awk -v c="$1" '$1 == c":" { print int($2 / 1024) }' /proc/meminfo; }

if [ "${1:-}" = --conseil ]; then
  chaines=${2:-1}
  coeurs=$(nproc)
  dispo=$(mo MemAvailable)
  # Environ 1 Go par compilation rustc en mode optimisé (plus pour
  # l'édition des liens) : on garde 2 Go de marge pour le reste.
  par_memoire=$(( (dispo - 2048) / 1024 / chaines ))
  par_coeurs=$(( coeurs / chaines ))
  jobs=$(( par_memoire < par_coeurs ? par_memoire : par_coeurs ))
  [ "$jobs" -ge 1 ] || jobs=1
  echo "cœurs : $coeurs, mémoire disponible : $dispo Mo, chaînes en parallèle : $chaines"
  echo "export CARGO_BUILD_JOBS=$jobs RUST_TEST_THREADS=$(( coeurs / 2 > 1 ? coeurs / 2 : 1 ))"
  [ "$jobs" -ge 2 ] || echo "Peu de mémoire : fermer des applications, ou lancer les étapes lourdes une à une."
  exit 0
fi

JOURNAL=${1:?"usage : $0 JOURNAL [SEUIL_MO]  ou  $0 --conseil [CHAINES]"}
total=$(mo MemTotal)
seuil_defaut=$(( total / 10 > 1500 ? total / 10 : 1500 ))
SEUIL=${2:-$seuil_defaut}
echo "$(date +%T) début : mémoire $total Mo, seuil d'arrêt $SEUIL Mo, $(nproc) cœurs" >>"$JOURNAL"

while true; do
  dispo=$(mo MemAvailable)
  echange=$(( $(mo SwapTotal) - $(mo SwapFree) ))
  charge=$(cut -d' ' -f1 /proc/loadavg)
  temp=$(cat /sys/class/thermal/thermal_zone*/temp 2>/dev/null | sort -n | tail -1)
  temp=${temp:+$((temp / 1000))°C}
  echo "$(date +%T) dispo=${dispo}Mo echange=${echange}Mo charge=$charge temp=${temp:-?}" >>"$JOURNAL"
  if [ "$dispo" -lt "$SEUIL" ]; then
    echo "$(date +%T) GARDE-FOU : mémoire disponible < $SEUIL Mo, arrêt de cargo, rustc et zig" >>"$JOURNAL"
    pkill -u "$(id -u)" -x cargo; pkill -u "$(id -u)" -x rustc; pkill -u "$(id -u)" -x zig
  fi
  sleep 10
done

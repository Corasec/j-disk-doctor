#!/usr/bin/env bash
# Essais qui demandent root, lancés dans des conteneurs Docker jetables :
# rien ne se monte sur la vraie machine, le conteneur disparaît à la fin
# (`--rm`).
#
# 1. Vrais montages dans la corbeille : tests/vidage_montages.rs.
# 2. Corbeille sur de vrais systèmes de fichiers (E11-5 lot 2) :
#    tests/corbeille_systemes.rs, vfat, exFAT, XFS, btrfs et sous-volume.
#    Puis copies qui partagent leurs blocs (D-105) : tests/copies_partagees.rs,
#    sur un btrfs et un XFS créés dans des fichiers image **à l'intérieur**
#    du conteneur. Le montage d'une image passe par un périphérique
#    « loop » de la machine : le conteneur est donc `--privileged` ; le
#    montage disparaît avec lui et le périphérique est rendu (`autoclear`).
#    L'image `jdd-essai-partage` (Ubuntu + btrfs-progs, xfsprogs, dosfstools,
#    exfatprogs, tmux, procps, et un utilisateur ordinaire `essai`) est construite au premier
#    lancement, puis gardée par Docker.
#    Puis tests/instantanes.rs (AUDIT P-1) : un vrai instantané btrfs et une
#    copie reflink, ce qu'ils gardent des éléments du panier.
#    Puis tests/identite_btrfs.rs (AUDIT P-4) : un btrfs démonté et remonté
#    change de numéro de périphérique, l'élément reste reconnu.
# 3. Les scénarios « copies_partagees » et « instantanes » de
#    scripts/essai-terminal.sh, dans un vrai terminal (tmux), leur dossier
#    jetable sur ce btrfs puis sur ce XFS.
#
# - Le binaire de test est compilé ici, puis lancé dans le conteneur
#   (lecture seule) ; l'image doit avoir une glibc au moins aussi récente
#   que la machine (par défaut ubuntu:24.04 ; IMAGE=… pour en changer).
# - `--cap-add SYS_ADMIN` et `apparmor=unconfined` : le droit de faire des
#   montages, à l'intérieur du conteneur seulement.
# - Lancé par la CI locale complète (scripts/ci-locale.sh, tâche `root`).
#
# Usage : scripts/essai-root.sh
# Image téléchargée au premier lancement : voir docs/AUDIT.md
# § « Téléchargements de l'audit (à supprimer) ».
set -euo pipefail

command -v docker >/dev/null || { echo "docker est nécessaire (CONTRIBUTING.md § Prérequis)"; exit 1; }
command -v jq >/dev/null || { echo "jq est nécessaire (CONTRIBUTING.md § Prérequis)"; exit 1; }
IMAGE="${IMAGE:-ubuntu:24.04}"

# `--message-format=json` : cargo dit où il a rangé le binaire de test.
binaire() {
  local b
  b="$(cargo test --test "$1" --no-run --message-format=json \
    | jq -r --arg n "$1" 'select(.profile.test == true and .target.name == $n) | .executable')"
  [ -x "$b" ] || { echo "binaire de test $1 introuvable" >&2; exit 1; }
  echo "$b"
}

echo "== Vrais montages dans la corbeille"
docker run --rm --cap-add SYS_ADMIN --security-opt apparmor=unconfined \
  -v "$(binaire vidage_montages):/essai:ro" "$IMAGE" /essai --ignored --test-threads=1

echo "== Image des essais btrfs et XFS"
docker build --quiet -t jdd-essai-partage - >/dev/null <<FIN
FROM $IMAGE
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends btrfs-progs xfsprogs dosfstools exfatprogs tmux procps \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m essai
FIN
JDD="$(cargo build --release --message-format=json \
  | jq -r 'select(.target.name == "jdd" and .executable != null) | .executable')"
[ -x "$JDD" ] || { echo "binaire jdd introuvable" >&2; exit 1; }

echo "== btrfs remonté : identité par inode et naissance (AUDIT P-4)"
docker run --rm --privileged -e JDD_ESSAI_REMONTAGE=1 \
  -v "$(binaire identite_btrfs):/essai:ro" jdd-essai-partage /essai --ignored --test-threads=1

echo "== Corbeille sur vfat, exFAT, XFS, btrfs (E11-5 lot 2)"
docker run --rm --privileged -e JDD_ESSAI_CORBEILLE=1 \
  -v "$(binaire corbeille_systemes):/essai:ro" jdd-essai-partage /essai --ignored --test-threads=1

echo "== Copies qui partagent leurs blocs (btrfs, XFS)"
# XFS : 300 Mo au moins ; les images sont creuses (rien n'est écrit d'avance).
# Le dépôt est prêté en lecture seule (scripts et données des essais).
docker run --rm --privileged \
  -v "$(binaire copies_partagees):/essai:ro" -v "$(binaire instantanes):/essai-instantanes:ro" \
  -v "$JDD:/jdd:ro" -v "$PWD:/depot:ro" \
  -w /depot jdd-essai-partage bash -euc '
    for fs in btrfs xfs; do
      truncate -s 512M /image-$fs
      mkfs.$fs -q /image-$fs
      mkdir -p /mnt/$fs
      # btrfs : sous-volumes supprimables par leur propriétaire (scénario
      # « instantanes_non_montes »).
      options=loop; [ $fs = btrfs ] && options=loop,user_subvol_rm_allowed
      mount -o $options /image-$fs /mnt/$fs
    done
    trap "umount /mnt/btrfs /mnt/xfs" EXIT
    JDD_ESSAI_PARTAGE=/mnt/btrfs:/mnt/xfs /essai --ignored --test-threads=1
    # Instantané btrfs et copie reflink dans le panier (AUDIT P-1).
    JDD_ESSAI_PARTAGE=/mnt/btrfs:/mnt/xfs /essai-instantanes --ignored --test-threads=1
    # Interface jamais en root (D-11) : un utilisateur ordinaire.
    for fs in btrfs xfs; do
      echo "== Essai dans un vrai terminal, sur $fs"
      chown essai /mnt/$fs
      runuser -u essai -- env TMPDIR=/mnt/$fs \
        scripts/essai-terminal.sh --seul copies_partagees -j 1 /jdd
      runuser -u essai -- env TMPDIR=/mnt/$fs \
        scripts/essai-terminal.sh --seul instantanes -j 1 /jdd
      runuser -u essai -- env TMPDIR=/mnt/$fs \
        scripts/essai-terminal.sh --seul corbeille_sous_volume -j 1 /jdd
    done
  '

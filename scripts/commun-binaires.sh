# Ce que partagent les binaires publiés de Linux (scripts/compiler-binaires.sh,
# D-94) et de macOS (scripts/compiler-macos.sh, D-114) : binaire et archive
# reproductibles, sans aucun chemin de la machine qui compile. Lu par
# `source` ; demande RACINE (le dépôt) et RUSTC (tableau : la commande
# rustc du Rust épinglé).

# Dates des fichiers de l'archive fixées à celle du dernier commit : deux
# compilations du même commit donnent la même archive (à binaire égal).
DATE_ARCHIVE="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}"

# Pendant la compilation, SOURCE_DATE_EPOCH est une **constante**, jamais la
# date du commit (AUDIT P-2) : `rust-embed` (par `age` et `i18n-embed`)
# grave cette date dans le binaire sans le dire à cargo, qui ne recompile
# donc pas `age` quand elle change. Avec la date du commit, un dossier de
# compilation déjà rempli (le cache de la CI) gardait celle de sa première
# compilation, et l'archive différait de celle faite dans un dossier neuf.
# La valeur : le 1er janvier 1980, la plus petite date des archives zip,
# convention des compilations reproductibles. Elle ne sert à rien d'autre
# dans le binaire.
SOURCE_DATE_EPOCH=315532800
export SOURCE_DATE_EPOCH

# Chemins de la machine qui compile remplacés par des noms neutres. Sans
# cela, le binaire garde le chemin des sources de chaque dépendance (pour
# les messages d'erreur internes), donc le nom du compte :
# /home/<compte>/.cargo/registry/… devient /cargo/registry/…. Le binaire
# ne dépend plus de qui le compile ni d'où (contrôle : sans_chemins_locaux).
# - Rust : `--remap-path-prefix` ; le dernier qui s'applique l'emporte,
#   d'où le dossier personnel (cas général) en premier.
# - C (SQLite intégré, compilé par zig cc) : `-ffile-prefix-map`.
# CARGO_ENCODED_RUSTFLAGS (options séparées par \x1f) supporte les chemins
# à espaces ; il remplace RUSTFLAGS, repris ici (la CI locale y met -D warnings).
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
SEP=$'\x1f'
options=()
read -r -a options <<<"${RUSTFLAGS:-}"
options+=(
  "--remap-path-prefix=$HOME=/home/compilation"
  "--remap-path-prefix=$CARGO_HOME=/cargo"
  "--remap-path-prefix=$RACINE=/j-disk-doctor"
  # Bibliothèque standard : le chemin que rustc écrit de lui-même quand le
  # composant `rust-src` n'est pas installé (cas d'une installation minimale), pour que le
  # binaire soit le même avec ou sans lui.
  "--remap-path-prefix=$("${RUSTC[@]}" --print sysroot)/lib/rustlib/src/rust=/rustc/$("${RUSTC[@]}" -vV | sed -n 's/^commit-hash: //p')"
)
CARGO_ENCODED_RUSTFLAGS="$(IFS="$SEP"; echo "${options[*]}")"
export CARGO_ENCODED_RUSTFLAGS
unset RUSTFLAGS
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$CARGO_HOME=/cargo -ffile-prefix-map=$RACINE=/j-disk-doctor"

# Aucun chemin de la machine qui compile (dossier personnel, dossier du
# dépôt) ne doit rester dans le binaire.
sans_chemins_locaux() { # binaire
  local chemin
  for chemin in "$HOME" "$RACINE"; do
    if LC_ALL=C grep -aqF "$chemin" "$1"; then
      echo "$1 contient encore un chemin de cette machine ($(LC_ALL=C grep -acF "$chemin" "$1") lignes)" >&2
      return 1
    fi
  done
  echo "   aucun chemin de la machine qui compile"
}

# Range le binaire, les licences et le README dans <dossier>/<nom>.tar.gz :
#   <nom>/ jdd, LICENSE-MIT, LICENSE-APACHE, LICENCES-TIERCES.md, README.md
# LICENCES-TIERCES.md est pris dans <dossier>.
archiver() { # dossier, nom, binaire
  local dossier="$1" nom="$2"
  rm -rf "${dossier:?}/$nom" "$dossier/$nom.tar.gz"
  mkdir "$dossier/$nom"
  install -m 755 "$3" "$dossier/$nom/jdd"
  install -m 644 LICENSE-MIT LICENSE-APACHE README.md "$dossier/LICENCES-TIERCES.md" "$dossier/$nom/"
  # Droits fixés aussi : l'umask de la machine ne compte plus.
  tar --sort=name --mtime="@$DATE_ARCHIVE" --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' \
    -C "$dossier" -cf - "$nom" | gzip -n -9 > "$dossier/$nom.tar.gz"
  rm -rf "${dossier:?}/$nom"
  echo "   $dossier/$nom.tar.gz ($(du -h "$dossier/$nom.tar.gz" | cut -f1))"
}

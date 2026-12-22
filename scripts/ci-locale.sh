#!/usr/bin/env bash
# CI locale (D-98) : remplace GitHub Actions. Vérifie un commit dans un arbre
# propre, jamais dans le dossier de travail : ce qui est vérifié est
# exactement ce qui est committé (un fichier oublié dans le commit fait
# échouer, comme sur une CI distante).
#
# Deux niveaux :
#   --rapide   (défaut) pour chaque branche : formatage, clippy, tests,
#              Rust 1.89, audit des dépendances, licences, essai d'install.sh
#   --complete avant toute fusion dans `main` et toute étiquette de version :
#              le niveau rapide, plus les essais en root (vrais montages, dans
#              Docker), les quatre binaires et leur essai sur plusieurs
#              distributions (aarch64 émulé par qemu), la compilation pour
#              macOS (jamais lancée : pas de Mac), l'essai dans un vrai
#              terminal (scripts/essai-terminal.sh) et la préparation de la
#              publication à blanc
#
# Déroulement : les compilations d'abord, en parallèle (chaque chaîne Rust a
# son propre dossier de compilation, gardé d'une fois sur l'autre) ; puis les
# essais, un à un, sur une machine qui ne compile plus rien : un essai
# sensible au temps n'est pas ralenti par une compilation voisine.
#
# Trace : <dépôt>/.git/ci-locale/<commit>/ : un journal par tâche, `bilan`
# (tâche, résultat, durée), `resultat` (« ok rapide », « ok complete » ou
# « echec … ») et, au niveau complet, `publication/` : les quatre archives
# essayées, que scripts/publier.sh publie telles quelles. Le crochet .githooks/pre-push refuse de pousser `main` ou une
# étiquette `v*` sans « ok complete » pour le commit poussé.
#
# Usage : scripts/ci-locale.sh [--rapide | --complete] [--commit <réf>]
#         scripts/ci-locale.sh --prerequis    (seulement vérifier les outils)
# Outils : CONTRIBUTING.md § Prérequis (la vérification dit quoi installer).
set -uo pipefail

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"

NIVEAU=rapide
REF=HEAD
PREREQUIS_SEULS=non
while [ $# -gt 0 ]; do
  case "$1" in
    --rapide) NIVEAU=rapide ;;
    --complete) NIVEAU=complete ;;
    --commit) [ $# -ge 2 ] || { echo "--commit demande une référence" >&2; exit 2; }; REF="$2"; shift ;;
    --prerequis) PREREQUIS_SEULS=oui ;;
    -h|--aide|--help) sed -n '2,31p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1 (voir $0 --aide)" >&2; exit 2 ;;
  esac
  shift
done

RUST_MIN="$(sed -n 's/^rust-version = "\([^"]*\)".*/\1/p' Cargo.toml | head -1)"
RUST_BINAIRES="$(grep -v '^#' scripts/rust-binaires.txt | tr -d '[:space:]')"
OUTILS_ZIG="${OUTILS_ZIG:-$HOME/.local/share/jdd-zig}"
# Les binaires publiés, puis la compilation pour macOS (tâche `macos`, D-105).
CIBLES_RUST=(x86_64-unknown-linux-musl aarch64-unknown-linux-gnu aarch64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin)

# --- Prérequis -------------------------------------------------------------------
# Chaque outil manquant est nommé avec la commande qui l'installe ; rien
# n'est installé d'office.
manque=()
a() { command -v "$1" >/dev/null 2>&1; }
exiger() { # outil, conseil
  a "$1" || manque+=("$1 : $2")
}
chaine_rust() { rustup toolchain list 2>/dev/null | grep -q "^$1-"; }

exiger cargo "https://rustup.rs"
exiger rustup "https://rustup.rs"
exiger docker "voir CONTRIBUTING.md § Prérequis (Docker)"
exiger jq "paquet jq de la distribution"
exiger dash "paquet dash de la distribution"
exiger cargo-audit "cargo install cargo-audit --locked"
exiger cargo-about "cargo install cargo-about --locked"
if a rustup; then
  chaine_rust "$RUST_MIN" \
    || manque+=("Rust $RUST_MIN : rustup toolchain install $RUST_MIN --profile minimal")
fi
if [ "$NIVEAU" = complete ] || [ "$PREREQUIS_SEULS" = oui ]; then
  exiger tmux "paquet tmux de la distribution"
  exiger readelf "paquet binutils de la distribution"
  exiger python3 "paquet python3 de la distribution"
  if a rustup; then
    if ! chaine_rust "$RUST_BINAIRES"; then
      manque+=("Rust $RUST_BINAIRES (binaires) : rustup toolchain install $RUST_BINAIRES --profile minimal --target $(IFS=,; echo "${CIBLES_RUST[*]}")")
    else
      installees="$(rustup target list --installed --toolchain "$RUST_BINAIRES" 2>/dev/null)"
      for c in "${CIBLES_RUST[@]}"; do
        grep -qx "$c" <<<"$installees" \
          || manque+=("cible $c : rustup target add --toolchain $RUST_BINAIRES $c")
      done
    fi
  fi
  [ -x "$OUTILS_ZIG/bin/cargo-zigbuild" ] \
    || manque+=("Zig et cargo-zigbuild : python3 -m venv $OUTILS_ZIG && $OUTILS_ZIG/bin/pip install --require-hashes -r scripts/outils-binaires.txt")
  # Émulation ARM enregistrée auprès du noyau (binfmt_misc), avec le
  # drapeau F : utilisable depuis les conteneurs.
  if ! grep -qs '^flags:.*F' /proc/sys/fs/binfmt_misc/qemu-aarch64; then
    manque+=("émulation ARM (qemu, binfmt) : CONTRIBUTING.md § Prérequis, « Émulation ARM » (sudo)")
  fi
fi
if [ ${#manque[@]} -gt 0 ]; then
  [ "$PREREQUIS_SEULS" = oui ] && NIVEAU=complete
  echo "Outils manquants pour la CI $NIVEAU :" >&2
  printf '  - %s\n' "${manque[@]}" >&2
  exit 2
fi
if [ "$PREREQUIS_SEULS" = oui ]; then
  echo "Tous les outils de la CI complète sont là."
  exit 0
fi

# --- Le commit, dans un arbre propre ------------------------------------------------
COMMIT="$(git rev-parse --verify "$REF^{commit}")" || { echo "référence inconnue : $REF" >&2; exit 2; }
COURT="$(git rev-parse --short "$COMMIT")"
COMMUN="$(cd "$(git rev-parse --git-common-dir)" && pwd)"
TRACE="$COMMUN/ci-locale/$COMMIT"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/j-disk-doctor-ci"
# Chemin fixe : cargo reconnaît le même projet d'une fois sur l'autre et ne
# recompile que ce qui a changé.
ARBRE="$CACHE/arbre"
mkdir -p "$CACHE/cibles" "$TRACE"

# Une seule CI à la fois (l'arbre et les caches sont partagés).
exec 9>"$CACHE/verrou"
flock -n 9 || { echo "une CI locale tourne déjà (verrou $CACHE/verrou)" >&2; exit 2; }

if [ "$REF" = HEAD ] && [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "Attention : des changements non committés ne sont pas vérifiés (seul $COURT l'est)."
fi

git worktree remove --force "$ARBRE" >/dev/null 2>&1 || rm -rf "$ARBRE"
git worktree prune
git worktree add --quiet --detach "$ARBRE" "$COMMIT" || { echo "arbre de travail impossible" >&2; exit 2; }
nettoyer() { cd "$RACINE" && git worktree remove --force "$ARBRE" >/dev/null 2>&1; }
trap nettoyer EXIT
trap 'exit 130' INT TERM HUP
# La chaîne stable compile dans target/ (les scripts d'essai y cherchent
# leurs binaires), gardé dans le cache.
ln -s "$CACHE/cibles/stable" "$ARBRE/target"
mkdir -p "$CACHE/cibles/stable"
cd "$ARBRE"

rm -f "$TRACE"/*.log "$TRACE/bilan" "$TRACE/resultat"
# Mêmes réglages que l'ancienne CI : avertissements = erreurs, couleurs
# coupées dans les journaux, tests en français par défaut.
export RUSTFLAGS="-D warnings"
export CARGO_TERM_COLOR=never

# --- Les tâches ----------------------------------------------------------------
# Chaque tâche est une fonction ; son journal va dans $TRACE/<nom>.log.
t_verifications_compilation() {
  cargo fmt --all --check \
    && cargo clippy --all-targets --locked \
    && cargo test --locked --no-run \
    && if [ "$NIVEAU" = complete ]; then
      # Pour l'essai dans un vrai terminal.
      cargo build --release --locked \
        && cargo build --release --locked --example images_factices
    fi
}
t_rust_minimal() {
  CARGO_TARGET_DIR="$CACHE/cibles/$RUST_MIN" cargo "+$RUST_MIN" check --all-targets --locked
}
t_audit() { cargo audit --deny warnings; }
t_licences() { cargo about generate --locked --fail about.hbs -o "$CACHE/LICENCES-TIERCES.md"; }
t_install() { dash -n install.sh && scripts/essai-install.sh; }
t_binaires() {
  rm -rf dist
  CARGO_TARGET_DIR="$CACHE/cibles/binaires" scripts/compiler-binaires.sh
}
# Les archives macOS sont gardées dans la trace, jamais publiées avant
# l'essai sur un Mac (D-105, D-114).
t_macos() {
  rm -rf dist-macos
  CARGO_TARGET_DIR="$CACHE/cibles/macos" scripts/compiler-macos.sh \
    && rm -rf "$TRACE/macos" && mkdir -p "$TRACE/macos" \
    && cp dist-macos/*.tar.gz "$TRACE/macos/"
}
t_tests() { cargo test --locked; }
t_root() { scripts/essai-root.sh; }
t_essai_binaires() { ESSAI_ARM=obligatoire scripts/essai-binaires.sh dist/*.tar.gz; }
t_terminal() { scripts/essai-terminal.sh -j 4; }
# Les archives essayées sont gardées dans la trace : scripts/publier.sh
# publie celles-là, sans recompiler.
t_publication() {
  scripts/preparer-publication.sh --a-blanc \
    && rm -rf "$TRACE/publication" && mkdir -p "$TRACE/publication" \
    && cp dist/*.tar.gz "$TRACE/publication/"
}

declare -A RESULTAT DUREE
lancer() { # nom : la fonction t_<nom>, journal et durée
  local debut=$SECONDS
  if "t_$1" >"$TRACE/$1.log" 2>&1; then RESULTAT[$1]=ok; else RESULTAT[$1]=ECHEC; fi
  DUREE[$1]=$((SECONDS - debut))
}
# En parallèle : chaque tâche dans un sous-shell, son résultat dans un fichier.
lancer_fond() {
  ( local debut=$SECONDS
    if "t_$1" >"$TRACE/$1.log" 2>&1; then r=ok; else r=ECHEC; fi
    echo "$r $((SECONDS - debut))" >"$TRACE/$1.etat" ) &
}
relever() { # noms…
  local n
  for n in "$@"; do
    read -r RESULTAT[$n] DUREE[$n] <"$TRACE/$n.etat" || RESULTAT[$n]=ECHEC
    rm -f "$TRACE/$n.etat"
  done
}

echo "CI locale $NIVEAU de $COURT ($(git log -1 --format=%s "$COMMIT"))"
DEBUT=$SECONDS

# --- Ménage du cache ---------------------------------------------------------------
# Quand le Cargo.lock ou la version de Rust d'une chaîne change, cargo
# recompile presque tout sous de nouveaux noms et garde les anciens : le
# cache gonflait de plusieurs Go à chaque mise à jour des dépendances
# (2026-12-22 : 28 Go, partition pleine). Chaque dossier de compilation garde
# donc une signature (empreinte du Cargo.lock, version de Rust) ; si elle a
# changé, il est vidé avant de compiler. Les dates des fichiers ne disent pas
# ce qui a servi : cargo ne touche rien de ce qu'il réutilise, et la date
# d'accès n'est pas tenue sur une partition montée en noatime.
preparer_cible() { # dossier chaîne
  local dossier="$1" signature
  signature="$(sha256sum Cargo.lock | cut -d' ' -f1) $(rustc "+$2" -V 2>/dev/null || echo "$2")"
  mkdir -p "$dossier"
  if [ -f "$dossier/.signature-ci" ] && [ "$(cat "$dossier/.signature-ci")" != "$signature" ]; then
    echo "   cache ${dossier##*/} vidé : dépendances ou Rust changés ($(du -sh "$dossier" | cut -f1))"
    find "$dossier" -mindepth 1 -maxdepth 1 -exec rm -rf {} +
  fi
  echo "$signature" >"$dossier/.signature-ci"
}
preparer_cible "$CACHE/cibles/stable" stable
preparer_cible "$CACHE/cibles/$RUST_MIN" "$RUST_MIN"
if [ "$NIVEAU" = complete ]; then
  preparer_cible "$CACHE/cibles/binaires" "$RUST_BINAIRES"
  preparer_cible "$CACHE/cibles/macos" "$RUST_BINAIRES"
fi

COMPILATIONS=(verifications_compilation rust_minimal audit licences install)
[ "$NIVEAU" = complete ] && COMPILATIONS+=(binaires macos)
echo "1. Compilations et vérifications en parallèle : ${COMPILATIONS[*]}"
for n in "${COMPILATIONS[@]}"; do lancer_fond "$n"; done
wait
relever "${COMPILATIONS[@]}"
ORDRE=("${COMPILATIONS[@]}")

ESSAIS=(tests)
[ "$NIVEAU" = complete ] && ESSAIS+=(root essai_binaires terminal publication)
echo "2. Essais, un à un : ${ESSAIS[*]}"
for n in "${ESSAIS[@]}"; do
  # Un essai qui dépend d'une compilation ratée n'a pas de sens.
  case "$n" in
    tests|root|terminal) [ "${RESULTAT[verifications_compilation]}" = ok ] || { RESULTAT[$n]=saute; DUREE[$n]=0; ORDRE+=("$n"); continue; } ;;
    essai_binaires|publication) [ "${RESULTAT[binaires]}" = ok ] || { RESULTAT[$n]=saute; DUREE[$n]=0; ORDRE+=("$n"); continue; } ;;
  esac
  lancer "$n"
  ORDRE+=("$n")
  echo "   $n : ${RESULTAT[$n]} (${DUREE[$n]} s)"
done

# --- Bilan ---------------------------------------------------------------------------
echecs=()
{
  for n in "${ORDRE[@]}"; do
    printf '%-26s %-6s %5s s\n' "$n" "${RESULTAT[$n]}" "${DUREE[$n]}"
    [ "${RESULTAT[$n]}" = ok ] || echecs+=("$n")
  done
} >"$TRACE/bilan"
DUREE_TOTALE=$((SECONDS - DEBUT))
echo
cat "$TRACE/bilan"
if [ ${#echecs[@]} -eq 0 ]; then
  echo "ok $NIVEAU" >"$TRACE/resultat"
  echo "CI locale $NIVEAU VERTE pour $COURT en $((DUREE_TOTALE / 60)) min $((DUREE_TOTALE % 60)) s."
  echo "Cache : $(du -sh "$CACHE/cibles" 2>/dev/null | cut -f1) ($CACHE/cibles)"
  echo "Trace : $TRACE"
  exit 0
fi
echo "echec ${echecs[*]}" >"$TRACE/resultat"
for n in "${echecs[@]}"; do
  [ -f "$TRACE/$n.log" ] || continue
  echo
  echo "----- $n : fin du journal ($TRACE/$n.log)"
  tail -n 25 "$TRACE/$n.log"
done
echo
echo "CI locale $NIVEAU ROUGE pour $COURT : ${echecs[*]}"
exit 1

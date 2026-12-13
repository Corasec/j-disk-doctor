#!/usr/bin/env bash
# Prépare la publication d'une version (D-98) sans CI distante : publie les
# archives **essayées** par la CI locale complète du commit étiqueté, sans
# recompiler. Ne publie rien lui-même : il affiche la commande
# `gh release create … --draft` à lancer par le mainteneur.
#
# Garde-fous (le script échoue sinon) :
# - l'étiquette est annotée et vaut `v<version de Cargo.toml>` ;
# - le commit étiqueté est sur `main` d'origin, et l'étiquette y est poussée,
#   identique à celle d'ici ;
# - ce commit a une CI locale complète verte, avec ses quatre archives
#   (.git/ci-locale/<commit>/publication/) ;
# - scripts/preparer-publication.sh, lancé sur ce commit : CHANGELOG daté
#   et non vide, quatre archives, SHA256SUMS et texte de la Release.
#
# Résultat dans .git/publication/<étiquette>/ (hors du dépôt versionné).
#
# Usage : scripts/publier.sh v<version>
set -euo pipefail

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"
DEPOT="Corasec/j-disk-doctor"

[ $# -eq 1 ] && [[ "$1" == v* ]] || { echo "usage : $0 v<version>" >&2; exit 2; }
ETIQUETTE="$1"

[ "$(git cat-file -t "refs/tags/$ETIQUETTE" 2>/dev/null)" = tag ] \
  || { echo "$ETIQUETTE : pas d'étiquette annotée de ce nom (git tag -a $ETIQUETTE -m …)" >&2; exit 1; }
COMMIT="$(git rev-parse "$ETIQUETTE^{commit}")"
COURT="$(git rev-parse --short "$COMMIT")"
COMMUN="$(cd "$(git rev-parse --git-common-dir)" && pwd)"
TRACE="$COMMUN/ci-locale/$COMMIT"

echo "Mise à jour d'origin…"
git fetch --quiet origin
git merge-base --is-ancestor "$COMMIT" origin/main \
  || { echo "$ETIQUETTE ($COURT) n'est pas sur origin/main" >&2; exit 1; }
distante="$(git ls-remote origin "refs/tags/$ETIQUETTE" | cut -f1)"
[ "$distante" = "$(git rev-parse "refs/tags/$ETIQUETTE")" ] \
  || { echo "$ETIQUETTE n'est pas poussée sur origin, ou y est différente (git push origin $ETIQUETTE)" >&2; exit 1; }

[ "$(cat "$TRACE/resultat" 2>/dev/null)" = "ok complete" ] \
  || { echo "$COURT n'a pas de CI locale complète verte : scripts/ci-locale.sh --complete --commit $ETIQUETTE" >&2; exit 1; }
ls "$TRACE"/publication/*.tar.gz >/dev/null 2>&1 \
  || { echo "archives de la CI absentes de $TRACE/publication : relancer scripts/ci-locale.sh --complete --commit $ETIQUETTE" >&2; exit 1; }

# Arbre propre du commit étiqueté : Cargo.toml, CHANGELOG.md et install.sh
# de la version, pas ceux du dossier de travail.
TEMP="$(mktemp -d)"
trap 'git worktree remove --force "$TEMP/arbre" >/dev/null 2>&1; rm -rf "$TEMP"' EXIT
git worktree add --quiet --detach "$TEMP/arbre" "$COMMIT"
mkdir "$TEMP/dist"
cp "$TRACE"/publication/*.tar.gz "$TEMP/dist/"
(cd "$TEMP/arbre" && DIST="$TEMP/dist" scripts/preparer-publication.sh "$ETIQUETTE")

SORTIE="$COMMUN/publication/$ETIQUETTE"
rm -rf "$SORTIE"
mkdir -p "$SORTIE"
cp "$TEMP"/dist/*.tar.gz "$TEMP/dist/install.sh" "$TEMP/dist/SHA256SUMS" "$TEMP/dist/NOTES.md" "$SORTIE/"
(cd "$SORTIE" && sha256sum --quiet -c SHA256SUMS)

cat <<EOF

Prêt : $SORTIE
Relire $SORTIE/NOTES.md, puis créer la Release en brouillon (jeton gh avec
le droit Contents: write sur $DEPOT, ou à la main sur GitHub, onglet
Releases, avec les mêmes fichiers) :

  gh release create $ETIQUETTE --repo $DEPOT --draft --verify-tag \\
    --title "J Disk Doctor $ETIQUETTE" --notes-file "$SORTIE/NOTES.md" \\
    "$SORTIE"/*.tar.gz "$SORTIE/install.sh" "$SORTIE/SHA256SUMS"

Puis relire le brouillon sur GitHub et le publier.
EOF

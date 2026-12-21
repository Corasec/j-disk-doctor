#!/usr/bin/env bash
# Prépare une Release GitHub à partir des archives de dist/ (produites par
# scripts/compiler-binaires.sh) : vérifie l'étiquette, écrit SHA256SUMS et
# le texte de la Release (dist/NOTES.md, tiré de CHANGELOG.md).
#
# Garde-fous (le script échoue sinon) :
# - l'étiquette vaut `v<version de Cargo.toml>` ;
# - le commit étiqueté est sur `main` (origin/main) ;
# - CHANGELOG.md a une section `## [<version>] - <AAAA-MM-JJ>` non vide ;
# - les quatre archives de la version sont là, et rien d'autre.
#
# Usage :
#   scripts/preparer-publication.sh v0.1.0       publication réelle (étiquette)
#   scripts/preparer-publication.sh --a-blanc    essai : version de Cargo.toml,
#                                                date « non publiée » acceptée,
#                                                commit hors de main accepté
# Le dossier des archives est dist/ (DIST=<dossier> pour en changer).
# Lancé à blanc par la CI locale complète, et pour de bon par
# scripts/publier.sh, qui affiche la commande de création de la Release (D-98).
set -euo pipefail
# En cas d'échec : la ligne, la commande et son code de sortie (137 : tuée
# par le système, manque de mémoire par exemple ; 143 : arrêtée par un
# autre programme).
trap 'code=$?; echo "échec (code $code) : ligne $LINENO : $BASH_COMMAND" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RACINE"
DIST="${DIST:-dist}"

[ $# -eq 1 ] || { echo "usage : $0 v<version> | --a-blanc" >&2; exit 1; }

# Première ligne `version = "…"` : celle de [package], en tête de Cargo.toml.
VERSION="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' Cargo.toml | head -1)"
[ -n "$VERSION" ] || { echo "version introuvable dans Cargo.toml" >&2; exit 1; }

if [ "$1" = --a-blanc ]; then
  A_BLANC=1
  ETIQUETTE="v$VERSION"
  echo "Essai à blanc pour $ETIQUETTE"
else
  A_BLANC=0
  ETIQUETTE="$1"
  if [ "$ETIQUETTE" != "v$VERSION" ]; then
    echo "l'étiquette $ETIQUETTE ne correspond pas à la version de Cargo.toml ($VERSION)" >&2
    exit 1
  fi
  if ! git merge-base --is-ancestor HEAD origin/main; then
    echo "le commit étiqueté $ETIQUETTE n'est pas sur main" >&2
    exit 1
  fi
fi

# Section de la version dans CHANGELOG.md : de son titre au titre suivant.
titre="$(grep -m1 "^## \[$VERSION\] - " CHANGELOG.md || true)"
[ -n "$titre" ] || { echo "CHANGELOG.md : pas de section « ## [$VERSION] - … »" >&2; exit 1; }
date="${titre#"## [$VERSION] - "}"
if ! [[ "$date" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]]; then
  if [ "$A_BLANC" = 1 ]; then
    echo "(date « $date » acceptée pour l'essai ; à remplacer par la date de publication)"
  else
    echo "CHANGELOG.md : la section $VERSION doit porter la date de publication (AAAA-MM-JJ), pas « $date »" >&2
    exit 1
  fi
fi
notes="$(awk -v titre="$titre" '
  $0 == titre { dedans = 1; next }
  dedans && /^## \[/ { exit }
  dedans { print }
' CHANGELOG.md | sed -e '/./,$!d')"   # sans les lignes vides du début
[ -n "$(tr -d '[:space:]' <<<"$notes")" ] || { echo "CHANGELOG.md : la section $VERSION est vide" >&2; exit 1; }

# Exactement les quatre archives de cette version.
attendues=()
for arch in x86_64 aarch64; do
  for libc in gnu musl; do
    attendues+=("jdd-$VERSION-$arch-linux-$libc.tar.gz")
  done
done
for f in "${attendues[@]}"; do
  [ -s "$DIST/$f" ] || { echo "archive manquante : $DIST/$f" >&2; exit 1; }
done
presentes="$(cd "$DIST" && find . -maxdepth 1 -name '*.tar.gz' | wc -l)"
[ "$presentes" -eq ${#attendues[@]} ] \
  || { echo "$DIST contient $presentes archives, ${#attendues[@]} attendues" >&2; exit 1; }

# Le script d'installation (D-95) accompagne chaque version, compté dans
# les sommes : `…/releases/latest/download/install.sh` donne toujours le
# plus récent.
sh -n install.sh || { echo "install.sh : erreur de syntaxe" >&2; exit 1; }
cp install.sh "$DIST/install.sh"
(cd "$DIST" && sha256sum "${attendues[@]}" install.sh > SHA256SUMS)

{
  printf '%s\n\n' "$notes"
  cat <<EOF
### Installer

\`\`\`bash
curl -fsSLO https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh
less install.sh              # lire ce qu'on lance
sh install.sh                # mise à jour : sh install.sh --mise-a-jour
\`\`\`

Le script choisit l'archive de la machine (\`x86_64\` ou \`aarch64\` ;
\`gnu\` pour glibc 2.28 ou plus récente, \`musl\` statique sinon), vérifie
sa somme SHA-256 et l'installe dans \`~/.local/bin\`. À la main :

\`\`\`bash
sha256sum -c --ignore-missing SHA256SUMS
tar -xzf jdd-$VERSION-x86_64-linux-gnu.tar.gz
install -m 755 jdd-$VERSION-x86_64-linux-gnu/jdd ~/.local/bin/jdd
\`\`\`

\`jdd\` ne se connecte jamais au réseau. Licence MIT OU Apache-2.0 ; licences
des bibliothèques incluses : \`LICENCES-TIERCES.md\` dans chaque archive.
EOF
} > "$DIST/NOTES.md"

echo "Prêt pour $ETIQUETTE :"
sed 's/^/   /' "$DIST/SHA256SUMS"
echo "   texte de la Release : $DIST/NOTES.md ($(wc -l < "$DIST/NOTES.md") lignes)"

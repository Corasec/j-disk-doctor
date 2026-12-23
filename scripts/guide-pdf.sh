#!/usr/bin/env bash
# Imprime le guide en PDF, en français et en anglais : docs/GUIDE.md et
# docs/GUIDE.en.md mis en page par scripts/guide-pdf.py, puis imprimés par
# Chrome ou Chromium sans fenêtre (profil jetable, effacé ensuite).
#
# Usage : scripts/guide-pdf.sh [dossier de sortie]   (défaut : le dossier courant)
# Donne jdd-guide-fr.pdf et jdd-guide-en.pdf.
set -euo pipefail
trap 'echo "!!! ÉCHEC : « $BASH_COMMAND » a échoué (ligne $LINENO)" >&2' ERR

RACINE="$(cd "$(dirname "$0")/.." && pwd)"
SORTIE="$(cd "${1:-.}" && pwd)"
CHROME=""
for c in google-chrome chromium chromium-browser; do
  command -v "$c" >/dev/null && { CHROME="$c"; break; }
done
[ -n "$CHROME" ] || { echo "Chrome ou Chromium introuvable" >&2; exit 1; }

TRAVAIL="$(mktemp -d)"
trap 'rm -rf "$TRAVAIL"' EXIT
for langue in fr en; do
  source="$RACINE/docs/GUIDE.md"
  [ "$langue" = en ] && source="$RACINE/docs/GUIDE.en.md"
  python3 -I "$RACINE/scripts/guide-pdf.py" "$source" "$TRAVAIL/guide-$langue.html"
  timeout 120 "$CHROME" --headless=new --disable-gpu --no-first-run --no-default-browser-check \
    --user-data-dir="$TRAVAIL/profil" --no-pdf-header-footer \
    --print-to-pdf="$SORTIE/jdd-guide-$langue.pdf" "file://$TRAVAIL/guide-$langue.html" 2>/dev/null
  echo "$SORTIE/jdd-guide-$langue.pdf"
done

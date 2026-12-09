#!/usr/bin/env bash
# Fabrique un dossier personnel factice et réaliste pour essayer jdd à la main
# ou dans le parcours utilisateur (E11-1, docs/AUDIT.md) : projets de
# développement, caches, gros fichiers, doublons, images similaires, vieux
# fichiers, noms difficiles, liens, dossier illisible, corbeille non vide.
#
# Tous les noms sont inventés (utilisatrice « ana »). Environ 250 Mo.
#
# Usage : scripts/dossier-factice.sh <dossier>     (le dossier doit être vide
#         ou absent ; il devient le HOME factice)
#
# Puis, par exemple :
#   env -i HOME=<dossier> PATH=/usr/bin:/bin TERM=xterm-256color LANG=C.UTF-8 \
#     JDD_RACINE_SCAN=<dossier> target/release/jdd
# (sans XDG_* : jdd range son index dans <dossier>/.local/share, comme chez
# un vrai utilisateur, et les caches de <dossier>/.cache sont scannés.)
#
# Pour le supprimer : `chmod -R u+rwx <dossier> && rm -rf <dossier>`
# (le dossier « illisible » bloque un simple rm -rf).
set -euo pipefail

H="${1:?usage : scripts/dossier-factice.sh <dossier>}"
if [ -e "$H" ] && [ -n "$(ls -A "$H")" ]; then
  echo "$H n'est pas vide : refusé (rien n'est écrasé)"; exit 1
fi
mkdir -p "$H"
H="$(realpath "$H")"

# Un fichier de N kilo-octets au contenu aléatoire (donc unique, non compressible).
alea() { mkdir -p "$(dirname "$1")"; head -c "$(( $2 * 1024 ))" /dev/urandom > "$1"; }
# Un fichier de N kilo-octets de zéros (gros fichiers, images disque).
zeros() { mkdir -p "$(dirname "$1")"; head -c "$(( $2 * 1024 ))" /dev/zero > "$1"; }
texte() { mkdir -p "$(dirname "$1")"; printf '%s\n' "$2" > "$1"; }
vieillir() { touch -a -m -d "$1" "${@:2}"; }

# --- Documents et vie courante ------------------------------------------------
texte "$H/Documents/administratif/impots-2023.txt" "Déclaration (exemple inventé)"
texte "$H/Documents/administratif/contrat location.txt" "Bail (exemple inventé)"
alea  "$H/Documents/administratif/scan-carte-grise.pdf" 900
alea  "$H/Documents/projet-a/rapport final (v3).odt" 450
alea  "$H/Documents/projet-a/présentation – réunion été.odp" 2300
texte "$H/Documents/notes 📝 vacances.md" "Liste des choses à prendre"
texte "$H/Documents/.brouillon-caché.txt" "Fichier caché"
alea  "$H/Musique/Groupe inventé/album/01 - ouverture.flac" 6000
alea  "$H/Musique/Groupe inventé/album/02 - reprise.flac" 5500
alea  "$H/Vidéos/anniversaire-2021.mp4" 18000

# Un nom très long, pour les colonnes coupées et le défilement horizontal.
texte "$H/Documents/un-nom-de-fichier-vraiment-tres-tres-long-pour-voir-comment-il-est-coupe-dans-les-colonnes.txt" "long"

# --- Gros fichiers ---------------------------------------------------------------
zeros "$H/Téléchargements/distribution-inventee-24.04-amd64.iso" 40000
zeros "$H/VMs/debian-essai/disque.qcow2" 30000
alea  "$H/Téléchargements/archive-photos-2019.zip" 12000
alea  "$H/Téléchargements/installeur-appli.AppImage" 8000

# --- Doublons ----------------------------------------------------------------------
alea "$H/Téléchargements/facture-mars.pdf" 300
cp   "$H/Téléchargements/facture-mars.pdf" "$H/Documents/administratif/facture-mars.pdf"
cp   "$H/Téléchargements/facture-mars.pdf" "$H/Documents/administratif/facture-mars (1).pdf"
alea "$H/Vidéos/mariage-cousine.mp4" 9000
mkdir -p "$H/Sauvegardes/clé-usb-2022"
cp   "$H/Vidéos/mariage-cousine.mp4" "$H/Sauvegardes/clé-usb-2022/mariage-cousine.mp4"
# Dossier identique (copié tel quel) et presque identique (un fichier en plus).
cp -r "$H/Musique/Groupe inventé/album" "$H/Sauvegardes/clé-usb-2022/album"
cp -r "$H/Documents/projet-a" "$H/Sauvegardes/projet-a-copie"
texte "$H/Sauvegardes/projet-a-copie/notes-en-plus.txt" "ajout"
# Même taille, contenu différent : ne doit pas passer pour un doublon.
alea "$H/Téléchargements/meme-taille-1.bin" 500
alea "$H/Téléchargements/meme-taille-2.bin" 500

# --- Projets de développement -------------------------------------------------------
P="$H/Projets"
# Node, récent.
texte "$P/site-vitrine/package.json" '{ "name": "site-vitrine", "version": "1.0.0" }'
texte "$P/site-vitrine/index.js" "console.log('bonjour');"
for m in lodash react express typescript; do alea "$P/site-vitrine/node_modules/$m/index.js" 1500; done
alea "$P/site-vitrine/node_modules/.cache/babel/cache.json" 800
# Node, abandonné depuis longtemps.
texte "$P/vieux-prototype/package.json" '{ "name": "vieux-prototype" }'
for m in jquery moment; do alea "$P/vieux-prototype/node_modules/$m/index.js" 2500; done
# Rust.
texte "$P/outil-rust/Cargo.toml" '[package]
name = "outil-rust"
version = "0.1.0"'
texte "$P/outil-rust/src/main.rs" 'fn main() { println!("bonjour"); }'
alea "$P/outil-rust/target/debug/outil-rust" 6000
alea "$P/outil-rust/target/debug/deps/libexemple.rlib" 9000
texte "$P/outil-rust/target/CACHEDIR.TAG" "Signature: 8a477f597d28d172789f06886806bc55"
# Python avec environnement virtuel.
texte "$P/analyse-donnees/requirements.txt" "pandas
numpy"
texte "$P/analyse-donnees/.venv/pyvenv.cfg" "home = /usr/bin"
alea "$P/analyse-donnees/.venv/lib/python3.12/site-packages/numpy/core.so" 7000
alea "$P/analyse-donnees/__pycache__/analyse.cpython-312.pyc" 40
# Dépôts git (si git est là).
if command -v git >/dev/null; then
  # Trois dépôts propres (dossiers régénérables ignorés, un commit), un avec
  # du travail non commité.
  printf 'node_modules/\n' > "$P/site-vitrine/.gitignore"
  printf 'node_modules/\n' > "$P/vieux-prototype/.gitignore"
  printf 'target/\n' > "$P/outil-rust/.gitignore"
  printf '.venv/\n__pycache__/\n' > "$P/analyse-donnees/.gitignore"
  vieux="$(date -d '2 years ago' -R)"
  for d in site-vitrine outil-rust analyse-donnees vieux-prototype; do
    date_commit="$(date -R)"; [ "$d" = vieux-prototype ] && date_commit="$vieux"
    git -C "$P/$d" init -q
    git -C "$P/$d" add -A
    GIT_AUTHOR_DATE="$date_commit" GIT_COMMITTER_DATE="$date_commit" \
      git -C "$P/$d" -c user.name=ana -c user.email=ana@exemple.invalid \
      -c commit.gpgsign=false commit -q -m "premier jet"
  done
  texte "$P/analyse-donnees/analyse.py" "print('travail en cours')"
  # Deux dépôts poussés vers un « serveur » local ; outil-rust reste sans remote.
  for d in site-vitrine vieux-prototype; do
    git init -q --bare "$H/.serveur-git/$d.git"
    git -C "$P/$d" remote add origin "$H/.serveur-git/$d.git"
    git -C "$P/$d" push -q -u origin HEAD 2>/dev/null
  done
fi
vieillir "2 years ago" "$P/vieux-prototype" "$P/vieux-prototype/package.json"
find "$P/vieux-prototype" -exec touch -a -m -d "2 years ago" {} +

# --- Caches et configuration (XDG par défaut, dans le HOME) ---------------------
alea "$H/.cache/fournisseur-navigateur/Cache/data_0" 6000
alea "$H/.cache/thumbnails/large/a1b2c3.png" 300
alea "$H/.cache/thumbnails/normal/d4e5f6.png" 100
alea "$H/.cache/pip/http/1/2/paquet.whl" 3000
alea "$H/.cache/yarn/v6/paquet.tgz" 2000
alea "$H/.npm/_cacache/content-v2/sha512/ab/cdef" 4000
alea "$H/.cargo/registry/cache/index.crates.io/serde-1.0.0.crate" 2500
alea "$H/.mozilla/firefox/abcd1234.default/places.sqlite" 2000
alea "$H/.cache/mozilla/firefox/abcd1234.default/cache2/entries/0001" 5000
texte "$H/.config/editeur-inventé/settings.json" '{ "theme": "sombre" }'
# Reste d'une appli désinstallée (Restes, onglet Applis).
alea "$H/.config/appli-desinstallee/donnees.db" 1500
alea "$H/.local/share/appli-desinstallee/cache.bin" 2500
find "$H/.config/appli-desinstallee" "$H/.local/share/appli-desinstallee" -exec touch -a -m -d "1 year ago" {} +
# Flatpak et snap.
alea "$H/.var/app/org.exemple.Lecteur/cache/fontconfig/cache-1" 1200
alea "$H/snap/editeur-snap/common/.cache/donnees" 900
# À protéger : ne doit jamais être proposé.
texte "$H/.ssh/id_ed25519" "-----BEGIN OPENSSH PRIVATE KEY----- (factice)"
chmod 600 "$H/.ssh/id_ed25519"

# --- Vieux fichiers ------------------------------------------------------------
alea "$H/Documents/archives-2015/compta-2015.ods" 600
alea "$H/Documents/archives-2015/photos-classe.zip" 4000
find "$H/Documents/archives-2015" -exec touch -a -m -d "9 years ago" {} +

# --- Corbeille non vide (spécification freedesktop) -------------------------------
C="$H/.local/share/Trash"
alea "$C/files/ancien-brouillon.odt" 700
mkdir -p "$C/info"
printf '[Trash Info]\nPath=%s\nDeletionDate=2026-11-02T10:15:00\n' \
  "$H/Documents/ancien-brouillon.odt" > "$C/info/ancien-brouillon.odt.trashinfo"

# --- Liens et cas pénibles ------------------------------------------------------
ln -s "$H/Vidéos" "$H/Bureau-raccourci-videos"
ln -s "$H/n-existe-plus" "$H/lien-casse"
ln -s ../.. "$H/Projets/boucle"
mkdir -p "$H/dossier-illisible"
texte "$H/dossier-illisible/secret.txt" "illisible"
chmod 000 "$H/dossier-illisible"
mkfifo "$H/Projets/tube-nomme" 2>/dev/null || true
mkdir -p "$H/Documents/vide"

# --- Images similaires (si le dépôt est compilable) ---------------------------------
racine="$(dirname "$(dirname "$(realpath "$0")")")"
if command -v cargo >/dev/null && [ -f "$racine/Cargo.toml" ]; then
  (cd "$racine" && cargo run -q --release --example images_factices -- "$H") \
    || echo "(images similaires non créées : l'exemple n'a pas compilé)"
fi

echo "Dossier factice prêt : $H ($(du -sh "$H" 2>/dev/null | cut -f1))"

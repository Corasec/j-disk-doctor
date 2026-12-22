# Contribuer à J Disk Doctor

Ce guide explique comment installer l'environnement de développement, compiler, tester et proposer des changements.

> **État actuel :** voir la section [État](README.md#état) du README et le [backlog](docs/BACKLOG.md).
>
> **Depuis un Mac :** voir [docs/CONTRIBUER-MACOS.md](docs/CONTRIBUER-MACOS.md) (essai et corrections de la version macOS).

## Comprendre le projet d'abord

Lire dans cet ordre :

1. [docs/SCOPE.md](docs/SCOPE.md) : périmètre, modules et **principes non négociables** (sécurité des données).
2. [docs/DECISIONS.md](docs/DECISIONS.md) : décisions prises (stack, droits…) et décisions encore ouvertes.
3. [docs/BACKLOG.md](docs/BACKLOG.md) : jalons et tâches, avec leur statut.

## Prérequis

| Outil | Pourquoi | Installation |
|---|---|---|
| Linux (n'importe quelle distribution) | Seule plateforme visée | — |
| Rust stable (≥ 1.89, voir `rust-version` dans `Cargo.toml`) avec `clippy` et `rustfmt` | Langage du projet | `rustup`, sans `sudo` : voir ci-dessous |
| Compilateur C (`cc`), `make` et `pkg-config` | Certaines dépendances compilent du code C (ex. SQLite intégré) | paquets système, voir ci-dessous |
| git | Gestion des versions | paquets système |
| `gh` (GitHub CLI) *(facultatif)* | Créer la Release d'une version (mainteneur seulement) | paquets système |
| `tmux` | Essayer l'interface dans un vrai terminal piloté par script (essais de bout en bout) | paquets système |
| Un terminal moderne | Couleurs 24 bits et souris (clic, molette) | GNOME Terminal, Kitty, Alacritty, WezTerm… |
| `git-filter-repo` *(facultatif)* | Réécrire l'historique git (retirer des données de tout l'historique, `docs/AUDIT.md` § Réécriture de l'historique) | paquets système (`apt`/`dnf`/`pacman`/`zypper`/`apk` `install git-filter-repo`) |
| Docker | CI locale : essais d'`install.sh`, essais en root dans un conteneur (`scripts/essai-root.sh`), essais des binaires publiés (`scripts/essai-binaires.sh`) ; essayer l'onglet Docker | voir la documentation de Docker pour sa distribution |
| `jq`, `dash`, `binutils` (`readelf`), `python3` | CI locale (binaire de test des essais en root, syntaxe POSIX d'`install.sh`, contrôle des binaires, environnement de Zig) | paquets système |
| `cargo-audit`, `cargo-about` | CI locale : failles connues des dépendances, mentions de leurs licences | sans `sudo` : voir [CI locale](#ci-locale) |
| Rust 1.89 et Rust des binaires, Zig et `cargo-zigbuild` | CI locale : version minimale promise ; binaires publiés (`scripts/compiler-binaires.sh`) | sans `sudo`, versions épinglées : voir [CI locale](#ci-locale) |
| Émulation ARM (`qemu-user-static`, binfmt) | CI locale complète : essayer les binaires aarch64 ; `scripts/essai-tests-arm.sh` | avec `sudo` : voir [CI locale](#ci-locale) |

### Installer les outils système (avec `sudo`)

Une seule commande selon la famille de la distribution :

```bash
# Debian, Ubuntu, Mint, Pop!_OS…
sudo apt install build-essential pkg-config git gh tmux
# Fedora, RHEL, Rocky, Alma…
sudo dnf install gcc make pkgconf-pkg-config git gh tmux
# Arch, Manjaro, EndeavourOS…
sudo pacman -S --needed base-devel git github-cli tmux
# openSUSE
sudo zypper install gcc make pkg-config git gh tmux
# Alpine
sudo apk add build-base pkgconf git github-cli tmux
```

Si `gh` n'est pas dans les dépôts de la distribution (anciennes versions), voir les instructions officielles : <https://github.com/cli/cli#installation>.

### CI locale

Le projet n'a **pas de CI distante** (D-98) : la CI est `scripts/ci-locale.sh`,
lancée sur la machine du développeur. Elle vérifie un commit dans un arbre
propre (`git worktree` dans `~/.cache/j-disk-doctor-ci/`), jamais dans le
dossier de travail : ce qui est vérifié est exactement ce qui est committé.

```bash
scripts/ci-locale.sh                 # niveau rapide, sur HEAD (chaque branche)
scripts/ci-locale.sh --complete      # niveau complet (avant toute fusion dans main)
scripts/ci-locale.sh --commit <réf>  # un autre commit que HEAD
scripts/ci-locale.sh --prerequis     # dit ce qui manque, et comment l'installer
```

| Niveau | Tâches | Durée (machine à 16 fils) |
|---|---|---|
| **rapide** | formatage, clippy, tests ; compilation avec Rust 1.89 ; audit des dépendances ; licences ; essai d'`install.sh` | 2 à 5 min |
| **complet** | le niveau rapide, plus : essais en root (conteneur), les quatre binaires et leur essai sur plusieurs distributions (aarch64 émulé), l'essai complet dans un vrai terminal, la préparation de la publication à blanc | 26 min environ (2026-12-22) |

Les compilations tournent d'abord, en parallèle, chacune dans son dossier
gardé d'une fois sur l'autre ; les essais viennent ensuite, un à un, sur une
machine qui ne compile plus : un essai sensible au temps n'est pas ralenti
par une compilation voisine. Avertissements du compilateur = erreurs
(`RUSTFLAGS=-D warnings`), `--locked` partout.

Le cache (`~/.cache/j-disk-doctor-ci/cibles/`, environ 24 Go : stable,
Rust 1.89, binaires, macOS) se range tout seul : chaque dossier de
compilation garde une signature (empreinte du `Cargo.lock`, version de
Rust de sa chaîne) et il est vidé quand elle change, puisque cargo
recompilerait alors presque tout sous de nouveaux noms en gardant les
anciens. La CI dit la taille du cache à la fin. Pour tout effacer :
`rm -rf ~/.cache/j-disk-doctor-ci/cibles` (la CI suivante recompile tout).

Chaque passage laisse sa trace dans `.git/ci-locale/<commit>/` : un journal
par tâche, `bilan` (tâche, résultat, durée) et `resultat`. Le crochet git
`.githooks/pre-push` **refuse de pousser `main` ou une étiquette `v*`** si
le commit poussé n'a pas de CI complète verte (pour une autre branche, il le
rappelle seulement). À activer une fois par clone :

```bash
git config core.hooksPath .githooks
```

`git push --no-verify` le contourne : à ne faire qu'en connaissance de
cause, la CI locale étant la seule du projet.

**Outils** (une fois par machine). Sans `sudo` :

```bash
cargo install cargo-audit --locked
cargo install cargo-about --locked --features cli
rustup toolchain install 1.89 --profile minimal
# Rust des binaires, version de scripts/rust-binaires.txt :
rustup toolchain install "$(grep -v '^#' scripts/rust-binaires.txt)" --profile minimal \
  --target x86_64-unknown-linux-musl,aarch64-unknown-linux-gnu,aarch64-unknown-linux-musl,aarch64-apple-darwin,x86_64-apple-darwin
# Zig et cargo-zigbuild, versions et empreintes épinglées :
python3 -m venv ~/.local/share/jdd-zig
~/.local/share/jdd-zig/bin/pip install --require-hashes -r scripts/outils-binaires.txt
```

**Émulation ARM** (avec `sudo`), pour essayer les binaires aarch64 dans des
conteneurs : qemu en mode utilisateur, enregistré auprès du noyau
(`binfmt_misc`) avec le drapeau `F`, qui le rend utilisable depuis un
conteneur :

```bash
# Debian, Ubuntu…
sudo apt install qemu-user-static binfmt-support
# Fedora
sudo dnf install qemu-user-static
# Arch
sudo pacman -S qemu-user-static qemu-user-static-binfmt
# openSUSE
sudo zypper install qemu-linux-user
```

Vérifier avec `scripts/ci-locale.sh --prerequis` (il lit
`/proc/sys/fs/binfmt_misc/qemu-aarch64`).

### Installer Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source ~/.cargo/env          # ou ouvrir un nouveau terminal
rustc --version && cargo clippy --version && rustfmt --version
```

Compter environ 1,5 Go pour la toolchain (`~/.rustup`), plus 1 à 3 Go pour le dossier de compilation `target/` du projet.

### Vérifier le terminal

```bash
echo $COLORTERM    # doit afficher truecolor ou 24bit
```

Sans couleurs 24 bits, l'interface reste utilisable mais les couleurs seront approximatives.

## Récupérer et compiler

```bash
git clone git@github.com:Corasec/j-disk-doctor.git
cd j-disk-doctor
cargo build                 # compilation de développement
cargo run                   # lance l'interface (binaire jdd)
cargo build --release       # binaire optimisé : target/release/jdd
cargo install --path .      # installe jdd dans ~/.cargo/bin
```

### Binaires publiés

Les binaires distribués (D-94) sont compilés avec `cargo-zigbuild`, Zig
servant d'éditeur de liens et de compilateur C (SQLite intégré) :

| Variante | Cibles | Tourne sur |
|---|---|---|
| `gnu` (principale) | `x86_64` et `aarch64`, liés contre **glibc 2.28** au plus | Debian 10, RHEL/Alma/Rocky 8, Ubuntu 18.10 et plus récents ; garde NSS (comptes LDAP/SSSD) |
| `musl` | `x86_64` et `aarch64`, **statiques** | Partout, Alpine et conteneurs minimaux compris ; ne voit que les comptes de `/etc/passwd` |

Un binaire compilé avec `cargo build --release` demande la glibc de la
machine qui l'a compilé (AUDIT L4-3) : ce n'est pas lui qu'on publie.

Outils, sans `sudo` (versions et empreintes dans `scripts/outils-binaires.txt`) :

```bash
python3 -m venv ~/.local/share/jdd-zig     # paquet python3-venv sur Debian/Ubuntu
~/.local/share/jdd-zig/bin/pip install --require-hashes -r scripts/outils-binaires.txt
# Rust des binaires et ses cibles, à côté du Rust par défaut (qui n'en a pas besoin) :
rustup toolchain install "$(grep -v '^#' scripts/rust-binaires.txt)" --profile minimal \
  --target x86_64-unknown-linux-musl,aarch64-unknown-linux-gnu,aarch64-unknown-linux-musl,aarch64-apple-darwin,x86_64-apple-darwin
cargo install cargo-about --locked --features cli
```

Les binaires se compilent avec une **version de Rust épinglée**
(`scripts/rust-binaires.txt`), pas avec Rust stable du jour : c'est ce qui
permet de recompiler une ancienne version à l'identique. Si le Rust actif
n'est pas cette version, `compiler-binaires.sh` s'arrête et donne la
commande pour l'installer à côté, sans changer le Rust par défaut
(`rustup toolchain install <version> --profile minimal --target …`).

Compter environ 400 Mo pour Zig, 550 Mo pour les trois cibles Rust de Linux
et 300 Mo pour les deux cibles macOS.

**macOS (D-105, D-114)** : `scripts/compiler-macos.sh` compile jdd pour
les Mac à puce Apple et les Mac Intel, avec les mêmes outils (Zig fournit
ce qu'il faut du système d'Apple), et range chaque binaire dans
`dist-macos/jdd-<version>-<aarch64|x86_64>-macos.tar.gz`, avec les mêmes
contrôles et la même reproductibilité que ceux de Linux
(`scripts/commun-binaires.sh`), et en plus la **signature ad hoc** du
binaire `aarch64` (`scripts/signature-macos.py`, sans Mac : macOS refuse
de lancer un binaire arm64 non signé ; un binaire x86_64 n'en demande pas).
Pas de signature par un certificat d'Apple ni de notarisation (compte
développeur payant) : téléchargé par `install.sh` (`curl`), le binaire se
lance ; téléchargé par un navigateur, macOS le bloque
(`xattr -d com.apple.quarantine jdd` le débloque). Le binaire n'est jamais
lancé : pas de Mac. Ce qui ne peut pas être vérifié sans Mac est refusé sur
Mac (`src/plateforme.rs`, la corbeille par exemple). La CI locale complète
le lance (tâche `macos`) et garde les archives dans
`.git/ci-locale/<commit>/macos/`. **Elles ne sont pas publiées** tant que
l'essai sur un Mac n'a pas réussi (`docs/ESSAI-MACOS.md`) : `dist-macos/`
est à part de `dist/`, que lit la publication, et `install.sh` répond sur
Mac qu'il n'y a pas de binaire et donne la voie `cargo install`.

```bash
scripts/compiler-binaires.sh              # les 4 archives dans dist/ (≈ 2 min chacune)
scripts/compiler-binaires.sh x86_64-musl  # une seule
scripts/essai-binaires.sh                 # essai dans des conteneurs Docker
```

`compiler-binaires.sh` remplace les chemins de la machine qui compile
(dossier personnel, `~/.cargo`, dossier du dépôt) par des noms neutres
(`--remap-path-prefix`, `-ffile-prefix-map`) : sans cela, le binaire garde le
chemin des sources de chaque dépendance, donc le nom du compte. Avec les
dates et les droits fixés dans l'archive, la compilation est
**reproductible** : à commit égal (donc mêmes versions de Rust et de Zig,
épinglées dans `scripts/rust-binaires.txt` et `scripts/outils-binaires.txt`),
l'archive produite chez soi est identique, octet pour octet, à celle
publiée ; chacun peut ainsi vérifier qu'une Release vient bien de ses sources
(vérifié le 2026-12-11 sur `x86_64-musl` ; corrigé le 2026-12-21, D-115 :
la compilation se fait avec un `SOURCE_DATE_EPOCH` **fixe**, la date du
commit ne sert qu'aux dates de l'archive ; sinon `rust-embed`, par `age`,
gravait la date de sa première compilation et un dossier de compilation
déjà rempli ne redonnait pas le même binaire, AUDIT P-2). Pour vérifier une
Release, compiler dans un dossier neuf (`CARGO_TARGET_DIR`). Il contrôle
chaque binaire (architecture ; aucun chemin de la machine ; `gnu` : aucun
symbole au-delà de `GLIBC_2.28` ; `musl` : aucune bibliothèque demandée) et le range dans `dist/jdd-<version>-<arch>-linux-<gnu|musl>.tar.gz`,
avec les licences et `LICENCES-TIERCES.md`. `essai-binaires.sh` lance chacun,
sous le compte `nobody`, dans `almalinux:8` (glibc 2.28, le plancher),
`debian:12`, `almalinux:9`, `ubuntu:latest` (`gnu`), `alpine:latest` et
`busybox:latest` (`musl`) : `--version`, `--help` et un scan complet d'un
dossier factice, index SQLite compris. Il échoue aussi sur un avertissement
« version `GLIBC_…` not found » : une glibc trop vieille pour un symbole
faible laisse démarrer le binaire, mais il n'est pas sûr. Les binaires
`aarch64` sont essayés en émulation : sans qemu enregistré, l'essai seul
les saute, la CI locale complète les exige (`ESSAI_ARM=obligatoire`).

La CI locale complète fait les deux (tâches `binaires` et `essai_binaires`),
dans son arbre propre.

### Publier une version

Pas de CI distante (D-98) : une version se publie depuis la machine du
mainteneur, avec les archives **essayées** par la CI locale complète du
commit étiqueté (elles sont gardées dans `.git/ci-locale/<commit>/publication/`),
sans les recompiler. La Release est créée **en brouillon**, relue, puis
publiée. Pas de « pré-version », même en `0.x` : GitHub ne compte jamais
une pré-version comme la dernière (*latest*), et `install.sh` passe par
`…/releases/latest/download/`. Pas d'attestation de provenance (elle
n'existe qu'avec GitHub Actions) : `install.sh` vérifie la somme SHA-256,
qui protège d'un fichier abîmé, et la compilation reproductible permet à
chacun de recompiler une version et de comparer.

1. Branche `docs/version-<version>` : monter `version` dans `Cargo.toml`
   (puis `cargo build` pour mettre `Cargo.lock` à jour), et dans
   `CHANGELOG.md` remplacer `non publiée` par la date du jour
   (`## [0.1.0] - 2027-01-15`). Fusionner dans `main` comme d'habitude :
   CI locale complète sur le commit de fusion, puis push de `main`.
2. Étiquette annotée sur ce commit de `main` (le crochet `pre-push` exige
   la même CI complète verte) :

   ```bash
   git switch main && git pull
   git tag -a v0.1.0 -m "J Disk Doctor 0.1.0"
   git push origin v0.1.0
   ```

3. `scripts/publier.sh v0.1.0` vérifie l'étiquette (annotée, poussée,
   égale à la version de `Cargo.toml`, commit sur `origin/main`), la CI
   locale complète du commit et ses archives, puis lance
   `scripts/preparer-publication.sh` sur ce commit : section du CHANGELOG
   datée et non vide, quatre archives, `install.sh` joint, `SHA256SUMS` et
   texte de la Release. Tout est rangé dans `.git/publication/v0.1.0/`, et
   le script affiche la commande à lancer.
4. Relire `NOTES.md`, puis créer le brouillon : la commande
   `gh release create … --draft --verify-tag` affichée (jeton `gh` avec le
   droit *Contents: write* sur le dépôt), ou à la main sur GitHub, onglet
   *Releases*, avec les mêmes fichiers.
5. Sur GitHub : relire le brouillon, puis *Publish*.
6. Vérifier depuis une autre machine ou un dossier vide :

   ```bash
   curl -fsSLO https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh
   sh install.sh
   ```

En cas d'erreur avant la publication du brouillon : supprimer le brouillon
et l'étiquette (`git push --delete origin v0.1.0 && git tag -d v0.1.0`),
corriger par une branche, recommencer. Une version publiée ne se republie
pas : on passe à la suivante.

À chaque CI locale complète, la préparation tourne **à blanc**
(`preparer-publication.sh --a-blanc`) : mêmes vérifications, date
« non publiée » acceptée, rien n'est publié.

## Organisation du code

```
src/
├── main.rs        point d'entrée du binaire `jdd` : lit la ligne de commande et délègue
├── lib.rs         déclare les modules (utilisables aussi par les tests de tests/)
├── cli.rs         ligne de commande (clap) : `jdd`, `jdd scan [--privileged]`
├── risque.rs      niveaux de risque (● régén., ▲ vérif., ■ protégé), sans dépendance à l'interface
├── date.rs        dates à l'heure locale (`jiff`) : Journal, Évolution, corbeille, Docker
├── erreur.rs      erreurs du système, de SQLite et de TOML dites en français (AUDIT L3-2)
├── format.rs      tailles, nombres et durées dans la langue de l'interface
├── textes/        langue de l'interface (E9-7) : trait Textes, fr.rs et en.rs
├── ouvrir.rs      ouvrir un fichier ou montrer son dossier (xdg-open, gio, D-Bus FileManager1), S-16
├── preferences.rs préférences retenues d'une session à l'autre (preferences.toml, D-37), exclusions comprises
├── doublons/      doublons : entonnoir taille → identité → empreintes, exemplaire gardé, vérification S-14 ; dossiers.rs : dossiers identiques (E7-4)
├── commande.rs    commande officielle d'une règle : vérification, lancement sans shell, espace gagné
├── types.rs       nature d'un fichier d'après son extension (vidéo, archive, image disque…)
├── caches.rs      caches présents : règles régénérables retrouvées dans l'index
├── journal.rs     journal des actions (journal.sqlite, privé), une ligne par élément traité
├── corbeille/     mise à la corbeille freedesktop, la seule partie qui déplace des fichiers
│   ├── mod.rs         vérifications de dernière minute, .trashinfo, renommage sans écraser
│   ├── contenu.rs     lister les corbeilles (.trashinfo), mesurer, restaurer sans écraser
│   ├── emplacement.rs quelle corbeille (même partition, S-8), ouverte sans suivre les liens
│   ├── verifications.rs identité, montages, programmes en cours (S-4, S-5, S-9)
│   ├── execution.rs   exécuter le panier élément par élément, compte rendu, « libérer » (D-12)
│   └── vidage.rs      suppression définitive dans la corbeille, sans lien ni montage, bilan honnête (S-7)
├── index/         index SQLite du dernier scan complet
│   ├── emplacement.rs où ranger l'index, et pour qui (XDG, sudo/doas/pkexec)
│   ├── ecriture.rs    enregistrement : brouillon privé, copie sans suivre de lien, renommage
│   └── lecture.rs     consultation en lecture seule
├── panier/        le panier (en mémoire), sans action sur le disque
│   ├── mod.rs         ajout, retrait, éléments couverts par un dossier, total
│   └── admissibilite.rs ce qui peut entrer : règles, droits, dépôts git (E4-4)
├── regles/        ce que l'outil sait des dossiers connus (D-24, guide : docs/REGLES.md)
│   ├── mod.rs         lecture et vérification des règles TOML, règle qui s'applique à un chemin
│   ├── motif.rs       résolution de ~ et des variables XDG, motifs `*`
│   └── integrees/     règles fournies (protege, navigateurs, dev, android, systeme, bureau en dernier : à égalité la première gagne), intégrées au binaire
├── scan/          scanner du disque
│   ├── montages.rs    table des montages : quelles partitions scanner (D-20)
│   ├── exclusions.rs  dossiers jamais parcourus, choisis par l'utilisateur (E1-9, D-38)
│   ├── parcours.rs    parcours parallèle, lecture seule (D-19)
│   ├── arbre.rs       résultat en mémoire : dossiers, totaux, gros fichiers
│   ├── progression.rs compteurs partagés pendant le scan
│   └── resume.rs      résumé affiché par `jdd scan`
├── snapshot/      snapshot & migration (M5, docs/SNAPSHOT.md) : manifeste, inventaire de ce qui se réinstalle (E8-3), fichiers de configuration d'après les règles de sauvegarde (`integrees/sauvegarde.toml`, E8-2), écriture de l'archive (`archive.rs`, E8-4)
│   ├── systeme.rs     système d'origine (os-release, architecture, nom de la machine)
│   ├── paquets.rs     paquets installés à la main (bases d'Applis ; dnf/zypper pour rpm), dépôts flatpak
│   ├── depots.rs      dépôts git du dossier personnel : parcours parallèle, adresse sans identifiants
│   ├── outils.rs      versions d'outils (index, onglet Dev), cargo install, extensions VS Code
│   └── images.rs      images de conteneurs d'un registre (docker/podman)
└── ui/            interface terminal (Ratatui)
    ├── onglet.rs  liste des onglets, touches associées
    ├── app.rs     état de l'interface, réaction au clavier et à la souris (testable sans terminal)
    ├── vue.rs     dessin de l'écran à partir de l'état ; enregistre les zones cliquables
    ├── zones.rs   zones cliquables : quelle cible sous la souris ?
    ├── tache_scan.rs  scan en arrière-plan (fil séparé, progression partagée)
    ├── explorateur.rs navigation dans l'index (niveaux, sélection, tri), sans dessin
    ├── vue_explorateur.rs  dessin de l'Explorateur : fil d'Ariane, tableau, fiche
    ├── vue_panier.rs  fenêtres du panier, de confirmation, du compte rendu et de « libérer »
    ├── vue_corbeille.rs vue corbeille et sa confirmation
    ├── vue_commande.rs  confirmation et bilan d'une commande officielle
    ├── curseur.rs     sélection et défilement communs aux listes
    ├── treemap.rs, vue_treemap.rs  disposition des blocs (calcul pur), onglet Treemap
    ├── gros_fichiers.rs, vue_gros_fichiers.rs  onglet Gros fichiers (état, dessin)
    ├── onglet_caches.rs, vue_caches.rs          onglet Caches (état, dessin)
    ├── onglet_doublons.rs, vue_doublons.rs      onglet Doublons (recherche en arrière-plan, groupes, dessin)
    ├── vue_journal.rs onglet Journal
    ├── theme.rs   couleurs (24 bits ou 256 couleurs selon COLORTERM) et styles
    └── aide.rs    contenu de l'onglet Aide
tests/             tests d'intégration
```

**Tests de l'interface et vrai disque.** `App::default()` n'a pas de configuration : le scan y est désactivé. Les tests qui scannent utilisent `App::avec_config` avec un dossier temporaire à scanner et un autre pour l'index. Aucun test ne doit scanner le vrai disque ni écrire dans le vrai index.

Principe : l'**état** (`app.rs`) est séparé du **dessin** (`vue.rs`). Le comportement se teste sans terminal, et le dessin se teste dans un faux terminal (`ratatui::backend::TestBackend`).

**Souris.** Ratatui dessine mais ne sait pas ce qui est cliquable. À chaque dessin, la vue enregistre le rectangle de chaque élément cliquable avec sa *cible* (`Zones`). Un clic en (colonne, ligne) est ensuite traduit en cible par `Zones::cible_en`. Pour rendre un nouvel élément cliquable : l'ajouter à `Cible`, l'enregistrer dans la vue (par exemple avec `ligne_cliquable`), puis gérer la cible dans `App::activer`.

**Messages d'erreur.** Un message dit ce qui s'est passé et quoi faire. Une erreur du système ou d'une bibliothèque n'y est jamais collée telle quelle (`{e}`, `{erreur:#}`, `e.to_string()`, en anglais) : `erreur.fr()` (trait `crate::erreur::EnFrancais`) ou `crate::erreur::chaine(&erreur)` pour une erreur `anyhow`, `crate::erreur::toml` pour un fichier TOML mal écrit. La ligne de commande se lit par `cli::analyser` (aide de `clap` francisée par `cli::commande`), jamais `Cli::parse`.

## Utilisation prévue

| Commande | Rôle |
|---|---|
| `jdd` | Ouvre l'interface terminal (refusée en root). `r` lance un scan, `Échap` l'annule |
| `jdd scan` | Scanne toutes les partitions locales sans interface, affiche un résumé et enregistre l'index |
| `jdd scan <chemin>` | Scanne un seul dossier, sans franchir de point de montage (résumé seulement, l'index n'est pas modifié) |
| `sudo jdd scan --privileged` | Scanne aussi les zones réservées à root (`/var/lib/docker`, `/var/log`…), **en lecture seule**. L'index produit est rendu à l'utilisateur. |

L'interface ne doit **jamais** être lancée en root (décision D-11).

## Vérifications avant chaque commit

```bash
cargo fmt                       # formate le code
cargo clippy --all-targets -- -D warnings   # analyse, tests compris ; aucun avertissement toléré
cargo test                      # tests
```

La [CI locale](#ci-locale) refait ces vérifications, et vérifie en plus que
le projet compile avec la version minimale de Rust annoncée dans
`Cargo.toml` (`rust-version`) ; une branche n'est fusionnée dans `main` que
si sa CI locale complète est verte.

### Dépendances

La tâche « audit » de la CI locale lance `cargo audit --deny warnings` sur
`Cargo.lock` (base RustSec des avis de sécurité, téléchargée à chaque
passage) : un nouvel avis paraît sans que le code change, d'où l'intérêt de
lancer la CI rapide de temps en temps même sans changement. Elle
échoue sur une faille connue, mais aussi sur un paquet retiré par son auteur
(*yanked*) ou déclaré abandonné. Que faire :

- faille ou paquet retiré : `cargo update -p <paquet>` (ou une version plus
  récente dans `Cargo.toml`), puis la suite complète ;
- pas de correction possible, ou avis sans danger pour `jdd` : l'ajouter à
  `.cargo/audit.toml`, **avec son motif**, et le noter dans `docs/AUDIT.md`.

La tâche « licences » produit, avec `cargo about`, les
mentions des licences des bibliothèques incluses dans `jdd`
(`LICENCES-TIERCES.md`, joint aux binaires publiés ; il n'est pas
versionné). Elle échoue si une dépendance
arrive avec une licence absente de la liste `accepted` d'`about.toml` : lire
cette licence, décider si elle convient à un projet MIT OU Apache-2.0, puis
l'ajouter à la liste avec la dépendance en commentaire. En local :

```bash
cargo about generate --locked --fail about.hbs -o LICENCES-TIERCES.md
```

Les actions GitHub sont épinglées à un commit, avec leur version en
commentaire (`uses: actions/checkout@<empreinte> # v4.4.0`) : une étiquette
peut être déplacée par l'auteur de l'action, une empreinte non. Pour passer
à une version plus récente, lire ce qu'elle change, puis relever son
empreinte et l'écrire à la place de l'ancienne, version en commentaire
comprise :

```bash
git ls-remote https://github.com/actions/checkout 'refs/tags/v4*'
```

Pour `dtolnay/rust-toolchain`, on épingle la branche `master` et la version
de Rust se choisit par `toolchain:`.

## Portabilité (D-23, D-103)

`jdd` vise toute distribution Linux, pas la machine de développement. **Pour chaque tâche** (et à la relecture des fonctions déjà faites, E11-5), avant la fusion, on repasse cette liste et on note dans le commit ou le backlog ce qui a été vérifié, et comment :

- **Distributions et gestionnaires** : Debian et Ubuntu (apt, dpkg), Fedora et RHEL (dnf 4 et dnf 5, rpm), Fedora atomiques (rpm-ostree : Silverblue, Kinoite, Bazzite…), openSUSE (zypper), Arch (pacman), Alpine (apk, musl, BusyBox), Void (xbps), Gentoo (portage), NixOS ; snap, flatpak, Nix sur toute distribution. Un outil absent ne doit rien casser : il est détecté, sinon ignoré ou signalé.
- **Démarrage et session** : sans systemd (OpenRC, runit, s6), sans bureau (SSH, console), sans D-Bus.
- **Systèmes de fichiers** : ext4, **btrfs** (un sous-volume a son propre `st_dev` sans être un point de montage : les montages se lisent dans la table des montages, jamais en comparant `st_dev`), XFS, ZFS, F2FS, tmpfs, overlayfs ; réseau (NFS, CIFS, sshfs : lent, coupé, droits différents) ; FAT et exFAT (ni droits, ni liens, casse ignorée) ; FUSE. `/home` ou `/var` sur une partition séparée. Noms non UTF-8, liens symboliques et physiques, chemins très profonds.
- **Emplacements** : variables XDG déplacées, applis en flatpak (`~/.var/app`) et en snap (`~/snap`), variables propres aux outils (`CARGO_HOME`, `PIPX_HOME`…).
- **Machine** : aarch64 autant que x86_64, glibc et musl, langue de l'interface.
- **macOS (D-105, D-108)** : un appel propre à Linux (`/proc`, `statx`, `xdg-open`, `systemctl`…) ne s'écrit qu'à une couture de la carte de `src/plateforme.rs` ; `tests/coutures.rs` le vérifie. La compilation pour macOS (`scripts/compiler-macos.sh`) doit rester sans avertissement.
- **Vérifier pour de vrai** quand c'est possible : un conteneur Docker de chaque famille concernée (images listées dans `docs/AUDIT.md` § Téléchargements) ; sinon, l'écrire franchement (« lu d'après la documentation, non essayé sur… »). `scripts/essai-distros.sh` le fait pour `jdd snapshot --list` sur neuf distributions (Debian, Ubuntu, Alma 9, Fedora, openSUSE, Arch, Alpine, Void, Gentoo) avec le binaire musl (`SEULES='void|gentoo'` pour n'en lancer que certaines) ; il demande le réseau dans les conteneurs (installation de paquets), donc il n'est pas lancé par la CI locale : à lancer à la main quand on touche à la lecture des paquets ou des dépôts. `scripts/essai-age.sh` vérifie, dans un conteneur Debian 12, que le `secrets.age` de `jdd snapshot --secrets` s'ouvre avec l'outil `age` officiel (réseau aussi : à lancer quand on touche au chiffrement des secrets). `scripts/essai-restauration.sh` fait un snapshot sur une distribution et le restaure sur une autre, par `jdd restore` puis par le script de `jdd restore --script` (Debian → Ubuntu, Debian → Arch, Debian → Alpine, Fedora → Alma ; `PAR=jdd` ou `PAR=script` pour un seul ; réseau : à lancer quand on touche à la restauration). `scripts/essai-homebrew.sh` installe quelques formules et un cask dans l'image officielle `homebrew/brew` et vérifie que l'onglet Applis les lit (réseau : à lancer quand on touche à la lecture de Homebrew). `scripts/essai-systemd.sh` lance `jdd schedule` sous un vrai systemd dans un conteneur (session utilisateur, dossiers XDG déplacés dans le shell) et vérifie minuteries, index du scan planifié et `--stop` (réseau la première fois pour l'image : à lancer quand on touche à `src/planification.rs`). `scripts/essai-tests-arm.sh [MOTIF]` lance toute la suite de tests sur **aarch64** : binaires de test compilés pour aarch64 musl (zigbuild, Rust de `scripts/rust-binaires.txt`, cible `rustup target add aarch64-unknown-linux-musl`), lancés un par un dans une Alpine arm64 sous qemu, au nom d'un compte ordinaire. Il faut qemu pour arm64, comme pour la CI complète (§ [CI locale](#ci-locale)). Environ 15 min ; la cible pèse ~13 Go (`target/essai-arm`, à supprimer ensuite) ; image locale `jdd-essai-arm`. Hors CI : à lancer avant une version, et quand on touche aux appels bas niveau (tailles, alignement, ordre des octets).

## Textes de l'interface (français et anglais)

Tout texte affiché passe par `crate::textes` (E9-7, D-97). `textes::t()`
donne le catalogue de la langue en cours ; chaque texte est une méthode,
écrite pour le français (`Francais`) **et** l'anglais (`Anglais`), sinon le
code ne compile pas. Les textes sont rangés par domaine, un trait par
fichier, les deux langues côte à côte pour relire une traduction à côté
de l'original :

- `mod.rs` (trait `Textes`, qui réunit tous les autres), `fr.rs`, `en.rs` : nombres, dates, ligne de commande ;
- `cadre.rs` : barres, onglets, accueil, titres des fenêtres, Réglages ; les mots courts des barres de touches sont une énumération (`Mot`, `Touche` pour Entrée/Enter, Échap/Esc…) ;
- `aide.rs` : le contenu de l'onglet Aide, une table par langue (un test vérifie qu'elles ont les mêmes sections et les mêmes touches) ;
- `messages.rs` : messages généraux (scan, rescan, exclusions, journal) ;
- `erreur.rs` : erreurs du système et des bibliothèques (`erreur.texte()`) ;
- `preferences.rs`, `scan.rs` : fichier de préférences, sortie de `jdd scan` et messages hors de l'interface.

Un test en anglais met **son** fil en anglais sans toucher aux autres :
`let _anglais = textes::pour_ce_test(Langue::Anglais);` (la langue revient
quand la garde disparaît). Règles :

- un texte entier par méthode, avec ses paramètres (`fn fichiers_trouves(&self, n: u64) -> String`) ; jamais une phrase recollée par morceaux, l'ordre des mots change d'une langue à l'autre ;
- tailles, nombres, dates et pluriels par `crate::format` (`format::taille`, `format::pluriel`…), qui suit la langue ;
- même largeur dans les deux langues pour ce qui va dans une colonne (les tests le vérifient pour les âges et les dates) ;
- les raccourcis clavier ne changent pas avec la langue (seul le nom affiché de certaines touches change : Entrée/Enter, Échap/Esc, Espace/Space) ;
- les clés du fichier de préférences restent en français dans les deux langues.

La langue : réglage « langue » (`auto`, `fr`, `en`), sinon `LC_ALL`, puis
`LC_MESSAGES`, puis `LANG` (`fr…` : français ; tout le reste : anglais).

## Tests

Les tests doivent être **clairs** : on doit comprendre ce qui est vérifié rien qu'en lisant leur nom.

**Jamais de données personnelles** dans les tests, la doc ou les maquettes : pas de vrais chemins de
sa machine (`/home/<compte>/…`, noms de ses dossiers et fichiers), pas de noms de ses projets ni de ses
logiciels installés. Uniquement des exemples inventés (utilisateur `ana`, `~/Documents/projet-a/…`).
Les tests travaillent dans des dossiers jetables (`tempfile`) et ne lisent rien de la vraie machine.

- **Nom = comportement attendu**, en français, en `snake_case` : `un_fichier_modifie_depuis_le_scan_est_ignore`, et non `test_check_2`.
- **Structure préparer / agir / vérifier**, avec ces trois blocs visibles (séparés par une ligne vide ou un commentaire).
- **Un comportement par test**. Des messages d'échec explicites (`assert!(cond, "pourquoi")`).
- **Où** : tests unitaires dans le module (`#[cfg(test)] mod tests`), tests d'intégration dans `tests/`.
- **Données** : uniquement des arborescences créées pour le test dans un dossier temporaire (crate `tempfile`). Jamais de dépendance à la machine du développeur.
- **Priorité** : les comportements de sécurité (panier, corbeille, chemins protégés, dépôts git non poussés, revérification avant action) sont couverts avant tout le reste.

- **Langue** (E9-7) : les tests sont en français. Les tests unitaires et ceux qui construisent une `App` le sont d'office (personne n'y choisit de langue) ; ceux qui lancent le vrai binaire posent `LC_MESSAGES=fr_FR.UTF-8` et retirent `LC_ALL` (`scripts/essai-terminal.sh` aussi), sinon la langue de la machine décide. Un test en anglais impose la langue à **son fil seulement** (`textes::pour_ce_fil(Some(Langue::Anglais))`, remis à `None` à la fin) : les tests tournent en parallèle.

Une tâche de code n'est terminée qu'avec ses tests.

### Quels tests, quand

Trois niveaux, du plus rapide au plus complet :

| Quand | Quoi |
|---|---|
| **Pendant le travail** | les tests du module touché (`cargo test <nom>`), `cargo clippy` |
| **Avant de pousser une branche** | `scripts/ci-locale.sh` (niveau rapide) ; dans `scripts/essai-terminal.sh`, les scénarios de la fonction touchée et de ses voisines (`--seul …`), à toutes les tailles |
| **Avant chaque fusion dans `main`** | `scripts/ci-locale.sh --complete` sur le commit de fusion : tout, script d'essai complet, essais en root, binaires et compilation pour macOS compris |

La CI complète lance le script d'essai **complet** : une régression d'interface ailleurs que dans la fonction touchée se voit avant d'arriver sur `main`.

### Ressources de la machine pendant les tests

Les compilations Rust sont gourmandes : un `rustc` en mode optimisé prend
souvent près de 1 Go, et `cargo` lance par défaut autant de compilations
que de cœurs. La CI complète compile **plusieurs chaînes en même temps**
(stable, binaires publiés, macOS). Sur une machine où la mémoire manque, le
noyau ou `systemd-oomd` tue alors **le terminal entier**, sans message, avec
tout ce qui y tourne (session de travail comprise). Ces règles valent sur
n'importe quelle machine : elles ne supposent ni un nombre de cœurs ni une
taille de mémoire.

1. **Avant** : fermer les applications lourdes (navigateurs, messageries,
   machines virtuelles) et regarder la mémoire libre (`free -h`). Si
   l'échange (swap) est déjà très occupé, la marge est plus faible
   qu'elle n'en a l'air.
2. **Limiter le parallélisme** d'après la machine, pas une valeur fixe :
   `scripts/surveiller-machine.sh --conseil <chaînes>` propose
   `CARGO_BUILD_JOBS` d'après les cœurs et la mémoire disponible (compter
   1 chaîne pour `cargo test`, 2 pour `scripts/ci-locale.sh`, 3 pour
   `scripts/ci-locale.sh --complete`). `cargo` et les scripts du dépôt
   respectent cette variable ; `RUST_TEST_THREADS` limite les tests lancés
   en même temps.
3. **Une étape lourde à la fois** : ne pas enchaîner dans une même commande
   les tests, la compilation des binaires et celle pour macOS ; ne pas
   lancer deux CI ou deux scripts d'essai en même temps.
4. **Surveiller** pendant les étapes longues :
   `scripts/surveiller-machine.sh <journal>` en arrière-plan relève toutes
   les 10 s la mémoire disponible, l'échange, la charge et la température.
   Il arrête les compilations (`cargo`, `rustc`, `zig`) si la mémoire
   disponible passe sous un seuil (10 % de la mémoire, au moins 1,5 Go),
   **avant** que le système ne tue le terminal. Si le garde-fou s'est
   déclenché, baisser `CARGO_BUILD_JOBS` et relancer.
5. **Garder les résultats dans des fichiers** : les sorties longues vont
   dans un journal, et pas seulement à l'écran, pour qu'une coupure ne
   fasse pas perdre ce qui est déjà vérifié.
6. **Température** (portables surtout) : des pics brefs à la fin de
   l'édition des liens sont normaux. Si le processeur reste longtemps près
   de sa limite, le système ralentit ; baisser `CARGO_BUILD_JOBS`.
7. **Après** : arrêter le relevé, vérifier qu'il ne reste aucun processus
   lancé par les essais (`pgrep -a -u "$USER" -f 'cargo|rustc|tmux|jdd'`)
   ni de dossier jetable, et supprimer les gros dossiers de compilation
   temporaires qui ne servent plus.

**Après une coupure sans avertissement**, chercher la cause dans le journal
du système avant de relancer :
`journalctl --since "<heure>" | grep -iE "oom|out of memory|killed"`. Une
ligne « systemd-oomd … Killed … vte-spawn » ou « Out of memory: Killed
process » montre un manque de mémoire. Relancer alors avec moins de tâches
en parallèle, et non à l'identique.

### Essai dans un vrai terminal

Les tests d'interface dessinent l'écran en mémoire. Pour voir l'application telle qu'elle tourne vraiment (touches, rafraîchissement, messages), `scripts/essai-terminal.sh` la lance dans `tmux`, lui envoie des touches et vérifie l'écran à chaque étape :

```bash
cargo build --release && scripts/essai-terminal.sh
```

Il ne touche à rien de la machine : environnement vide (`env -i`), `HOME` et dossiers XDG dans un dossier jetable supprimé à la fin (même en cas d'échec), dossier personnel factice aux noms inventés, aucune exécution du panier. La variable **`JDD_RACINE_SCAN=<dossier>`**, prévue pour ces essais, fait scanner ce seul dossier au lieu du disque, à l'interface comme à `jdd scan` sans dossier (qui écrit alors l'index, comme l'interface) ; **`JDD_RACINE_SYSTEME=<dossier>`** fait lire à `jdd snapshot` ce faux système (bases de paquets, `/etc`) au lieu de `/` ; **`JDD_ESSAI_PLANTAGE=1`** fait planter exprès le fil du scan, pour vérifier que l'interface continue et que le terminal reste en bon état. Chaque fonction d'interface nouvelle y ajoute son scénario. Le script essaie aussi **plusieurs tailles de terminal** (80×24 pour un petit portable, 120×32, 200×50 pour un grand écran, D-39) : une fonction se juge à chacune.

Chaque scénario est une fonction `scenario_<nom>`, précédée d'un commentaire `# --- Scénario : <titre>`. Il tourne dans son propre processus, avec son propre dossier jetable et son propre serveur `tmux` : plusieurs scénarios peuvent tourner en même temps sans se gêner. Options :

```bash
scripts/essai-terminal.sh --liste                 # les scénarios, avec leur titre
scripts/essai-terminal.sh --seul theme            # ceux dont le nom contient « theme »
scripts/essai-terminal.sh --seul molette,tailles  # plusieurs motifs
scripts/essai-terminal.sh -j 8                    # 8 à la fois (4 par défaut ; -j 1 : l'un après l'autre)
scripts/essai-terminal.sh --seul theme --ecrans   # montre aussi les écrans d'un scénario réussi
```

Après chaque touche ou clic, le script attend que l'écran change (0,6 s au plus) plutôt qu'une pause fixe ; pour un texte qui doit finir par apparaître (fin d'un scan…), utiliser `attendre`. Une ligne `OK` ou `ÉCHEC` s'affiche dès qu'un scénario se termine ; les écrans capturés d'un scénario en échec sont toujours affichés en entier. Le script sort en erreur si un scénario échoue, ou si un `jdd` lancé par les essais leur survit.

Pour essayer **à la main** sur des données réalistes (parcours utilisateur, `docs/AUDIT.md`), `scripts/dossier-factice.sh <dossier>` fabrique un dossier personnel factice d'environ 240 Mo : projets de développement avec dépôts git, caches, gros fichiers, doublons, images similaires, vieux fichiers, noms difficiles, liens, dossier illisible, corbeille non vide. Le lancer ensuite avec `env -i HOME=<dossier> JDD_RACINE_SCAN=<dossier> …` (commande complète en tête du script) ; pour le supprimer : `chmod -R u+rwx <dossier> && rm -rf <dossier>`.

### Essai d'`install.sh`

`scripts/essai-install.sh` essaie le script d'installation (D-95) dans des
conteneurs Docker (debian:12, almalinux:8, ubuntu, alpine, busybox, et
bash:3.2 où il tourne sous `bash --posix` 3.2.57, le `/bin/sh` de macOS), sous
`nobody` puis en root, contre une Release factice locale (`JDD_SOURCE`,
faux `jdd`) : installation, variante détectée, « déjà à jour », mise à
jour, somme abîmée refusée sans rien changer, architecture inconnue
refusée (`JDD_ARCH`), glibc trop vieille → musl (`JDD_GLIBC`), `PATH`
signalé, désinstallation qui garde puis efface les données, `--systeme` ;
et macOS simulé (`JDD_OS=Darwin`, D-114) : archive Mac, `--gnu` refusé,
version sans binaire Mac refusée avec la voie `cargo install`, tâches
launchd retirées ; système inconnu refusé.
Moins d'une minute ; la CI locale le lance à chaque passage (tâche `install`).
`install.sh` est écrit en `sh` POSIX (pas de bash) : il doit tourner sous
`dash`, l'`ash` de busybox et le bash 3.2 de macOS.

### Essais en root (vrais montages)

Quelques garanties ne s'essaient qu'avec de vrais montages, qui demandent root : un dossier monté (*bind*) dans la corbeille ne doit jamais être vidé (S-5, `tests/vidage_montages.rs`) ; une copie qui partage ses blocs (« reflink ») ne doit pas compter comme de la place libérée (D-105, `tests/copies_partagees.rs`, sur un vrai btrfs et un vrai XFS créés dans des fichiers image, puis le scénario `copies_partagees` de `scripts/essai-terminal.sh` dans un vrai terminal sur chacun). Ces tests sont marqués `#[ignore]` : `cargo test` ne les lance pas. En local, on ne les lance **jamais avec `sudo` sur sa machine**, mais dans des conteneurs Docker jetables (celui des copies partagées est `--privileged`, pour monter les images par un périphérique « loop » ; le montage disparaît avec lui) :

```bash
scripts/essai-root.sh
```

La CI locale complète les lance ainsi (tâche `root`).

### Vérifier l'exactitude du scanner

Les totaux de `jdd scan` doivent être identiques à ceux de GNU `du` (version 9 ou plus) sur une partition :

```bash
du -sxB1 /usr     # taille sur disque, en octets
du -sxb /usr      # taille apparente (les dossiers comptent pour 0)
```

## Règle de sécurité pour le développement

L'outil supprime des fichiers. Pendant le développement :

- **Ne jamais tester une suppression sur de vraies données.** Les tests créent leurs fichiers dans des dossiers temporaires jetables (crate `tempfile`).
- Pour essayer l'interface à la main, scanner un dossier de test plutôt que `/`.
- Toute suppression passe par le panier puis la corbeille (voir les principes dans [docs/SCOPE.md](docs/SCOPE.md)). Ne jamais ajouter de chemin de code qui supprime directement.
- **Afficher un nom de fichier** toujours via `format::nom_affichable` (ou `ajuster`, qui l'utilise) : un nom Linux peut contenir des caractères de contrôle ou des séquences d'échappement du terminal.

## Workflow git

Le but est une **traçabilité complète sur GitHub** : chaque branche et chaque merge y sont visibles. La vérification, elle, se fait en local ([CI locale](#ci-locale)).

1. Partir de `main` à jour : `git switch main && git pull`.
2. Créer une branche par sujet :
   - `feat/<sujet>` pour une fonctionnalité ;
   - `fix/<sujet>` pour une correction de bug ;
   - `docs/<sujet>` pour de la documentation ;
   - `chore/<sujet>` pour l'outillage ou la CI.
3. Committer, puis **pousser la branche** : `git push -u origin <branche>`.
4. Avant de merger, vérifier :
   - formatage, clippy et tests (§ Vérifications avant chaque commit) ;
   - **systématiquement, quand c'est possible, la nouvelle fonction dans un vrai terminal** : ajouter son scénario à `scripts/essai-terminal.sh` et le lancer, avec ceux des fonctions voisines (§ Quels tests, quand ; § Essai dans un vrai terminal) ;
   - la CI locale rapide de la branche, verte (`scripts/ci-locale.sh`).
5. Une fois le travail terminé et vérifié, merger dans `main` **avec un commit de merge**, lancer la CI locale complète sur ce commit, puis seulement pousser `main` (le crochet `pre-push` le refuse sinon) :
   ```bash
   git switch main
   git merge --no-ff <branche>
   scripts/ci-locale.sh --complete
   git push origin main
   ```
   Si la CI complète est rouge : `git reset --hard origin/main` (la fusion n'était pas poussée), corriger sur la branche, recommencer.
6. Passer à la tâche suivante seulement après ce merge.

**En train** (D-126, 2026-12-22) : plusieurs branches peuvent partager **une seule** CI complète, qui est longue. Chaque branche du train suit les étapes 1 à 4 (CI rapide verte, essais ciblés, branche poussée), puis elle est fusionnée `--no-ff` dans `main` **en local**, et la branche suivante part de ce `main` local. Après la dernière branche, une CI complète sur le dernier commit de fusion, puis le push de `main` : le crochet `pre-push` ne vérifie que ce commit. Le contenu du train est annoncé avant de commencer. Si la CI complète est rouge, on cherche la fusion en cause et on la corrige sur une branche du même train. Une version (`docs/version-*`) a toujours sa propre CI complète : ses archives deviennent la Release.

Messages de commit : en français, préfixés comme les branches (`feat:`, `fix:`, `docs:`, `chore:`), avec une première ligne courte qui dit ce qui change.

Mettre à jour les statuts dans [docs/BACKLOG.md](docs/BACKLOG.md) et [docs/DECISIONS.md](docs/DECISIONS.md) dans la même branche que le travail correspondant.

# Essai sur un Mac

jdd se compile pour macOS (`scripts/compiler-macos.sh`, D-107, D-114), mais
tout ce qui suit a été écrit **sans Mac** (D-105), d'après la documentation
d'Apple.
Cette fiche dit quoi vérifier sur un vrai Mac, et comment ; comment s'organiser (accès, branches, corrections) : `docs/CONTRIBUER-MACOS.md`. Elle grossit à
chaque branche macOS ; la carte des coutures en tête de `src/plateforme.rs`
dit où se trouve chaque version Mac dans le code.

Règles, comme sous Linux : **jamais sur ses vrais dossiers**. Travailler dans
un dossier jetable, avec les données de jdd redirigées :

```sh
export BROUILLON="$(mktemp -d)"
export XDG_DATA_HOME="$BROUILLON/donnees" XDG_CONFIG_HOME="$BROUILLON/config"
```

Pour chaque point : noter « ✅ », ou ce qui s'est passé (message exact,
capture d'écran), la version de macOS et le type de Mac (Intel ou Apple).

## 0. Compiler et lancer les tests

- [ ] `cargo build --release` puis `cargo test` : noter **chaque test qui
  échoue** (nom et message). Certains sont propres à Linux et peuvent
  échouer pour une bonne raison : ils seront marqués comme tels.

## 1. Volumes et scan (`feat/macos-socle`)

- [ ] `jdd scan` (tout le disque) : le résumé dit **une** partition scannée,
  `/`, et écarte `/System/Volumes/Data`, `VM`, `Preboot`… comme « volume du
  système macOS ». Le total est proche de l'espace occupé que donne « À
  propos de ce Mac › Stockage » (ou `df -h /`), sans compter deux fois.
- [ ] `/Users/<vous>` apparaît bien dans l'Explorateur (les « firmlinks »
  sont suivis).
- [ ] Une clé USB branchée est écartée comme « support amovible » ; un
  partage réseau (SMB) comme « montage réseau ».
- [ ] La fiche d'un fichier : sa date d'ouverture est suivie de « (à un
  jour près) », comme sous Linux en `relatime`. Vérifier que c'est vrai :
  `stat -f %Sa fichier`, lire le fichier (`cat fichier > /dev/null`), puis
  `stat -f %Sa fichier` à nouveau. Si la date change à **chaque** lecture,
  la noter : la valeur `STRICTATIME` (`0x80000000`) de
  `src/scan/montages.rs` est alors à revoir.

## 2. Ouvrir, montrer dans le Finder (`feat/macos-socle`)

- [ ] `o` sur une photo : elle s'ouvre dans Aperçu (ou l'application par
  défaut).
- [ ] `O` sur un fichier : le Finder s'ouvre, le fichier **sélectionné**.
- [ ] `o` sur une application (`/Applications/Calculator.app`) ou un fichier
  `.command` : **refusé** (« c'est un programme ou un script »), rien ne se
  lance. `O` la montre dans le Finder.
- [ ] Depuis une connexion SSH : `o` répond « pas de session graphique ».

## 3. Presse-papiers et notification (`feat/macos-socle`)

- [ ] `C` sur une commande (onglet Caches) : le message dit « Commande
  copiée (pbcopy) » ; Cmd+V la colle dans un éditeur.
- [ ] Alerte « disque presque plein » : régler le seuil très haut dans les
  Réglages (pour qu'elle se déclenche), puis `jdd check`. Une notification
  apparaît (Terminal peut demander l'autorisation d'envoyer des
  notifications la première fois). Remettre le seuil ensuite.

## 4. Scans planifiés (`feat/macos-socle`)

- [ ] `jdd schedule` : deux fichiers `jdd.check.plist` et `jdd.scan.plist`
  dans `~/Library/LaunchAgents/`, et `plutil -lint` les dit valides :
  `plutil -lint ~/Library/LaunchAgents/jdd.*.plist`.
- [ ] `launchctl print gui/$(id -u)/jdd.check` répond ; `jdd schedule
  --status` dit les deux tâches actives.
- [ ] `launchctl kickstart gui/$(id -u)/jdd.check` lance une vérification
  (rien de visible si le disque n'est pas presque plein).
- [ ] `jdd schedule --stop` : les fichiers disparaissent, `launchctl print`
  ne trouve plus les tâches.

## 5. Copies APFS (`feat/macos-socle`)

Dans le dossier jetable (sur le disque interne, APFS) :

```sh
mkdir -p "$BROUILLON/copies" && cd "$BROUILLON/copies"
head -c 50000000 /dev/urandom > original.bin
cp -c original.bin clone.bin     # clone APFS : aucun bloc en plus
cp original.bin copie.bin        # vraie copie
jdd scan "$BROUILLON/copies"
```

- [ ] Onglet Doublons, recherche : le groupe montre `clone.bin` comme
  « partagé, gain 0 », et `copie.bin` avec un gain de 48 Mo environ.
- [ ] La fiche du groupe dit « partagés avec un clone APFS ».
- [ ] Espace sur le groupe : seule `copie.bin` va au panier.
- [ ] Si le gain affiché ne correspond pas : noter ce que donne
  `stat -f '%z %b' *.bin` (taille et blocs de 512 octets).

## 6. Corbeille (`feat/macos-corbeille`, D-110)

La corbeille de jdd sur Mac est **désactivée tant que cet essai n'est pas
fait**. Elle ne marche qu'avec la variable `JDD_ESSAI_MACOS=1`, à n'utiliser
**que pour cet essai**, sur le dossier jetable.

- [ ] Sans la variable : mettre un élément à la corbeille est refusé (« la
  corbeille de jdd n'a pas encore été essayée sur macOS »), rien ne bouge.

Ensuite, avec la variable (`export JDD_ESSAI_MACOS=1`), dans le dossier
jetable :

```sh
mkdir -p "$BROUILLON/essai/a" && cd "$BROUILLON/essai"
head -c 3000000 /dev/urandom > a/gros.bin
echo bonjour > a/petit.txt
jdd scan "$BROUILLON/essai" && jdd
```

- [ ] Mettre `a/gros.bin` au panier, puis à la corbeille : il apparaît dans
  la corbeille du **Finder**, et a disparu de `a/`.
- [ ] Si macOS refuse (« donnez à votre terminal l'Accès complet au
  disque ») : noter le message, accorder l'accès (Réglages Système ›
  Confidentialité et sécurité › Accès complet au disque), relancer, refaire.
- [ ] Onglet Corbeille de jdd : `gros.bin` y est, avec son origine ; les
  éléments que le Finder avait déjà dans sa corbeille **n'y sont pas**.
- [ ] Restaurer `gros.bin` depuis jdd : il revient dans `a/`, et quitte la
  corbeille du Finder. (« Remettre » du Finder ne sait pas le faire : c'est
  attendu.)
- [ ] Le remettre à la corbeille, puis le **vider** depuis jdd : il
  disparaît ; les autres éléments de la corbeille du Finder sont intacts.
- [ ] Ouvrir `a/petit.txt` dans TextEdit, le laisser ouvert, et le mettre à
  la corbeille par jdd : refusé (« des programmes l'utilisent »), il reste
  en place. Si le refus dit que `lsof` n'a pas pu répondre, noter le
  message.
- [ ] Clé USB (ou image disque) jamais utilisée avec la corbeille : y
  copier un fichier, le scanner, le mettre à la corbeille par jdd : refusé
  (« pas de corbeille du Finder sur … »). Mettre un autre fichier de la clé
  à la corbeille **depuis le Finder**, puis recommencer : accepté, il va
  dans `/Volumes/<clé>/.Trashes/<uid>`.
- [ ] Simulation (avant la mise à la corbeille) : elle annonce la bonne
  corbeille (`~/.Trash` ou `.Trashes/<uid>`).

À la fin : `unset JDD_ESSAI_MACOS`, vider le dossier jetable.

## 7. Règles (`feat/macos-regles`, D-111)

Les règles du Mac (`src/regles/integrees/macos.toml`, et `chemins_macos` dans
les autres fichiers) sont écrites d'après la documentation : ici, on vérifie
qu'elles reconnaissent les bons dossiers. **Scanner son dossier personnel est
sans risque** (lecture seule, index rangé dans `$BROUILLON`) ; ne **rien**
mettre au panier et ne lancer **aucune** commande pendant cette section.

```sh
jdd scan ~ && jdd
```

- [ ] Sans « Accès complet au disque » pour le terminal : comment jdd montre
  les dossiers que macOS lui cache (`~/Library/Mail`, `Messages`,
  `Safari`…) ? Noter le message. Puis accorder l'accès, rescanner.
- [ ] Onglet Caches : les familles et les tailles sont plausibles ;
  `~/Library/Caches` y est (« Caches des applications »), et, s'ils sont
  installés : Xcode (`DerivedData`, symboles des appareils, simulateurs),
  Homebrew, CocoaPods, Chrome, Firefox, Safari, VS Code, JetBrains.
- [ ] Explorateur, fiche de `~/Library` : « contient un élément protégé »
  (trousseaux, Mail…), le dossier ne peut pas aller au panier.
- [ ] Explorateur, marques de risque : `~/Library/Mail`, `Messages`,
  `Mobile Documents` (iCloud Drive), `CloudStorage`,
  `~/Pictures/*.photoslibrary`, `/Applications`, `/System`, `/Library`,
  `/opt/homebrew` (ou `/usr/local/Cellar`) en **■ protégé** ;
  `~/Library/Containers` et `MobileSync/Backup` en **▲ vérif.** ;
  `~/Library/Containers/<appli>/Data/Library/Caches` en **● régén.**
- [ ] Les **gros dossiers de `~/Library` sans règle** (aucune marque) :
  noter leur chemin, sans le nom de vos fichiers, et leur taille. Ce sont
  les règles à ajouter.
- [ ] Noms des programmes à fermer : Chrome, VS Code, Safari, Xcode et le
  Simulateur ouverts, noter ce que donne
  `ps -A -o comm= | sed 's|.*/||' | sort -u` pour chacun (jdd compare ces
  noms à `fermer_avant`, par exemple « Google Chrome », « Electron »).
- [ ] Commandes officielles : avec `C`, copier celles de Homebrew
  (`brew cleanup --prune=all`) et des simulateurs
  (`xcrun simctl delete unavailable`) **sans les lancer** ; vérifier
  seulement qu'elles existent (`brew cleanup --help`,
  `xcrun simctl help delete`).

## 8. Applications (`feat/macos-applis`, D-112)

L'onglet Applis lit les applis `.app` de `/Applications` et
`~/Applications` (par leur `Contents/Info.plist`) et Homebrew (`Cellar`,
`Caskroom`), sans lancer `brew`. **Ne rien désinstaller** pendant cette
section : `x` ouvre une confirmation, la refuser (`Échap`).

```sh
jdd    # puis 9 (Applis)
```

- [ ] Sous-onglet Paquets, `t` (tous) : les applis de `/Applications`
  sont là avec leur nom affiché (pas le nom du dossier quand ils
  diffèrent), leur version et une taille plausible ; aucune appli d'Apple
  (Safari, Mail…).
- [ ] Origine : « brew cask » pour une appli installée par
  `brew install --cask`, « App Store » pour une appli de l'App Store,
  « ? » pour une appli glissée à la main ou installée par un `.pkg`.
  Noter les applis mal classées (nom de l'appli seulement).
- [ ] Formules Homebrew (« brew ») : seules celles demandées
  (`brew leaves --installed-on-request` pour comparer), versions
  identiques à `brew list --versions`.
- [ ] Un cask sans appli (police, outil en ligne de commande) est listé
  pour lui-même, sous son nom affiché.
- [ ] Fiche d'une appli de cask : « Pour l'enlever : brew uninstall --cask
  <nom> ». `x` propose la commande : **refuser**.
- [ ] Fiche d'une appli de l'App Store ou glissée à la main : `x` ouvre le
  Finder sur l'appli, sélectionnée (rien d'autre ne se passe).
- [ ] Un `Info.plist` illisible ou absent (rare) : l'appli est listée sous
  le nom de son dossier, sans planter.
- [ ] Steam installé : les jeux sont dans le sous-onglet Jeux.

## 9. Traces et restes dans `~/Library` (`feat/macos-restes`, D-113)

Les traces d'une appli (cache, réglages, données…) sont cherchées dans
`~/Library` par son identifiant (`com.exemple.lecteur`) et, dans `Caches`,
`Logs` et `Application Support`, par son nom ; les restes sont ce qui n'y
appartient à aucune appli installée. La liste des dossiers du système à
écarter (`DU_SYSTEME` dans `src/applis/bibliotheque.rs`) est écrite sans
Mac : **c'est surtout elle que cette section corrige**. Ne rien mettre au
panier.

```sh
jdd    # puis 9 (Applis)
```

- [ ] Fiche d'une appli connue (navigateur, éditeur…) : ses traces sont
  les siennes (`Caches/<id>`, `Preferences/<id>.plist`,
  `Application Support/<nom>`, `Containers/<id>`…), avec la bonne nature
  et le bon risque (cache ●, le reste ▲). Noter une trace manquante ou
  d'une autre appli (chemin sans vos noms de fichiers).
- [ ] Sous-onglet Restes : pour chaque reste, est-ce vraiment une appli
  désinstallée ? Noter **chaque faux reste** (dossier du système, d'un
  service d'Apple, d'un outil en ligne de commande) : son dossier de
  `~/Library` et son nom. Ce sont les noms à ajouter à `DU_SYSTEME`.
- [ ] Aucun reste en `com.apple.*`, ni dans `Group Containers`, ni les
  tâches de jdd (`LaunchAgents/jdd.check.plist`, `jdd.scan.plist`).
- [ ] Un vrai reste connu (appli supprimée depuis, glissée hors de
  `/Applications`) : il apparaît, ses entrées de même nom regroupées
  (conteneur et préférences ensemble), marqué ▲.
- [ ] Temps entre l'ouverture de l'onglet Applis (`9`) et l'apparition
  de la liste : noter s'il dépasse quelques secondes.

## 10. Binaire publié et `install.sh` (`ci/binaires-macos`, D-114)

Les archives Mac (`jdd-<version>-<aarch64|x86_64>-macos.tar.gz`) sont
produites par la CI locale complète (`.git/ci-locale/<commit>/macos/`) mais
**pas publiées** : le mainteneur les transmet pour cet essai, avec leur
somme SHA-256. Tout se passe dans `$BROUILLON`, **même le dossier
personnel** pour `install.sh` (sinon il installe dans le vrai
`~/.local/bin`).

```sh
cd "$BROUILLON"
shasum -a 256 jdd-*-macos.tar.gz        # comparer aux sommes transmises
tar -xzf jdd-*-aarch64-macos.tar.gz     # x86_64 sur un Mac Intel
./jdd-*-macos/jdd --version
```

- [ ] La somme correspond.
- [ ] `--version` affiche la version. Sinon, noter le message exact (par
  exemple « ne peut pas être ouvert car le développeur ne peut pas être
  vérifié ») ; puis `xattr -d com.apple.quarantine ./jdd-*-macos/jdd` et
  réessayer : noter si cela suffit.
- [ ] `codesign -dv ./jdd-*-macos/jdd 2>&1` : « Signature=adhoc » pour
  aarch64 ; pour x86_64, « code object is not signed at all » est attendu.
- [ ] Mac à puce Apple avec Rosetta : `arch -x86_64 ./jdd --version` avec
  l'archive x86_64 (facultatif).
- [ ] `install.sh` avec une Release locale, sur le vrai `/bin/sh` :

  ```sh
  mkdir -p rel/latest/download maison
  cp jdd-*-macos.tar.gz rel/latest/download/
  (cd rel/latest/download && shasum -a 256 *.tar.gz > SHA256SUMS)
  HOME="$BROUILLON/maison" JDD_SOURCE="$BROUILLON/rel" sh install.sh
  HOME="$BROUILLON/maison" JDD_SOURCE="$BROUILLON/rel" sh install.sh --desinstaller --effacer-donnees
  ```

  Noter : « Installation de jdd … (aarch64, macos) », le binaire dans
  `maison/.local/bin`, la version vérifiée, le conseil de `PATH` pour zsh,
  puis la désinstallation complète.
- [ ] Sans archive Mac dans la Release (le cas de la v0.1.0, Linux
  seulement) : une Release locale qui ne liste qu'une archive Linux.

  ```sh
  mkdir -p rel2/latest/download
  printf '%064d  jdd-0.1.0-x86_64-linux-gnu.tar.gz\n' 0 > rel2/latest/download/SHA256SUMS
  HOME="$BROUILLON/maison" JDD_SOURCE="$BROUILLON/rel2" sh install.sh
  ```

  Noter le message « pas de binaire macOS » et la commande
  `cargo install --locked --git …` qu'il donne ; la lancer pour de vrai si
  Rust est installé (avec `CARGO_HOME="$BROUILLON/cargo"` pour ne rien
  laisser dans le vrai `~/.cargo`).

## 11. Restauration à la main d'un snapshot (`fix/lisezmoi-busybox`, D-128)

Le `LISEZMOI.txt` d'un snapshot donne une commande `find` + `cp -Pp` pour
copier les réglages sans rien remplacer. Elle est essayée avec les outils
GNU et BusyBox ; reste le `find` et le `cp` de macOS (BSD).

- [ ] Dans le brouillon, un faux snapshot et un faux dossier personnel :

  ```sh
  mkdir -p snap/configs/home/.config/git "snap/configs/home/.config/mon appli" maison2/.config/git
  printf '[user]\n' > snap/configs/home/.config/git/config
  printf 'alias\n' > snap/configs/home/.bashrc
  printf 'x=1\n' > "snap/configs/home/.config/mon appli/réglages.ini"
  ln -s .bashrc snap/configs/home/.profile
  printf 'à moi\n' > maison2/.bashrc
  ```

  Puis, depuis `snap`, la commande copiée **telle quelle** du `LISEZMOI.txt`
  d'un vrai snapshot (`jdd snapshot` sur le Mac, ou `src/snapshot/archive.rs`,
  `COPIER_A_LA_MAIN`), précédée de `HOME="$BROUILLON/maison2"` :

  ```sh
  cd snap && HOME="$BROUILLON/maison2" sh -c '<la commande>'; echo $?; cd ..
  ```

  Noter : code 0 ; `maison2/.bashrc` dit toujours « à moi » ;
  `maison2/.config/git/config` et `maison2/.config/mon appli/réglages.ini`
  copiés ; `readlink maison2/.profile` donne `.bashrc`.

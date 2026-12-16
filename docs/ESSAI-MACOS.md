# Essai sur un Mac

jdd se compile pour macOS (`scripts/compiler-macos.sh`, D-107), mais tout ce
qui suit a été écrit **sans Mac** (D-105), d'après la documentation d'Apple.
Cette fiche dit quoi vérifier sur un vrai Mac, et comment. Elle grossit à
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

## Hors de cette fiche pour l'instant

- La **corbeille** est refusée sur macOS (« pas encore disponible sur
  macOS ») : `feat/macos-corbeille`.
- Règles de nettoyage propres au Mac (`~/Library/Caches`…) :
  `feat/macos-regles`. Onglet Applis : `feat/macos-applis`.

# Snapshot & Migration (module 8, M5)

Transporter son *setup* d'un PC à l'autre : les réglages et la liste de ses outils, pas les données. Décisions D-16, D-17 et D-102 (`docs/DECISIONS.md`). Découpage en branches validé le 2026-12-13 (`docs/BACKLOG.md`, E8).

## En bref

```
jdd snapshot                 # crée jdd-snapshot-<machine>-<date>.tar.gz dans le dossier courant
jdd snapshot --list          # montre ce qui partirait, sans rien écrire
jdd snapshot --secrets       # ajoute les secrets, chiffrés par une phrase de passe
jdd restore <fichier>        # sur la nouvelle machine : étape par étape
jdd restore <fichier> --script restaurer.sh   # écrit le script sans rien lancer
```

Ligne de commande d'abord ; la revue à cocher dans l'interface vient ensuite. Noms en anglais (D-101).

## Le fichier

Une seule archive `jdd-snapshot-<machine>-<AAAA-MM-JJ>.tar.gz`, qui s'ouvre **sans jdd** sur n'importe quel Linux (`tar xzf`) :

| Contenu | Rôle |
|---|---|
| `LISEZMOI.txt` / `README.txt` | Comment restaurer avec jdd, et à la main sans lui |
| `manifeste.toml` | Le système d'origine, la liste de ce qui est à réinstaller, la liste des fichiers sauvegardés (chemin, droits, taille, empreinte) |
| `configs/home/…` | Les fichiers de configuration, en clair, chemins relatifs au dossier personnel |
| `configs/etc/…` | Les fichiers de `/etc` modifiés (dernière branche, E8-2) |
| `secrets.age` | Les secrets, seulement avec `--secrets` : une archive chiffrée par phrase de passe (format `age`, déchiffrable aussi par l'outil `age` seul) |

`tar.gz` plutôt que `tar.zst` : une machine fraîchement installée a toujours `gzip`, pas toujours `zstd`, et des fichiers de configuration pèsent peu.

## Ce qui part : les règles de sauvegarde

Mêmes principes que les règles de nettoyage (`docs/REGLES.md`) : fichiers TOML fournis dans le binaire, remplaçables par les siens dans `~/.config/j-disk-doctor/sauvegarde/*.toml` (même `id` = remplace).

```toml
[[sauvegarde]]
id         = "git"
nom        = "Réglages de git"
famille    = "Dev"
chemins    = ["~/.gitconfig", "~/.config/git"]
decision   = "garder"
c_est_quoi = "Nom, adresse, alias et réglages de git."
```

`decision` :

| Valeur | Effet |
|---|---|
| `garder` | Part dans `configs/` |
| `secret` | Ne part qu'avec `--secrets`, et alors chiffré dans `secrets.age` ; sinon cité dans le manifeste (« non sauvegardé : secret ») |
| `jamais` | Ne part pas, cité nulle part |

**Candidats** : ce qui est caché à la racine du dossier personnel (`~/.*`), le contenu de `~/.config/`, `~/.local/bin/`, `~/.local/share/applications/` et la crontab personnelle (`crontab -l`, gardée en texte). Un candidat qu'aucune règle ne couvre est **à décider** : il ne part pas, `--list` le montre avec sa taille, et on l'ajoute par une règle à soi (en attendant la revue à cocher de l'interface).

**Jamais, sans règle à écrire** : les caches (toute règle de nettoyage `regenerable`), `~/.cache`, la corbeille, les profils de navigateur (mots de passe, cookies), les données de jdd, les sockets, tubes et fichiers spéciaux.

**Plafond** : un élément de plus de 10 Mo ne part pas ; il est signalé (« trop gros pour une configuration : à copier à part »). Réglable par règle (`plafond = "50 Mo"`).

**Liens symboliques** gardés comme liens, jamais suivis.

**Secrets fournis** (`decision = "secret"`) : `~/.ssh` (clés privées ; `config` et `known_hosts` vont avec), `~/.gnupg`, `~/.netrc`, `~/.git-credentials`, `~/.config/gh/hosts.yml`, `~/.npmrc`, `~/.pypirc`, `~/.aws/credentials`, `~/.docker/config.json`, `~/.kube/config`.

## Ce qui est seulement listé (`manifeste.toml`)

Rien n'est copié : on note de quoi le réinstaller (E8-3).

- Paquets installés **à la main** : apt (`apt-mark showmanual`), dnf, pacman (`-Qqe`), apk (`world`), zypper ; snap, flatpak ; Nix (profil de l'utilisateur).
- Dépôts git du dossier personnel : chemin, URL du dépôt distant, branche. Un dépôt sans dépôt distant, ou avec du travail non poussé, est signalé : un `git clone` ne le rendrait pas.
- Outils : versions nvm et paquets npm globaux, outils pipx, `cargo install`, chaînes rustup, extensions VS Code (et VSCodium), SDK Android (paquets de `sdkmanager`), images Docker (nom et étiquette).

## La restauration (D-17)

Le plan est fabriqué **sur la nouvelle machine** : c'est là qu'on connaît sa distribution (`/etc/os-release` : `ID`, `ID_LIKE`, `VERSION_ID`), son architecture et ses gestionnaires.

- **Même famille** (Debian/Ubuntu, Fedora/RHEL, Arch, Alpine, openSUSE, par `ID` et `ID_LIKE`) : les paquets sont réinstallés par le gestionnaire. **Famille différente** : les paquets sont listés « à installer à la main », sans deviner les noms. Snap, flatpak, npm, pipx, cargo, VS Code et `git clone` ne dépendent pas de la distribution.
- **Étape par étape par défaut** : chaque étape montre sa commande ; on répond oui, non (sauter), tout (le reste sans demander) ou quitter. Une étape avec `sudo` rend le terminal comme pour les commandes officielles (D-13) ; `jdd` lui-même ne tourne jamais en root.
- **Échec** : l'étape s'arrête, la sortie de la commande est montrée ; on réessaie, on saute ou on quitte. Les étapes faites sont notées à côté de l'archive : relancer `jdd restore` reprend à la première non faite.
- **Fichiers de configuration** : un fichier absent est posé ; un fichier identique est laissé ; un fichier **différent** déjà présent part à la corbeille (restaurable, au journal) avant d'être remplacé : rien n'est écrasé.
- `--script` écrit un `sh` lisible qui fait la même chose, avec les mêmes confirmations, pour une machine sans jdd ou pour le relire avant.
- Réseau : `jdd` ne se connecte toujours pas (D-95) ; ce sont les commandes officielles lancées (`apt`, `git clone`…) qui téléchargent.

## Essais

Toujours sur un faux dossier personnel et un faux système (faux `os-release`, faux gestionnaires, comme `tests/commun/systeme_factice.rs`). Jamais de snapshot de la vraie machine de l'utilisateur, ni dans le dépôt ni ailleurs.

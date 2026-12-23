# J Disk Doctor

*[English version](README.en.md)*

Application terminal (Rust + Ratatui, pilotable à la souris) pour **comprendre, nettoyer et sauvegarder intelligemment** une machine Linux de développeur.

> Libérer de l'espace sans rien perdre d'important.

L'interface existe en **français et en anglais**. **[Guide des fonctions, écran par écran](docs/GUIDE.md)**.

## Ce que fait l'application

| Onglet | Rôle |
|---|---|
| **1 Explorateur** | Parcourir tout le disque dossier par dossier : tailles, dates, et le risque de chaque dossier connu (cache, données à vérifier, protégé) |
| **2 Treemap** | Voir d'un coup d'œil où part la place |
| **3 Gros fichiers** | Les plus gros fichiers, filtrés par type, taille et âge |
| **4 Caches** | Les caches connus (navigateurs, npm, pip, Gradle, Android…), avec ce qu'on perd en les supprimant |
| **5 Dev** | Les projets et leurs dossiers régénérables (`node_modules`, `target`…), les versions d'outils installées (nvm, pyenv, SDK Android…) et celles qu'aucun projet n'utilise plus |
| **6 Docker** | Images, conteneurs, volumes et cache de build, nettoyés par les commandes du moteur lui-même |
| **7 Doublons** | Fichiers et dossiers identiques, dossiers presque identiques, images similaires (`i`), petits fichiers en double (`f`) |
| **8 Journal** | Tout ce qui est parti à la corbeille ou a été supprimé, et l'évolution de la place occupée |
| **9 Applis** | Les applications installées (paquets, Flatpak, Snap, jeux…) et les restes de celles désinstallées |

**Rien n'est supprimé sans revue.** On met les éléments dans le **panier** (`Espace`), on les relit (`p`, puis `s` pour simuler), et ils partent par défaut à la **corbeille** : on peut les restaurer (`c`). Les éléments protégés (clés SSH, gestionnaires de mots de passe, fichiers système…) n'entrent jamais dans le panier. `jdd` ne lance jamais son interface en root et ne se connecte jamais au réseau.

`?` dans l'application donne toutes les touches ; la souris marche partout.

## État

🟢 **Première version publiée : 0.1.0** (Linux). Ce qui a changé de version en version : [CHANGELOG.md](CHANGELOG.md).

- **Fait** : les 9 onglets ci-dessus, le panier, la corbeille et sa restauration, le journal, les réglages (thème clair ou sombre, langue, exclusions), les règles que vous pouvez compléter ([docs/REGLES.md](docs/REGLES.md)), l'alerte « disque presque plein », et le passage à une nouvelle machine ([`jdd snapshot` et `jdd restore`](#changer-de-machine)).
- **Essayé** surtout sur Ubuntu (ext4, GNOME) ; les binaires sont essayés sur AlmaLinux 8 et 9, Debian 12, Ubuntu, Alpine et BusyBox, en `x86_64` et en `aarch64` ; toute la suite de tests passe aussi sur `aarch64` (en émulation, `scripts/essai-tests-arm.sh`). La lecture des paquets installés (onglet Applis, `jdd snapshot --list`) est essayée sur Debian, Ubuntu, AlmaLinux 9, Fedora, openSUSE, Arch, Alpine, Void et Gentoo (`scripts/essai-distros.sh`). Podman est essayé sur une vraie installation (6.2). Les formats de rpm-ostree, Flatpak, Nix, Bottles et itch sont lus d'après leur documentation, sans essai sur une vraie machine : un retour est bienvenu.
- **À venir** : la version **macOS**. Le code se compile déjà pour macOS, mais n'a pas encore été essayé sur un vrai Mac : elle sortira après cet essai ([docs/CONTRIBUER-MACOS.md](docs/CONTRIBUER-MACOS.md)).

## Installation

Binaires pour Linux `x86_64` et `aarch64`, toutes distributions (glibc 2.28 ou plus récente, ou variante statique musl), installés sans `sudo` dans `~/.local/bin` :

```bash
curl -fsSLO https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh
less install.sh              # facultatif mais conseillé : lire ce qu'on lance
sh install.sh
```

Ou en une ligne, sans relire le script : `curl -fsSL https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh | sh`

| Pour | Commande |
|---|---|
| Mettre à jour | reprendre le dernier `install.sh` (première ligne ci-dessus), puis `sh install.sh --mise-a-jour` |
| Désinstaller | `sh install.sh --desinstaller` (l'index et les préférences sont gardés, sauf si vous répondez « o ») |
| Installer pour tous les comptes | `sh install.sh --systeme` (dans `/usr/local/bin`, `sudo` pour la copie seulement) |
| Une version précise, ou forcer la variante | `sh install.sh --version 0.1.0`, `--musl`, `--gnu` ; toutes les options : `sh install.sh --aide` |

Le script parle français ou anglais, comme `jdd` (d'après `LC_ALL`, `LC_MESSAGES`, `LANG`) ; ses options existent aussi en anglais (`--update`, `--uninstall`, `--system`…). Il vérifie la somme SHA-256 de ce qu'il télécharge. `jdd` lui-même ne se connecte jamais au réseau : pas de mise à jour automatique, c'est vous qui lancez `--mise-a-jour`.

### Depuis les sources

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y   # Rust
git clone https://github.com/Corasec/j-disk-doctor.git && cd j-disk-doctor
cargo install --path .
jdd
```

Prérequis détaillés, compilation, tests et workflow git : voir **[CONTRIBUTING.md](CONTRIBUTING.md)**.

### Changer de machine

```bash
jdd snapshot --list            # ce qui serait gardé, sans rien écrire
jdd snapshot                   # l'archive jdd-snapshot-<machine>-<date>.tar.gz
jdd snapshot --secrets         # avec clés SSH et jetons, chiffrés par une phrase de passe
jdd restore <archive>          # sur la nouvelle machine, étape par étape
jdd restore <archive> --plan   # seulement le plan
```

`jdd snapshot` garde ce qu'il faut pour retrouver son environnement de travail, sans les données : les fichiers de configuration, et la liste de ce qui est à réinstaller (paquets, Flatpak et Snap, dépôts git, outils, extensions, images Docker). L'archive n'est lisible que par vous et s'ouvre sans jdd (`tar xzf`), avec un mode d'emploi. `jdd restore` montre le plan, puis demande avant chaque étape ; rien n'est écrasé (un fichier différent déjà là part d'abord dans la corbeille de jdd), et on peut reprendre là où on s'est arrêté. `--script <fichier>` écrit le même plan en script `sh`, pour une machine sans jdd. Ce qui est gardé se règle par des règles, comme le reste (`jdd snapshot --help`).

### Facultatif : être prévenu quand le disque se remplit

```bash
jdd check            # l'espace libre de chaque partition, tout de suite
jdd schedule           # vérification toutes les heures, scan chaque semaine
jdd schedule --status    # ce qui est planifié
jdd schedule --stop # tout retirer
```

`jdd schedule` installe deux minuteries systemd de votre compte (sans `sudo`, sans service permanent) : une notification de bureau prévient quand il reste à la fois moins de 10 % et moins de 5 Go libres (réglable dans les Réglages), et le scan hebdomadaire tourne en priorité basse, sur secteur seulement, jamais pendant que l'interface est ouverte. Rien n'est planifié tant que vous ne le demandez pas. Sans systemd, `jdd schedule` affiche les lignes à ajouter à votre crontab. La notification passe par `notify-send` (paquet `libnotify-bin` ou `libnotify`), présent sur la plupart des bureaux.

### Facultatif : copier les commandes (touche `C`)

`C` copie dans le presse-papiers la commande de l'élément choisi. Sans outil installé, `jdd` passe par la séquence OSC 52 du terminal (acceptée par beaucoup de terminaux, pas tous : GNOME Terminal et les autres terminaux VTE l'ignorent, et `jdd` le dit). Pour une copie sûre, installez l'outil de votre session : `wl-clipboard` (Wayland) ou `xclip` (X11). On colle ensuite avec Ctrl+Maj+V dans un terminal, Ctrl+V dans un éditeur.

```bash
sudo apt install wl-clipboard xclip            # Debian, Ubuntu
sudo dnf install wl-clipboard xclip            # Fedora
sudo pacman -S --needed wl-clipboard xclip     # Arch
sudo zypper install wl-clipboard xclip         # openSUSE
sudo apk add wl-clipboard xclip                # Alpine
```

## Documentation

- [Guide des fonctions, avec captures d'écran](docs/GUIDE.md) ([English](docs/GUIDE.en.md))
- [Contribuer : installation, développement, workflow](CONTRIBUTING.md)
- [Journal des versions](CHANGELOG.md)
- [Périmètre et principes](docs/SCOPE.md)
- [Backlog](docs/BACKLOG.md)
- [Décisions](docs/DECISIONS.md)

## Sécurité

Une faille qui met des données en danger se signale en privé : voir [SECURITY.md](SECURITY.md).

## Licence

J Disk Doctor est publié sous **MIT OU Apache-2.0**, au choix de qui reprend le code : voir [LICENSE-MIT](LICENSE-MIT) et [LICENSE-APACHE](LICENSE-APACHE). Sauf mention contraire, toute contribution proposée pour être incluse au projet est acceptée sous ces deux licences, sans condition supplémentaire.

Les licences des bibliothèques incluses dans `jdd` sont jointes aux binaires publiés (fichier `LICENCES-TIERCES.md`, produit par `cargo about`).

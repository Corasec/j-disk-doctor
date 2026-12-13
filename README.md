# J Disk Doctor

[![CI](https://github.com/Corasec/j-disk-doctor/actions/workflows/ci.yml/badge.svg)](https://github.com/Corasec/j-disk-doctor/actions/workflows/ci.yml)

*[English version](README.en.md)*

Application terminal (Rust + Ratatui, pilotable à la souris) pour **comprendre, nettoyer et sauvegarder intelligemment** une machine Linux de développeur.

> Libérer de l'espace sans rien perdre d'important.

## Ce que fera l'application

| Module | Rôle |
|---|---|
| **Scan & Explorateur** | Indexer tout le disque, naviguer en treemap / tableau, voir tailles, dates, activité |
| **Gros fichiers** | Lister les plus gros fichiers et dossiers avec filtres (type, âge, taille) |
| **Caches** | Détecter les caches connus (navigateurs, npm, pip, Gradle, Android…) avec niveau de risque |
| **Doublons** | Trouver les fichiers identiques et proposer lequel garder ; images similaires (la même photo redimensionnée, recompressée ou convertie, `i`) |
| **Environnement dev** | Inventorier Node/nvm, SDK Android, Gradle, Python, Docker… et repérer ce qu'aucun projet n'utilise plus |
| **Docker** | Images, build cache, volumes, conteneurs arrêtés |
| **Panier & Journal** | Rien n'est supprimé sans revue ; corbeille par défaut ; historique des actions |
| **Snapshot & Migration** | Sauvegarder uniquement l'essentiel (configs) et générer de quoi réinstaller une nouvelle machine |

## État

🟡 **Jalon M1 en cours.** `jdd` ouvre l'interface (onglets, souris, aide) et lance le scan avec `r` ; `jdd scan` fait de même en ligne de commande. L'Explorateur parcourt le résultat dossier par dossier et indique le risque de chaque dossier connu (caches, données, éléments protégés), d'après des règles que vous pouvez compléter ([docs/REGLES.md](docs/REGLES.md)). Stack : **Rust + Ratatui**.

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

Le script parle français ou anglais, comme `jdd` (d'après `LC_ALL`, `LC_MESSAGES`, `LANG`) ; ses options existent aussi en anglais (`--update`, `--uninstall`, `--system`…). Il vérifie la somme SHA-256 de ce qu'il télécharge (et l'attestation de provenance si [`gh`](https://cli.github.com/) est installé et connecté). `jdd` lui-même ne se connecte jamais au réseau : pas de mise à jour automatique, c'est vous qui lancez `--mise-a-jour`.

### Depuis les sources

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y   # Rust
git clone https://github.com/Corasec/j-disk-doctor.git && cd j-disk-doctor
cargo install --path .
jdd
```

Prérequis détaillés, compilation, tests et workflow git : voir **[CONTRIBUTING.md](CONTRIBUTING.md)**.

### Facultatif : copier les commandes (touche `C`)

`C` copie dans le presse-papiers la commande de l'élément choisi. Sans outil installé, `jdd` passe par la séquence OSC 52 du terminal (acceptée par beaucoup de terminaux, pas tous). Pour une copie sûre, installez l'outil de votre session : `wl-clipboard` (Wayland) ou `xclip` (X11).

```bash
sudo apt install wl-clipboard xclip            # Debian, Ubuntu
sudo dnf install wl-clipboard xclip            # Fedora
sudo pacman -S --needed wl-clipboard xclip     # Arch
sudo zypper install wl-clipboard xclip         # openSUSE
sudo apk add wl-clipboard xclip                # Alpine
```

## Documentation

- [Contribuer : installation, développement, workflow](CONTRIBUTING.md)
- [Journal des versions](CHANGELOG.md)
- [Périmètre et principes](docs/SCOPE.md)
- [Backlog](docs/BACKLOG.md)
- [Décisions](docs/DECISIONS.md)

## Licence

J Disk Doctor est publié sous **MIT OU Apache-2.0**, au choix de qui reprend le code : voir [LICENSE-MIT](LICENSE-MIT) et [LICENSE-APACHE](LICENSE-APACHE). Sauf mention contraire, toute contribution proposée pour être incluse au projet est acceptée sous ces deux licences, sans condition supplémentaire.

Les licences des bibliothèques incluses dans `jdd` sont jointes aux binaires publiés (fichier `LICENCES-TIERCES.md`, produit par `cargo about`).

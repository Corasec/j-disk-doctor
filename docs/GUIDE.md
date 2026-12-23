# Guide de J Disk Doctor

*Toutes les fonctions de `jdd`, écran par écran. [English version](GUIDE.en.md).*

Les écrans de ce guide sont de vraies captures de `jdd` 0.1.0, dans un terminal de 120 colonnes sur 32 lignes, chez une utilisatrice inventée, **ana** : son dossier personnel, ses projets, ses photos et son moteur Docker sont factices (`scripts/captures-guide.sh` les refait).

## Sommaire

1. [En deux mots](#en-deux-mots)
2. [Installer et lancer](#installer-et-lancer)
3. [L'écran de jdd](#lécran-de-jdd)
4. [Premier scan et Explorateur](#premier-scan-et-explorateur)
5. [Treemap](#treemap)
6. [Gros fichiers](#gros-fichiers)
7. [Caches](#caches)
8. [Dev](#dev)
9. [Docker](#docker)
10. [Doublons](#doublons)
11. [Applis](#applis)
12. [Panier, simulation, corbeille](#panier-simulation-corbeille)
13. [Journal et Évolution](#journal-et-évolution)
14. [Aide et réglages](#aide-et-réglages)
15. [Commandes sans interface](#commandes-sans-interface)
16. [Changer de machine : snapshot et restauration](#changer-de-machine--snapshot-et-restauration)
17. [Règles, sécurité, vie privée](#règles-sécurité-vie-privée)

## En deux mots

`jdd` montre ce qui prend de la place sur le disque, explique chaque dossier (« c'est quoi, qu'est-ce qu'on perd, comment le récupérer ») et propose de nettoyer **sans risque** : rien n'est supprimé directement, tout passe par un panier, une confirmation, puis la corbeille, d'où l'on peut restaurer. Il prépare aussi le passage à une nouvelle machine.

Trois niveaux de risque reviennent partout :

| Repère | Sens |
|---|---|
| ● **régén.** | se retélécharge ou se reconstruit (cache, dossier de compilation) |
| ▲ **vérif.** | peut contenir des données : à regarder avant |
| ■ **protégé** | jamais proposé au nettoyage (clés SSH, trousseaux, données de navigateur, dossiers du système, `jdd` lui-même) |

## Installer et lancer

```bash
curl -fsSLO https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh
less install.sh       # facultatif : lire ce qu'on lance
sh install.sh         # dans ~/.local/bin, sans sudo
jdd
```

Linux `x86_64` et `aarch64`, toutes distributions. Mise à jour : `sh install.sh --mise-a-jour` ; désinstallation : `sh install.sh --desinstaller`. `jdd` ne se connecte **jamais** au réseau. Depuis les sources : `cargo install --path .` (voir le [README](../README.md)).

## L'écran de jdd

![Premier lancement](guide/captures/fr/01-accueil.svg)

- **En haut** : l'état de l'index (date du dernier scan, total indexé) et le panier ; un clic sur « Panier » l'ouvre.
- **Les onglets** `1` à `9` (ou un clic) ; `Tab` / `Maj+Tab` pour passer de l'un à l'autre.
- **Au centre**, la liste ; **à droite**, la **fiche** de la ligne choisie : ce que c'est, ce qu'on perd, comment le récupérer.
- **En bas**, les touches utiles ici et le dernier message (`M` le lit en entier s'il est coupé).

Tout se fait au clavier **ou à la souris** : clic, double-clic, clic droit pour remonter, molette (`Maj`+molette pour faire défiler un nom coupé). `?` ouvre l'aide, `,` les réglages, `c` la corbeille, `q` quitte, `Ctrl+Z` suspend (`fg` pour revenir). L'affichage s'adapte de 80×24 aux grands écrans.

## Premier scan et Explorateur

`r` lance le scan : toutes les partitions locales, **en lecture seule**, quelques secondes à quelques dizaines de secondes. Le résultat est gardé dans un index : les ouvertures suivantes sont immédiates. `Échap` annule un scan en cours (l'index précédent reste).

![Explorateur](guide/captures/fr/02-explorateur.svg)

L'**Explorateur** liste les dossiers du plus gros au plus petit, avec leur barre et leur risque ; la bande du bas les montre en blocs (`t` l'affiche ou la masque).

| Touche | Action |
|---|---|
| `Entrée`, `→`, double-clic | ouvrir le dossier |
| `Retour`, `←`, clic droit | remonter (ou clic sur le fil d'Ariane) |
| `s` | tri : taille, nom, nombre de fichiers, récent |
| `d` | mode détaillé (nombre de fichiers, date de modification) ou épuré (barre) |
| `g` | répartition par type (vidéos, archives, images disque…) du dossier choisi |
| `R` | rescanner seulement ce dossier |
| `e` | exclure ce dossier des prochains scans (ou ne plus l'exclure) |
| `o` / `O` | ouvrir avec l'application par défaut / montrer dans le gestionnaire de fichiers |
| `Espace` | ajouter au panier |

Un dossier illisible est marqué ⚠ (et compté à part) ; `sudo jdd scan --privileged` peut le mesurer, sans rien proposer de nettoyer hors de votre compte.

## Treemap

![Treemap](guide/captures/fr/03-treemap.svg)

Chaque bloc a la surface de sa taille. Clic ou `Entrée` pour entrer, clic droit pour remonter, flèches pour passer d'un bloc au suivant. `m` change la couleur : **par risque**, **par contenu** (vidéos, code, caches…) ou **par ancienneté**. `d` (mode détaillé) ajoute le pourcentage et les sous-dossiers dans chaque bloc.

## Gros fichiers

![Gros fichiers](guide/captures/fr/04-gros-fichiers.svg)

Tous les fichiers du disque, du plus gros au plus petit, avec leur âge, leur type et leur dossier. Filtres : `t` type, `f` taille minimum, `a` âge (ou clic sur `[ ]`), `s` ordre (taille, âge, nom). La fiche dit ce qu'est le type (« image disque : souvent retéléchargeable ») et la date de dernière ouverture. Les fichiers déjà à la corbeille n'y figurent pas.

## Caches

![Caches](guide/captures/fr/05-caches.svg)

Les caches reconnus, rangés par famille (Dev, Bureau, Navigateurs, Système, Éditeurs, Android…), avec ce qu'on perd et comment les retrouver. `Espace` met tous les dossiers d'un cache au panier. Quand l'outil a sa propre commande de nettoyage (`npm cache clean`, `flatpak uninstall --unused`…), `x` la lance après confirmation, et `C` la copie dans le presse-papiers. Les caches d'applications qui ne sont plus installées sont repérés dans l'onglet [Applis](#applis), sous-onglet « Restes ».

## Dev

![Dev](guide/captures/fr/06-dev.svg)

Trois sous-onglets (`Tab`) :

- **Outils installés** : versions installées par nvm, fnm, volta, pyenv, conda, rustup, SDKMAN, asdf, mise, SDK Android…, et leur taille.
- **Projets** : chaque projet trouvé, son activité, son état **git** et la place de ses dossiers **régénérables** (`target`, `node_modules`, `.venv`, `build`…). `→` déplie un projet. Un dépôt **non commité ou non poussé** est signalé ⚠ : seuls ses dossiers ignorés par git peuvent aller au panier, le code reste.
- **Inutilisés** : versions d'un outil qu'aucun projet ne peut utiliser (jamais la version par défaut ni celle du système) ; `x` lance la commande officielle (`nvm uninstall`…).

`s` trie par plus gros régénérable ou projets inactifs (6 mois et plus) d'abord. Après le nettoyage, la fiche dit comment tout reconstruire (`cargo build`, `npm install`…).

## Docker

![Docker](guide/captures/fr/07-docker.svg)

Images, conteneurs, volumes et cache de construction, lus **par les commandes du moteur** (`docker` ou `podman`), jamais dans `/var/lib/docker`. Les images les plus récentes de chaque dépôt sont gardées (★, `g` pour en garder 1, 2, 3 ou 5) ; les autres sont proposées. `Espace` sélectionne, `x` nettoie par les commandes du moteur après confirmation (deux confirmations pour les volumes). `j` règle la durée gardée du cache de construction ; `m` passe de Docker à Podman quand les deux sont installés ; un moteur distant (`DOCKER_HOST`) est signalé comme tel.

## Doublons

`Entrée` lance la recherche des fichiers en double (taille, puis empreinte, puis comparaison octet par octet). Les **dossiers identiques** et **presque identiques** sont regroupés.

![Doublons](guide/captures/fr/08-doublons.svg)

Dans chaque groupe, une copie est gardée (★), choisie dans le dossier le plus « rangé » ; `Entrée` sur une autre copie la garde à la place. `Espace` met une copie, ou tout le groupe, au panier ; `A` met toutes les copies de tous les groupes. `o` sur un groupe ouvre toutes ses copies pour comparer. Avant la corbeille, chaque fichier est encore comparé octet par octet à l'exemplaire ★.

- `i` : **images similaires** (la même photo redimensionnée, recompressée ou convertie), à vérifier de ses yeux (`o`).
- `f` : **petits fichiers en double** (16 Ko à 1 Mo), plus long, pour la session seulement.
- Sur btrfs ou XFS, les copies qui partagent déjà leurs blocs (`cp --reflink`) sont reconnues : les supprimer ne libérerait rien, et `jdd` le dit.

## Applis

![Applis](guide/captures/fr/09-applis.svg)

Les applications installées, en **lecture seule** : paquets (apt, dnf, pacman, zypper, apk, Portage, xbps, rpm-ostree, Flatpak, Snap, Nix, Homebrew), jeux (Steam, Lutris, Heroic, Bottles, itch) et installations **à la main** (AppImage, dossiers dans `~/.local` ou `/opt`). `t` montre tous les paquets installés à la demande, pas seulement ceux du menu. `→` déplie une appli sur ses traces (configuration, cache, données). `x` lance sa commande de désinstallation officielle, après confirmation (avec `sudo` dans le terminal) ; ses traces sont proposées ensuite.

![Restes d'applications](guide/captures/fr/10-applis-restes.svg)

Le sous-onglet **Restes** liste les dossiers de configuration, de cache ou de données dont aucune application installée ne porte le nom : des restes probables d'applis désinstallées, marqués ▲ (un logiciel que l'inventaire ne voit pas peut encore s'en servir).

## Panier, simulation, corbeille

Partout, `Espace` ajoute la ligne au panier. `p` l'ouvre :

![Panier](guide/captures/fr/11-panier.svg)

`s` **simule** : les mêmes vérifications que l'exécution (droits, fichiers ouverts, montages, dépôts git), sans rien toucher.

![Simulation](guide/captures/fr/12-simulation.svg)

`Entrée` exécute, après une confirmation où « Annuler » est choisi par défaut :

![Confirmation](guide/captures/fr/13-confirmation.svg)

![Compte rendu](guide/captures/fr/14-compte-rendu.svg)

Tout part dans la **corbeille du bureau** (la même que celle du gestionnaire de fichiers, une par partition), et les dossiers concernés sont rescannés. `l` libère l'espace tout de suite (vide ces éléments de la corbeille). `c` montre la corbeille depuis n'importe quel onglet : `r` restaure, `Suppr` supprime définitivement, `v` vide (avec confirmation).

![Corbeille](guide/captures/fr/15-corbeille.svg)

Les garde-fous : jamais de dossier ■ protégé, jamais hors de votre compte, jamais au travers d'un montage ; un fichier ouvert par un programme ou un dépôt git non poussé est signalé avant ; l'identité de chaque élément est revérifiée au moment d'agir.

## Journal et Évolution

![Journal](guide/captures/fr/16-journal.svg)

Le **Journal** garde chaque action (date, élément, taille, résultat, commande lancée le cas échéant). Le sous-onglet **Évolution** (`Tab`) suit l'espace occupé d'un scan à l'autre, partition par partition (`←` `→`) ; la fiche compare un scan au précédent : ce qui a grossi, ce qui a diminué.

![Évolution](guide/captures/fr/17-evolution.svg)

## Aide et réglages

`?` ouvre l'aide : toutes les touches, onglet par onglet, et une section « Bon à savoir ».

![Aide](guide/captures/fr/18-aide.svg)

`,` ouvre les **réglages**, retenus d'une session à l'autre dans `~/.config/j-disk-doctor/preferences.toml` (modifiable aussi à la main) : thème (automatique, sombre, clair ; `NO_COLOR` respecté), langue (français ou anglais, d'après la langue du système par défaut), défilement des noms coupés, mode et tri de l'Explorateur, filtres des Gros fichiers, tags Docker gardés, seuil de l'alerte disque plein, dossiers exclus des scans.

![Réglages](guide/captures/fr/19-reglages.svg)

## Commandes sans interface

| Commande | Rôle |
|---|---|
| `jdd scan` | scanner et mettre à jour l'index, sans l'interface |
| `sudo jdd scan --privileged` | mesurer aussi les dossiers illisibles (aucun nettoyage hors de votre compte) |
| `jdd check` | vérifier l'espace libre de chaque partition ; notification de bureau si l'une est presque pleine (moins de 10 % **et** moins de 5 Go, réglable) |
| `jdd schedule` | planifier `jdd check` toutes les heures et un scan chaque semaine (minuteries systemd de votre compte, sans `sudo` ; sans systemd : les lignes à mettre dans la crontab) |
| `jdd schedule --status` / `--stop` | voir / retirer ce qui est planifié |
| `jdd snapshot` … `jdd restore` … | changer de machine (section suivante) |

Chaque commande a son aide : `jdd <commande> --help`.

## Changer de machine : snapshot et restauration

`jdd snapshot` garde ce qu'il faut pour retrouver son environnement de travail, **sans les données** : fichiers de configuration choisis et liste de ce qui est à réinstaller (paquets, Flatpak et Snap, dépôts git, outils, extensions, images Docker). `--list` montre ce qui serait gardé, sans rien écrire :

```text
$ jdd snapshot --list
Ce que le snapshot garderait et noterait pour tout réinstaller (rien n'est copié ni écrit) :
Système d'origine : Ubuntu 24.04.5 LTS (ubuntu, x86_64), machine « machine-ana »

Fichiers de configuration (4)
  Dépôts de paquets ajoutés : /etc/apt/sources.list, /etc/apt/sources.list.d/ubuntu.sources (2,8 Ko)
  Réglages du système : /etc/environment, /etc/hosts (277 o)

Secrets (1)
  Ne partent qu'avec jdd snapshot --secrets, chiffrés.
  Clés SSH : ~/.ssh (46 o)

/etc : 23 autres fichiers hors paquets, non suivis, ne partent pas (une règle [[sauvegarde]] peut en ajouter).

À décider (ne partent pas) (3)
  ~/.config/appli-desinstallee  (1,5 Mo)
  ~/.serveur-git  (51,9 Ko)
  ~/.config/editeur-inventé  (22 o)
  Pour en garder un : une règle [[sauvegarde]] (decision = "garder") dans un fichier .toml de ~/.config/j-disk-doctor/sauvegarde/ ; voir jdd snapshot --help.

Paquets installés à la main (97)
  apt (97) : apt, base-files, base-passwd, bash, bsdutils, btrfs-progs, coreutils, dash, debconf, debianutils, diffutils, dosfstools, dpkg, e2fsprogs, exfatprogs, findutils, gcc-14-base, git, gpgv, grep, gzip, hostname, init-system-helpers, libacl1, libapt-pkg6.0t64, libassuan0, libattr1, libaudit-common, libaudit1, libblkid1, libbz2-1.0, libc-bin, libc6, libcap-ng0, libcap2, libcom-err2, libcrypt1, libdebconfclient0, libext2fs2t64, libffi8, libgcc-s1, libgcrypt20, libgmp10, libgnutls30t64, libgpg-error0, libhogweed6t64, libidn2-0, liblz4-1, liblzma5, libmd0, libmount1, libncursesw6, libnettle8t64, libnpth0t64, libp11-kit0, libpam-modules, libpam-modules-bin, libpam-runtime, libpam0g, libpcre2-8-0, libproc2-0, libseccomp2, libselinux1, libsemanage-common, libsemanage2, libsepol2, libsmartcols1, libss2, libssl3t64, libstdc++6, libsystemd0, libtasn1-6, libtinfo6, libudev1, libunistring5, libuuid1, libxxhash0, libzstd1, login, logsave, mawk, mount, ncurses-base, ncurses-bin, passwd, perl-base, procps, sed, sensible-utils, sysvinit-utils, tar, tmux, ubuntu-keyring, unminimize, util-linux, xfsprogs, zlib1g

Dépôts git (2)
  ~/Projets/site-vitrine  /home/ana/.serveur-git/site-vitrine.git  (master)
  ~/Projets/vieux-prototype  /home/ana/.serveur-git/vieux-prototype.git  (master)

À signaler (2)
  ~/Projets/analyse-donnees : aucun dépôt distant : un git clone ne le rendrait pas, à copier à part
  ~/Projets/outil-rust : aucun dépôt distant : un git clone ne le rendrait pas, à copier à part
```

```text
$ jdd snapshot
Inventaire en cours (quelques secondes)…
Snapshot écrit : /home/ana/jdd-snapshot-machine-ana-2026-12-23.tar.gz (3,7 Ko), lisible par vous seul.
  4 réglages (4 fichiers), 99 éléments à réinstaller.
  1 secret non inclus : jdd snapshot --secrets les ajoute, chiffrés.
  3 éléments à décider non inclus : jdd snapshot --list les montre.

À signaler (2)
  ~/Projets/analyse-donnees : aucun dépôt distant : un git clone ne le rendrait pas, à copier à part
  ~/Projets/outil-rust : aucun dépôt distant : un git clone ne le rendrait pas, à copier à part
```

L'archive n'est lisible que par vous et s'ouvre sans jdd (`tar xzf`), avec un mode d'emploi. Les secrets (clés SSH, jetons, trousseaux) n'y entrent qu'avec `--secrets`, chiffrés par une phrase de passe (format `age`). Sur la nouvelle machine, `jdd restore` montre le plan, puis demande avant chaque étape ; rien n'est écrasé (un fichier différent déjà là part d'abord dans la corbeille de jdd), et on peut reprendre là où on s'est arrêté :

```text
$ jdd restore jdd-snapshot-machine-ana-2026-12-23.tar.gz --plan
Restauration du snapshot de « machine-ana » (Ubuntu 24.04.5 LTS (x86_64), 2026-12-23)
sur cette machine : Ubuntu 24.04.5 LTS (x86_64), famille Debian/Ubuntu

1. Fichiers de /etc, déposés à part (rien n'est écrit dans /etc)
   configs/etc/ → ~/etc-de-machine-ana/ (4)

2. Dépôts git (un dossier déjà là est laissé)
   git clone --branch master /home/ana/.serveur-git/site-vitrine.git ~/Projets/site-vitrine
   git clone --branch master /home/ana/.serveur-git/vieux-prototype.git ~/Projets/vieux-prototype

À faire à la main
  /etc de l'ancienne machine, à comparer puis reporter avec sudo : diff -ru ~/etc-de-machine-ana /etc

Rien n'a été lancé. Pour restaurer étape par étape :
  jdd restore /home/ana/jdd-snapshot-machine-ana-2026-12-23.tar.gz
Ou en script, à relire avant :
  jdd restore /home/ana/jdd-snapshot-machine-ana-2026-12-23.tar.gz --script restaurer.sh
```

`--script restaurer.sh` écrit le même plan en script `sh`, à relire, pour une machine sans jdd. Les fichiers de `/etc` sont déposés à part (`~/etc-de-<machine>/`), jamais écrits dans `/etc`. Conception détaillée : [SNAPSHOT.md](SNAPSHOT.md).

## Règles, sécurité, vie privée

- Ce que `jdd` reconnaît (caches, dossiers de compilation, dossiers protégés, ce que garde le snapshot) vient de **règles** en TOML, intégrées ou ajoutées par vous dans `~/.config/j-disk-doctor/` : format dans [REGLES.md](REGLES.md).
- `jdd` ne se connecte jamais au réseau, n'envoie rien, ne se met pas à jour tout seul.
- Principes et garde-fous : [SCOPE.md](SCOPE.md) ; signaler une faille : [SECURITY.md](../SECURITY.md).
- Fichiers de `jdd` : l'index et le journal dans `~/.local/share/j-disk-doctor/`, les réglages et règles dans `~/.config/j-disk-doctor/` (suivent `XDG_DATA_HOME` et `XDG_CONFIG_HOME`).

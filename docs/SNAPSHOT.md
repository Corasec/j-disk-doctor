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
| `manifeste.toml` | Le système d'origine, la liste de ce qui est à réinstaller, la liste des fichiers sauvegardés (`[[fichiers]]` : chemin dans l'archive, destination `~/…`, genre, droits, taille, empreinte xxh3, cible d'un lien) ; écrit en dernier |
| `configs/home/…` | Les fichiers de configuration, en clair, chemins relatifs au dossier personnel (`configs/absolu/…` pour un dossier XDG placé hors du dossier personnel) |
| `configs/texte/<règle>.txt` | Les réglages notés en texte (`dconf.txt`, `crontab.txt`) |
| `configs/etc/…` | Les fichiers de `/etc` modifiés ou ajoutés là où c'est utile (§ « Les fichiers de `/etc` ») ; à la restauration, déposés à part, jamais dans `/etc` |
| `secrets.age` | Les secrets, seulement avec `--secrets` : une archive chiffrée par phrase de passe (format `age`, déchiffrable aussi par l'outil `age` seul) |

`tar.gz` plutôt que `tar.zst` : une machine fraîchement installée a toujours `gzip`, pas toujours `zstd`, et des fichiers de configuration pèsent peu.

**Écriture** (E8-4, fait) : bibliothèques `tar` et `flate2`, en Rust pur, plutôt que le `tar` du système (options différentes entre GNU et BusyBox). L'archive est écrite dans le dossier courant, ou `--output` (un dossier, ou un nom de fichier), d'abord sous un nom provisoire caché, en droits **600** (des réglages peuvent contenir des choses privées), puis prend son nom **sans jamais en remplacer un** : si le nom est pris, `-2`, `-3`… (lien dur, qui échoue si le nom est pris ; sur un système de fichiers sans liens durs, renommage après vérification). Les en-têtes tar gardent les droits et la date, pas le propriétaire : à l'extraction, les fichiers sont à qui extrait. Un fichier illisible est signalé et sauté ; un fichier qui disparaît entre l'inventaire et l'écriture est sauté sans bruit. Un nom de fichier qui n'est pas de l'UTF-8 est signalé et non gardé (le manifeste est en TOML). Sans `--secrets`, les secrets n'y sont pas ; le manifeste les cite.

**Secrets** (`--secrets`, fait le 2026-12-14) : la phrase de passe est demandée **avant** l'inventaire, deux fois, sur `/dev/tty` (jamais en argument : elle resterait dans l'historique du shell et la liste des processus), sans écho ; le terminal passe en mode brut le temps de la saisie (Ctrl+C abandonne sans rien écrire, et le terminal est toujours rendu dans son état), au moins **8 caractères**, trois essais ; sans terminal (tâche planifiée, script), refus clair. Les secrets partent dans un `.tar.gz` à part, rangé lui aussi sous `configs/home/…`, avec sa propre liste `manifeste-secrets.toml` (droits, empreintes) : leurs noms et empreintes ne sont **pas** dans le `manifeste.toml` en clair (une empreinte d'un mot de passe court se devine) ; ce `.tar.gz` est chiffré par la crate `age` (implémentation de référence en Rust ; validé le 2026-12-14 contre un format écrit à la main) avec le coût scrypt de l'outil `age` officiel (`N = 2^18`, environ une seconde et 256 Mo par essai de phrase, le même sur toutes les machines), et devient `secrets.age` (droits 600). Le manifeste en clair note seulement `secrets_inclus = true`. Le `LISEZMOI.txt` donne alors la commande à la main : `age -d secrets.age | tar xzf -`, puis la même copie fichier par fichier. Les tampons en clair sont effacés de la mémoire après usage (`Zeroizing`), au mieux. `--secrets` sans aucun secret trouvé : pas de `secrets.age`, et le résumé le dit.

**Essayé** (2026-12-14) : sur un faux dossier personnel (`tests/snapshot_archive.rs`, dont l'ouverture par le `tar` du système et une restauration à la main par la commande du `LISEZMOI.txt`, lancée telle quelle par `sh` ; avec `--secrets` : rien des secrets en clair, déchiffrement par jdd, mauvaise phrase refusée) ; la saisie de la phrase dans un vrai terminal à 80×24, 120×32 et 200×50 (`scripts/essai-terminal.sh`, scénario `snapshot_secrets` : rien ne s'affiche, phrase trop courte et saisies différentes redemandées, Ctrl+C, clavier rendu) ; contre l'**outil `age` officiel** (Go, 1.1.1, Debian 12, `scripts/essai-age.sh`) : `age -d secrets.age | tar xzf -` rend la clé intacte, droits 600 et dossier 700 gardés, mauvaise phrase refusée ; sur les neuf distributions de `scripts/essai-distros.sh` (archive en 600 ouverte par leur `tar`, GNU ou BusyBox) ; sur un vrai dossier personnel, en lecture seule, l'archive écrite dans un brouillon puis supprimée : 14,5 Ko, 27 éléments, 6,4 s. **Non essayé** : l'écriture sur FAT ou un montage réseau (repli du lien dur sur le renommage).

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

**Candidats** : ce qui est caché à la racine du dossier personnel (`~/.*`) et le contenu de `$XDG_CONFIG_HOME` (`~/.config/`). Un candidat prend la décision de la règle la plus précise qui le couvre (à précision égale : jamais, puis secret, puis garder). Une règle peut viser **un sous-dossier** ou un fichier d'un candidat (`~/.config/Code/User/settings.json`, `~/.local/bin`, `~/.cargo/config.toml`) : seule cette partie part, le reste du candidat ne part pas et n'est pas listé ; à l'inverse, un secret dans un dossier gardé (`~/.config/git/credentials`) en est détaché et part à part (`sauf` dans le manifeste). Un candidat qu'aucune règle ne couvre est **à décider** : il ne part pas, `--list` le montre avec sa taille, et on l'ajoute par une règle à soi (en attendant la revue à cocher de l'interface).

**En texte** : les réglages de GNOME, Cinnamon et MATE (base dconf binaire, liée à la version) sont notés par `dconf dump /`, relus à la restauration par `dconf load /` (étape à confirmer) ; la crontab personnelle par `crontab -l`. Seules les règles fournies peuvent lancer une commande (`texte`) ; `dconf` absent alors que la base existe est signalé.

**Règles fournies** (`src/snapshot/integrees/sauvegarde.toml`) : shells (bash, zsh, fish, starship), éditeurs (Vim, Neovim, Emacs, VS Code et VSCodium `User/` seulement), terminaux et multiplexeurs, bureau (dconf, KDE `k*rc`, gestionnaires de fenêtres et leurs barres, GTK, polices, applis par défaut, démarrage automatique, services de l'utilisateur, clavier), `~/.local/bin` et les entrées de menu, crontab, git, outils de développement et du terminal, les réglages de jdd ; en « jamais » : outils installés (`~/.rustup`, `~/.cargo`, `~/.nvm`…, réinstallés d'après l'inventaire), historiques, sessions et données d'applis (messageries, `~/.local`, `~/.var`). Une règle de l'utilisateur de même `id` la remplace ; `decision = "jamais"` sans chemins l'éteint. Une règle de l'utilisateur ne vise que le dossier personnel, un dossier XDG ou `/etc/…`, sans `**`.

**Jamais, quoi que disent les règles** : les caches (toute règle de nettoyage `regenerable`, aussi à l'intérieur d'un dossier gardé), `$XDG_CACHE_HOME`, la corbeille, les profils de navigateur (mots de passe, cookies), les sockets, tubes et fichiers spéciaux. Les données de jdd (index, journal) sont dans `~/.local/share`, qui ne part pas ; ses réglages (`~/.config/j-disk-doctor`) partent.

**Plafond** : un **fichier** de plus de 10 Mo ne part pas ; il est signalé (« trop gros pour une configuration : à copier à part »), le reste de son dossier part. Réglable par règle (`plafond = "50 Mo"`).

**Liens symboliques** gardés comme liens, jamais suivis.

**Secrets fournis** (`decision = "secret"`) : `~/.ssh` (clés privées ; `config` et `known_hosts` vont avec), `~/.gnupg`, `~/.netrc`, `~/.git-credentials`, `~/.config/gh/hosts.yml`, `~/.npmrc`, `~/.pypirc`, `~/.aws/credentials`, `~/.docker/config.json`, `~/.kube/config`.

**Essayé** (2026-12-14) : sur un faux dossier personnel (`tests/snapshot_configs.rs`) ; sur les neuf distributions de `scripts/essai-distros.sh` (réglages de git gardés sans leur fichier d'identifiants, `~/.ssh` en secret, un réglage inconnu à décider) ; sur un vrai dossier personnel, en lecture seule : 15 éléments gardés, 5 secrets, 47 à décider (39 de moins de 100 Ko), 6,6 s en tout avec le reste de l'inventaire, 41 Mo. Non essayés sur un vrai système : dconf (faux `dconf`), KDE, les gestionnaires de fenêtres (simples dossiers, rien de propre à une distribution).

## Les fichiers de `/etc`

Fin de E8-2 (`feat/snapshot-etc`, plan validé par l'utilisateur le 2026-12-15). Module `src/snapshot/etc.rs`.

- **Modifiés** : un fichier livré par un paquet dont le contenu n'est plus celui d'origine part (« Fichiers de `/etc` modifiés »), sauf règle « jamais » ou « secret ». L'empreinte d'origine vient de la base du gestionnaire, lue sans rien modifier :

  | Gestionnaire | Empreinte d'origine |
  |---|---|
  | dpkg | `status` (`Conffiles:`, MD5), puis `info/*.md5sums` pour les autres fichiers |
  | pacman | `local/<paquet>/mtree` (gzip, SHA-256) |
  | apk | `installed` (`Z:Q1…`, SHA-1 en base64) |
  | portage | `CONTENTS` (`obj … <md5> …`) |
  | rpm | `rpm -qa --qf '[%{=FILEDIGESTALGO}\t%{FILEDIGESTS}\t%{FILENAMES}\n]'` (lecture seule, délai de 60 s ; MD5 ou SHA-256) |

  rpm demande `%{=…}` pour une valeur par paquet dans `[…]` ; sans `=`, il refuse (« array iterator used with different sized arrays »). La même erreur touchait la liste des fichiers de chaque paquet rpm de l'onglet Applis (`%{NAME}`) : corrigée ici, vue grâce à l'essai sur Alma. xbps (Void), Slackware, Solus : pas d'empreinte lue ; s'il n'y a aucune base lue, c'est signalé (« aucune base de paquets lue ») et seuls les endroits suivis partent. Un système atomique (rpm-ostree) passe par rpm. Un fichier livré dont l'empreinte est inconnue ne part pas.
- **Ajoutés** : un fichier qu'aucun paquet ne livre ne part que s'il est sous un **endroit suivi** par une règle « garder » : dépôts de paquets et leurs clés (`apt/sources.list.d`, `yum.repos.d`, `zypp/repos.d`, `pacman.d`, `apk/repositories`, `xbps.d`, `portage`), matériel (`udev/rules.d`, `modprobe.d`, `modules-load.d`, `X11/xorg.conf.d`), système (`sysctl.d`, services écrits dans `systemd/system` et `systemd/user`, compléments de `logind`, `journald`, `resolved`, `environment`, `profile.d`, `security/limits.d`, `cron.d`, `hosts`, `sudoers.d`, `ssh/sshd_config.d`, `docker/daemon.json`, `containers/registries.conf.d`, `default/grub.d`). Les autres sont seulement **comptés** (« N autres fichiers hors paquets, non suivis ») : la plupart sont fabriqués par le système (certificats, caches, identité). Une règle de l'utilisateur peut ajouter un endroit (`chemins = ["/etc/appli-a"]`) ou en retirer un (`decision = "jamais"`).
- **Jamais**, même modifiés : disques (`fstab`, `crypttab`), comptes (`passwd`, `shadow`, `group`, `gshadow`, `subuid`, `subgid` et leurs copies `-`), identité (`machine-id`, `hostname`, `machine-info`), clés d'hôte SSH, `ssl/private`, `ssl/certs`, `pki`, fichiers fabriqués (`resolv.conf`, `ld.so.cache`, `adjtime`, `mtab`, `alternatives`), démarrage (`default/grub`, `kernel/cmdline`, `mkinitcpio.conf`, `dracut.conf.d`, `initramfs-tools`), trousseaux des gestionnaires de paquets (`pacman.d/gnupg`, `portage/gnupg`, fabriqués sur la machine). Les copier sur une autre machine la casserait.
- **Secrets** (seulement avec `--secrets`, chiffrés) : `NetworkManager/system-connections`, `wireguard`, `ppp/*-secrets`, `wpa_supplicant`.
- Seuls les **fichiers ordinaires** comptent : les liens (`alternatives`, services activés par `systemctl enable`) ne partent pas. Plafond de 10 Mo comme ailleurs.
- **Sans root** : `jdd snapshot` reste sous le compte de l'utilisateur (il refuse root) ; les fichiers illisibles pour lui sont signalés sur une seule ligne (« /etc : 9 fichiers illisibles sous votre compte (droits de root), ne partent pas : … », cinq noms puis « et N autres »), pas sauvegardés.
- Dans l'archive : `configs/etc/…`, destination `/etc/…` dans le manifeste ; les secrets de `/etc` sous le même chemin dans `secrets.age`. Le `LISEZMOI.txt` dit de comparer (`diff -ru configs/etc /etc`), pas de copier tels quels.
- **À la restauration, rien n'est écrit dans `/etc`** : une étape « Fichiers de /etc, déposés à part » les pose dans `~/etc-de-<machine>/` (dossier créé en 700, nom de machine réduit à des caractères sûrs ; un fichier déjà là et différent part à la corbeille, comme les autres fichiers), et « À faire à la main » donne la comparaison : `diff -ru ~/etc-de-<machine> /etc`, avec un avertissement si l'ancienne machine était d'une autre famille de distributions (chemins et formats peuvent différer). Les secrets de `/etc` rejoignent ce dossier à l'étape des secrets.
- `JDD_RACINE_SYSTEME=<dossier>` (essais, comme `JDD_RACINE_SCAN`) : `jdd snapshot` lit ce faux système (bases de paquets, `/etc`) au lieu de `/`.

**Essayé** (2026-12-15) : sur de faux systèmes (`tests/snapshot_etc.rs` : dpkg, pacman, apk, portage ; ajouté suivi ou compté ; jamais et secrets ; sans base ; illisible ; règle de l'utilisateur ; archive) et la restauration (`tests/restauration.rs`, `tests/restauration_execution.rs` : étape, dossier en 700, corbeille, script sous les quatre shells) ; dans un vrai terminal (scénario `snapshot_etc`, `--list` à 80×24, 120×32 et 200×50, archive, `restore --plan`, restauration) ; sur les neuf distributions de `scripts/essai-distros.sh` (Debian 12, Ubuntu 24.04, Alma 9, Fedora, openSUSE Tumbleweed, Arch, Alpine, Void, Gentoo : le réglage de bash ou de sh du système, modifié exprès, est vu partout sauf sur Void où « aucune base de paquets lue » est dit ; un fichier ajouté dans `sysctl.d` part et se retrouve dans `configs/etc/` ; ni `/etc/shadow` ni les trousseaux `gnupg` cités ; la première passe a trouvé les deux requêtes rpm fausses et les trousseaux de pacman et portage) ; sur la vraie machine, en lecture seule (Ubuntu, dpkg) : 1 fichier modifié, 3 ajoutés sous un endroit suivi, 273 non suivis, 9 illisibles sans root, aucun fichier « jamais » cité ; environ 9 s à froid pour tout l'inventaire, 2 à 3 s en cache, la lecture des bases de paquets et de `/etc` comprise. **Non essayé** : rpm-ostree comme source (pas de conteneur), Slackware et Solus.

## Ce qui est seulement listé (`manifeste.toml`)

Rien n'est copié : on note de quoi le réinstaller (E8-3, fait : `jdd snapshot --list`). Tout est lu sans rien modifier ; les programmes interrogés (`git`, `docker`, `dnf`) le sont en lecture seule, avec un délai.

- **Paquets installés à la main**, pas leurs dépendances, d'après les bases lues par l'onglet Applis : apt (`extended_states`), pacman (`%REASON%`), apk (`world`) ; snaps (sauf ceux de base, `--classic` noté), flatpaks (applis, pas les runtimes, avec leurs dépôts `repo/config`) ; Nix (profil de l'utilisateur) ; portage (`/var/lib/portage/world`) et xbps (`automatic-install`) ; sur un système atomique (Fedora Silverblue, Kinoite, Bazzite…), seuls les paquets ajoutés à l'image (`rpm-ostree status --json`, `requested-packages`). rpm ne fait pas la différence : zypper la note (`/var/lib/zypp/AutoInstalled`), dnf la donne (`dnf -C repoquery --userinstalled`, depuis son cache, sans réseau) ; sans eux, tous les paquets rpm sont notés et c'est signalé. À la restauration, seuls ceux qui manquent seront installés.
- **Dépôts git** du dossier personnel, par un parcours dédié (pas l'index : un dépôt créé depuis le dernier scan n'est pas oublié), en parallèle : il saute les caches (règles régénérables), les zones tenues par un gestionnaire (règles « désinstaller » : flatpak) ou un logiciel (données de conteneurs sans root, Steam, Lutris, Bottles, Wine, `~/snap`, greffons de Neovim, Vim, tmux, zsh : leurs clones ne sont pas des projets), les exclusions de l'utilisateur, `node_modules`, la corbeille ; il ne suit pas les liens et ne franchit pas les points de montage, lus dans la table des montages comme pour le scan (un sous-volume btrfs, qui a son propre numéro de périphérique, est bien parcouru ; un dossier sur une autre partition est signalé). Noté : chemin `~/…`, adresse du dépôt `origin` (sinon le premier) lue dans `.git/config`, **sans identifiants** (un jeton glissé dans une adresse `https://` ne part pas), branche lue dans `.git/HEAD`. Signalé : un dépôt sans dépôt distant (pas noté), du travail non commité ou non poussé (comme le panier, D-64). Un sous-module ou un `git worktree` (`.git` est un fichier) vient avec son dépôt.
- **Versions d'outils** de l'onglet Dev (nvm et ses paquets npm globaux, pyenv, rustup, pipx, sdkmanager…), avec leur commande de réinstallation (E5-12) ; celles installées par la distribution passent par les paquets. Elles viennent de l'index : sans scan, c'est signalé. Une version sans commande sûre (environnement conda, émulateur Android) est signalée.
- **`cargo install`** (`.crates2.json`) : du registre ou d'un dépôt git ; depuis un dossier local, signalé.
- **Extensions** de VS Code, VS Code Insiders et VSCodium, en paquet, en snap ou en flatpak (`extensions.json`, sinon les noms des dossiers).
- **Images de conteneurs** (docker ou podman) venues d'un registre ; une image construite sur la machine est signalée, à reconstruire ; un moteur arrêté est signalé.

Mesuré le 2026-12-14 sur un vrai dossier personnel (environ 90 000 dossiers parcourus, 29 dépôts, 35 versions d'outils) : 4 à 6 s (parcours 2 à 4 s selon le cache disque, versions d'outils lues dans l'index 1,3 s, git 0,3 s), 40 Mo.

**Essayé sur de vraies distributions** (`scripts/essai-distros.sh`, conteneurs Docker, 2026-12-14) : Debian 12, Ubuntu 24.04 (apt), Alma 9 (dnf 4), Fedora (dnf 5), openSUSE Tumbleweed (zypper), Arch (pacman), Alpine (apk, musl) : un paquet installé à la main est noté, sa dépendance écartée, un dépôt noté sans le jeton de son adresse. Void (xbps) et Gentoo (portage, paquets binaires du binhost officiel) ajoutés et essayés le 2026-12-14. **Non essayés sur un vrai système** : snap, flatpak et Nix (lus d'après leur documentation et les fichiers de l'onglet Applis), rpm-ostree (ne tourne pas dans un conteneur : `rpm-ostree status --json`, essayé sur un faux système), podman (même ligne de commande que docker). Pas lus : Slackware (pkgtools ne distingue pas les dépendances) et Solus (eopkg).

## La restauration (D-17)

Le plan est fabriqué **sur la nouvelle machine** : c'est là qu'on connaît sa distribution (`/etc/os-release` : `ID`, `ID_LIKE`, `VERSION_ID`), son architecture et ses gestionnaires.

- **Même famille** (Debian/Ubuntu, Fedora/RHEL, Arch, Alpine, openSUSE, par `ID` et `ID_LIKE`) : les paquets sont réinstallés par le gestionnaire. **Famille différente** : les paquets sont listés « à installer à la main », sans deviner les noms. Snap, flatpak, npm, pipx, cargo, VS Code et `git clone` ne dépendent pas de la distribution.
- **Étape par étape par défaut** : chaque étape montre sa commande ; on répond oui, non (sauter), tout (le reste sans demander) ou quitter. Une étape avec `sudo` rend le terminal comme pour les commandes officielles (D-13) ; `jdd` lui-même ne tourne jamais en root.
- **Échec** : l'étape s'arrête, la sortie de la commande est montrée ; on réessaie, on saute ou on quitte. Les étapes faites sont notées dans les données de jdd, sous l'empreinte SHA-256 de l'archive (`restaurations/<sha256>.toml`, choix du 2026-12-15 au lieu de « à côté de l'archive » : une archive sur une clé en lecture seule ou déplacée garde sa reprise) : relancer `jdd restore` reprend à la première non faite.
- **Fichiers de configuration** : un fichier absent est posé ; un fichier identique est laissé ; un fichier **différent** déjà présent part à la corbeille (restaurable, au journal) avant d'être remplacé : rien n'est écrasé.
- `--script` écrit un `sh` lisible qui fait la même chose, avec les mêmes confirmations, pour une machine sans jdd ou pour le relire avant.
- Réseau : `jdd` ne se connecte toujours pas (D-95) ; ce sont les commandes officielles lancées (`apt`, `git clone`…) qui téléchargent.

**Plan et script** (E8-5, E8-6, fait le 2026-12-14, choix validés le jour même) :

- `jdd restore <archive> --plan` montre le plan sans rien lancer ; `--script <fichier>` l'écrit en `sh` POSIX (droits 700, jamais de remplacement d'un fichier existant). Un plan est une suite d'étapes, chacune avec ce qu'elle montre et son code `sh` : le même code sert à l'exécution par jdd (E8-7, ci-dessous).
- **Ordre** : paquets de la distribution, flatpaks, snaps, fichiers de configuration, fichiers de `/etc` (déposés à part), secrets, dconf, crontab, versions d'outils, `cargo install`, extensions, dépôts git, images. Les configurations avant les outils et les dépôts : clés SSH et réglages de git sont là pour un `git clone` en SSH.
- **Famille** : par l'`ID`, puis les `ID_LIKE` d'`os-release` (Debian/Ubuntu, Fedora/RHEL, openSUSE, Arch, Alpine, Gentoo, Void ; Fedora atomique par `/run/ostree-booted`). Les paquets déjà installés (dépendances comprises, lus comme l'onglet Applis) sont sautés. Même famille : la liste des paquets est mise à jour, puis chaque nom est cherché dans les dépôts (`apt-cache show`, `dnf info`, `zypper search -x`, `pacman -Si`, `apk search -x`, `emerge -p`, `xbps-query -R`) ; ceux qui existent sont installés d'un coup, les autres annoncés « à la main » (un nom absent ne fait pas échouer les autres) ; si l'installation groupée échoue quand même (conflit entre versions de distributions), le script réessaie un paquet à la fois, sans question du gestionnaire (l'étape est déjà acceptée), et liste ceux qui n'ont pas pu l'être. Autre famille ou famille inconnue : listés à la main, avec un avertissement. Nix : à la main. Autre architecture : un avertissement, rien de retiré.
- **Programme absent** (`flatpak`, `snapd`, `git`, `age`) : une étape l'installe d'abord par la famille quand le nom du paquet est sûr (liste de la liste mise à jour d'abord), sauf si l'étape des paquets l'installe déjà ; sinon « à la main » et les étapes qui en dépendent sont sautées.
- **Fichiers** : l'archive est vérifiée par son empreinte SHA-256 (le script refuse une autre archive) et ouverte dans un dossier temporaire supprimé à la fin. Absent, posé ; identique (`cmp`), laissé ; différent, l'ancien part à la **corbeille de la norme XDG** (`$XDG_DATA_HOME/Trash`, `.trashinfo` avec le chemin encodé, nom suivi de `.2`, `.3`… si pris) puis le nouveau est posé ; un dossier absent est copié d'un coup avec ses droits (`~/.ssh` en 700) ; les liens restent des liens. Les secrets passent par `age -d`.
- **Questions** : avant chaque étape, oui (`o`/`y`), sauter (`n`), tout le reste (`t`/`a`), quitter (`q`) ; la crontab est demandée même après « tout » (elle remplace l'actuelle). Après un échec : réessayer, sauter, quitter. Le script refuse de tourner en root ; `sudo`, sinon `doas`.
- **Manifeste non sûr** : une archive peut venir d'ailleurs. Avant d'entrer dans le code, chaque nom (paquet, extension, image, version, branche) doit être fait de lettres, chiffres et `._+:@/-=~` sans `-` en tête ; chaque chemin doit rester sous le dossier personnel (ni `..`, ni chemin absolu) ; une adresse ne commence pas par `-` (et `git clone --`) ; éditeurs et moteurs d'une liste connue. Ce qui ne passe pas est listé « noms refusés ». Tout est en plus échappé pour le shell. L'archive est refusée si un élément s'ouvrirait hors de son dossier (`..`, chemin absolu, élément rangé sous un lien).

**Exécution par jdd** (E8-7, fait le 2026-12-15, choix validés le jour même) :

- `jdd restore <archive>` montre le plan, puis demande avant chaque étape, comme le script (oui, sauter, tout le reste, quitter ; la crontab toujours demandée ; après un échec : réessayer, sauter, quitter). « q » à la première question ne lance rien. Pas de mode sans question : « t » suffit. Sans terminal (entrée redirigée), rien n'est lancé.
- L'archive est lue une fois pour son empreinte, puis ouverte depuis le même fichier dans un dossier temporaire privé (supprimé à la fin, même après une erreur), élément par élément : rien ne doit en sortir (`..`, chemin absolu, élément sous un lien), seuls fichiers, dossiers et liens symboliques sont acceptés (ni lien physique, ni périphérique), sans `setuid`.
- Les **commandes** lancent le code `sh` de l'étape avec le prélude du script (`$X` : le dossier temporaire ; `sudo`, sinon `doas`) ; leur sortie va au terminal ; Ctrl+C arrête la commande, pas jdd (même mécanisme que les commandes officielles, D-13), puis la question d'échec est posée.
- Les **fichiers de configuration** et les **secrets** sont posés par jdd : absent, posé (créé sans jamais remplacer, droits et date gardés, dossier fermé en 700 jusqu'à ses droits) ; identique, laissé ; différent, l'ancien part à **la corbeille de jdd** par le même chemin que le panier (identité, montages, fichiers ouverts), noté au journal, restaurable depuis l'onglet Corbeille ; s'il ne peut pas partir, il reste en place et le nouveau n'est pas posé (l'étape est en échec). Les secrets : la phrase est demandée (trois essais), déchiffrés en mémoire par jdd (pas besoin d'`age`), ouverts dans le dossier temporaire puis posés ; la copie en clair est supprimée aussitôt.
- **Journal** : chaque étape lancée y a sa ligne « snapshot » (avec la commande montrée, sauf pour les fichiers), réussie ou non, en plus des mises à la corbeille.
- **Reprise** : une étape réussie est notée (`<données de jdd>/restaurations/<sha256>.toml`, 600 dans un dossier 700) par sa sorte et l'empreinte de son code ; au lancement suivant elle est annoncée « déjà faite le … » et sautée. Le plan étant recalculé, une étape dont le contenu a changé (paquets installés entre-temps) est de nouveau proposée.

**Essayé** (2026-12-14) : sur un faux système (`tests/restauration.rs` : famille, paquets déjà là, vérification dans les dépôts, autre famille, programmes absents, ordre, noms douteux, archive piégée ; le code `sh` sous `sh`, `dash`, `bash --posix` et le `sh` de BusyBox : pose, identique, corbeille avec `.trashinfo` encodé, droits de `~/.ssh`) ; dans un vrai terminal (`scripts/essai-terminal.sh`, scénario `restauration_plan`, 80×24, 120×32, 200×50 : plan, `o`, `q`, relance, archive changée refusée) ; sur de vraies distributions (`scripts/essai-restauration.sh`, Docker) : Debian 12 → Ubuntu 24.04 (apt : paquets manquants installés), Debian 12 → Arch (autre famille : paquets à la main, `git` installé par pacman d'abord), Debian 12 → Alpine (`sh` de BusyBox, `git` par apk), Fedora → Alma 9 (dnf : les paquets de base de l'image Fedora, notés comme demandés, sont en partie en conflit avec Alma — `coreutils` contre `coreutils-single` — : l'installation groupée échoue, le repli un par un installe tous les autres et annonce `coreutils` non installé, l'étape est sautée) ; dans chaque cas : réglages posés, ancien `.bashrc` à la corbeille avec son `.trashinfo`, dépôt recloné. **Non essayés** : openSUSE, Gentoo, Void et Fedora atomique comme cible (commandes d'après leur documentation), snap, flatpak, outils, extensions et images dans le script (code vérifié par les tests seulement), secrets par `age -d` dans le script (la commande est celle du LISEZMOI, essayée par `scripts/essai-age.sh`).

**Essayé** (exécution, 2026-12-15) : `tests/restauration_execution.rs` (pose avec corbeille et journal, ancien qui ne peut pas partir, questions, réponse inattendue, fin de l'entrée, « tout » sauf la crontab, échec puis réessai, reprise, clé d'étape, prélude, secrets avec une mauvaise phrase puis la bonne, trois mauvaises, archive piégée : `..`, chemin absolu, élément sous un lien, lien physique, périphérique) ; dans un vrai terminal (scénario `restauration_execution` : refus sans terminal, « o » puis « q » à 80×24, reprise à 120×32, tout déjà là à 200×50, lignes du Journal) ; textes anglais relus ; sur de vraies distributions (`PAR=jdd scripts/essai-restauration.sh`) : Debian 12 → Ubuntu 24.04, Debian 12 → Arch, Debian 12 → Alpine (binaire musl, BusyBox), Fedora → Alma 9 (le repli paquet par paquet, puis l'étape sautée) : réglages posés, ancien `.bashrc` à la corbeille de jdd avec son `.trashinfo`, dépôt recloné. **Non essayés** comme pour le script (openSUSE, Gentoo, Void, Fedora atomique, snap, flatpak, outils, extensions, images) ; les secrets par jdd sont essayés par les tests seulement (la saisie de la phrase réutilise celle de `jdd snapshot --secrets`, essayée dans un vrai terminal).

## Essais

Toujours sur un faux dossier personnel et un faux système (faux `os-release`, faux gestionnaires, comme `tests/commun/systeme_factice.rs`). Jamais de snapshot de la vraie machine de l'utilisateur, ni dans le dépôt ni ailleurs.

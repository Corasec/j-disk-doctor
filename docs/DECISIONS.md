# Décisions

Format : chaque décision a un statut **🟡 ouverte** ou **✅ prise**, les options envisagées et une recommandation.

## ✅ Prises

| # | Décision | Date |
|---|---|---|
| D-01 | Nom du projet : **J Disk Doctor** (`j-disk-doctor`) | 2026-12-04 |
| D-02 | Périmètre du scan : **tout le disque**, pas seulement le dossier personnel | 2026-12-04 |
| D-03 | L'outil gère Docker **lui-même**, sans compter sur un script de nettoyage personnel de l'utilisateur | 2026-12-04 |
| D-04 | Suppression : **panier + corbeille par défaut** ; jamais de suppression directe | 2026-12-04 |
| D-05 | Le module Snapshot & Migration est **reporté** après les modules de nettoyage | 2026-12-04 |
| D-10 | Stack : **Rust + Ratatui**, interface terminal (TUI) pilotable à la souris (voir détail) | 2026-12-07 |
| D-11 | Droits : appli en **utilisateur** ; seule la sous-commande de scan peut tourner en `sudo`, en lecture seule ; une commande officielle lancée par l'utilisateur peut contenir `sudo`, qui demande lui-même le mot de passe (voir détail) | 2026-12-07 |
| D-13 | Actions sudo (apt, journald, snap…) : commande **affichée**, et pour les règles fournies **lançable depuis l'outil** dans le terminal, interface en pause (voir détail) | 2026-12-07 |
| D-19 | Parcours du disque **maison, en parallèle avec `rayon`** (voir détail) | 2026-12-07 |
| D-20 | Partitions scannées : **toutes les partitions locales de vrais disques**, rien d'autre (voir détail) | 2026-12-07 |
| D-21 | Index « **ce qui compte** » : tous les dossiers, fichiers ≥ 1 Mo un par un, petits fichiers résumés par dossier (voir détail) | 2026-12-07 |
| D-22 | Index dans `$XDG_DATA_HOME/j-disk-doctor/index.sqlite`, **remplacé d'un bloc** en fin de scan (voir détail) | 2026-12-07 |
| D-23 | **Portabilité** : l'outil vise toute distribution Linux, pas une machine particulière (voir détail) | 2026-12-07 |
| D-24 | Règles de nettoyage au format **TOML** (au lieu de YAML) (voir détail) | 2026-12-07 |
| D-12 | Suppression définitive : **tout passe d'abord par la corbeille** ; raccourci « libérer l'espace maintenant » après exécution (voir détail) | 2026-12-07 |
| D-27 | **Panier en mémoire pour la session**, vidé en quittant | 2026-12-07 |
| D-28 | **Corbeille freedesktop écrite pour le projet** plutôt que la crate `trash` (voir détail) | 2026-12-07 |
| D-29 | Panier, corbeille et libération en **trois branches** : `feat/panier`, `feat/corbeille`, `feat/liberer` ; protection des dépôts git (E4-4) dès le panier (✅ les trois sont faites) | 2026-12-07 |
| D-14 | Doublons : **xxh3 (128 bits)** pour la recherche, puis **comparaison octet par octet** juste avant d'agir ; recherche à partir de 1 Mo, petits fichiers en option pour un dossier choisi (voir détail) | 2026-12-07 |
| D-25 | Nouveau module **Applications** : logiciels et jeux installés, avec la bonne méthode de suppression (SCOPE module 9, E10) | 2026-12-07 |
| D-26 | Où afficher les Applications : onglet dédié « 9 Applis » (voir D-34) | 2026-12-08 |
| D-41 | Copier la commande (E3-10, `feat/copier-commande`), validé par l'utilisateur : touche **`C` (Maj+c)** partout (`c` reste la corbeille du Journal), action « C copier la commande » dans la barre du bas (placée juste après `x`) quand il y a une commande, bouton `[Copier]` dans « Lancer la commande officielle ? » et « Nettoyage Docker ? ». Copié : commande d'une règle (Explorateur, Treemap, Caches, y compris les règles personnelles que `x` refuse, S-15), désinstallation Dev (Outils, Inutilisés ; jamais un outil du système), désinstallation Applis, commandes de la sélection Docker **une par ligne**. Moyens dans l'ordre : `wl-copy` (Wayland), `xclip` puis `xsel` (X11), sinon **OSC 52** ; sous SSH, OSC 52 d'abord. Texte échappé (S-11), sans caractère de contrôle, passé par l'entrée standard d'un programme appelé par son chemin absolu, sorties muettes, arrêté après 2 s ; OSC 52 en base64 (écrit pour le projet, sans dépendance). Avec OSC 52 on ne sait pas si le terminal accepte : le message le dit et rappelle Maj+glisser. Copier n'exécute jamais rien. Module `presse_papiers`, copie faite par la boucle principale (seule à écrire vers le terminal) | 2026-12-09 |
| D-40 | Molette dans les fenêtres superposées (`fix/molette-fenetres`, remarque de l'utilisateur sur le panier), validé par l'utilisateur : une fenêtre ouverte reçoit la molette **où que soit la souris** (rien ne bouge derrière) ; dans le panier, la corbeille et les Réglages, un cran = ↓ ou ↑ trois fois (la ligne choisie se déplace) ; les **fenêtres de texte** (comptes rendus, confirmations, ce que perdrait un dossier) défilent à la molette, ↑↓, Page↑↓, Début, Fin, sans dépasser la fin, avec une ligne « ▴ N lignes au-dessus · ▾ N lignes de plus » quand le texte dépasse ; les boutons restent visibles ; une autre fenêtre repart du haut. Maj+molette reste le défilement horizontal. Hauteur du texte replié mesurée par `Paragraph::line_count` de Ratatui (option `unstable-rendered-line-info` : à revérifier à chaque mise à jour de Ratatui) | 2026-12-09 |
| D-39 | Ergonomie selon la taille du terminal (`fix/audit-terminal`, après le premier essai dans un vrai terminal), validé par l'utilisateur, qui travaille sur un portable et sur un grand écran : **petit écran (80 colonnes)** : le nom passe d'abord (au moins 20 colonnes, 14 en mode détaillé) ; s'effacent dans l'ordre la barre de proportion, puis Récent et Fichiers (détaillé), Type puis Dossier (Gros fichiers), Activité (Dev), Dossiers (Caches), Créée et Image (Docker), Traces puis Origine (Applis), tous redits dans la fiche ; onglets aux noms de 5 lettres (l'actif garde son nom) ; sous-onglets et lignes de filtres ou de boutons abrégés pour tenir sur la ligne. **Grand écran** : nom limité à 60 colonnes (la taille reste près de lui) ; au-delà de 140 colonnes, la fiche s'élargit d'une colonne pour deux, 70 au plus. **Barre du bas** : les touches qui ne tiennent pas disparaissent (`,`, `r`, puis celles de l'onglet, de la fin vers le début) ; `?` et `q` restent ; le dernier message prend la place laissée par les touches, au moins le tiers droit, coupé avec « … » ; `p voir le panier` dès qu'il n'est plus vide. Aide : les lignes longues passent à la ligne. Fil d'Ariane trop long : le dernier élément garde sa fin (`…/home`). Les essais en terminal (`scripts/essai-terminal.sh`) passent par 80×24, 120×32 et 200×50. | 2026-12-08 |
| D-38 | Exclusions des scans (E1-9, `feat/exclusions`), validé par l'utilisateur : **exclure ≠ protéger** : un dossier exclu n'est **jamais parcouru** (vitesse, vie privée, disque de sauvegarde), alors qu'une règle « protégé » le compte sans jamais le proposer. Chemins écrits **comme dans les règles** (`~`, `$XDG_…`, `/`, `*` dans un nom) ; un chemin exclu exclut tout ce qu'il contient ; refusés : `/`, le dossier personnel entier, un chemin relatif ou avec `..`. Rangés dans **`preferences.toml`**, section `[scan]`, clé `exclusions` (lecture tolérante de D-37). Appliqués par les trois scans : interface, `jdd scan`, `sudo jdd scan --privileged` (préférences de l'utilisateur **d'origine**, dans `~/.config`). Une partition exclue n'est pas parcourue du tout ; un dossier demandé explicitement à `jdd scan <dossier>` l'est. Dans l'index (schéma v4, colonne `exclu`) le dossier reste, **visible dans l'Explorateur** en « ⊘ exclu », sans taille, jamais au panier ni dans les autres onglets ; résumé du scan : « N dossiers exclus ». **`e`** (Explorateur, Treemap) exclut ou rétablit le dossier choisi, sans confirmation ; effet au **prochain scan** (« ⊘ à exclure », « ⊘ à scanner ») ; un dossier pris par un motif `*` se retire dans les Réglages. Fenêtre Réglages : liste, `Suppr` ou `[✕]`. Coût mesuré (2 millions de fichiers, 330 000 dossiers, 5 motifs `*`) : dans le bruit de mesure, grâce à une comparaison du dernier nom d'abord. | 2026-12-08 |
| D-37 | Préférences (E9-9, `feat/preferences`), validé par l'utilisateur : fichier **TOML** `$XDG_CONFIG_HOME/j-disk-doctor/preferences.toml` (à défaut `~/.config/…`), avec `version = 1`. Retenus : défilement horizontal, mode et tri de l'Explorateur, tri et filtres des Gros fichiers, tags Docker gardés et rétention du cache ; **pas** l'état de navigation (onglet, dossier, panier). Enregistré **dès qu'un réglage change**, par fichier provisoire puis renommage ; droits et lien symbolique conservés ; clés inconnues gardées (commentaires personnels non gardés, en-tête explicatif écrit). Fichier **abîmé** : valeurs par défaut, message avec la ligne, fichier **jamais réécrit** tant qu'il n'est pas corrigé. Valeur fausse ou **hors bornes** (tags 1–20, rétention 1–365 jours) : cette clé seule reprend sa **valeur par défaut** (pas la borne, qui cacherait une faute de frappe), message qui la nomme ; une valeur hors du cycle mais dans les bornes est acceptée, la touche passe ensuite à la valeur proposée suivante. Dossier non modifiable : un seul message, réglages valables jusqu'à la fermeture. **Fenêtre Réglages** (touche `,`, repère « réglages » de la barre) : ↑↓, Entrée/Espace/clic pour la valeur suivante, chemin du fichier et état d'enregistrement. L'interface ne tournant jamais en root (D-11), pas de cas `sudo`. | 2026-12-08 |
| D-36 | Fichiers des paquets (S-13, `feat/paquets-proprietaires`), validé par l'utilisateur : **deux protections**. (1) Les zones des gestionnaires de logiciels deviennent des règles intégrées « protégé, à désinstaller » (Flatpak, Nix, Guix, Homebrew ; ostree protégé ; bases de toutes les familles : dpkg, rpm, dnf, zypper, pacman, apk, portage, xbps, Slackware, eopkg, swupd, snap). (2) Les fichiers déclarés par les paquets (dpkg, pacman, apk, portage, pkgtools, xbps, eopkg par leurs fichiers ; rpm par `rpm -qa`) : **refus au panier**, y compris d'un dossier qui n'en contient **qu'un seul** (prudence), et ligne « Paquet : … » dans la fiche de l'Explorateur. Liste complète gardée **compacte en mémoire** (environ 20 Mo pour 320 000 chemins, lue en 0,1 s sur la machine de développement), lue au premier besoin, jamais pour un chemin du dossier personnel | 2026-12-08 |
| D-35 | Désinstallation des applications (E10-5, `feat/applis-desinstaller`), validé par l'utilisateur : **Steam** : `steam://uninstall/<id>` ouvert par `xdg-open`, Steam demande lui-même confirmation (seule exception à S-16, qui ne lance qu'un lanceur pour qu'il pose sa question) ; autres lanceurs de jeux : indication seule ; **appli à la main** : dossier au panier (corbeille) avec ses traces, **caches ● cochés d'office**, ainsi que son **lanceur du menu** (précisé pendant l'implémentation : inutile sans l'appli), configuration et données ▲ **jamais cochées d'office** ; **après la désinstallation d'un paquet** (commande officielle, fenêtre existante, `sudo` dans le terminal) : ses traces personnelles sont **proposées au panier sans être cochées** ; préfixes Proton (`compatdata/<id>`) et caches de shaders des jeux désinstallés : au panier (corbeille) | 2026-12-08 |
| D-34 | Applications (E10), validé par l'utilisateur : **onglet dédié « 9 Applis »** (tranche D-26) ; la barre raccourcit « Gros fichiers » en « Gros » sous 108 colonnes, puis réduit les onglets non actifs à leur touche ; par défaut, les **paquets installés à la demande qui apportent un lanceur au menu** (`t` : tous ceux demandés ; les dépendances jamais listées) ; apt : **`remove`**, pas `purge` (traces personnelles proposées à part) ; **pas de « dernière utilisation »** sauf quand le lanceur la note (Steam, Lutris). Lecture : dpkg, pacman, apk, snap, flatpak par leurs fichiers ; rpm et nix-env par leur commande. Traces : nom égal (réduit à lettres et chiffres) ou suivi d'une version, au premier niveau de `~/.config`, `~/.cache`, `~/.local/share` et un niveau dessous (dossiers d'éditeur) pour les noms d'au moins 6 caractères | 2026-12-08 |
| D-33 | Docker : interrogé par sa ligne de commande (`docker`, sinon `podman`), **jamais par ses fichiers** (règle protégée) ; l'interface ne passe pas root (groupe `docker` ou Podman sans root) ; **sélection Docker séparée du panier** (suppressions sans corbeille), **1 tag gardé par dépôt**, rétention du build cache **7 jours** par défaut, conteneurs arrêtés et volumes orphelins **jamais cochés d'office**, seconde confirmation nommant chaque volume ; dépendance `serde_json` pour lire les réponses | 2026-12-08 |
| D-32 | Inutilisés (E5-10) : proposé seulement si aucun projet ne peut l'utiliser, **ni version par défaut, ni système**, outil (sorte de paquet pour le SDK Android) demandé par au moins un projet, et aucune demande de cet outil sans version installée ; image système Android : proposée si aucun émulateur ne l'utilise (un `config.ini` illisible bloque toutes les images) ; venv isolés et AVD exclus ; commande officielle d'abord (`x`, programme du PATH, pas de shell, nom de version en `-…` refusé), sinon corbeille | 2026-12-08 |
| D-31 | Croisement besoins ↔ outils **prudent** : une version qui pourrait servir compte comme utilisée (`>=18` : toutes les 18 et plus ; borne haute ignorée ; `1.8` = Java 8) ; une demande non comprise (`lts/*`, `*`) ne conclut rien | 2026-12-08 |
| D-30 | Outils installés : **table de gestionnaires large** (D-23) dans `dev/outils.rs`, tailles lues dans l'index, version par défaut lue dans les petits fichiers des gestionnaires, rien n'est lancé ; **lecture seule** jusqu'à E5-10 (la fiche affiche la commande officielle de désinstallation) ; `Tab` passe d'un sous-onglet à l'autre, puis à l'onglet suivant | 2026-12-08 |
| D-15 | Projets : **tous ceux de l'index, sans configuration** : un dossier contenant `.git` ou un fichier repère de projet (noté au scan, index v3), où qu'il soit ; le plus haut l'emporte en cas d'imbrication ; ni le dossier personnel ni les zones exclues (exclusions personnelles : E1-9) | 2026-12-08 |

### D-10 · Stack technique — détail
**Choix : Rust + Ratatui (TUI).** Objectifs de l'utilisateur : qualité, légèreté, interface terminal lisible et utilisable comme une vraie interface graphique (défilement, clics), et apprendre un nouveau langage.

| Option | Pour | Contre |
|---|---|---|
| **Rust + Ratatui** ✅ | Binaire unique (~5–10 Mo), démarrage instantané ; scan parallèle le plus rapide (`jwalk`) ; le compilateur oblige à traiter les erreurs (idéal pour un outil qui supprime) ; écosystème complet (`trash`, `rusqlite`, `xxhash`/`blake3`, `bollard`, `serde_yaml` → remplacé par `toml`, voir D-24) | Apprentissage exigeant ; compilation lente ; clics souris à gérer soi-même (repérer la zone cliquée) ; outillage lourd en dev (rustup ~1–1,5 Go, `target/` 1–3 Go) |
| Go + Bubble Tea | Presque aussi léger et rapide, langage simple | Moins de garanties à la compilation |
| Python + Textual | Widgets et souris les plus complets d'emblée | Lourd (interpréteur), scan 3–10× plus lent, rien de nouveau à apprendre |
| Web local (FastAPI + React), Electron, Tauri | Treemap et graphiques riches | Plus lourds ; l'utilisateur préfère le terminal |

Ce que l'on accepte en terminal : une treemap plus grossière (blocs colorés, ~20–40 rectangles lisibles) en complément du tableau, et pas d'aperçu d'images pour l'instant.
Conséquences : pas de serveur web ni de port à protéger. Il faut prévoir tôt une couche « zones cliquables » réutilisable (E0-6). Le terminal cible (GNOME Terminal) gère les couleurs 24 bits et la souris.

### D-11 · Droits pour scanner tout le disque — détail
Certaines zones (`/var/lib/docker`, `/root`, `/var/log`…) ne sont lisibles qu'en root.
- **A. ✅** L'appli (interface, panier, suppressions) tourne en utilisateur. Les zones illisibles sont signalées. Seule une sous-commande de scan (ex. `jdd scan --privileged`) peut être lancée via `sudo`, en lecture seule. Elle écrit l'index, puis rend le fichier à l'utilisateur (`chown`). L'interface n'est jamais lancée en root.
  Précision (2026-12-07, D-13) : une commande officielle confirmée par l'utilisateur peut commencer par `sudo`. Seul ce processus enfant devient root, le temps de la commande ; `sudo` demande lui-même le mot de passe, l'interface ne le voit pas et ne change jamais de droits.
- B. Toute l'appli en root : simple mais dangereux.
- C. Helper privilégié via polkit/pkexec pour des opérations précises.

### D-13 · Actions nécessitant sudo — détail
**Choix** (2026-12-07) : A **et** lancement depuis l'outil.
- La fiche affiche la commande officielle (A).
- Pour une règle **fournie**, `x` propose de la lancer : confirmation (« Annuler » par défaut, « définitif »), puis l'interface se met en pause et rend le terminal ; `sudo` y demande le mot de passe. Au retour : espace gagné mesuré sur la partition, ligne « commande » au journal, proposition de rescanner.
- La commande d'une règle de l'utilisateur reste seulement à copier (S-15).
- Écarté : `pkexec` (fenêtre graphique, absente en SSH ou sans agent polkit, contraire à D-23).

### D-19 · Parcours du disque — détail
Parcours écrit pour le projet et réparti sur tous les cœurs avec `rayon`. Il ne suit jamais les liens symboliques et ne franchit jamais un point de montage : c'est l'orchestrateur qui choisit les racines à scanner (D-20). Un fichier à plusieurs noms (lien physique) n'est compté qu'une fois, grâce à la paire (périphérique, inode). Un dossier illisible est noté, puis le parcours continue ; un fichier disparu pendant le scan est ignoré.
Écarté : `jwalk`, moins de contrôle sur les erreurs et les frontières de montage.
Mesure de référence sur la machine de développement : `find` parcourt `/` en 22 s sur un seul cœur. Objectif : moins de 10 s.

### D-20 · Partitions scannées — détail
On lit la table des montages du noyau (`/proc/self/mountinfo`) et on classe chaque montage :
- **Scanné** : partition locale d'un vrai disque, quel que soit le système de fichiers (ext2/3/4, btrfs, xfs, zfs, f2fs, bcachefs, jfs, reiserfs, nilfs2, vfat, exfat, ntfs, ntfs3, fuseblk, hfsplus…), y compris sur LVM, LUKS ou RAID.
- **Ignoré mais listé dans le résumé** : systèmes virtuels (`proc`, `sysfs`, `tmpfs`…), images (`squashfs` des snaps, `iso9660`), couches de conteneurs (`overlay`), montages réseau (`nfs`, `cifs`, `sshfs`…), supports amovibles probables (sous `/media` ou `/run/media`), instantanés (`/.snapshots`, timeshift).
- **Pas de double comptage** : un montage « bind » d'une partie d'un système déjà scanné est ignoré. Des sous-volumes btrfs montés séparément (`/` et `/home` sur Fedora, par exemple) sont scannés chacun une fois.

### D-21 · Contenu de l'index — détail
Tous les dossiers avec leurs totaux. Les fichiers dont la **taille sur disque** est ≥ 1 Mo (seuil réglable) sont enregistrés un par un. Pour chaque dossier, ses petits fichiers sont résumés (nombre, tailles). La liste des petits fichiers d'un dossier est lue sur le disque à la demande, quand on l'ouvre dans l'Explorateur.
Mesure sur la machine de développement, en utilisateur : 324 000 dossiers, 11 000 fichiers ≥ 1 Mo, 2 millions de petits fichiers. L'index fait environ 30 Mo, contre environ 250 Mo s'il contenait tout.
Les noms de fichiers sont conservés en octets bruts : sous Linux, un nom n'est pas forcément de l'UTF-8 valide.

### D-22 · Emplacement et écriture de l'index — détail
- Emplacement : `$XDG_DATA_HOME/j-disk-doctor/index.sqlite`, soit par défaut `~/.local/share/j-disk-doctor/index.sqlite`.
- Le scan écrit dans un fichier temporaire, qui remplace l'ancien index d'un seul coup (renommage) une fois le scan terminé. Un scan interrompu ne casse jamais l'index précédent.
- En scan privilégié (`sudo`, `doas` ou `pkexec`), l'index est écrit chez l'utilisateur d'origine (`SUDO_UID`, `DOAS_USER`, `PKEXEC_UID`), puis lui est rendu (`chown`).
- Écriture **en une seule transaction à la fin du scan**, depuis l'arbre en mémoire. Dépendance : `rusqlite`, avec SQLite intégré au binaire.
  *Ajusté le 2026-12-07 pendant l'implémentation* : le fil d'écriture dédié prévu au départ n'apporte rien. Mesure sur la machine de développement : 325 000 dossiers et 11 000 fichiers écrits en 0,4 s, pour un index de 19 Mo, avec un pic mémoire d'environ 120 Mo. À reconsidérer si la mémoire pose problème sur de très gros disques.
- **Confidentialité et écriture sûre** (*ajouté le 2026-12-07*, branche `fix/droits-index`). L'index liste tous les fichiers du disque, y compris ceux de `/root` après un scan privilégié :
  - dossier en `0700` (refermé s'il était ouvert aux autres), fichier en `0600` ;
  - SQLite construit la base dans un brouillon privé, puis on la copie à côté de l'index et on renomme ;
  - toutes les écritures se font par rapport au descripteur du dossier vérifié (`openat`, `renameat`, `fchown`), avec `O_NOFOLLOW` et `O_EXCL`. Le dossier ne peut pas être un lien et doit appartenir à l'utilisateur concerné ;
  - en scan privilégié, le brouillon est dans `/tmp`, jamais dans un `TMPDIR` venu de l'utilisateur.
  Ainsi, root ne peut jamais être amené à écrire ailleurs que dans le dossier prévu.
- Seul un scan **complet** remplace l'index. `jdd scan <chemin>` affiche un résumé sans toucher à l'index, pour ne pas remplacer l'index du disque par celui d'un seul dossier.

### D-23 · Portabilité — détail
Exigence de l'utilisateur : un outil général, utilisable sur n'importe quel PC Linux. Il ne doit pas être dimensionné pour la machine de développement.
- **Aucune supposition** sur la distribution, l'environnement de bureau, le gestionnaire de paquets ou le système d'init. Les modules propres à un outil (apt, journald, snap, flatpak…) ne s'activent que si cet outil est détecté.
- **Disques** : voir D-20. Il faut aussi supporter `/home` ou `/var` sur des partitions séparées.
- **Fichiers** : noms non UTF-8, chemins très profonds, liens physiques en masse (pnpm, ostree, flatpak), fichiers creux.
- **Terminal** : fonctionne avec 256 couleurs, et entièrement au clavier si la souris n'est pas disponible.
- **Distribution du binaire** (plus tard) : binaire statique (musl) pour x86_64 et aarch64, indépendant de la version de glibc.
- **Tests** : sur des arborescences créées pour le test et des exemples variés, jamais sur les chemins d'une machine réelle.

### D-12 · Suppression définitive — détail
**Choix C** (2026-12-07). Mettre à la corbeille sur le même disque ne libère aucun espace tant qu'elle n'est pas vidée.
- Tout élément passe d'abord par la corbeille : il n'existe pas de suppression définitive directe par élément.
- À la fin d'une exécution, un raccourci propose : « Libérer l'espace maintenant : vider de la corbeille les N éléments qu'on vient d'y mettre ». Il ne touche **que** ces éléments, jamais le reste de la corbeille. Il demande une confirmation séparée et l'action est inscrite au journal.
- La vue Corbeille (E4-7) permet aussi de vider plus tard.
- Écartées : A (option « supprimer définitivement » par élément) et B (corbeille seule, sans raccourci).

### D-28 · Corbeille — détail
Implémentation propre de la spécification freedesktop (environ 200 lignes) plutôt que la crate `trash`, pour garder le contrôle :
- vérification de l'identité de l'élément au tout dernier moment (S-4) ;
- jamais de copie entre partitions : corbeille de la partition concernée, `$racine/.Trash-<uid>` (S-8) ;
- tests sur une fausse corbeille dans un dossier jetable.
Compatible avec la corbeille du bureau (fichiers `.trashinfo`), donc restaurable depuis le gestionnaire de fichiers.

### D-24 · Format des règles — détail
**Choix : TOML.** La bibliothèque YAML de référence en Rust (`serde_yaml`) n'est plus maintenue depuis 2024. TOML est le format natif de l'écosystème Rust (`Cargo.toml`), bien maintenu (crate `toml`), et évite les pièges de YAML (`no` lu comme « faux », indentation significative).
- Règles fournies intégrées au binaire ; règles de l'utilisateur dans `$XDG_CONFIG_HOME/j-disk-doctor/regles/*.toml`, ignorées si elles ne lui appartiennent pas ou si d'autres peuvent les modifier (S-12).
- Champs : `id`, `nom`, `famille`, `chemins` (`~`, variables XDG, motifs `*`), `risque`, `c_est_quoi`, `on_perd`, `recuperer`, `methode` (`corbeille` | `commande` | `desinstaller`), `commande` (liste d'arguments, S-10), `fermer_avant`.
- Plusieurs règles sur un même chemin : la plus précise gagne ; `protege` l'emporte toujours (S-6).

### D-14 · Doublons — détail
**Choix** (2026-12-07) :
- Recherche en entonnoir : taille exacte → identité (liens physiques fusionnés, E7-2) → hash partiel (début, milieu, fin) → hash complet **xxh3 128 bits**.
- Juste avant de mettre une copie à la corbeille : **comparaison octet par octet** avec l'exemplaire gardé (S-14). Elle écarte tout risque de collision, accidentelle ou fabriquée (xxh3 n'est pas cryptographique).
- Taille minimale : **1 Mo** (fichiers de l'index, D-21) ; en option, pour un dossier choisi, relecture des petits fichiers.
- Exemplaire gardé proposé : copie protégée d'abord, puis dossier de référence (Photos, Documents, Musique) avant Téléchargements / temporaires / caches, puis chemin le plus court ou copie la plus ancienne. L'utilisateur peut en choisir un autre.
- Exclus : fichiers vides, liens symboliques, snap/flatpak, `node_modules`, caches. Après mesure sur la machine de développement (2026-12-07), principe élargi : **seules les données de l'utilisateur sont examinées**. Un fichier décrit par une règle (SDK, configuration…) ou situé dans un dépôt git appartient à un outil ou à un projet, dont les copies internes sont voulues (ex. les `libc.a` du NDK : 6 Go de « doublons » à ne pas toucher). Les fichiers protégés restent examinés, comme exemplaires à garder seulement. Sont aussi exclus les fichiers du système (`/usr`, `/opt`, `/etc`, `/var/lib`, `/var/cache`…, `/nix`, `/gnu`) et les données snap par révision (`<dossier personnel>/snap/<appli>/<révision>`). Mesure : 58 groupes, 778 Mo, tous dans les données personnelles.
- Exclusions étendues à toutes les distributions (D-23), à la demande de l'utilisateur : `/var/db` (Gentoo, Void), Homebrew (`/home/linuxbrew`), Timeshift, et un principe général : **un fichier situé dans un dossier caché appartient à une application ou à un outil** (`~/.config`, `~/.local/share`, `~/.var/app`, `~/.wine`, `~/.steam`, `.git`, `.venv`, corbeilles `~/.local/share/Trash` et `.Trash-1000`, `/.snapshots`…). Plus une liste de dossiers d'outils au nom visible (`node_modules`, `site-packages`, conda, `steamapps`, `drive_c`, `go/pkg/mod`). Ce principe ne fait que réduire ce qui est examiné : il ne peut rien faire supprimer.
- **Projets sans git** (2026-12-07, après test : `style.css` et `react-dom.js` de deux copies d'un site WordPress proposés) : un dossier contenant un fichier repère (`wp-settings.php`, `package.json`, `composer.json`, `Cargo.toml`, `pyproject.toml`, `Makefile`, `CMakeLists.txt`…) est un projet ; ses fichiers sont écartés comme ceux d'un dépôt git. La recherche ne remonte pas au-delà du dossier personnel. Pour deux copies d'un même projet, la question se pose au niveau du dossier entier (E7-4).
- Écarté : faire d'un fichier de projet un exemplaire gardé (jamais proposé, mais témoin). Mesuré : un fichier de build (`app/build/outputs/…apk`, effacé par `gradle clean`) serait devenu l'exemplaire ★ et les deux vraies copies auraient été proposées ; des photos originales de Téléchargements auraient été proposées parce qu'un projet en contenait une copie. Un fichier de projet peut être regénéré ou disparaître avec le projet : seul un fichier protégé sert de témoin.
- **Dossiers identiques** (E7-4, 2026-12-07, choix « A puis B » de l'utilisateur) : A = dossiers strictement identiques (arborescence, types, tailles, cibles des liens, contenu de tous les fichiers), à partir de 10 Mo ; candidats tirés de la signature cumulée de l'index ; un dossier *dans* un projet n'est jamais proposé, un projet entier copié peut l'être ; S-14 étendue aux dossiers (recomparaison complète avant la corbeille). B = dossiers presque identiques (E7-9), ensuite.
- **Dossiers presque identiques** (E7-9, 2026-12-08, validé par l'utilisateur) : règle générale, rien de propre à un type de contenu. Paires trouvées par vote : les gros fichiers de l'index de même nom et même taille votent (poids = taille) pour la paire de racines obtenue en retirant leur fin de chemin commune (racines à des profondeurs différentes acceptées). **60 % du contenu commun exigé de chaque côté** (d'abord « sur le plus petit », corrigé le même jour : un fourre-tout comme Téléchargements contenant tout un dossier ne doit pas former une paire avec lui) ; une paire écartée laisse place à ses sous-paires de même nom ; dossiers refusés : dossier personnel et ses parents, zones exclues, dossier *dans* un projet ou un dépôt, règle non protégée ; paires déjà identiques (E7-4) non répétées ; fichiers classés identique / déplacé / modifié / propre, les **modifiés comptent comme perdus** ; paires seulement (trois versions = trois paires) ; une paire contenue dans une paire retenue n'est pas proposée en plus ; décision toujours manuelle. Mesure de référence : `site-wp`, 85 % de recouvrement, 56 Mo perdus côté ancien. Panier : l'autre dossier y est rattaché comme exemplaire gardé (jamais les deux), avec les fichiers mesurés ; avant la corbeille, le dossier ne part que si les deux dossiers sont toujours ceux de la recherche, qu'aucun fichier n'y est apparu ni n'a changé de taille, et que chaque fichier annoncé conservé est identique octet par octet dans l'autre version (les fichiers annoncés perdus partent : la confirmation les a annoncés). Un dossier sans identifiant d'index entrant au panier est vérifié contre tous les dépôts git de l'index qu'il contient.
- Écartées : BLAKE3 partout (bon choix aussi, mais la comparaison octet par octet rend déjà la recherche sûre), sha256 (plus lent sans gain).

## 🟡 Ouvertes

### D-16 · Stockage du snapshot (module 8)
Où stocker la sauvegarde des configs et comment protéger les secrets (clés SSH/GPG, tokens) ?
Options à étudier : archive chiffrée locale (age/gpg) sur disque externe, dépôt git privé de dotfiles (type chezmoi), stockage cloud chiffré.

### D-17 · Lancement automatique de la restauration (module 8)
Exécution manuelle étape par étape, automatique, ou les deux ? Que faire en cas d'échec d'une étape ?

### D-30 · Version macOS (à évaluer)
Demande de l'utilisateur (2026-12-07) : faire tourner l'outil aussi sur Mac (pour un ami), si cela n'alourdit pas trop l'application. Premier tour d'horizon :
- **Fonctionne tel quel** : Rust, Ratatui/crossterm (Terminal, iTerm2), le scan, l'index SQLite, les doublons, le panier.
- **À écrire pour macOS** : la corbeille (`~/.Trash` sans fichiers `.trashinfo` ; pour que « Remettre » marche dans le Finder, passer par l'API système `NSFileManager.trashItem`) ; la liste des volumes (`/proc` n'existe pas : `getmntinfo`) ; les règles (`~/Library/Caches`, Xcode `DerivedData` et simulateurs, Homebrew `/opt/homebrew`) ; les exclusions système (`/System`, `/Library`, `/Applications`) ; les commandes officielles (`brew` au lieu d'`apt`) ; la détection des applis à fermer.
- **Pièges propres à macOS** : les clones APFS (`cp` crée des copies qui partagent leurs blocs : supprimer un « doublon » cloné ne libère rien, il faudrait le détecter) ; l'autorisation « Accès complet au disque » à donner au terminal ; le volume système en lecture seule.
- Piste : un module `plateforme` avec une version Linux et une version macOS (`#[cfg(target_os = …)]`), le reste du code inchangé. En attendant, éviter de lier du code nouveau à `/proc` quand une alternative portable existe.
- À décider plus tard (après M3), avec un Mac sous la main pour tester.

### D-18 · Mode d'utilisation
- **A.** Commande à lancer à la demande qui ouvre le navigateur *(recommandée en V1)*
- B. Service permanent (systemd utilisateur) avec scans planifiés et alertes « disque presque plein »

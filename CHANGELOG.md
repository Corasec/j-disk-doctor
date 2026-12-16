# Journal des versions

Toutes les évolutions notables de J Disk Doctor (`jdd`) sont notées ici.
Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
numéros de version selon [SemVer](https://semver.org/lang/fr/) : tant que la
version commence par `0.`, l'outil est jeune et chaque version peut changer
son fonctionnement.

La section d'une version sert de texte à sa Release GitHub
(`scripts/preparer-publication.sh`) : son titre est
`## [<version>] - <AAAA-MM-JJ>`, avec la date de publication.
`non publiée` à la place de la date tant que la version est en préparation.

## [0.1.0] - non publiée

Première version publiée.

### Ajouté

- **Interface terminal** pilotable au clavier et à la souris (clic, molette),
  utilisable de 80×24 aux grands écrans, thèmes clair et sombre (`NO_COLOR`
  respecté), aide intégrée et réglages.
- **Scan et Explorateur** : index de tout le disque (SQLite local), navigation
  dossier par dossier, Treemap, répartition par type de fichier, rescan d'un
  dossier, exclusions, évolution de l'occupation dans le temps ; `jdd scan`
  sans interface.
- **Gros fichiers**, **Caches** (navigateurs, gestionnaires de paquets,
  outils de développement, Flatpak, Snap…) avec un niveau de risque pour
  chacun, d'après des règles que l'on peut compléter.
- **Doublons** : fichiers et dossiers identiques ou presque, petits fichiers,
  images similaires (même photo redimensionnée, recompressée ou convertie).
  Sur btrfs et XFS, une copie qui partage ses blocs avec l'original (copie
  « reflink », que `cp` fait de lui-même depuis coreutils 9) est reconnue :
  le gain annoncé est celui qui sera vraiment libéré.
- **Environnement de développement** : SDK, chaînes d'outils et caches des
  projets, avec la commande officielle de nettoyage et la façon de
  réinstaller.
- **Docker** (et Podman) : images, cache de construction, volumes, conteneurs
  arrêtés.
- **Applications** : paquets, jeux, applications installées à la main et
  restes de configuration d'applications désinstallées (lecture seule).
- **Panier, corbeille et journal** : rien n'est supprimé sans revue ; tout
  passe par la corbeille du bureau (restaurable), simulation avant de vider,
  journal de chaque action et de la commande lancée. Juste avant d'agir,
  chaque élément est revérifié : même disque, même inode et même date de
  naissance qu'au scan, sinon il reste en place.
- **Français et anglais** : la langue suit le système (`LC_ALL`,
  `LC_MESSAGES`, `LANG`) ou le réglage « langue » ; les règles se traduisent
  par une sous-table `[regle.en]` ; `install.sh` parle aussi les deux
  langues. README en anglais (`README.en.md`).
- **Alerte « disque presque plein » et scans planifiés** (facultatifs) :
  `jdd check` lit l'espace libre sans lire aucun fichier et prévient par
  une notification de bureau, sans se répéter ; `jdd schedule` l'installe
  toutes les heures, avec un scan hebdomadaire en priorité basse, par des
  minuteries systemd de l'utilisateur (sans `sudo`, sans service
  permanent ; lignes `crontab` sans systemd) ; seuil réglable ; l'interface
  le dit aussi à son ouverture.
- Binaires pour Linux `x86_64` et `aarch64`, en deux variantes : `gnu`
  (glibc 2.28 ou plus récente) et `musl` (statique). `aarch64` n'est encore
  essayé qu'en émulation.
- Script `install.sh` : installation sans `sudo` dans `~/.local/bin` (ou
  `--systeme`), choix de la variante, somme SHA-256 vérifiée, mise à jour
  (`--mise-a-jour` ou `--update`) et désinstallation (`--desinstaller` ou
  `--uninstall`) qui garde l'index et les préférences sauf demande.

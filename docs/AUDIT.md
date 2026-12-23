# Audit de fin de projet (E11)

## E11-1 · Parcours utilisateur (2026-12-09)

**Méthode.** Casquette de testeur, dans un vrai terminal (tmux), sur un dossier
personnel factice fabriqué par `scripts/dossier-factice.sh` (≈ 240 Mo, noms
inventés : projets Node/Rust/Python avec dépôts git, caches XDG, flatpak et
snap, gros fichiers, doublons, dossiers identiques, images similaires, vieux
fichiers, noms accentués, emoji, liens, tube nommé, dossier illisible,
corbeille non vide). `HOME` pointé sur ce dossier, `JDD_RACINE_SCAN` aussi ;
dossier supprimé à la fin. Parcours : premier lancement, chaque onglet avant
et après le scan, panier, simulation, corbeille pour de vrai, restauration,
vidage de la corbeille, Journal et Évolution, Réglages et thèmes, `NO_COLOR`,
clavier et souris, à 80×24, 120×32 et 200×50. Docker et Applis lisent le vrai
système : seulement regardés, rien n'en est noté.

**Ce qui marche bien.** Le scan, l'Explorateur, la Treemap, la fiche ;
panier → simulation → confirmation (« Annuler » choisi d'office) → compte
rendu → rescan automatique ; restauration ; vidage de la corbeille (avec
l'avertissement pour ce que d'autres programmes y ont mis) ; Journal avec les
commandes ↻ ; les quatre thèmes et `NO_COLOR` (sélection en vidéo inverse) ;
onglets et cases à la souris ; mise en page des trois tailles dans l'ensemble.
Les clés SSH et le profil Firefox sont bien protégés, le dossier illisible est
signalé.

Corrigés : ✅ (branche et décision dans `docs/DECISIONS.md`). A-2, A-3, A-4 : `fix/risques-explorateur` (D-53). A-1, A-6, C-1 : `fix/premiers-pas` (D-54). A-5, A-11 : `fix/apres-restauration` (D-55). A-7 : `fix/sous-totaux-caches` (D-56). A-8 : `fix/journal-80` (D-57). A-9, A-10 : `fix/colonnes-80`. C-2, C-3, C-9, C-13 et le texte de D-3 : `fix/textes` (D-58). C-5, C-6, C-7, C-11 : `fix/marges-fenetres` (D-59). C-4, C-8 : `fix/comptes` (D-60). C-10 et les couleurs de risque de la Treemap pour les dossiers reconnus par Dev : `fix/grands-ecrans` (D-61). C-12 : `fix/barre-grand-ecran` (D-62).

Gravité : **gênant** (trompe ou bloque l'utilisateur), **cosmétique**,
**à discuter** (choix de conception à revoir ensemble), **à vérifier**.

### Gênants

| N° | Où | Constat | Attendu |
|---|---|---|---|
| A-1 ✅ | Onglets 2, 3, 4, 5, 7 avant le premier scan | « Onglet « Gros fichiers » : à venir. » : on croit la fonction pas encore programmée | « Pas encore de scan : r pour scanner » (comme l'Explorateur) |
| A-2 ✅ | Explorateur, `.git` d'un projet | Cochable sans aucun avertissement ; la fiche dit seulement « Espace : ajouter au panier » (l'onglet Dev, lui, ne prend jamais un dossier suivi par git) | Au moins un risque « ▲ vérif. » et une fiche « historique du dépôt : perdu » ; ou refusé |
| A-3 ✅ | Explorateur et panier | Colonne Risque vide pour `node_modules`, `target`, `.venv`, `__pycache__` ; la fiche ne dit pas ce que c'est. Le panier les montre aussi sans risque | « ● régén. » et « dépendances Node · ↻ npm install », comme dans l'onglet Dev |
| A-4 ✅ | Explorateur, `~/.var`, `~/snap`, `~/.config` | « Contient un élément protégé (Profils Firefox et Thunderbird) » et refus du panier, alors qu'aucun Firefox n'y est installé. Cause : `Regles::protege_a_l_interieur` compare seulement les motifs de la règle, sans vérifier que le dossier protégé existe | Ne citer (et ne refuser pour) un élément protégé que s'il existe dans l'index ou sur le disque |
| A-5 ✅ | Onglet Dev après une restauration | Le projet dont on vient de restaurer `node_modules` reste à « 0 o », sans case, jusqu'à la relance de jdd. Cause trouvée en corrigeant : l'élément restait **masqué dans tous les onglets** (masques posés à la mise à la corbeille, jamais retirés) | Onglet Dev recalculé après le rescan de la restauration |
| A-6 ✅ | Fenêtres de confirmation | Le bouton qui a le focus est **souligné**, le bouton d'action est en **gras** : on lit « Mettre à la corbeille » comme sélectionné alors que c'est « Annuler » | Un seul repère du focus, sans ambiguïté (vidéo inverse ou `›[Annuler]‹`) |
| A-7 ✅ | Onglet Caches | Les sous-totaux se recouvrent : « Caches des applications » (tout `~/.cache`, 16,1 Mo) contient déjà pip, Yarn, Firefox, Miniatures ; Bureau 18,5 + Dev 11,3 + Navigateurs 4,9 ≠ 24,5 Mo de l'en-tête | « Caches des applications » sans ce qui a déjà une ligne à soi (« le reste de ~/.cache »), ou l'imbrication montrée |
| A-8 ✅ | Journal à 80×24 | « ~/Proj…_modules » pour deux projets différents : impossible de savoir lequel ; la colonne Résultat garde de la place vide | Colonne Élément plus large, coupe qui garde le nom du projet |
| A-9 ✅ | Onglet Dev à 80×24 | « analyse-donnees⚠ non commité », « vieux-prototypepropre » : nom collé à la colonne suivante | Une espace au moins, nom coupé avec « … » |
| A-10 ✅ | Réglages, 80 et 120 colonnes | « Exclusions des scans · dossiers jamais parcourus (e sur un dossier de l'Explo » : coupé net | Phrase repliée sur deux lignes |
| A-11 ✅ | Gros fichiers | Après une relance, les fichiers mis à la corbeille apparaissent (sans case, « ■ protégé ») ; pendant la session ils n'y étaient pas : liste incohérente et bruit | Fichiers de la corbeille absents de la liste (ou regroupés « dans la corbeille ») |

### À discuter

Décisions de l'utilisateur (2026-12-09) : **D-1** oui, avec un avertissement ;
**D-2** oui, un mode « petits fichiers » jamais automatique, lancé à la main,
qui dit avant de partir qu'il est lent ; **D-3** seuil de 10 Mo gardé, mais
annoncé dans le texte de l'onglet Doublons ; **D-4** oui, `c` ouvre la
corbeille depuis tous les écrans. Ordre des corrections : A-2, A-3, A-4, puis
A-1 et A-6, puis A-5 et A-11, puis A-7 à A-10, puis les cosmétiques.

Mise en œuvre validée par l'utilisateur (2026-12-10), à faire dans cet ordre,
une branche chacune :

1. ✅ **D-4** (`fix/corbeille-partout`, D-63) : `c` ouvre la corbeille depuis tous les onglets ; dans la Treemap,
   le mode de couleur passe de `c` à `m` (aide et barre du bas suivent) ;
   « c corbeille » dans la barre du bas (parmi les premières touches à
   disparaître sur petit écran, toujours dans l'aide).
2. ✅ **D-1** (`fix/git-panier`, D-64) : une **règle unique**, dans tous les onglets, pour tout élément
   situé dans un dépôt git (sauf `.git` lui-même) : s'il est **ignoré par git**
   (`git check-ignore`) et ne contient **aucun fichier suivi**
   (`suivi_par_git`), il passe au panier quel que soit l'état du dépôt (jamais
   poussé, commits non poussés, non commité, stash), avec un avertissement
   (« Projet jamais poussé : seul ce dossier, ignoré par git, partira ; le code
   reste. ») gardé sur la ligne du panier ; sinon, le dépôt qui le contient
   doit être propre et poussé (`probleme_depot`). Restent bloqués : non suivi
   mais pas ignoré, git muet, dépôt d'un autre utilisateur. Corrige aussi un
   **trou trouvé en lisant le code** (à confirmer d'abord par un test) :
   `App::verifier_ajout` ne regarde que les dépôts *dans* l'élément
   (`Index::depots_git`), jamais le dépôt *qui le contient* : on pourrait
   mettre au panier `projet-a/src` avec des modifications non commitées
   (principe 5). Dans l'onglet Dev, `OngletDev::blocage` ne bloque plus les
   dossiers ignorés. Limite connue : un dossier personnel qui est lui-même un
   dépôt (dotfiles) bloque tout ce qui n'est pas ignoré tant qu'il n'est pas
   propre.
3. ✅ **D-2** (`feat/petits-doublons`, D-65) : touche `f` de l'onglet Doublons ; une fenêtre explique d'abord
   que l'index ne garde que les fichiers de 1 Mo et plus (D-21), donc qu'il
   faut relire le dossier personnel, ce qui peut prendre plusieurs minutes
   ([Lancer] [Annuler]) ; jamais automatique, progression affichée, Échap
   arrête. Fichiers de **16 Ko à 1 Mo** ; sautés : dossiers cachés, dossiers
   reconnus par Dev (`node_modules`, `target`, `.venv`, `.git`), caches,
   exclusions de l'utilisateur. Section « Petits fichiers en double », même
   fiche, même exemplaire gardé, même vérification octet par octet avant la
   corbeille (S-14) ; résultats pour la session seulement (pas dans l'index).

| N° | Où | Constat | Question |
|---|---|---|---|
| D-1 ✅ | Onglet Dev | Un projet git jamais poussé (projet purement local, sans remote, cas courant) ne peut jamais aller au panier, même pour `target/` ou `node_modules/` ignorés par git, qui ne contiennent aucun travail | Le principe 5 de `docs/SCOPE.md` protège le travail git ; faut-il l'appliquer aux dossiers régénérables ignorés par git ? (les autoriser avec un avertissement ?) |
| D-2 ✅ | Doublons | Seuls les fichiers de 1 Mo et plus sont comparés : trois copies d'une facture PDF de 300 Ko ne sont pas trouvées | Un mode « petits fichiers aussi » (relecture du disque, plus lent) ? |
| D-3 ✅ | Doublons, dossiers presque identiques | `projet-a` et sa copie avec un fichier en plus ressortent seulement comme un fichier `.odp` en double, pas comme dossiers presque identiques | Seuil voulu (dossier trop petit) ou manque ? |
| D-4 ✅ | Corbeille | Accessible seulement par Journal puis `c` ; rien dans la barre du bas des autres onglets ni dans le titre | Un accès plus visible (titre, compte rendu) ? |

### Cosmétiques

| N° | Où | Constat |
|---|---|---|
| C-1 ✅ | Aide | Section « Affichage (à venir) : / filtrer » : fonction absente |
| C-2 ✅ | Barre d'état | « 5 dossiers rescanné en 4 ms » : accord du pluriel |
| C-3 ✅ | Fiche des petits fichiers | « moins de 1 Mio » alors que partout ailleurs Mo, Ko |
| C-4 ✅ | Explorateur | « (2 petits fichiers) 0 o » : un lien symbolique et un tube nommé comptés comme fichiers |
| C-5 ✅ | Fiches | Ligne repliée qui repart en colonne 0 : « compilation Rust · ↻ » puis « cargo build » (Dev) ; case « [ ] » coupée sur deux lignes devant le chemin d'une copie (Doublons) |
| C-6 ✅ | Fenêtres | Texte replié sans marge à gauche : avertissement du panier, Simulation, Aide (« │Navigation »), axe de l'Évolution (« │240,7 Mo ») |
| C-7 ✅ | Fenêtres superposées | Une colonne de lettres de la fiche reste visible à droite de la fenêtre (Panier, Simulation, Compte rendu) |
| C-8 ✅ | Doublons | « 22,3 Mo récupérables » devient « 22,3 Mo » après la recherche d'images |
| C-9 ✅ | Aide | Compteur « 0/102 » : commence à 0 |
| C-10 ✅ | Panier vide à 200×50 | Très grande fenêtre vide ; « Dans l'Explorateur : Espace » alors que tous les onglets savent remplir le panier |
| C-11 ✅ | Corbeille | Colonne Taille collée au bord droit |
| C-12 ✅ | Explorateur, Dev à 200×50 | Colonnes groupées à gauche, grand vide à droite (largeurs fixes) |
| C-13 ✅ | Vue corbeille | Après `r` (restaurer), le message « … restauré dans … » s'écrit dans la barre d'état, cachée par la fenêtre : rien ne confirme la restauration, sinon la ligne qui disparaît |

### À vérifier

| N° | Constat | Suite |
|---|---|---|
| V-1 ✅ | « Scan terminé en 1 ms » pour 147 fichiers : vraisemblable sur un petit dossier en cache, à confirmer sur la mesure de durée | Confirmé le 2026-12-21 : la durée est celle du parcours seul (`ui/tache_scan.rs`, `scan::lancer`), sans l'écriture de l'index ; 140 fichiers en cache : 0 à 1 ms, le programme entier moins de 10 ms. Reste cosmétique : sous la milliseconde, « 0 ms » s'affichait : corrigé le 2026-12-21 (`fix/duree-sous-ms`), « < 1 ms » (`format::duree`, vérifié par le scénario `tailles`) |
| V-2 ✅ | Une fois, `c` dans le Journal a semblé sans effet (corbeille non ouverte) ; non reproduit | Clos le 2026-12-21 : jamais revu depuis ; aucun sous-onglet ne garde `c` (Évolution ne prend que les flèches et les pages) ; couvert par `c_ouvre_la_corbeille_depuis_tous_les_onglets` (`tests/panier.rs`) et quatre scénarios de `scripts/essai-terminal.sh`, dont un depuis le Journal |

## E11-2 · Audit du code (2026-12-10)

**Plan validé le 2026-12-10**, du plus grave au moins grave, un lot après
l'autre : 1. sécurité des suppressions (relecture ligne à ligne, essais
« méchants » sur des dossiers jetables) ; 2. plantages (accès par indice,
conversions `as`, terminal après un plantage ; ligne à ligne) ; 3. messages
d'erreur ; 4. portabilité (systèmes de fichiers, distributions en conteneurs
Docker, terminaux) ; 5. performance sur une arborescence factice de 1 à 2
millions de fichiers ; 6. tests instables (suite lancée une vingtaine de
fois) ; 7. dépendances (`cargo audit`). Lots 3 à 7 par échantillons.

**Lot 6 élargi le 2026-12-10 (validé par l'utilisateur) : stratégie des
tests**, le script d'essais complet durant environ 15 minutes. Trois
niveaux : pendant le travail, les tests du module touché et clippy ; avant
chaque fusion, `cargo test` complet et, dans `scripts/essai-terminal.sh`,
les scénarios de la fonction touchée et de ses voisines (scénarios choisis
par leur nom) ; aux jalons (fin d'un lot, avant publication), le script
complet, les essais en root et la robustesse. En plus : le script complet
lancé par la CI à chaque fusion dans `main` (une régression ailleurs est
rattrapée aussitôt, corrigée par une branche `fix/…`) ; le script accéléré
(attendre que l'écran change au lieu des pauses fixes de 0,6 s après chaque
touche, scénarios en parallèle, chacun avec son serveur tmux et son dossier
jetable ; objectif 3 à 4 minutes) ; la règle écrite dans `CONTRIBUTING.md`.

**Lot 8 ajouté le 2026-12-10, fait juste après le lot 3** : cycle de vie,
ressources et pannes. Angle mort révélé par L2-6 : les essais vérifiaient
ce que l'outil affiche, jamais qu'il s'arrête ni ce qu'il consomme. Au
programme : chaque façon de quitter (`q`, Ctrl+C, SIGTERM, terminal fermé,
`kill -9`, plantage) dans chaque état (repos, scan, doublons, commande
lancée, fenêtre ouverte), puis processus disparu, index et journal intacts,
pas de fichier temporaire restant, relance possible ; deux `jdd` en même
temps ; programme externe qui ne répond pas (`git`, `docker`) ; longue
session (mémoire, descripteurs, fils stables) ; disque plein ou en lecture
seule pendant une écriture (conteneur, petit `tmpfs`) ; Ctrl+Z puis `fg`,
connexion `ssh` coupée. Méthode : provoquer la panne exprès, et vérifier à
chaque essai les effets de bord (processus restants, fichiers temporaires,
consommation au repos).

**Inventaire.** Environ 37 000 lignes hors tests, 15 000 de tests. Aucun
`unwrap()` ni `expect()` hors tests ; un seul `panic!` (règle intégrée
invalide, voulu : ces règles sont fixes et testées) ; 4 blocs `unsafe`
(gestionnaires de signaux) ; environ 237 accès par indice ; 8 `as u16`,
25 `as usize`. Ce qui détruit est concentré dans `corbeille/vidage.rs` ;
le reste déplace (`corbeille/mod.rs`) ou retire des fichiers temporaires.

Gravité : **grave** (des données hors de la corbeille peuvent être perdues),
**moyen** (une garantie de `docs/SCOPE.md` est affaiblie, sans perte
définitive), **faible** (cas rare, ou conséquence bénigne), **cosmétique**,
**à vérifier**.

### Téléchargements de l'audit (à supprimer)

Tenu à jour à chaque téléchargement, pour ne rien oublier d'une session à
l'autre. Relu le 2026-12-13 (D-98), puis le 2026-12-22 (fin d'E11-5 : chaque image gardée sert à un script d'essai) : une partie est devenue l'outillage de
la CI locale et reste installée ; le reste est supprimé. Seule
l'émulation ARM a été installée avec `sudo`, par l'utilisateur.

**Gardés : outils de la CI locale** (`scripts/ci-locale.sh`, CONTRIBUTING
§ CI locale). Pour tout retirer si le projet s'arrête : les commandes
ci-dessous.

| Quoi | Taille | Sert à | Pour le retirer |
|---|---|---|---|
| `cargo-audit` 0.23 et sa base RustSec (`~/.cargo/advisory-db`) | 24 + 64 Mo | tâche `audit` | `cargo uninstall cargo-audit && rm -rf ~/.cargo/advisory-db` |
| `cargo-about` 0.9.3 | 16 Mo | tâches `licences` et `binaires` | `cargo uninstall cargo-about` |
| Rust 1.89 (`rust-version`) | 561 Mo | tâche `rust_minimal` | `rustup toolchain remove 1.89` |
| Rust des binaires (`scripts/rust-binaires.txt`, 1.100.1) et ses cibles musl et aarch64 | 1,2 Go | tâche `binaires` | `rustup toolchain remove 1.100.1` |
| Cibles macOS de ce Rust, `aarch64-apple-darwin` et `x86_64-apple-darwin` (téléchargées le 2026-12-16, D-105) | 295 Mo | tâche `macos` | `rustup target remove --toolchain 1.100.1 aarch64-apple-darwin x86_64-apple-darwin` |
| Zig 0.15.2 et cargo-zigbuild (`~/.local/share/jdd-zig`) | 401 Mo | tâche `binaires` | `rm -rf ~/.local/share/jdd-zig` |
| Images Docker `almalinux:8`, `almalinux:9`, `debian:12`, `ubuntu:latest`, `alpine:latest`, `busybox:latest` | ≈ 620 Mo | essais des binaires et d'`install.sh` | `docker rmi almalinux:8 almalinux:9 debian:12 ubuntu:latest alpine:latest busybox:latest` |
| Image Docker `ubuntu:24.04` | 78 Mo | essais en root | `docker rmi ubuntu:24.04` |
| Image Docker `jdd-essai-partage` (construite le 2026-12-16 depuis `ubuntu:24.04` : btrfs-progs, xfsprogs, tmux, procps ; dosfstools et exfatprogs ajoutés le 2026-12-22 ; paquets téléchargés une fois) | ~165 Mo | essais en root des copies partagées (D-105), instantanés (P-1, P-3), identité btrfs (P-4), corbeille par système de fichiers (E11-5 lot 2) | `docker rmi jdd-essai-partage` |
| Image Docker `jdd-essai-systemd` (construite le 2026-12-22 depuis `ubuntu:24.04` : systemd, dbus, session utilisateur ; paquets téléchargés une fois) | 103 Mo | essai réel de `jdd schedule` sous systemd (`scripts/essai-systemd.sh`, AUDIT P-12) | `docker rmi jdd-essai-systemd` |
| Image Docker `jdd-captures` (construite le 2026-12-23 par `scripts/captures-guide.sh` depuis `jdd-essai-partage` : `git` téléchargé, compte `ana`) | ~80 Mo de plus | captures d'écran du guide (D-132), à refaire avant une version dont l'interface change | `docker rmi jdd-captures` |
| Image Docker `jdd-essai-arm` (construite le 2026-12-22 par `scripts/essai-tests-arm.sh` : `alpine:3.21` arm64 + `git`, téléchargés) et la cible de compilation aarch64 (~13 Go, `target/essai-arm` ou celle donnée par `CIBLE_ARM`) | 21 Mo + 13 Go | suite de tests sur aarch64 (AUDIT P-24), à relancer avant une version | `docker rmi jdd-essai-arm` ; `rm -rf target/essai-arm` |
| Images Docker `fedora:latest`, `opensuse/tumbleweed:latest`, `archlinux:latest`, `ghcr.io/void-linux/void-glibc-full:latest`, `gentoo/stage3:latest` (téléchargées le 2026-12-14, D-103) | ≈ 2 Go | essais réels par famille de distributions (dnf 5, zypper, pacman), à commencer par `jdd snapshot --list` | `docker rmi fedora:latest opensuse/tumbleweed:latest archlinux:latest ghcr.io/void-linux/void-glibc-full:latest gentoo/stage3:latest` |
| Image Docker `bash:3.2` (téléchargée le 2026-12-21 avec l'accord de l'utilisateur, D-114) | 12 Mo | `scripts/essai-install.sh` : `install.sh` sous le bash 3.2 de macOS | `docker rmi bash:3.2` |
| Image Docker `homebrew/brew` (téléchargée le 2026-12-18 avec l'accord de l'utilisateur, D-112) | 2,1 Go | `scripts/essai-homebrew.sh` : lecture d'un vrai Homebrew | `docker rmi homebrew/brew` |
| Cache de la CI (`~/.cache/j-disk-doctor-ci` : compilations par chaîne Rust, arbre du commit vérifié) | ≈ 24 Go (2026-12-22) ; vidé tout seul, chaîne par chaîne, quand le `Cargo.lock` ou Rust changent | CI rapide en 2 min au lieu de 13 | `rm -rf ~/.cache/j-disk-doctor-ci` (se reconstruit au passage suivant) |
| Émulation ARM (`qemu-user-static`, `binfmt-support`, installés par l'utilisateur avec `sudo`) | — | essais des binaires aarch64 | `sudo apt remove qemu-user-static binfmt-support` |

**Supprimés**

| Quoi | Téléchargé le | Supprimé le |
|---|---|---|
| Images Docker `fedora:latest`, `archlinux:latest`, `opensuse/tumbleweed` et conteneurs `l4-*` (lot 4) | 2026-12-10 | 2026-12-10 |
| Dépendances Rust copiées (`cargo vendor`, 323 Mo) et archive des sources (lot 4), dans le brouillon | 2026-12-10 | 2026-12-10 |
| Arborescence factice de 2,4 millions de fichiers et son image ext4 de 5 Go (lot 5), dans le brouillon | 2026-12-11 | 2026-12-11 |
| Premier Zig et cargo-zigbuild, dans le brouillon (remplacés par `~/.local/share/jdd-zig`) | 2026-12-11 | 2026-12-11 |
| Dossier factice (`scripts/dossier-factice.sh`, ≈ 240 Mo), dans le brouillon | 2026-12-10 | brouillon vidé (constaté le 2026-12-13) |
| Cibles musl et aarch64 du Rust **stable** (≈ 540 Mo ; les binaires utilisent le Rust épinglé, qui a les siennes) | 2026-12-11 | 2026-12-13 |
| Image Docker `jdd-essai-podman` (102 Mo ; essai réel de Podman, réponses gardées dans `tests/donnees/podman/`) | 2026-12-22 | 2026-12-22 |
| Compilations périmées du cache de la CI (22 Go, partition du cache pleine), avec l'accord de l'utilisateur ; cible de compilation aarch64 du premier essai de P-24 (13 Go, brouillon) | 2026-12-15 à 2026-12-22 | 2026-12-22 |

### Lot 1 · Sécurité des suppressions

**Relu ligne à ligne** : `corbeille/mod.rs` (mise à la corbeille),
`verifications.rs`, `emplacement.rs`, `execution.rs` (exécution, « libérer »),
`vidage.rs` (suppression définitive), `contenu.rs` (liste, restauration), les
refus du panier, les autres suppressions (fichiers temporaires de l'index et
des préférences).

**Ce qui tient** (vérifié par la relecture et par des essais sur des
dossiers jetables) : identité disque + inode lue par le dossier parent
ouvert (S-4) ; renommage sans jamais écraser, `.trashinfo` réservé en
`O_EXCL` ; corbeille ouverte sans suivre les liens et refusée si elle est un
lien ou appartient à un autre (essai : corbeille remplacée par un lien,
refusée) ; vidage par rapport à des dossiers ouverts, liens jamais suivis,
arrêt à un autre système de fichiers ; « libérer » ne vise que les éléments
de l'exécution ; un élément qui contient la corbeille (le dossier personnel)
est refusé ; restauration sans écraser, `..` dans le chemin d'origine
refusé ; noms piégés (retour à la ligne, octets non UTF-8, `-rf`, `%41 %`,
240 caractères) : corbeille, liste et restauration correctes ; parent en
lecture seule : « droits insuffisants », rien ne bouge.

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L1-1 ✅ | grave | `vidage.rs` | Le vidage ne s'arrête qu'à un **autre numéro de disque** : un montage *bind* du même système de fichiers a le même numéro. Un dossier mis à la corbeille par un autre programme (`mv`, gestionnaire de fichiers) avec un montage *bind* à l'intérieur : « tout supprimer » dans la vue Corbeille efface le contenu du dossier d'origine du montage, hors de la corbeille. `jdd` lui-même ne met pas un tel dossier à la corbeille (S-5 lit la table des montages). **Confirmé** par un essai en conteneur (root) : le fichier du dossier d'origine est effacé, la suppression ne s'arrête qu'au point de montage lui-même (« Device or resource busy ») | Avant de descendre dans un dossier : `statx` et l'attribut « racine de montage » (Linux ≥ 5.8), plus la table des montages au début de chaque suppression |
| L1-2 ✅ | moyen | `corbeille/mod.rs`, `verifier` puis `deplacer` | L'identité est vérifiée **avant** les autres contrôles ; la comparaison octet par octet d'un doublon (S-14) peut durer des minutes sur un gros fichier. Si l'élément est remplacé entre-temps, c'est le nouveau, non vérifié, qui part à la corbeille (réversible, mais contraire à S-4) | Revérifier l'identité juste avant le renommage, et la destination juste après (sinon la remettre en place) |
| L1-3 ✅ | faible | `verifier`, `restaurer` | Le chemin du parent est vérifié (`canonicalize`) puis rouvert par son nom : un dossier du chemin remplacé par un lien entre les deux passerait. L'identité lue par le dossier ouvert limite l'effet (même inode), mais les contrôles S-5, S-6, S-9 et git portent sur le chemin | Ouvrir le chemin dossier par dossier sans suivre de lien (`O_NOFOLLOW` depuis `/`) |
| L1-4 ✅ | faible | `vidage.rs`, `ouvrir_pour_vider` | Rendre un dossier en lecture seule modifiable (`chmodat`) suit les liens. Seul cas : un sous-dossier modifiable par tous dans un dossier mis à la corbeille, où un autre utilisateur remplacerait l'entrée par un lien vers un dossier à nous | Ouvrir d'abord, puis changer les droits par le descripteur (`fchmod`) |
| L1-5 ✅ | moyen | Règles | Les dossiers de `jdd` (index, journal, préférences, règles de l'utilisateur) ne sont protégés par aucune règle : on peut les mettre au panier, l'index en cours d'utilisation compris, et perdre le journal (ce qui a été supprimé, commandes pour réinstaller) | Règle protégée intégrée pour `$XDG_DATA_HOME/j-disk-doctor` et `$XDG_CONFIG_HOME/j-disk-doctor` |
| L1-6 ✅ | faible | Vue Corbeille, suppression | Supprime par le nom, sans identité : si un autre programme met un élément du même nom dans la corbeille entre l'affichage et la confirmation, c'est lui qui est supprimé | Noter disque + inode à la lecture de la corbeille et les exiger au vidage |
| L1-7 ✅ | faible | `deplacer` | Essai : un nom de plus de 245 octets ne peut pas aller à la corbeille (`nom.trashinfo` dépasse 255 octets). Message trompeur : « corbeille inutilisable : … File name too long » | Raccourcir le nom dans `files/` (le `.trashinfo` garde le chemin complet, la restauration rend le vrai nom) |
| L1-8 ✅ | cosmétique | `restaurer` | Essai : un chemin d'origine avec `..` est refusé avec « un dossier du chemin d'origine est devenu un lien » | « chemin d'origine anormal » |
| L1-9 ✅ (lot 4 : corbeille et restauration essayées sur vfat et exFAT, la revérification après le renommage ne se trompe pas ; remontage : L4-2) | à vérifier | vfat, exFAT | Ces systèmes n'ont pas de vrais inodes : le numéro peut changer quand le noyau oublie le fichier. S-4 bloquerait alors (« relancez un scan ») sur une clé USB : sûr, mais gênant. Depuis L1-2, l'identité est aussi revérifiée juste après le renommage dans la corbeille : si un renommage change le numéro sur ces systèmes, l'élément serait remis en place à chaque fois | Essai au lot 4 (image disque vfat en conteneur) |

### Lot 2 · Plantages

**Méthode.** Relecture des accès par indice, des découpes de texte, des
soustractions qui peuvent passer sous zéro, des divisions, des conversions
`as` et des blocs `unsafe` ; puis deux tests exploratoires (non gardés) sur
le dossier factice de `scripts/dossier-factice.sh`, compilés avec la
vérification des débordements (un calcul faux y plante aussitôt) :

- **toutes les tailles** : chaque onglet (Docker et Applis sur les faux
  systèmes des tests), avant et après avoir descendu dans la liste, et dix
  fenêtres (Répartition, Panier, Simulation, Confirmation, Réglages,
  Corbeille, Aide, Évolution, petits fichiers…), dessinés à 22 largeurs
  (1 à 700 colonnes) × 16 hauteurs (1 à 120 lignes) : environ 25 000 dessins ;
- **au hasard** : 24 suites de 4 000 touches et clics au hasard (souris
  comprise, tailles changeantes, panier exécuté pour de vrai dans une copie
  jetable), `HOME` et dossiers XDG redirigés vers le brouillon, empreinte du
  vrai dossier de `jdd` identique avant et après.

**Ce qui tient.** Aucun `unwrap()` ni `expect()` hors tests. Les lignes
des listes sont recalculées à chaque accès et lues avec `.get()` : leurs
indices correspondent toujours aux données du moment, et les clics
utilisent les zones du dernier dessin. Découpes de texte sur des positions
données par `find`/`rfind` ou des longueurs vérifiées ; divisions entières
gardées (total nul, largeur nulle) ; calculs de mise en page protégés
(`saturating_sub`, `min`). Les décodeurs d'images sont isolés
(`catch_unwind`). Gestionnaires de signaux (`unsafe`) : ne font rien, et
l'ancien est remis. **Au hasard : 96 000 événements, aucun plantage.**
**Toutes les tailles : un seul plantage (L2-2).**

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L2-1 ✅ | moyen | `ui/mod.rs`, crochet de plantage | Le crochet installé par `ratatui::init` remet le terminal en état **quel que soit le fil qui plante**. Si un fil d'arrière-plan plante (scan, doublons, Dev…), l'interface le signale bien (« s'est arrêté brutalement ») mais continue de dessiner sur un terminal rendu (écran normal, clavier non brut, souris coupée), et le message du plantage s'écrit par-dessus l'écran | Remettre le terminal seulement si le fil principal plante ; pour un autre fil, garder le message et l'afficher dans l'interface (« … s'est arrêté brutalement : …, signalez-le ») |
| L2-2 ✅ | faible | `vue_panier.rs`, `centrer` | Essai : à 700 colonnes (grand écran, petite police), la largeur d'une fenêtre centrée (`largeur × pourcentage`, en `u16`) déborde : plantage en test ; en version optimisée, fenêtre de taille fausse | Calculer en `u32` |
| L2-3 ✅ | faible | `corbeille/contenu.rs` (mesure), `corbeille/vidage.rs` | Essai : une arborescence de 30 000 niveaux dans la corbeille fait **déborder la pile** à l'ouverture de la vue Corbeille et au vidage : arrêt net, terminal non remis en état, et à chaque ouverture. 3 000 niveaux passent ; le scan et l'index s'arrêtent d'eux-mêmes à la longueur maximale d'un chemin. Cas pathologique | Parcours sans récursion (pile explicite) |
| L2-4 ✅ | faible | Signaux | Rien ne rattrape SIGTERM (`kill`, fermeture de session) ni SIGHUP : `jdd` s'arrête en laissant le terminal en mode brut, sur l'écran secondaire | Rattraper SIGTERM, SIGHUP : drapeau relevé par la boucle, sortie normale |
| L2-5 ✅ | cosmétique | Onglet Docker | Deux découpes de texte par octets sur des données de Docker (décalage horaire « +0100 », nom de volume anonyme) planteraient sur un caractère non ASCII ; Docker n'en produit pas | `is_ascii`, `chars().take(12)` |
| L2-6 ✅ | moyen | Signaux, attente du clavier | **Régression de L2-4**, vue par l'utilisateur (processeur à 100 % dans `htop`, 19 `jdd` orphelins des essais) : SIGHUP rattrapé, un `jdd` dont on ferme le terminal ne mourait plus ; `crossterm` 0.29 relit alors sans fin un terminal disparu (« fin de fichier »), sans rendre la main, un cœur à 100 %. Même sans signal, tout terminal fermé sous un `jdd` qui ne reçoit pas SIGHUP finissait ainsi | SIGHUP plus rattrapé (arrêt immédiat, rien à remettre en état) ; attente du clavier faite par l'outil (`poll`, qui voit la fermeture) ; garde finale de `scripts/essai-terminal.sh` : aucun `jdd` des essais ne doit rester en vie |

**D-L2 ✅ (accepté le 2026-12-10, `tests/robustesse.rs`).** Les deux tests exploratoires, en plus léger, valent
la peine d'être gardés dans la suite : un dossier factice construit dans le
test (quelques Mo), toutes les tailles et quelques suites au hasard à
graines fixes, en moins de 30 secondes. Ils attraperaient à l'avenir tout
nouveau calcul de mise en page faux.

### Lot 3 · Messages d'erreur

**Méthode.** Pannes provoquées dans un vrai terminal (`tmux`, dossier
jetable, à 120 et 250 colonnes) : index, journal, préférences et règle
abîmés ; dossier de données en lecture seule ou remplacé par un lien ;
`git` absent ; Docker sans droit sur son socket ; ouvrir un fichier sans
session graphique ; mise au panier et mise à la corbeille dans un dossier en
lecture seule ; `HOME` absent ; pas de terminal ; erreurs de la ligne de
commande. Puis relecture des quelque 45 endroits du code qui collent une
erreur dans un message.

**Ce qui tient.** La plupart des messages écrits pour l'outil disent ce qui
s'est passé et quoi faire : Docker sans droit (« votre compte n'est pas dans
le groupe docker (sudo usermod -aG docker $USER, puis se reconnecter).
L'outil ne passe jamais root. (a : réessayer) ») ; `git` absent (le projet
est marqué « à vérifier », le panier le signale) ; pas de session graphique ;
préférences abîmées (« valeurs par défaut ; le fichier n'est pas modifié tant
qu'il n'est pas corrigé ») ; `--privileged` sans root (« Relancez avec :
sudo jdd scan --privileged ») ; refus du panier pour un dossier non
modifiable ; simulation. Un scan remplace bien un index abîmé. Codes de
sortie corrects (1 erreur, 2 mauvais usage).

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L3-1 ✅ | moyen | Fenêtres superposées (panier, confirmation…) | Un message posé pendant qu'une fenêtre est ouverte s'écrit dans la barre du bas, que la fenêtre remplace par ses propres raccourcis : **il est invisible**. Essai : journal abîmé, « Exécuter » dans le panier : rien ne se passe, aucun message (le refus « Journal inaccessible, rien n'a été fait » existe pourtant) ; idem « Corbeille introuvable » | Montrer le message dans la fenêtre ouverte, ou garder la barre du message visible sous les fenêtres |
| L3-2 ✅ | moyen | Partout (environ 45 endroits) | L'erreur du système est collée telle quelle, **en anglais** : « Permission denied (os error 13) », « Not a directory (os error 20) », « file is not a database: Error code 26 ». Ce qui suit les deux-points, souvent la cause, n'est pas compris d'un utilisateur francophone, et ne dit pas quoi faire | Un module `erreur` qui traduit les cas fréquents (droits insuffisants, introuvable, disque plein, lecture seule, pas un dossier, fichier abîmé) avec un conseil ; l'original gardé entre parenthèses pour les cas rares |
| L3-3 ✅ | moyen | Barre du bas, Explorateur | Les messages longs sont coupés par « … » sur une ligne, **sans moyen de lire la suite** ; la partie coupée est souvent la plus utile (chemin, quoi faire). À 120 colonnes : « Préférences illisibles (… » perd « valeurs par défaut… » ; à 250 colonnes, le refus du panier est encore coupé | Voir D-L3 |
| L3-4 ✅ | faible | Index, journal, historique abîmés | « Index illisible : file is not a database… », « Journal illisible : … » : ne disent ni quel fichier ni quoi faire. Pour l'index : un scan (`r`) le remplace ; pour le journal et l'historique (à garder), il faut l'écarter soi-même | Dire le fichier et la marche à suivre (« r : un nouveau scan le recrée » ; « mettez-le de côté (renommez-le) pour en commencer un nouveau ; l'outil n'y touche pas ») |
| L3-5 ✅ | faible | Règles de l'utilisateur | Une règle invalide donne l'erreur TOML brute, sur plusieurs lignes aplaties : « TOML parse error at line 1, column 1 \|1 \| [[regle]] \| ^^^^^^^^^missing field `nom` » | Ligne et champ en français (« ligne 1 : champ « nom » manquant »), renvoi au format des règles |
| L3-6 ✅ | faible | Compte rendu de la corbeille | Échec dans un dossier non modifiable : « droits insuffisants : le système refuse de le déplacer » ne dit ni quel dossier ni quoi faire (le refus du panier, lui, le dit). Le même compte rendu propose « l libérer l'espace maintenant » et annonce un rescan alors que rien n'a bougé | Nommer le dossier en cause ; masquer « libérer » et le rescan quand rien n'est parti |
| L3-7 ✅ | faible | Lancement sans terminal | `jdd < /dev/null` (tâche planifiée, tube) : plantage de `ratatui` en anglais (« failed to initialize terminal: … No such device or address »), code 101 | Vérifier le terminal avant : « jdd a besoin d'un terminal ; sans interface : jdd scan » |
| L3-8 ✅ | cosmétique | Ligne de commande | « Error: … Caused by: No such file or directory (os error 2) » (anyhow) et les messages de `clap` en anglais (« error: unexpected argument », « Usage », « Print help ») | Écrire l'erreur nous-mêmes (« Erreur : … », cause traduite par L3-2) ; textes d'aide de `clap` en français là où c'est possible |

**D-L3 (à décider).** Pour les messages longs (L3-3), trois possibilités :
(a) le message passe à la ligne, sur 2 ou 3 lignes, dans l'Explorateur et
dans la barre du bas (qui grandit le temps du message) ; (b) un clic sur le
message, ou une touche, ouvre une fenêtre avec le texte entier ; (c) une
fenêtre « Messages » garde les derniers messages en entier. Recommandation :
(b), en marquant « … (clic : lire en entier) » quand le message est coupé ;
simple, rien ne bouge à l'écran, et il reste lisible à 80 colonnes.

**D-L3 : (b) validé le 2026-12-10, avec l'ordre de correction.** `fix/erreurs-systeme` fait (D-73), `fix/messages-visibles` fait (D-74), `fix/compte-rendu` fait (D-75), `fix/ligne-de-commande` fait (D-76) : **lot 3 terminé**.

**Ordre de correction.** `fix/erreurs-systeme` (L3-2, L3-4, L3-5 :
le module de traduction d'abord, il sert aux autres) ; `fix/messages-visibles`
(L3-1, L3-3 selon D-L3) ; `fix/compte-rendu` (L3-6) ; `fix/ligne-de-commande`
(L3-7, L3-8).

### Lot 8 · Cycle de vie, ressources et pannes

**Méthode (2026-12-10).** Relecture de la boucle principale, des signaux,
des fichiers temporaires (index, préférences) et de chaque programme
externe lancé ; puis pannes provoquées dans un vrai terminal (`tmux`,
serveur à part), sur le dossier factice et sur une arborescence jetable de
300 000 fichiers, `HOME`, dossiers XDG et `TMPDIR` redirigés vers le
brouillon. Disque plein et lecture seule : interface lancée dans un
conteneur (`ubuntu:24.04`, utilisateur non root) avec de petits `tmpfs`.
Après chaque essai : processus restants, fichiers temporaires, état du
terminal, `PRAGMA integrity_check` de l'index et de l'historique.

**Ce qui tient.**

- **Quitter** : `q`, Ctrl+C, SIGTERM et terminal fermé, au repos, pendant
  un scan, pendant une recherche de doublons (2,3 Go) et fenêtre ouverte :
  arrêt en moins de 60 ms, aucun processus ni fichier temporaire restant,
  terminal rendu, relance normale.
- **Commande officielle lancée** (faux programme qui ne rend pas la main) :
  terminal fermé, la commande s'arrête avec `jdd` ; Ctrl+C n'arrête que la
  commande (« a été interrompue », retour à l'interface) ; Ctrl+Z suspend
  les deux, `fg` reprend correctement.
- **Deux `jdd` en même temps**, scans lancés ensemble six fois : index et
  historique intègres, rien de perdu.
- **Longue session** (31 scans, 720 changements d'onglet, 15 recherches de
  doublons) : mémoire stable (18 Mo), 7 descripteurs, un seul fil au repos ;
  au repos, 0,2 % d'un cœur.
- **Disque plein ou en lecture seule** : dossier de données, dossier
  temporaire, préférences : message clair, rien ne reste derrière ; panier
  sur un disque plein : « Journal inaccessible, rien n'a été fait », rien
  ne bouge ; **vider la corbeille sur un disque plein marche**, et c'est
  noté au journal ; un réglage non enregistré reste valable jusqu'à la
  fermeture.
- Docker, gestionnaires de paquets et presse-papiers sont interrogés avec
  un délai.
- Connexion `ssh` coupée : même mécanisme que le terminal fermé (non
  essayée à part). `kill -9` : le terminal reste sur l'écran secondaire, la
  souris capturée ; rien n'est possible côté outil (`reset` le remet).

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L8-1 ✅ | moyen | Signaux, suspension | Essai : `kill -TSTP` puis `fg` : l'interface revient **inutilisable**. Le shell a remis le terminal en mode ligne : écran normal, chaque touche s'affiche (« jjq ») et n'arrive qu'après Entrée, `q` ne répond plus. Ctrl+Z, lui, ne fait rien (en mode brut c'est une touche) : impossible de suspendre l'outil comme `less` ou `vim` | Ctrl+Z suspend proprement (terminal rendu, puis arrêt) ; au retour (SIGCONT), mode brut, écran secondaire et souris remis, écran redessiné ; idem pour un SIGTSTP venu de l'extérieur |
| L8-2 ✅ | moyen | `admissibilite.rs`, ajout au panier et mise à la corbeille | `git` est lancé **sans délai, dans le fil de l'interface** (`status --porcelain`, `stash list`…). Essai : faux `git` qui ne répond pas, Espace sur `target` d'un dépôt : l'interface se fige, `q` sans effet, jusqu'à la fin de git. Cas réels : très gros dépôt, dossier sur un partage réseau lent ou coupé | Délai (30 s) puis refus clair (« git ne répond pas : élément laissé de côté, à vérifier ») ; à terme, vérification en arrière-plan |
| L8-3 ✅ | faible | Sortie de l'outil | Les programmes interrogés en arrière-plan ne sont pas arrêtés à la sortie. Essai : le faux `git` lancé par l'analyse de l'onglet Dev survit à `jdd` (rattaché à `systemd`). Docker et gestionnaires de paquets ont un délai, mais il ne joue plus une fois `jdd` parti | Arrêter à la sortie les programmes encore en cours (git, docker, paquets) |
| L8-4 ✅ | faible | `index/ecriture.rs`, `greffe.rs` | `kill -9`, panne de courant ou manque de mémoire pendant l'écriture de l'index : restent `index.sqlite.tmp-<pid>` (la taille de l'index) dans le dossier de données, **jamais retiré** (seul un processus du même numéro le retire), et le brouillon `jdd-XXXXXX` dans `$TMPDIR`. Confirmé par un essai (écriture ralentie avec `strace`, puis `kill -9`) | Au lancement, retirer les `index.sqlite.tmp-<pid>` dont le processus n'existe plus (fichier à nous, jamais un lien) ; brouillons nommés `jdd-<pid>-…` pour en faire autant |
| L8-5 ✅ | moyen | `regles/mod.rs`, règles intégrées | **Plantage au lancement**, à chaque fois, si `XDG_CONFIG_HOME` est un dossier juste sous la racine (`/config`, `/cfg` : conteneurs, configuration rangée à part) : « thread 'main' panicked… règle intégrée invalide : bureau.toml, règle « electron-caches » : « ** » trop près de la racine », code 101. Le `panic!` voulu suppose des règles fixes ; or `$XDG_CONFIG_HOME` y est remplacé par la valeur de l'utilisateur | Le garde-fou « ** trop près de la racine » protège contre un motif trop large ; sous un dossier de configuration choisi par l'utilisateur, le motif reste borné : compter `$XDG_CONFIG_HOME` comme assez profond, ou écarter la règle avec un message au lieu de planter ; test avec `XDG_CONFIG_HOME=/cfg` |
| L8-6 ✅ | faible | Signaux | SIGINT et SIGQUIT venus de l'extérieur (`kill -INT`, superviseur de tâches) tuent `jdd` sans remettre le terminal : écran secondaire et souris capturée restent, le shell s'affiche par-dessus l'ancienne image. (Ctrl+C au clavier est une touche : sortie propre) | Les rattraper comme SIGTERM |
| L8-7 ✅ | faible | SIGTERM pendant une commande lancée | `jdd` attend la fin de la commande, puis « Entrée pour revenir » : il ne s'arrête qu'après Entrée | Après la commande, si un arrêt est demandé, sortir sans attendre Entrée |
| L8-8 ✅ | cosmétique | Messages « disque plein » | Le brouillon de l'index est construit dans `$TMPDIR` (souvent `/tmp`, un petit disque en mémoire). Plein : « enregistrement de l'index impossible : disque plein : libérez de la place » ; l'utilisateur libère son disque, rien ne change | Dire lequel : « dossier temporaire /tmp plein » ou « dossier de l'index … plein » |
| L8-9 ✅ (L4-1) | à vérifier | Scan des partitions | Essai en conteneur : `jdd scan` échoue en entier : « scan de /etc/hostname impossible : n'est pas un dossier » (un fichier monté seul est pris pour une partition). Concerne aussi toolbox et distrobox | Ignorer les points de montage qui ne sont pas des dossiers ; à traiter au lot 4 (portabilité) |

**D-L8 (à décider).** (1) Ctrl+Z : suspendre l'outil, comme `less`, `vim`
ou `mc` (recommandé : c'est le geste attendu dans un terminal, et la
réparation du retour, L8-1, est nécessaire de toute façon), ou continuer à
l'ignorer et seulement réparer le retour après un SIGTSTP extérieur ?
(2) Délai de git (L8-2) : 30 secondes recommandées (un `git status` d'un
très gros dépôt peut prendre une dizaine de secondes).

**D-L8 validé le 2026-12-10, avec l'ordre de correction** : Ctrl+Z suspend l'outil ; délai de git : 30 secondes.

`fix/regles-xdg` fait (D-77), `fix/git-delai` fait (D-78), `fix/suspension` fait (D-79), `fix/restes-temporaires` fait (D-80) : **lot 8 terminé** (L8-9 rejoint le lot 4).

**Ordre de correction.** `fix/regles-xdg` (L8-5 : plantage au
lancement, le plus simple) ; `fix/git-delai` (L8-2, L8-3) ;
`fix/suspension` (L8-1, L8-6, L8-7, selon D-L8) ; `fix/restes-temporaires`
(L8-4, L8-8). L8-9 rejoint le lot 4.

### Lot 4 · Portabilité

**Méthode (2026-12-10).** Par échantillons, dans des conteneurs Docker
jetables. **Distributions** : Fedora 45 (rpm, dnf), Arch (pacman),
openSUSE Tumbleweed (rpm, zypper), Alpine (musl, apk) ; `jdd` compilé
dans chacune avec le Rust de la distribution (dépendances copiées une fois
par `cargo vendor`), toute la suite de tests lancée en utilisateur normal,
puis l'interface dans tmux. **Systèmes de fichiers** : images de 400 Mo
en ext4, vfat, exFAT, btrfs et xfs montées dans un conteneur privilégié ;
scan, panier, corbeille, vue Corbeille, restauration ; remontage entre le
scan et l'exécution (clé débranchée puis rebranchée). **Terminaux** :
`TERM=linux`, `vt100`, `dumb`, locales `C` et ISO-8859-1 (dans tmux).

**Ce qui tient.**

- **996 tests sur 996** sur les quatre distributions, musl compris.
- **Onglet Applis** : rpm (Fedora 262 paquets, openSUSE 178), pacman et apk
  lus pour la première fois sur une vraie distribution, avec taille,
  version, origine et la bonne commande (`sudo dnf remove`,
  `sudo zypper remove`, `sudo pacman -R`, `sudo apk del`).
- **Corbeille sur les cinq systèmes de fichiers** : `.Trash-<uid>` à la
  racine du disque (norme freedesktop), vue Corbeille et restauration
  correctes.
- Un disque monté dont la racine est illisible est compté à 0, le scan
  continue.
- Affichage identique avec les quatre `TERM` et les deux locales (tmux
  traduit pour son propre terminal : voir L4-5 et L4-6).
- **Non essayés** : NTFS (ntfs3), NFS et SMB, Podman, Nix, Flatpak, Bottles,
  itch.

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L4-1 ✅ | moyen | `scan/mod.rs`, `montages.rs` | **Tout le scan échoue** si un point de montage n'est pas un dossier (L8-9) : « scan de /etc/hostname impossible : n'est pas un dossier ». Cas réels : conteneurs Docker et Podman, toolbox, distrobox (on y travaille souvent), fichiers montés seuls par des outils. Plus largement, la boucle des racines s'arrête à la première qui échoue (`?`) | Ignorer les montages qui ne sont pas des dossiers (nouvelle catégorie « fichier monté ») ; une racine en échec devient une zone illisible, le scan continue |
| L4-2 ✅ | faible | Identité S-4, vfat et exFAT (L1-9) | Essai : clé démontée puis remontée entre le scan et l'exécution : les numéros d'inode changent (20 → 23), l'exécution refuse : « il a changé depuis le scan (ce n'est plus le même élément) : relancez un scan ». Sûr, rien ne bouge, mais **le message est faux**. Sans remontage, tout marche (numéro stable tant que le noyau garde le fichier en mémoire) | Voir D-L4 |
| L4-3 | ✅ fait (`ci/binaires`, D-94) | Binaire publié | Compilé sur la machine de développement, le binaire demande glibc 2.39 : il ne tourne pas sur Debian 12 (2.36) ni RHEL/Alma/Rocky 9 (2.34) | **Piste validée le 2026-12-10** : deux binaires. Un binaire glibc compilé pour une vieille glibc (2.28, par exemple avec `cargo-zigbuild`), le principal : il garde la recherche des comptes par le système (NSS : comptes LDAP, SSSD, annuaire d'entreprise, nécessaires à `sudo jdd scan --privileged`). Un binaire statique musl pour Alpine et les systèmes minimaux (musl ne lit que `/etc/passwd`, et son allocateur est plus lent sur les gros scans). Paquets des distributions ensuite. À mettre en œuvre en E11-3 |
| L4-4 ✅ | cosmétique | Onglet Applis | Le message « Aucun paquet n'apporte de lanceur au menu… » passe à la ligne sans marge : « la demande. » colle au bord | Marge sur toutes les lignes |
| L4-5 ✅ | faible | Terminaux | `jdd` dessine toujours en UTF-8 avec des séquences d'échappement, même sous `TERM=dumb` (shell d'Emacs, certains outils) ou dans un terminal non UTF-8 : écran illisible | `TERM=dumb` : refuser comme sans terminal, avec un message ; locale non UTF-8 : le signaler au lancement |
| L4-6 ✅ (essai de l'utilisateur, 2026-12-11 : console texte à haute résolution, police fine, plusieurs centaines de colonnes ; cadres, barres, vidéo inverse et couleurs des risques corrects, vert et orange bien distincts ; le rond `●` est dessiné en pavé par la police de la console, la couleur et le mot qui le suivent restent : lisible ; souris non essayée ; pas besoin d'un mode 16 couleurs) | à vérifier (utilisateur) | Vraie console texte Linux | Non reproductible en conteneur : glyphes (`▸ ● ▉`) selon la police de la console, 16 couleurs (le noyau approche les 256 couleurs), souris (gpm). L'outil n'a pas de mode 16 couleurs | Essai de deux minutes par l'utilisateur sur une console (Ctrl+Alt+F3), sur un petit dossier et avec les dossiers XDG redirigés ; selon le résultat, un mode 16 couleurs |

**D-L4 (à décider).** Pour L4-2 (clé USB remontée) : (a) garder le refus,
qui est sûr, mais avec un message juste et le geste qui débloque : « sur ce
système de fichiers (vfat, exFAT), l'outil ne peut plus reconnaître le
fichier après un débranchement : R pour rescanner ce dossier, puis
réessayez » ; (b) sur ces systèmes, reconnaître le fichier par sa taille,
sa date de modification et son chemin plutôt que par son numéro. Plus
souple, mais moins sûr : un fichier remplacé par un autre de même taille et
de même date passerait. Recommandation : **(a)**, conforme à S-4 ; le
rescan d'un dossier (`R`) prend une seconde.

**D-L4 : (a) validé le 2026-12-10, avec l'ordre de correction.**

**Ordre de correction.** `fix/montages-fichiers` (L4-1) fait (D-81) ;
`fix/cle-usb` (L4-2 selon D-L4) fait (D-82 : le rescan seul ne suffit pas, le panier garde l'identité de l'ajout ; le message dit de retirer, rescanner, remettre) ; `fix/terminaux` (L4-5) fait (D-83) ; `fix/marge-applis`
(L4-4) fait (même défaut corrigé dans les messages d'erreur de Dev et d'Évolution). **Lot 4 terminé.** L4-3 en E11-3 ; L4-6 vérifié par l'utilisateur (2026-12-11).


### Lot 5 · Performance

**Méthode (2026-12-11).** Arborescence factice générée dans le brouillon
(noms inventés) : 200 projets (`node_modules`, `target`), des caches
reconnus (yarn, pip, npm), 300 photos de 2 Mo dont 100 en double, un
dossier plat de 100 000 fichiers, une branche de 300 niveaux, des
documents ; mesurée à 1, puis 2 millions de fichiers, puis avec 400 000
dossiers de plus (« monorepo » très ramifié), et enfin avec 400 fichiers de
4 Mo identiques sauf au dernier octet et 30 000 fichiers de 20 Ko de même
taille (pire cas des doublons). Interface dans tmux (`JDD_RACINE_SCAN`,
données de jdd dans le brouillon). Cache froid : image ext4 de
l'arborescence (`mkfs.ext4 -d`, sans root) montée dans un conteneur jetable,
démontée entre deux essais. `perf` n'est pas permis aux utilisateurs sur la
machine de développement : mesures de temps et appels système (`strace -c`).

**Mesures (cache chaud, sauf mention).**

| Arborescence | Scan | Index | Mémoire de l'interface |
|---|---|---|---|
| 1 M fichiers, 50 000 dossiers | 0,16 s ; écriture de l'index 0,27 s | 2,9 Mo | 33 Mo |
| 2 M fichiers, 70 000 dossiers | 0,31 s | 4,1 Mo | 50 Mo |
| 2,4 M fichiers, 470 000 dossiers | 0,7 s ; **10 à 12 s à froid** | 26 Mo | 73 Mo |

- Onglets (Treemap, Gros fichiers, Caches, Dev, Explorateur, répartition
  `g`) : affichés en 5 à 15 ms à toutes ces tailles. Applis : 0,25 à 0,4 s
  (lecture des bases de paquets, une fois).
- Rescan ciblé (`R`) d'un dossier de 1,5 million de fichiers : 0,2 à 0,3 s.
- Doublons : 0,8 s pour 400 fichiers de 4 Mo de même taille lus en entier
  (1,6 Go, en cache) ; petits doublons : 4,9 s pour 30 000 fichiers de
  20 Ko ; mémoire maximale 80 Mo.
- Pendant un scan à froid de 10 s : changement d'onglet et annulation
  (Échap) immédiats ; sortie propre.
- Le parcours seul (`jdd scan <dossier>`, sans index) garde l'arbre en
  mémoire : 120 à 160 Mo pour 400 000 à 470 000 dossiers, soit environ
  400 octets par dossier.
- Nombre de fils à froid (`RAYON_NUM_THREADS`) : 4, 12 (défaut, un par
  cœur), 32, 64 : 9,5 s, 9,2 s, 8,7 s, 8,7 s ; gain faible, sous réserve
  (un périphérique loop sérialise les lectures).
- Machine de l'utilisateur, une fois (scan complet pendant l'essai L4-6) :
  environ 1,9 million de fichiers en 17,6 s.
- Incident de méthode : `jdd scan` en ligne de commande ignore
  `JDD_RACINE_SCAN` ; trois mesures ont ainsi parcouru tout le vrai disque
  (lecture seule, données de jdd redirigées dans le brouillon) ; l'index et
  les traces produits ont été supprimés aussitôt, les vrais dossiers de jdd
  sont inchangés (voir L5-1).

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L5-1 ✅ (D-84) | moyen (essais) | `main.rs`, `scan::planifier` | `JDD_RACINE_SCAN` n'est lue que par l'interface : `jdd scan` sous cette variable parcourt tout le disque. Piège pour les essais et les scripts (il vient de servir) | `jdd scan` sans dossier la respecte aussi, comme l'interface (variable réservée aux essais) ; test qui le vérifie |
| L5-2 | à surveiller | Mémoire du scan | Environ 400 octets par dossier pendant le scan (arbre complet en mémoire avant l'écriture de l'index) : 5 millions de dossiers (serveur, NAS) demanderaient environ 2 Go | Rien pour l'instant ; à reprendre si un utilisateur le signale (écriture de l'index au fil du parcours) |
| L5-3 | sans suite | Fils de lecture | Plus de fils que de cœurs ne gagne presque rien à froid | Garder le défaut |

**Conclusion.** Rien de lent ni de gourmand aux tailles d'un poste de
travail, ni dans le pire cas des doublons. **Validé le 2026-12-11** : une seule
branche, `fix/racine-scan-cli` (L5-1), puis le lot 6.

### Lot 6 · Tests instables et stratégie des tests

**Méthode (2026-12-11).** Suite complète (`cargo test --no-fail-fast`)
lancée 20 fois de suite sur la machine de développement ; script d'essai
complet chronométré ; relecture des lancements de programmes dans le code
(les tests écrivent de faux programmes puis les lancent).

**Mesures.** Suite complète : 45 à 50 s (59 s la première fois). Un seul
test instable sur 1 010 : **4 échecs sur 20**. Script d'essai complet :
713 s (près de 12 minutes, tous les scénarios passés), dont environ 6 minutes de pauses fixes (205 appuis de touche,
la plupart joués aux trois tailles, suivis chacun de 0,6 s d'attente).

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L6-1 ✅ | moyen | `presse_papiers::par_programme` | `le_programme_recoit_le_texte_par_son_entree` échoue 4 fois sur 20 : le faux `wl-copy`, tout juste écrit, ne se lance pas (« Text file busy », ETXTBSY : un autre test, en parallèle, a créé un processus pendant que le fichier était encore ouvert en écriture) et le texte part au terminal | Lancer par le même chemin que `externe` (réessai sur ETXTBSY), rendu public |
| L6-2 ✅ | faible | `commande::executer`, `ouvrir` | Même exposition (`status()` sans réessai) ; `tests/commandes.rs` avait échoué ainsi une fois (2026-12-10) | Même correction |
| L6-3 ✅ | moyen (méthode) | `scripts/essai-terminal.sh` | Script complet trop long pour chaque fusion ; pauses fixes de 0,6 s après chaque touche | Attendre que l'écran change (0,6 s au plus) au lieu d'une pause fixe |
| L6-4 ✅ | moyen (méthode) | idem | Impossible de ne lancer que quelques scénarios ; tout s'enchaîne dans un seul serveur tmux | Scénarios en fonctions nommées, choisis par motif (`--seul …`), et lancés en parallèle (chacun son serveur tmux et son dossier jetable) |
| L6-5 ✅ | moyen (méthode) | CI | Le script n'est lancé qu'à la main : une régression d'interface ailleurs passe inaperçue | Tâche de CI sur `main` (après chaque fusion) : tmux installé, binaire compilé, script complet |
| L6-6 ✅ | faible | `CONTRIBUTING.md` | Les trois niveaux de tests (pendant le travail, avant la fusion, aux jalons) ne sont pas écrits | Section « Quels tests, quand » |
| L6-7 ✅ | faible | onglet Applis (`applis::inventorier`) | Vu par le premier passage de l'essai sur la CI (machine très remplie : des dizaines de Go d'outils dans `/opt` et `/usr/local`) : la première lecture de l'onglet prend **11 s** (cache disque froid), les suivantes 0 à 1 s ; pendant ce temps, seulement « Lecture des paquets… », sans progression. La mesure des installations manuelles (parcours complet de chaque dossier) en est la cause probable | Afficher la liste avant les tailles des installations manuelles, ou dire ce qui est lu ; l'essai attend 120 s et note la durée (ligne « >>> Applis lues en … ») |

**Ordre de correction validé le 2026-12-11.** `fix/etxtbsy` (L6-1, L6-2) fait (D-85 ; 0 échec sur 30 passages) ;
`test/essai-scenarios` (L6-4 : fonctions nommées, `--seul`, parallèle) fait
(D-86 ; 38 scénarios, `-j 4` : 187 s deux fois, `-j 8` : 111 s, contre 713 s ;
tous verts) ;
`test/essai-rapide` (L6-3) fait (D-87 ; `-j 4` : 98 à 99 s sur quatre passages, `-j 8` : 64 s, `-j 1` : 342 s contre 713 s ; `-j 12` pendant `cargo test` : 60 s ; tous verts) ; `ci/essai-terminal` (L6-5, L6-6) fait (D-88 ; 103 à 111 s
sur la CI). **Lot 6 terminé.** L6-7 : mesure faite sur la CI (installations
manuelles 14,0 s sur 14,4 s à froid ; paquets 0,4 s), lecture en deux temps
validée le 2026-12-11, `fix/applis-deux-temps` fait (D-89).

### Lot 7 · Dépendances

**Méthode (2026-12-11).** `cargo audit` (base RustSec du jour, 1 641
avis) sur `Cargo.lock` ; mises à jour disponibles (`cargo update --dry-run
--verbose`) ; doublons de versions (`cargo tree -d`) ; licences des paquets
compilés pour Linux (`cargo tree -f "{l}"`) ; fonctions de ratatui
compilées sans servir (essai sans ses fonctions par défaut, annulé
ensuite) ; provenance des paquets ; actions de la CI.

**Ce qui tient.** **Aucune faille connue.** `Cargo.lock` est versionné et
toute la CI compile avec `--locked` ; les 264 paquets viennent de crates.io,
chacun avec sa somme de contrôle. 18 dépendances directes, 156 paquets
compilés sous Linux (265 dans `Cargo.lock`, toutes plateformes comprises).
Deux doublons seulement : `miniz_oxide` 0.8 et 0.9 (à l'intérieur
d'`image`), `syn` 2 et 3 (à la compilation seulement). Licences toutes
permissives (MIT, Apache-2.0, BSL-1.0, Zlib, Unicode-3.0, BSD en option,
SQLite intégré dans le domaine public). `nix` et `rustix` se recoupent un
peu (`nix` : signaux et comptes ; `rustix` : fichiers) : sans suite. La CI
n'a que le droit de lire le dépôt.

| N° | Gravité | Où | Constat | Piste |
|---|---|---|---|---|
| L7-1 ✅ | faible | `Cargo.lock` | `serde`, `serde_core` et `serde_derive` 1.0.229 ont été **retirés** (*yanked*) par leur auteur ; 1.0.230 est compatible. Six autres mises à jour compatibles (dont `chrono` 0.4.46) | `cargo update`, puis suite complète et essai |
| L7-2 ✅ | à discuter | `chrono` (5 fichiers, 11 appels ; 2 fichiers de tests) | Avis RUSTSEC-2026-0543 : **`chrono` n'est plus maintenu**, aucune version corrigée (pas une faille). Sert aux dates de la corbeille (`.trashinfo`, heure locale), du Journal, de l'Évolution et de Docker | (a) garder et accepter l'avis, motif écrit ; (b) passer à `jiff` (conseillé par l'avis ; fuseau local lu dans `/etc/localtime` et la base tz du système) ; (c) `time`, déjà compilé pour le calendrier de ratatui, mais son heure locale échoue dans un programme à plusieurs fils |
| L7-3 ✅ | faible | `Cargo.toml`, `ratatui` | Les fonctions par défaut de ratatui compilent des éléments inutilisés (calendrier, qui tire `time` ; macros) : 8 paquets de plus. Binaire inchangé (7,9 Mo, LTO) | `default-features = false` et la liste de ce qui sert (`crossterm`, `layout-cache`, `underline-color`, `unstable-rendered-line-info`) : essayé, compile |
| L7-4 ✅ | en E11-5 | `rusqlite` | 0.44 est sortie (0.43 utilisée) ; aucun avis | **Fait** le 2026-12-22 (`fix/rusqlite-0.44`) : rusqlite 0.44 (SQLite intégré plus récent, Rust 1.89 au moins comme le projet), base64 0.23 (sans changement de code ; plus qu'une version compilée), et les 18 autres mises à jour compatibles de `cargo update` ; md-5, sha1 et sha2 gardés en 0.10 (comme age). 1447 tests passent ; un index écrit par l'ancien binaire s'ouvre dans le nouveau |
| L7-5 ✅ | moyen (méthode) | CI | Rien ne vérifie les avis automatiquement : un nouvel avis paraît sans que le code change | Étape `cargo audit` dans la CI à chaque push, et un passage programmé chaque semaine ; avis acceptés listés avec leur motif dans un fichier du dépôt |
| L7-6 ✅ | faible | `.github/workflows/ci.yml` | Actions désignées par une étiquette mobile (`@v4`, `@v2`, `@stable`) : leur auteur peut en changer le code sans que le dépôt change. Effet limité (droit de lecture seul) | Épingler chaque action à son commit (empreinte SHA, version en commentaire) |
| L7-7 | ✅ fait (`docs/licence`, D-93) | `Cargo.toml`, dépôt | Le projet n'a pas encore de licence (ni champ `license`, ni fichier `LICENSE`) ; un binaire publié doit reprendre les mentions de licence de ses dépendances | Au moment de la publication : choisir la licence, générer la liste des mentions (outil type `cargo-about`) |

**Ordre de correction validé le 2026-12-11.** `fix/dependances` (L7-1, L7-3) fait (148 paquets compilés au lieu de 156) ;
`ci/audit` (L7-5, L7-6) fait (tâche « Audit des dépendances », `--deny warnings`, chaque push et chaque lundi ; avis acceptés dans `.cargo/audit.toml`) ; L7-2 : **passage à `jiff` décidé**, `fix/jiff` fait (D-91 : module
`src/date.rs`, test du fuseau local ; `cargo audit --deny warnings` sans
aucun avis accepté). **Lot 7 terminé**, jalon vérifié le 2026-12-11 : suite complète (1 020 tests), essai complet sur la CI (38 scénarios, 101 s), essais en root (`scripts/essai-root.sh`, 3 sur 3). L7-7 rejoint E11-3.

**Ajout du 2026-12-14 (`feat/snapshot-secrets`).** La crate `age` (secrets
du snapshot, D-16) amène environ 100 paquets compilés de plus, dont trois
sous **BSD-3-Clause** (`curve25519-dalek`, `x25519-dalek`, `subtle`) :
licence permissive, compatible avec MIT OU Apache-2.0, mention reprise
dans `LICENCES-TIERCES.md` ; ajoutée à `about.toml`, validé par
l'utilisateur le 2026-12-14. Choix de `age` plutôt qu'un format écrit à
la main sur les briques RustCrypto (24 paquets seulement) : validé le même
jour (moins de risque d'erreur de sécurité que de paquets). Avis
RUSTSEC-2026-0374 (`basic-toml` plus maintenu, amené par `age` pour la
compilation seulement) accepté dans `.cargo/audit.toml`, validé le même jour.

## Réécriture de l'historique git (faite le 2026-12-11, D-96)

**Mis à jour le 2026-12-11** : à la demande de l'utilisateur, la réécriture
passe **avant** la mise en œuvre de la publication et de l'installation
(D-93 à D-95) : les Releases et le script d'installation seront faits
directement sur le nouveau dépôt.


**Décidé le 2026-12-11 par l'utilisateur** : la réécriture se fait **à la toute
fin**, juste avant de rendre le code public ; l'historique corrigé est
**poussé sur un nouveau dépôt** (l'actuel reste privé, en archive). Le dépôt
reste privé d'ici là. Restent à trancher à ce moment-là : la méthode, l'adresse
des commits, deux éléments de la version actuelle (voir plus bas).

**Analyse du 2026-12-11** (faite sans rien modifier ; refaire les mesures au
moment de la réécriture, l'historique aura grandi). 298 commits, tous sur
`main`, dont 79 avant le 2026-12-08 ; 136 branches, toutes fusionnées.
Données de la machine de développement trouvées : six (chemin du dossier
personnel, noms de deux dossiers, un script personnel, un vrai chemin de
fichier dans un test, la photographie du disque et du profil), uniquement
dans d'anciennes versions de `docs/MAQUETTES.md`, `docs/SCOPE.md`,
`docs/DECISIONS.md`, `src/ui/vue_doublons.rs` et `src/doublons/`. Aucune
dans les messages de commit. Dans la version actuelle, le nom du compte
restait sous une autre forme (fil d'Ariane `/ › home › <compte>` de trois
maquettes, un commentaire, un chemin de clé USB dans un test) : corrigé le
2026-12-11 (`fix/nom-de-compte`) ; chercher donc aussi le **nom du compte
seul** dans tout l'historique, pas seulement le chemin `/home/<compte>`. La liste exacte se
retrouve dans les lignes retirées par le commit « docs: exemples inventés à
la place des données de la machine » (2026-12-08) ; elle ne s'écrit jamais
dans le dépôt. Avant de réécrire, comparer aussi tout l'historique aux noms
des dossiers et fichiers du dossier personnel (sans rien en noter).

| Méthode | Garde | Contre |
|---|---|---|
| **A** (recommandée) : remplacer ces passages dans tout l'historique (`git filter-repo --replace-text`) par des exemples inventés | Les commits, dates, messages et fusions | Dépend d'une liste complète : rescanner tout l'historique après coup |
| **B** : repartir d'un seul commit | La version actuelle | Tout l'historique public perdu ; aucun risque d'oubli |
| **C** : fondre les commits d'avant le 2026-12-08 en un seul | L'historique depuis le 2026-12-08 | Les 4 premiers jours en un commit |

- **Nouveau dépôt plutôt que `push --force`** : GitHub garde les anciens
  commits accessibles par leur empreinte après un `push --force` (seul son
  support peut les effacer).
- Ne pousser que `main` (les messages « Merge branch '…' » gardent la trace
  des branches). Toutes les empreintes changent ; les D-xx et L-xx restent.
- Réécriture sur une copie neuve ; le dossier de travail n'est rebranché
  qu'après validation. Le jeton `gh` ne vaut que pour le dépôt actuel :
  l'utilisateur crée le nouveau dépôt (ou donne un jeton pour lui).
- Outil : `git-filter-repo` (`sudo apt install git-filter-repo`, à noter
  dans `CONTRIBUTING.md` § Prérequis).
- **Tranché le 2026-12-11** : méthode **A** ; adresse anonyme GitHub dans
  tout l'historique (`--mailmap`) et pour les commits suivants (`git config
  user.email`, propre au dépôt) ; dans la version actuelle, profil « Cible »
  de `docs/SCOPE.md` généralisé et taille du disque des maquettes remplacée
  par des chiffres inventés (`docs/exemples-inventes`). Nouveau dépôt
  `j-disk-doctor` (privé jusqu'à la publication) ; son commit « Initial
  commit » (licence seule) est remplacé par l'historique réécrit, par un
  unique push forcé.


## E9-7 · Audit de l'interface en anglais (2026-12-13, `fix/audit-anglais`)

Parcours de l'interface en anglais aux trois tailles (80×24, 120×32, 200×50, `scenario_langue`), `jdd scan` et `jdd --help` en anglais sur un dossier jetable, et recherche dans le code des textes français restés hors du catalogue. Ordre des corrections et guillemets droits validés le 2026-12-13.

| # | Constat | Correction |
|---|---|---|
| EN-A | Français visible au quotidien : copie d'une commande (`C`), indication de défilement des fenêtres (« ▾ 12 lignes de plus »), raisons de garder une version d'outil (Dev), zones illisibles du scan (« accès refusé »), exclusions refusées, raisons des Doublons (« le fichier a changé depuis le scan »…) | Passés au catalogue ; tests en anglais ; `scenario_langue` vérifie la copie (fait) |
| EN-B | Erreurs techniques en français : contextes d'anyhow (« création de … impossible »…), index absent ou d'une autre version, scan privilégié, refus de l'interface en root, HOME introuvable | Passés au catalogue (`Erreurs`) ; seuls `panic!`/`unreachable!` (bogues) restent en français ; `tests/erreurs_anglais.rs` (fait) |
| EN-C | Guillemets français « … » dans 60 lignes des textes anglais | Guillemets droits "…" ; garde-fous `tests/guillemets_anglais.rs` et `pas_de_francais` (fait) |
| EN-D1 | Tournures : « The checks of the run, done now; … written to the log », « Folder concerned: 2.0 MB at the last scan » | « The same checks as the real run, done now: nothing was moved, created or logged », « Folder size at the last scan: 2.0 MB » (fait) |
| EN-D2 | Doublons à 80×24 : la fin de l'accueil passait sous les boutons (dans les deux langues) | Le texte se serre (sans lignes vides) quand il ne tient pas ; test à 80×24 dans les deux langues (fait) |

Gardés tels quels (décidé le 2026-12-13) : orthographe britannique (colour, recognised, cancelled), cohérente partout ; le dernier message garde la langue où il a été écrit après un changement de langue, comme le Journal ; le « . » visible à côté de la confirmation à 80×24 est la fiche en arrière-plan.

## E11-5 · Constats à relire (portabilité des fonctions déjà faites)

Notés au fil des branches, à traiter pendant la relecture E11-5 (D-103). Lots validés le 2026-12-21 : 1 scan et index, 2 corbeille et panier, 3 emplacements, 4 session et démarrage, 5 Docker, 6 machine et dépendances (L7-4). Lot 1 essayé en conteneur : vfat, exFAT, F2FS, NTFS (`ntfs3`) donnent les totaux de `du` à l'octet, noms non UTF-8 et liens physiques compris ; constats P-3 à P-7, ordre validé : P-3 et P-5, P-4, P-6, P-7 (doc) ; **lot 1 terminé**. Lot 2 essayé en conteneur (`tests/corbeille_systemes.rs`) : mettre à la corbeille, vue Corbeille, restaurer et vider passent sur vfat, exFAT, XFS et btrfs ; `/home` séparé : un élément de `/` n'a pas de corbeille (refus clair, comme GLib et la norme freedesktop) ; aucun déplacement entre disques (renommage seul, `RENAME_NOREPLACE` avec repli vérifié). Constats P-8 à P-10, pistes validées le 2026-12-22 ; **lot 2 terminé**. Lot 3 relu le 2026-12-22 : variables XDG déplacées, caches et profils flatpak et snap déjà couverts ; constats P-11 à P-13, pistes et découpage validés (`fix/variables-outils` pour P-11 et P-13, puis `fix/schedule-environnement` pour P-12) ; **lot 3 terminé**. Lot 4 relu et essayé le 2026-12-22 (Alpine avec BusyBox et musl, Void avec runit, Gentoo de base, systemd en conteneur) : sans systemd les lignes `crontab` sont données, `nice` et `ionice` existent sous BusyBox, `jdd check` marche sans bureau ni `notify-send`, ouverture, copie et notification ont leur repli ; constats P-14 à P-16, pistes validées (`fix/schedule-sans-systemd`) ; **lot 4 terminé**. Lot 5 (Docker) relu le 2026-12-22 : moteur toujours interrogé par ses commandes, données des moteurs protégées, démon injoignable et accès refusé expliqués ; constats P-17 à P-20, pistes et téléchargement de Podman validés ; ordre : `fix/docker-desktop` (P-17), essai de Podman puis `fix/podman` (P-18, P-19), `fix/docker-distant` (P-20) ; tous faits : **lot 5 terminé**. Lot 6 (machine et dépendances) relu et essayé le 2026-12-22 : appels au noyau justes sur aarch64 (numéros calculés d'après la taille des structures) ; constats P-21 à P-24 et L7-4, pistes validées ; corrigés dans le train A (D-126).

| # | Constat | Vu le |
|---|---|---|
| P-1 ✅ | **Instantanés btrfs et ZFS** (snapper par défaut sur openSUSE, Timeshift sur Fedora ou Ubuntu en btrfs) : **toute** suppression peut ne rien libérer tant qu'un instantané garde les données, pas seulement les doublons. Seul le vidage de la corbeille le dit (`corbeille/vidage.rs`) ; le panier, « libérer » et l'Explorateur annoncent la place entière. Piste : `FIEMAP` dit « partagé » pour les blocs gardés par un instantané (même mesure que D-105), à essayer avec un instantané btrfs dans `scripts/essai-root.sh` **Corrigé** (`fix/instantanes`, D-116) : à l'ouverture de la simulation et de la confirmation du panier, `partage::part_partagee` mesure chaque élément par `FIEMAP` (APFS : place privée) dans un fil à part, bornée à 20 000 fichiers ou 2 s par élément ; la part partagée « avec un instantané ou une autre copie » est annoncée, ZFS et les éléments trop gros sont dits « non vérifiés ». Rien dans l'Explorateur (trop coûteux au scan). Essayé sur un vrai instantané btrfs et une copie reflink sur XFS (`tests/instantanes.rs`, scénario `instantanes`, par `scripts/essai-root.sh`) ; ZFS non essayé | 2026-12-16 (`fix/copies-partagees`) |
| P-2 ✅ | **Reproductibilité des binaires : la CI ne redonne pas l'archive faite à la main.** Même commit (`87690a8`), même Rust et même Zig épinglés, mêmes `RUSTFLAGS` : l'archive `x86_64-linux-musl` de la CI complète et celle de `scripts/compiler-binaires.sh` lancé à la main diffèrent par le seul binaire, de 42 octets dans `.data.rel.ro` (mêmes taille et chaînes, aucun chemin). À la main, le résultat est stable : même archive depuis un autre chemin du dépôt, un autre dossier de compilation, 2 ou 6 tâches. Piste : le cache de compilation de la CI (`~/.cache/j-disk-doctor-ci/cibles/binaires`), réutilisé d'un commit à l'autre ; essai : compiler à la main dans un dossier neuf et lancer la CI avec ce cache vidé, puis comparer. Tant que ce n'est pas réglé, CONTRIBUTING § Binaires publiés promet trop (« identique, octet pour octet, à celle publiée ») **Cause trouvée le 2026-12-21** : `age` → `i18n-embed-fl` → `rust-embed` grave `SOURCE_DATE_EPOCH` dans le binaire (date des 14 fichiers de traduction, 3 octets bas de 14 valeurs de 8 octets), à l'expansion d'une macro, sans le signaler à cargo ; la CI, avec son cache, gardait `age` compilé le 2026-12-14 (date du commit `0aba8ae`, qui l'a ajouté) : deux CI de commits différents donnaient le même binaire, une compilation dans un dossier neuf un autre. **Corrigé** (`fix/reproductibilite`, D-115) : compilation avec un `SOURCE_DATE_EPOCH` fixe (`scripts/commun-binaires.sh`), cache de la CI vidé une fois (`cibles/binaires`, `cibles/macos`) | 2026-12-21 (`ci/binaires-macos`, `fix/reproductibilite`) |
| P-3 ✅ | **Instantanés btrfs non montés comptés comme des données** (lot 1, essayé) : `/.snapshots` de `snapper create-config` (sous-volume imbriqué, non monté : Arch, Manjaro, Fedora), stockage btrfs de Docker, `/var/lib/machines`. Essai : 6 Mo réels annoncés 24 Mo avec 3 instantanés, « plus gros fichiers » remplis de leurs copies. **Corrigé** (`fix/instantanes-non-montes`, D-117) : `scan::instantanes`, sous-volume reconnu par son numéro de périphérique et l'inode 256, puis `BTRFS_IOC_GET_SUBVOL_INFO` (instantané : `parent_uuid` renseigné ou lecture seule) ; non parcouru, « ⊘ snapshot » dans l'Explorateur, jamais au panier, annoncé par `jdd scan` ; `R` ne le parcourt pas. `tests/instantanes.rs`, scénario `instantanes_non_montes` (btrfs, par `scripts/essai-root.sh`) | 2026-12-21 (E11-5 lot 1) |
| P-4 ✅ | **Numéro de périphérique btrfs instable** (lot 1, essayé : 137 puis 140 au remontage, racine comprise) : après un remontage (et peut-être un redémarrage), le panier refuse « plus le même élément » et les Doublons ne trouvent plus rien avant un nouveau scan. Refus à tort, jamais de mauvaise suppression. Décidé le 2026-12-21 : sur btrfs, même élément si seul le périphérique diffère et que l'inode **et** la date de naissance sont identiques **Corrigé** (`fix/identite-btrfs`, D-118) : `Identite::designe`, utilisée par la corbeille (vérification avant d'agir, puis déplacement avec le numéro d'aujourd'hui) et les Doublons (fichiers et dossiers) ; `tests/identite_btrfs.rs` démonte et remonte un vrai btrfs (`scripts/essai-root.sh`) | 2026-12-21 (E11-5 lot 1) |
| P-5 ✅ | **ZFS `snapdir=visible`** : le scan entrerait dans `.zfs/snapshot/*` (montés à la demande). Corrigé avec P-3 : `.zfs` sur ZFS jamais parcouru. Lu d'après la documentation, **non essayé** (pas de module ZFS sur la machine de développement) | 2026-12-21 (E11-5 lot 1) |
| P-6 ✅ | **Fedora atomiques (Silverblue, Kinoite, Bazzite)** : `/var` est un montage « bind » de `/sysroot/ostree/deploy/<os>/var` ; le montage `/sysroot` (lecture seule) le couvre, `/var` est donc écarté comme doublon et son contenu rangé sous `/sysroot/…/var` (règles de `/var` sans effet, chemins étranges, lecture seule). Piste : préférer le montage bind en écriture. Lu d'après la documentation, non essayé sur une vraie machine **Corrigé** (`fix/ostree-var`, D-119) : `montages::selectionner` préfère un bind en écriture au montage en lecture seule qui le couvre ; `/var` et `/etc` scannés à leur place, le parcours de `/sysroot` s'arrête devant eux (`Selection::scannes_ailleurs`). Tables de montage reconstituées (Silverblue avant et après composefs) dans les tests ; non essayé sur une vraie machine | 2026-12-21 (E11-5 lot 1) |
| P-7 ✅ | **Partage NFS « hard » coupé** : `jdd scan <dossier>` dessus peut rester bloqué, y compris à la fermeture (le scan complet ignore le réseau). Limite à dire dans l'aide et le README. Non essayé **Fait** (`fix/ostree-var`) : dit dans « Bon à savoir » de l'aide (`?`), dans les deux langues | 2026-12-21 (E11-5 lot 1) |
| P-8 ✅ | **Corbeille d'un sous-volume btrfs imbriqué invisible** (lot 2, essayé) : un élément d'un sous-volume non monté à part (`~/projets` créé avec `btrfs subvolume create`) part dans `<sous-volume>/.Trash-<uid>` (un renommage n'en sort pas, comme GLib) ; la vue Corbeille ne cherchait qu'aux points de montage : ni restaurable ni vidable depuis jdd, place jamais rendue. **Fait** (`fix/corbeille-sous-volume`, D-120) : la vue ajoute les corbeilles notées au Journal (`Journal::corbeilles_utilisees`, `contenu::ajouter_utilisees`) ; celles des autres outils restent invisibles | 2026-12-22 (E11-5 lot 2) |
| P-9 ✅ | **Racine d'un sous-volume au panier** (lot 2, essayé) : refusée, mais avec « il contient la corbeille ou il est dedans », après avoir créé un `.Trash-<uid>` dans le sous-volume. **Fait** : refus `RacineDeSousVolume` avant toute création, dès la simulation (« à supprimer avec `btrfs subvolume delete` ») ; un dossier d'un autre disque que son parent que le noyau ne reconnaît pas comme sous-volume est refusé comme un montage | 2026-12-22 (E11-5 lot 2) |
| P-10 ✅ | **Vidage d'un dossier qui contient un sous-volume** (lot 2, essayé) : le dossier partait, mais le vidage s'arrêtait en cours de route (« un disque est monté dans… », faux) : élément coincé dans la corbeille. **Fait** : le vidage entre dans un sous-volume btrfs imbriqué ordinaire (absent de la table des montages, pas racine de montage selon `statx`, inode 256 et réponse de `BTRFS_IOC_GET_SUBVOL_INFO`) et le retire vide comme un dossier (Linux 4.18) ; un instantané arrête le vidage sans y toucher (« à supprimer avec l'outil qui l'a créé ») ; noyau sans `statx` ou refus de le retirer : message vers `btrfs subvolume delete` | 2026-12-22 (E11-5 lot 2) |
| P-11 ✅ | **Variables propres aux outils ignorées** (lot 3, essayé) : un dossier rangé à la manière de `xdg-ninja` (`GNUPGHOME=~/.local/share/gnupg`, `PASSWORD_STORE_DIR=~/.local/share/pass`) n'était reconnu par aucune règle : clés et coffre acceptés au panier, sans la protection. De même `CARGO_HOME`, `RUSTUP_HOME`, `GOPATH`/`GOMODCACHE`, `GRADLE_USER_HOME` : caches non trouvés, toolchains absentes de l'onglet Dev. **Fait** (`fix/variables-outils`, D-121) : (a) `motif::VARIABLES_OUTILS`, `Environnement::outil`, règles, onglet Dev et snapshot les suivent ; (b) dossiers GnuPG (`pubring.kbx`, `trustdb.gpg`) et coffres `pass` (`.gpg-id`) trouvés par le scan protégés d'après leur contenu, où qu'ils soient (`Regles::proteger_par_contenu`, nouveaux repères : il faut un nouveau scan) | 2026-12-22 (E11-5 lot 3) |
| P-12 ✅ | **Les tâches de `jdd schedule` n'ont pas les variables du shell** (lot 3, essayé sous un vrai systemd) : systemd utilisateur, cron et launchd ne lisent pas `~/.bashrc` ni `~/.profile`. Avec `XDG_CONFIG_HOME` déplacé dans le shell, `jdd schedule` **échouait** (« Unit file jdd-check.timer does not exist » : unités écrites où systemd ne cherche pas) ; avec `XDG_DATA_HOME` déplacé, le scan planifié aurait écrit son index ailleurs que là où l'interface le lit (verrou et seuil aussi). **Fait** (`fix/schedule-environnement`, D-122) : unités écrites selon le `XDG_CONFIG_HOME` de systemd (`systemctl --user show-environment`), variables XDG non par défaut transmises (`Environment=`, préfixe de la ligne `crontab`, `EnvironmentVariables` du `.plist`) et annoncées ; `--stop` retire aussi les unités de l'ancien dossier ; `scripts/essai-systemd.sh` (avant : échec ; après : minuteries actives, index au bon endroit, `--stop` propre). launchd non essayé (pas de Mac) | 2026-12-22 (E11-5 lot 3) |
| P-13 ✅ | **Mots de passe d'une appli flatpak** (`~/.var/app/<appli>/data/keyrings`, portail des secrets) sans explication. **Fait** : règle « à vérifier » `trousseaux-flatpak` qui dit ce qu'on perd ; pas protégée, les restes d'une appli désinstallée doivent pouvoir partir | 2026-12-22 (E11-5 lot 3) |
| P-14 ✅ | **Un courriel par heure sous cron** (lot 4, essayé avec le crond de BusyBox sur Alpine) : `jdd check` écrit toujours le seuil et une ligne par partition ; cron envoie toute sortie par courriel. **Fait** (`fix/schedule-sans-systemd`, D-123) : les lignes `crontab` jettent la sortie normale (`>/dev/null`) ; essayé : plus de courriel quand tout va bien, l'alerte non notifiée arrive encore par courriel | 2026-12-22 (E11-5 lot 4) |
| P-15 ✅ | **Pas de cron installé** (lot 4, essayé : Void, Gentoo de base) : le message disait d'ajouter les lignes à la crontab. **Fait** : si `crontab` est introuvable, le message dit d'installer un cron (cronie, ou le crond de BusyBox) et d'activer son service ; les lignes restent données | 2026-12-22 (E11-5 lot 4) |
| P-16 ✅ | **Serveur où l'on se connecte en SSH** (lot 4, essayé sous systemd en conteneur) : sans « linger », les minuteries d'un utilisateur ne tournent qu'avec une session ouverte ; l'alerte ne viendrait qu'à la connexion suivante. **Fait** : en SSH sans linger (lu dans `/var/lib/systemd/linger/<utilisateur>`), `jdd schedule` le dit et donne `loginctl enable-linger` ; jdd ne le lance pas | 2026-12-22 (E11-5 lot 4) |
| P-17 ✅ | **Docker Desktop pour Linux** (lot 5, lu) : toutes ses données, volumes compris, sont dans une image disque de l'utilisateur, `~/.docker/desktop/vms/0/data/Docker.raw`, couverte par aucune règle (de même `~/.lima`, `~/.colima`, protégés sur macOS seulement) : en tête de Gros fichiers, envoyable au panier. **Fait** (`fix/docker-desktop`) : les trois dossiers rejoignent la règle protégée « Données de Docker et Podman » sous Linux ; scénario `docker_desktop`. Non essayé avec un vrai Docker Desktop (il demande KVM et un bureau) | 2026-12-22 (E11-5 lot 5) |
| P-18 ✅ | **Podman jamais essayé pour de vrai** (lot 5, **essayé** : Podman 6.2 en conteneur) : `podman system df -v --format '{{json .}}'` est refusé (« cannot combine --format and --verbose flags ») : l'onglet Docker ne marchait **pas du tout** avec Podman (Fedora, RHEL). Le snapshot, lui, lisait `Repository` et `Tag` quand Podman écrit `repository` et `tag` : toutes ses images étaient ignorées. **Fait** (`fix/podman`, D-124) : Podman est lu par ses commandes JSON (`images`, `ps -a --size`, `container inspect` pour les volumes montés, `volume ls`), la taille des volumes dans le tableau de `system df -v` (illisible : « ? », le volume monté reste gardé) ; champs du snapshot lus aussi en minuscules ; réponses réelles dans `tests/donnees/podman/` | 2026-12-22 (E11-5 lot 5) |
| P-19 ✅ | **Docker et Podman installés ensemble** (lot 5, lu) : seul Docker était lu. **Fait** (`fix/podman`, D-124) : les deux moteurs sont trouvés, `m` passe de l'un à l'autre (option (a) choisie par l'utilisateur), sélection vidée au passage ; le titre rappelle l'autre moteur ; un `docker` qui n'est que Podman (script `podman-docker`, lien) compte une fois ; le snapshot note les images des deux ; scénario `docker_podman` | 2026-12-22 (E11-5 lot 5) |
| P-20 ✅ | **Moteur distant** (lot 5) : avec `DOCKER_HOST=ssh://…`, un contexte Docker distant ou `CONTAINER_HOST`, l'onglet montrait les images d'une autre machine comme si elles occupaient ce disque. **Fait** (`fix/docker-distant`, D-125) : détecté sans lancer le moteur (`DOCKER_HOST`, contexte choisi lu dans `~/.docker/contexts/meta/<sha256>/meta.json`, `CONTAINER_HOST`, `CONTAINER_CONNECTION`) ; `localhost` et les sockets locales restent « cette machine » (Podman machine, Colima) ; ligne d'avertissement en tête de l'onglet, et dans la confirmation du nettoyage (« la place se libère là-bas ») ; le journal mesure déjà l'espace libre du disque local. **Essayé** avec un vrai Podman distant (service TCP dans un second conteneur) ; scénario `docker_distant` ; non essayé avec un vrai Docker sur un contexte SSH | 2026-12-22 (E11-5 lot 5) |
| P-21 ✅ | **Vider la corbeille échoue sur une arborescence très profonde** (lot 6, essayé) : le vidage garde un dossier ouvert par niveau ; sous la limite courante de 1024 fichiers ouverts (défaut de systemd et des conteneurs ; 1 048 576 sur la machine de développement, ce qui le cachait), 1500 niveaux donnent « trop de fichiers ouverts » (le scan passe). **Fait** (`fix/limite-fichiers`, D-127) : au lancement, `jdd` relève sa limite souple jusqu'à 65 536 au plus (`src/ressources.rs`), sans dépasser la dure ; message « dossiers imbriqués trop profondément… ulimit -n » si elle manque encore ; tests relancés dans un processus à part sous `ulimit -n 1024` ; scénario `vidage_profond` (lancé sous 1024 : l'ancien binaire échoue, le nouveau vide les 1500 niveaux) | 2026-12-22 (E11-5 lot 6) |
| P-22 ✅ | **La restauration à la main du snapshot ne restaure rien sous BusyBox** (lot 6, essayé) : `cp -an configs/home/. ~/` du `LISEZMOI.txt` saute tout le dossier existant et sort avec 0 (Alpine) ; `tar -k` de BusyBox s'arrête au premier fichier présent. **Fait** (`fix/lisezmoi-busybox`, D-128) : commande fichier par fichier (`archive::COPIER_A_LA_MAIN`, `find` + `cp -Pp`, rien de remplacé) dans les quatre modes d'emploi ; le test la lit dans le `LISEZMOI.txt` et le `README.txt` extraits et la lance par `sh` ; essayée dans Alpine (BusyBox) et Debian 12 (GNU) : réglage déjà là gardé, lien et nom accentué copiés ; essai Mac dans `docs/ESSAI-MACOS.md` § 11 | 2026-12-22 (E11-5 lot 6) |
| P-23 ✅ | **Comptes réseau et binaire musl** (lot 6, lu) : musl ne voit que `/etc/passwd` ; choisi sur glibc < 2.28 (CentOS 7, RHEL 7, où LDAP et SSSD sont courants), `sudo jdd scan --privileged` y échoue sur « compte de l'utilisateur d'origine introuvable ». **Fait** (`fix/comptes-reseau`, D-129) : repli sur `getent passwd <uid|nom>` (`emplacement::par_getent`, délai 5 s) ; sinon, avec le binaire musl, le message dit qu'il ne lit que `/etc/passwd` et conseille le binaire glibc. Essayé dans Debian 12 avec un compte connu seulement de NSS (`libnss-extrausers`, installé dans un conteneur jeté) : l'ancien binaire musl échoue, le nouveau écrit l'index chez le compte, à son nom (1500:1500) ; message en français et en anglais vu dans Alpine | 2026-12-22 (E11-5 lot 6) |
| P-24 ✅ | **Tests jamais lancés sur aarch64** (lot 6) : premier essai (binaires de test en aarch64 musl, Alpine arm64 sous qemu, 15 min) : 61 sur 64 passent ; les 3 échecs : `git` absent de l'image, textes d'`age` lus dans les sources en mode test (absentes du conteneur), et P-21. **Fait** (`test/essai-arm`) : script manuel `scripts/essai-tests-arm.sh [MOTIF]`, hors CI, documenté dans CONTRIBUTING § Portabilité : image Alpine arm64 avec `git`, dépôt, cible et sources des crates montés aux mêmes chemins (textes d'`age`), compte ordinaire `ana`. Relancé le 2026-12-22 après P-21 : **64 binaires de test sur 64 passent**, en 12 min sous qemu | 2026-12-22 (E11-5 lot 6) |

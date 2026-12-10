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
| D-3 | Doublons, dossiers presque identiques | `projet-a` et sa copie avec un fichier en plus ressortent seulement comme un fichier `.odp` en double, pas comme dossiers presque identiques | Seuil voulu (dossier trop petit) ou manque ? |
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

| N° | Constat |
|---|---|
| V-1 | « Scan terminé en 1 ms » pour 147 fichiers : vraisemblable sur un petit dossier en cache, à confirmer sur la mesure de durée |
| V-2 | Une fois, `c` dans le Journal a semblé sans effet (corbeille non ouverte) ; non reproduit |

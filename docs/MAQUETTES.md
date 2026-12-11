# Maquettes de l'interface (vue d'ensemble)

Statut : **validé le 2026-12-07** (tâche E0-5). Ces maquettes fixent l'esprit de l'interface ; les détails seront ajustés à l'écran pendant le développement. Les chiffres sont fictifs mais réalistes (repris de la photographie de `SCOPE.md`).

Les maquettes sont dessinées pour un terminal de **100 colonnes**, soit une fenêtre de terminal ordinaire agrandie. En dessous de cette largeur, l'interface s'adapte : les onglets n'affichent plus que leur numéro, et la fiche passe sous la liste ou s'ouvre en fenêtre.

## Conventions communes

### Disposition de tous les écrans

```
┌ ① Titre · disque · panier ───────────────────────────────────────────────────────────────────────┐
│ ② Onglets                                                                                        │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ ③ Contenu de l'onglet (liste, tableau, arbre…)           │ ④ Fiche de l'élément sélectionné      │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ ⑤ Actions possibles ici (cliquables) et raccourcis clavier                                       │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- Le **panier** est toujours visible dans le titre (①), avec le total récupérable et le nombre d'éléments.
- La **fiche** (④) répond aux trois questions du principe 3 : *qu'est-ce que c'est, que perd-on, comment le récupérer*. En mode épuré, elle tient en une phrase.
- La **barre du bas** (⑤) liste uniquement les actions possibles à cet endroit. Chacune est cliquable, et son raccourci clavier est indiqué.
- L'**onglet actif** est en surbrillance dans l'appli ; dans les maquettes il est entre crochets : `[1 Explorer]`.

### Mode épuré et mode détaillé

Chaque écran s'ouvre en **mode épuré** : seules les informations utiles à la décision sont affichées. La touche `d`, ou un clic sur `[Détails]`, passe en **mode détaillé**. Le choix est mémorisé pour chaque onglet.

**Jamais masqué, même en mode épuré :** le niveau de risque, les alertes (`⚠`, par exemple un dépôt git non poussé), l'exemplaire gardé dans un groupe de doublons, et le total du panier.

| Écran | Mode épuré (par défaut) | Le mode détaillé ajoute |
|---|---|---|
| Explorer | Nom, taille, barre de proportion, risque. Fiche en une phrase | Nombre de fichiers, date du fichier le plus récent, fiche complète (que perd-on, comment récupérer) |
| Treemap | Blocs avec nom et taille | Un niveau de sous-dossiers en plus, pourcentages |
| Gros fichiers | Nom, taille, âge | Type, dates de modification et d'accès, dossier |
| Caches | Nom, taille, risque, regroupés par famille | Méthode de nettoyage, chemins, commandes de nettoyage et de régénération |
| Dev | Version, taille, nombre de projets qui l'utilisent | Liste des projets, chemins, dates de dernier commit |
| Docker | Image, taille, ★ gardée | Date de création, conteneurs et projets liés |
| Doublons | Groupes, gain possible, exemplaire gardé | Chemins complets, dates, raison du choix de l'exemplaire |
| Journal | Date, action, élément, taille | Destination dans la corbeille, détail des erreurs |

Les maquettes ci-dessous montrent le **mode épuré**, sauf l'Explorateur, montré dans les deux modes.

### Niveaux de risque

Le risque est indiqué par **trois indices à la fois** : une forme, une couleur et un mot. Il reste lisible sans couleurs, pour un daltonien, ou une fois copié dans du texte. Les trois symboles font tous exactement une colonne de large, contrairement aux émojis, et ne décalent donc pas les tableaux.

| Affichage | Couleur | Sens |
|---|---|---|
| `● régén.` | vert | Régénérable : se retélécharge ou se reconstruit |
| `▲ vérif.` | orange | À vérifier : peut contenir des données |
| `■ protégé` | rouge | Important : jamais proposé au nettoyage |

Le triangle évoque un panneau d'avertissement et le carré un blocage. Le choix exact des symboles et des couleurs sera ajusté à l'écran pendant M1.

### Souris et clavier

| Action | Souris | Clavier |
|---|---|---|
| Changer d'onglet | clic sur l'onglet | `1` à `8`, `?` pour l'aide, ou `Tab` |
| Sélectionner une ligne | clic | `↑` `↓` |
| Ouvrir un dossier ou un détail | double-clic | `Entrée` |
| Remonter d'un niveau | clic sur le fil d'Ariane, ou clic droit | `Retour arrière` |
| Défiler | molette | `PgUp` `PgDn` |
| Trier une colonne | clic sur l'en-tête | `s` |
| Ajouter ou retirer du panier | clic sur la case `[ ]` | `Espace` |
| Ouvrir le panier | clic sur « Panier » dans le titre | `p` |
| Mode détaillé / épuré | clic sur `[Détails]` | `d` |
| Filtrer ou rechercher | clic sur le champ de filtre | `/` |
| Quitter | — | `q` |

Une case cochée `[x]` signifie que l'élément est dans le panier. Les éléments `■ protégé` n'ont pas de case.

### Plan de navigation

```
Accueil / scan
      │
      ▼
Onglets :  1 Explorer · 2 Treemap · 3 Gros fichiers · 4 Caches · 5 Dev · 6 Docker · 7 Doublons
           8 Journal · 9 Applis · ? Aide
      │
      │  cases [ ] cochées depuis n'importe quel onglet
      ▼
Panier ─► Confirmation ─► Exécution ─► Journal
```

Tous les onglets alimentent **un seul panier global**.

**Selon la taille du terminal (D-39).** Les maquettes sont dessinées pour environ 100 colonnes. À 80 colonnes, la barre des onglets passe aux noms de 5 lettres, l'onglet actif garde son nom (`1 Explo 2 Tree 3 Gros 4 Cache 5 Dev …`), et les colonnes secondaires (barre de proportion, Type, Activité, Dossiers) s'effacent pour laisser au nom au moins 20 colonnes. Sur un grand écran, le nom s'arrête à 60 colonnes et la fiche s'élargit (jusqu'à 70 colonnes). La barre du bas retire d'abord les touches les moins utiles ; `? aide` et `q quitter` restent toujours, et le dernier message prend la place restante (au moins le tiers droit).

---

## 1. Accueil et scan en cours

Au lancement, l'appli affiche le dernier scan s'il en existe un, sinon elle propose d'en lancer un.

```
┌ J Disk Doctor ───────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                  │
│   Disque /   ████████████████████████████████████████░░░░░░░░░░   410 / 500 Go · 82 %            │
│                                                                                                  │
│   Scan en cours…                                                                                 │
│   ██████████████████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░   1 204 311 fichiers · 186 Go · 0:42        │
│   /home/anna/Android/Sdk/system-images/android-34/google_apis/x86_64/…                           │
│                                                                                                  │
│   Plus gros dossiers déjà trouvés                                                                │
│     /home/anna/Archives        30,1 Go                                                           │
│     /home/anna/Downloads       26,4 Go                                                           │
│     /home/anna/Android         21,0 Go                                                           │
│                                                                                                  │
│   ⚠ 3 zones illisibles sans droits root, dont /var/lib/docker.                                   │
│     [Voir la liste]  [Comment les scanner ?]                                                     │
│                                                                                                  │
├──────────────────────────────────────────────────────────────────────────────────────────────────┤
│ [Annuler le scan] Échap                                                              ? aide · q  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

**[Comment les scanner ?]** ouvre une fenêtre qui explique la commande `sudo jdd scan --privileged` (lecture seule) et propose de la copier. L'interface ne demande jamais le mot de passe elle-même (D-11).

---

## 2. Explorateur

### Mode épuré (par défaut)

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│[1 Explorer] 2 Treemap  3 Gros fichiers  4 Caches  5 Dev  6 Docker  7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ / › home › ana                                [Détails]  │ ~/.gradle                             │
│     Nom              Taille                   Risque     │ 14,2 Go · ● régén.                    │
│ [ ] ▸ Archives      30,1 Go  ████████████████            │                                       │
│ [ ] ▸ Downloads     26,4 Go  ██████████████              │ Caches de Gradle : rien de perdu,     │
│ [ ] ▸ Android       21,0 Go  ███████████      ▲ vérif.   │ retéléchargés au prochain build.      │
│ [x] ▸ .gradle       14,2 Go  ████████         ● régén.   │                                       │
│ [ ] ▸ .config       13,0 Go  ███████          ▲ vérif.   │ [Retirer du panier]                   │
│ [ ] ▸ .cache         8,4 Go  ████             ● régén.   │                                       │
│     ▸ .ssh           12 Ko                    ■ protégé  │                                       │
│ [ ] ▸ projets-dev    5,5 Go  ███                         │                                       │
│       …                                                  │                                       │
│ ──────────────────────────────────────────────────────── │                                       │
│ ███████ Archives ██████ Downloads █████ Android ███ …    │                                       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Entrée ouvrir · Retour remonter · Espace panier · d détails · / filtrer · 2 treemap       ? · q  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Mode détaillé (`d`)

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│[1 Explorer] 2 Treemap  3 Gros fichiers  4 Caches  5 Dev  6 Docker  7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ / › home › ana             Filtre [        ]  [Épuré]    │ ~/.gradle                             │
│     Nom              Taille   Fich.  Récent  Risque      │ ───────────────────────────────────── │
│ [ ] ▸ Archives      30,1 Go    12 k  8 mois              │ Taille       14,2 Go                  │
│ [ ] ▸ Downloads     26,4 Go     3 k  hier                │ Fichiers     92 341                   │
│ [ ] ▸ Android       21,0 Go   184 k  3 j     ▲ vérif.    │ Plus récent  il y a 2 jours           │
│ [x] ▸ .gradle       14,2 Go    92 k  2 j     ● régén.    │ Risque       ● régén.                 │
│ [ ] ▸ .config       13,0 Go    41 k  auj.    ▲ vérif.    │                                       │
│ [ ] ▸ .cache         8,4 Go    60 k  auj.    ● régén.    │ C'est quoi : caches et distributions  │
│     ▸ .ssh           12 Ko       6   1 an    ■ protégé   │ de Gradle.                            │
│ [ ] ▸ projets-dev    5,5 Go   420 k  auj.                │ On perd : rien, sauf du temps au      │
│       …                                                  │ prochain build.                       │
│                                                          │ Récupérer : relancer un build.        │
│                                                          │                                       │
│                                                          │ [Retirer du panier] [Dans Fichiers]   │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Entrée ouvrir · Retour remonter · Espace panier · d épuré · s trier · / filtrer          ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- La **bande de treemap** en bas de la liste donne la répartition d'un coup d'œil. Un clic sur un bloc ouvre le dossier, et `2` ouvre l'onglet Treemap complet. `t` masque ou affiche la bande.
- La colonne **Récent** (mode détaillé) donne la date du fichier le plus récent du dossier, pour voir s'il est encore vivant.
- La colonne **Risque** reste vide quand aucune règle ne connaît le dossier.
- **`R` rescanner** (E1-7, D-47, aussi dans la Treemap) : relit seulement le dossier choisi (celui d'un fichier) et met l'index à jour, parents compris, sans tout relire. L'interface reste utilisable ; à la fin, on est toujours au même endroit et le message dit ce qui a changé (`« 2019 » rescanné en 3 ms : 3,0 Mo de plus.`). La fiche porte alors `↻ Rescanné il y a 5 min`. Après la corbeille (mise, restauration, suppression, libération), les dossiers concernés sont rescannés d'eux-mêmes.

---

### Répartition de l'espace (E2-7, D-50)

Dans la fiche d'un dossier (ou d'une partition), avant l'état du panier : ses plus grosses parts, autant que la place le permet (5 au plus ; à défaut, la seule ligne « Répartition : touche g »).

```
│ Répartition (g) :          │      │ Répartition (g) :                │
│ Vidéos ███████▉   120,0 Go │      │ Vidéos           ██████  120,0 Go│
│ Caches ██▍         35,2 Go │      │ Caches           ██▍      35,2 Go│
│ Dev ré.█▊          27,0 Go │      │ Dev régénérable  █▊       27,0 Go│
│ + 6 autres : 48,1 Go       │      │ + 6 autres : 48,1 Go             │
```

`g` (Explorateur, Treemap, ou le bouton de la barre du bas) ouvre la liste complète par-dessus l'écran :

```
┌ Répartition de l'espace ─────────────────────────────────────────────────────────────────────┐
│ ~ · 230,3 Go                                                                                 │
│                                                                                              │
│ Vidéos           ████████████████▋        120,0 Go   52 %                                    │
│ Caches           ████▉                     35,2 Go   15 %  14 dossiers · onglet 4 Caches     │
│ Dev régénérable  ███▊                      27,0 Go   12 %  23 dossiers · onglet 5 Dev        │
│ Images           ██▊                       20,1 Go    9 %                                    │
│ Corbeille        █▍                        10,0 Go    4 %  1 dossier · touche c              │
│ …                                                                                            │
│ Ce que jdd reconnaît par son usage (caches, Dev, corbeille, données d'applis)                │
│ d'abord ; le reste par type de fichier (d'après l'extension).                                │
│ [Fermer]  ↑↓ molette · Échap fermer                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
```

- Usages reconnus : caches (règles), dossiers régénérables des projets, outils de dev (SDK, versions), corbeilles, données d'applis. Un usage dans un autre garde sa part (un cache dans des données d'applis).
- Le reste par type de fichier : vidéos, audio, images, archives, images disque, paquets, bases de données, documents, autres (la place des dossiers eux-mêmes compte dans « Autres »).
- Dans un dossier reconnu en entier (un cache), la répartition se fait par type seulement : « Caches ; par type : ».
- Dossiers de 1 Mo et plus seulement ; sinon `g` le dit dans la barre d'état. Index d'avant la version 7 : `g` demande un nouveau scan complet.
- La colonne des précisions (nombre de dossiers, où les voir) s'efface quand la fenêtre est étroite.

---

## 3. Treemap (onglet)

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer [2 Treemap] 3 Gros fichiers  4 Caches  5 Dev  6 Docker  7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────────────────────────────────────────────┤
│ / › home › ana                      Couleur : [par risque ▾]                          [Détails]  │
│ ┌──────────────────────────────┬──────────────────────────┬──────────────────────┬─────────────┐ │
│ │ Archives                     │ Downloads                │ Android      ▲       │ .gradle   ● │ │
│ │ 30,1 Go                      │ 26,4 Go                  │ 21,0 Go              │ 14,2 Go     │ │
│ │                              │                          │                      │             │ │
│ │                              │                          ├──────────┬───────────┼──────┬──────┤ │
│ │                              │                          │ .config▲ │ .cache  ● │ .npm │ git… │ │
│ │                              │                          │ 13,0 Go  │ 8,4 Go    │ 4,1  │ 5,5  │ │
│ └──────────────────────────────┴──────────────────────────┴──────────┴───────────┴──────┴──────┘ │
│ Survol : .gradle · 14,2 Go · ● régén. · Caches de Gradle, retéléchargés au prochain build.       │
├──────────────────────────────────────────────────────────────────────────────────────────────────┤
│ clic entrer · clic droit remonter · Espace panier · c changer la couleur                ? · q    │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- La surface de chaque bloc est proportionnelle à la taille. Cliquer un bloc entre dans le dossier.
- Le menu **Couleur** (`m`) colore les blocs par risque, par contenu ou par ancienneté.

**Mode détaillé et couleur par contenu** (E2-2, D-92, validé le 2026-12-11) :

```
┌ Treemap ─────────────────────────────────────────────────────────────────────────────────────────┐
│ / › home › ana                                                                       [Détails]   │
│ ┌ Vidéos/  30,1 Go · 34 % ────┐┌ Téléchargements/  26,4 Go · 30 % ┐┌ Android/ ▲ 21,0 Go · 24 % ┐ │
│ │ 2024/        │ 2023/         ││ iso/         │ photos/  │ setup/││ Sdk/            │ avd/    │ │
│ │ 14,2 Go      │ 9,8 Go        ││ 12,0 Go      │ 6,1 Go   │ 4,0 Go││ 15,0 Go         │ 5,2 Go  │ │
│ │              │               ││              │          │       ││                 │         │ │
│ │              │ 2022/  6,1 Go ││              │ 3 autres │       ││                 │ 2 aut.  │ │
│ └──────────────────────────────┘└─────────────────────────────────┘└───────────────────────────┘ │
│ ┌ .cache/ ●  6,2 Go · 7 % ─────┐┌ Documents/  3,1 Go · 3 % ───────┐┌ 4 autres  1,9 Go · 2 % ───┐ │
│ │ pip/  2,9 Go │ npm/  1,8 Go  ││ projet-a/ 1,6 Go │ factures/    ││                           │ │
│ └──────────────────────────────┘└─────────────────────────────────┘└───────────────────────────┘ │
│ Vidéos/ · 30,1 Go · 34 % · surtout des vidéos (96 %)                  Couleur : [par contenu]    │
├──────────────────────────────────────────────────────────────────────────────────────────────────┤
│ Couleur par contenu : ■ Vidéos, audio, images  ■ Archives, ISO, paquets  ■ Documents  ■ Bases    │
│                       ■ Caches et dev régénérable  ■ Outils et applis  ■ Corbeille  ■ Mélangé    │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- En mode détaillé (`d`), un bloc d'au moins 12 colonnes sur 4 lignes montre son titre (nom, taille, %) puis son propre contenu en petits blocs, les plus petits regroupés en « N autres ». Un clic sur un sous-bloc entre dans le dossier, où il est déjà choisi ; le survol le décrit dans la ligne du bas (`Videos/2024 · 3,0 Mo · 60 %`, part comptée sur son dossier). Le clavier choisit toujours parmi les grands blocs.
- **Couleur par contenu** : les 14 catégories de la répartition (`g`) en 8 couleurs (légende). Un bloc prend la couleur de sa catégorie principale si elle fait **au moins 50 %** de sa taille, sinon « Mélangé » ; un fichier, celle de son type ; un dossier dans une zone reconnue (cache, `node_modules`…), celle de son usage ; un dossier de moins de 1 Mo (pas de totaux par type dans l'index) est « Mélangé ». La légende n'apparaît que dans ce mode (une ligne, ou deux, ou en libellés courts sur petit écran) ; sans couleur, la catégorie s'écrit dans le bloc (« Médias 96 % ») et la légende disparaît. La bande de l'Explorateur suit la même couleur.
- Le survol affiche la fiche courte sur une ligne. La fiche complète s'ouvre avec `Entrée`.

---

## 4. Gros fichiers

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap [3 Gros fichiers] 4 Caches  5 Dev  6 Docker  7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ Type [Tous ▾]  Taille ≥ [500 Mo]  Âge ≥ [6 mois]         │ ubuntu-22.04-desktop.iso              │
│ Dans [~ ▾]                                 42 fichiers   │ 4,7 Go · ISO · ~/Downloads            │
│     Fichier                          Taille   Âge        │                                       │
│ [ ] ubuntu-22.04-desktop.iso         4,7 Go   2 ans      │ Image d'installation d'Ubuntu,        │
│ [ ] VID_20240612_181203.mp4          3,9 Go   1 an       │ retéléchargeable sur ubuntu.com.      │
│ [ ] app-release-v1.2.aab             1,1 Go   9 mois     │                                       │
│ [ ] backup-db-2024.sql.gz            1,0 Go   1 an       │ [Ajouter au panier]                   │
│ [ ] pixel_7.avd/userdata.img         0,9 Go   7 mois     │                                       │
│       …                                                  │                                       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Espace panier · clic sur un filtre pour le changer · s trier · d détails                  ? · q  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Chaque filtre est un bouton : un clic ouvre une petite liste de valeurs (types, seuils de taille, âges, emplacements).

---

## 5. Caches

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap  3 Gros fichiers [4 Caches] 5 Dev  6 Docker  7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ 23 caches détectés · 31,8 Go récupérables                │ npm                                   │
│     Cache                    Taille   Risque             │ 4,1 Go · ● régén.                     │
│ ▾ Développement              18,6 Go                     │                                       │
│ [x]  Gradle                   9,8 Go  ● régén.           │ Paquets npm téléchargés : rien de     │
│ [ ]  npm                      4,1 Go  ● régén.           │ perdu, retéléchargés au prochain      │
│ [ ]  yarn                     2,3 Go  ● régén.           │ npm install.                          │
│ [ ]  playwright (navigateurs) 1,6 Go  ● régén.           │                                       │
│ ▾ Navigateurs                 5,2 Go                     │ Nettoyé avec la commande officielle   │
│ [ ]  Chrome                   4,4 Go  ● régén.           │ npm cache clean --force               │
│ ▾ Système (commande sudo à copier)  8,0 Go               │                                       │
│      journald                 2,9 Go  ● régén. [Copier]  │ [Ajouter au panier]                   │
│      apt                      1,2 Go  ● régén. [Copier]  │                                       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Espace panier · Entrée détail · clic sur un groupe pour le replier · d détails           ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- Un cache est nettoyé par sa **commande officielle** quand elle existe, sinon ses fichiers vont à la corbeille. Le mode détaillé affiche la méthode utilisée pour chaque cache.
- Les caches système n'entrent pas dans le panier. On copie la commande et on la lance soi-même (D-13, option A recommandée).

---

## 6. Dev (module phare)

Trois sous-onglets : **Outils installés**, **Projets**, **Inutilisés**.

### 6a. Outils installés → qui les utilise

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap  3 Gros fichiers  4 Caches [5 Dev] 6 Docker  7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ [Outils installés]  Projets   Inutilisés (9 · 17,3 Go)   │ Node 16.20.2 (nvm)                    │
│     Outil / version            Taille   Projets          │ 92 Mo · utilisé par 1 projet          │
│ ▾ Node (nvm)                                             │                                       │
│ [ ]  14.21.3                    85 Mo     aucun          │ • vieux-site, dernier commit il y     │
│ [ ]  16.0.0                     88 Mo     aucun          │   a 1 an                              │
│      16.20.2                    92 Mo       1            │                                       │
│      18.20.5  (défaut)          97 Mo       4            │ Utilisé par un projet : pas de case   │
│      22.23.4                   101 Mo       1            │ panier. Ouvrir le projet pour         │
│ ▾ Android SDK                                            │ décider.                              │
│ [ ]  system-images;34          6,4 Go     aucun          │                                       │
│      platforms;android-34      0,1 Go       2            │ [Voir le projet]                      │
│ ▸ Gradle (wrapper)  ▸ Python  ▸ Java  ▸ Docker           │                                       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Entrée détail · Espace panier · Tab sous-onglet suivant · d détails                       ? · q  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Réalisé (2026-12-08) : colonnes Taille, Modifié et Projets (E5-9) ; la fiche liste les projets qui peuvent utiliser la version, avec ce qu'ils demandent et dans quel fichier ; la fiche d'un projet liste ses « Outils demandés » et la version installée qui y répond (⚠ sinon). Les cases du panier arrivent avec E5-10. La fiche d'une version donne son emplacement, sa taille, si elle est la version par défaut, ses paquets globaux (Node) et la commande officielle de désinstallation. Une installation du système (JDK de `/usr/lib/jvm`) renvoie au gestionnaire de paquets.

### 6b. Projets

```
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│  Outils installés  [Projets]  Inutilisés                 │ vieux-site                            │
│     Projet             Activité   Git            Régén.  │ Dernier commit il y a 1 an            │
│     j-disk-doctor      auj.       propre          0 Mo   │ Git propre et poussé · Node 16.20.2   │
│     appli-mobile       3 sem.     ⚠ non poussé  1,8 Go   │                                       │
│     vieux-site         1 an       propre        1,2 Go   │ Dossiers régénérables :               │
│     api-django         5 mois     propre        0,6 Go   │ [ ] node_modules   1,1 Go             │
│                                                          │ [ ] dist           0,1 Go             │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
```

Un projet avec du travail **non commité ou non poussé** est signalé par `⚠`. Ses dossiers ne sont pas proposés tant que ce travail n'est pas réglé (principe 5, E4-4).

Réalisé (2026-12-08) : les dossiers régénérables se cochent **dans la liste**, en dépliant le projet (→), comme les copies dans l'onglet Doublons ; la fiche les détaille avec la façon de les recréer. Un dossier suivi par git (un `vendor/` commité) n'est jamais pris. Un projet sans activité depuis 6 mois ressort (colonne Activité en couleur, phrase dans la fiche) ; `s` trie les inactifs d'abord.

### 6c. Inutilisés

C'est la liste à plat de tout ce qui est installé mais n'est utilisé par aucun projet, triée par taille. C'est la vue « gain rapide » du module : versions Node, system-images Android, distributions Gradle, venvs orphelins, images Docker.

Réalisé (2026-12-08) : colonnes Version, Outil, Taille, avec la case du panier. La fiche dit pourquoi la version est proposée (ce que demandent les projets de cet outil, ou « aucun émulateur ne l'utilise ») et comment s'en défaire : `x` lance la commande officielle quand son programme est installé, sinon `Espace` la met au panier. Les venv isolés restent dans Outils installés (pas des versions d'outil) ; les images Docker viendront avec l'onglet Docker.

---

## 7. Docker

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap  3 Gros fichiers  4 Caches  5 Dev [6 Docker] 7 Doublons  8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ [Images 18 Go]  Conteneurs  Volumes  Build cache 45 Go   │ postgres:15.3                         │
│     Image                          Taille                │ 412 Mo · aucun conteneur, aucun       │
│ ▾ postgres                                               │ projet                                │
│       postgres:16.4                432 Mo  ★ gardée      │                                       │
│ [x]   postgres:15.3                412 Mo                │ Version plus ancienne du même         │
│ ▾ api-django                                             │ dépôt. ★ = dernier tag gardé.         │
│       api-django:latest            1,1 Go  ★ gardée      │                                       │
│ [ ]   api-django:<none>            1,1 Go                │ [Retirer du panier]                   │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Espace panier · Tab sous-onglet suivant · d détails                                      ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Réalisé (2026-12-08, lecture seule) : sous-onglets Images (groupées par dépôt, ★ gardée, gardée, proposée), Conteneurs, Volumes (▲ à vérifier pour les arrêtés et les orphelins), Build cache (bilan, et place libérée pour 1, 7, 30, 90 jours, `j` pour changer). La fiche dit pourquoi chaque élément est gardé ou proposé. `a` réinterroge le moteur.

Réalisé (2026-12-08, nettoyage) : cases `[ ]` / `[x]` sur ce qui est proposé seulement ; `Espace` sélectionne (sélection Docker, hors panier) ; `x` ouvre « Nettoyage Docker » avec chaque commande exacte, ce qu'on perd et le gain estimé (Annuler choisi) ; s'il y a des volumes, seconde fenêtre qui les nomme avec leur taille (Annuler de nouveau choisi). Les commandes tournent hors de l'interface, l'une après l'autre ; compte rendu (✓ / ✗ par commande, espace gagné sur la partition), journal, puis moteur réinterrogé.

Réalisé (2026-12-08, E6-2) : `g` dans Images fait passer le nombre de tags gardés par dépôt à 1, 2, 3 ou 5 ; l'en-tête de colonne le rappelle (« ★ : 2 plus récente(s) par dépôt (g) »), la fiche dit « parmi les N plus récentes du dépôt ».

- Le **build cache** a une action dédiée : garder ce qui a moins de N jours (valeur réglable).
- Les **volumes** sont toujours `▲ vérif.`, car ils peuvent contenir des données de bases de données.

---

## 8. Doublons

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap  3 Gros fichiers  4 Caches  5 Dev  6 Docker [7 Doublons] 8 Journal  ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ 128 groupes · 9,6 Go récupérables          Dans [~ ▾]    │ IMG_2041.jpg · 3 copies               │
│ ▾ IMG_2041.jpg ×3                     gain 8,0 Mo        │ Contenu identique vérifié.            │
│     ★ ~/Archives/DCIM/IMG_2041.jpg         4,0 Mo        │                                       │
│ [x]   ~/Downloads/IMG_2041.jpg             4,0 Mo        │ ★ = exemplaire gardé. Cliquer une     │
│ [x]   ~/Downloads/photos (1)/IMG_2041.jpg  4,0 Mo        │ autre ligne pour changer.             │
│ ▸ montage-final.mp4 ×2                gain 2,1 Go        │                                       │
│ ▸ android-studio.tar.gz ×2            gain 1,2 Go        │                                       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Espace panier · Entrée déplier · clic sur une copie pour la garder · d détails           ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Le panier refuse de supprimer toutes les copies d'un groupe : au moins un exemplaire est toujours gardé.

### 8b. Dossiers presque identiques (E7-9, validée le 2026-12-08)

```
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ 128 groupes · 9,6 Go récupérables          Dans [~ ▾]    │ site_old ↔ site · 85 % en commun      │
│ ▸ montage-final.mp4 ×2                gain 2,1 Go        │ Presque identiques : à vous de        │
│ ▸ IMG_2041.jpg ×3                     gain 8,0 Mo        │ choisir, rien n'est garanti.          │
│ ── Dossiers presque identiques (2) ───────────────────── │                                       │
│ ▾ site_old ↔ site                     85 % commun        │ ~/Downloads/old/site_old   397 Mo     │
│ [x] ~/Downloads/old/site_old    397 Mo · perd 56 Mo      │   identiques    15 576 f.  334 Mo     │
│     ~/Downloads/site            420 Mo · perd 86 Mo      │   déplacés         623 f.    5 Mo     │
│ ▸ Thèse ↔ Thèse (copie)               72 % commun        │   modifiés       1 557 f.   44 Mo     │
│                                                          │   propres          152 f.   14 Mo     │
│                                                          │ Serait perdu (les plus gros) :        │
│                                                          │   3,2 Mo dup-installer/…database.sql  │
│                                                          │   1,8 Mo …/main.js.map   (modifié)    │
│                                                          │   … 1 686 autres · d : liste complète │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Espace panier · Entrée déplier · o ouvrir · O montrer · d liste complète                 ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- Section à part sous les doublons ; ces paires ne comptent pas dans « récupérables » (rien n'est garanti).
- Une ligne par paire (contenu commun du dossier le moins couvert), dépliée : les deux dossiers, leur taille et ce que chacun perdrait.
- Pas de ★ : l'utilisateur choisit le dossier (Espace) ; le panier refuse de prendre les deux.
- Fiche : les catégories (identiques, déplacés, modifiés, propres ; les vides ne sont pas montrées) et les plus gros fichiers perdus ; `d` ouvre la liste complète dans une fenêtre par-dessus l'écran, triée par taille.
- `o` sur la paire ouvre les deux dossiers ; sur un dossier, celui-là. `O` le montre dans son dossier parent.
- La confirmation du panier annonce, pour chaque dossier : « ⚠ N fichiers (X) perdus en retirant … absents de …, ou dans une autre version ». Avant la corbeille, revérification complète (voir `docs/DECISIONS.md`).

---

## 9. Panier, confirmation, exécution

Le panier s'ouvre en **fenêtre par-dessus l'écran** (décidé le 2026-12-07). Il se présente comme un moment de revue distinct avant la confirmation. La fenêtre occupe presque tout l'écran, et sa liste se trie et se filtre comme les autres. Le total reste visible en permanence dans le titre.

### 9a. Panier (clic sur « Panier » dans le titre, ou `p`)

```
┌ Panier ──────────────────────────────────────────────────────────────────────────────────────────┐
│ 8 éléments · 12,4 Go                                                                             │
│     Élément                              Taille   Risque     Origine     Action                  │
│ [x] ~/.gradle/caches                     9,8 Go   ● régén.   Caches      corbeille               │
│ [x] postgres:15.3                        412 Mo   ● régén.   Docker      docker rmi              │
│ [x] ~/Downloads/IMG_2041.jpg             4,0 Mo   ▲ vérif.   Doublons    corbeille               │
│     …                                                                                            │
│                                                                                                  │
│ ⚠ La corbeille est sur le même disque : l'espace n'est libéré qu'une fois la corbeille vidée.    │
├──────────────────────────────────────────────────────────────────────────────────────────────────┤
│ [Vider le panier]  [Simuler]  [Exécuter…]    s trier · / filtrer · Espace retirer · Échap fermer │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 9b. Confirmation (fenêtre)

```
                  ┌ Confirmer ─────────────────────────────────────────────────┐
                  │ 8 éléments · 12,4 Go                                       │
                  │   7 → corbeille (restaurables)                             │
                  │   1 → commande Docker : docker rmi postgres:15.3           │
                  │                                                            │
                  │ Dont 1 élément ▲ vérif. : relisez-le avant de confirmer.   │
                  │                                                            │
                  │              [Annuler]              [Confirmer]            │
                  └────────────────────────────────────────────────────────────┘
```

Le bouton **Confirmer** n'a pas le focus par défaut : appuyer sur `Entrée` par réflexe annule au lieu de confirmer.

### 9c. Exécution

```
│ Exécution  ████████████████████████░░░░░░░░   5/8 · 10,1 Go                                      │
│ ✔ ~/.gradle/caches → corbeille                                                                   │
│ ✔ postgres:15.3 supprimée                                                                        │
│ ✘ ~/Downloads/x.zip : fichier modifié depuis le scan, ignoré                                     │
```

Avant chaque action, l'élément est **revérifié** : s'il a changé depuis le scan, il est ignoré et signalé.

---

## 10. Journal (onglet, aussi accessible depuis le panier)

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap  3 Gros fichiers  4 Caches  5 Dev  6 Docker  7 Doublons [8 Journal] ? Aide │
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ Date          Action       Élément              Taille   │ 07/12 15:42 · corbeille               │
│ 07/12 15:42   corbeille    ~/.gradle/caches     9,8 Go   │ ~/.gradle/caches · 9,8 Go             │
│ 07/12 15:41   commande     ~/go/pkg/mod         2,1 Go   │                                       │
│               $ go clean -modcache                       │                                       │
│ 07/12 15:42   docker rmi   postgres:15.3        412 Mo   │                                       │
│ 07/12 15:40   ignoré       ~/Downloads/x.zip       —     │ [Restaurer depuis la corbeille]       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Corbeille : 10,2 Go   [Voir la corbeille]  [Vider la corbeille…]   d détails            ? · q    │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sous une commande officielle (réussie ou non), la ligne « $ … » donne son texte exact (E3-11, D-51) ; sous une action faite qui se défait, « ↻ … » donne la commande qui recrée (E5-12).

---

### Sous-onglet Évolution (E1-8, D-48)

`Tab` passe de « Actions » (le journal ci-dessus) à « Évolution » : l'historique des scans complets.

```
┌ Journal ───────────────────────────────────────────────────┐┌ Fiche ─────────────────────────┐
│  Actions (12)  [Évolution (5 scans)]                       ││ 09/12/2026 16:40               │
│ Espace occupé · /home  (←→ partition)                      ││ Occupé : 269,0 Go (78 %)       │
│281 Go│                                       ⢀⣀⣀•          ││ Capacité : 344,0 Go            │
│      │                      ⣀⣀⣀⠤⠤⠔⠒⠒⠉⠉⠉                   ││ Compté : 250,3 Go              │
│      │     ⣀⣀⣀⠤⠤⠔⠒⠒⠉⠉⠉⠁                                    ││                                │
│247 Go│⠒⠊⠉⠉                                                 ││ Depuis le 02/12/2026 :         │
│      └─────────────────────────────────────────────────    ││   +12,0 Go                     │
│ 01/09/26                                         09/12/26  ││ A grossi :                     │
│ Date                  Occupé       Écart  Scan             ││    +8,1 Go  ~/VMs/debian       │
│ 09/12/2026 16:40    269,0 Go    +12,0 Go  utilisateur      ││    +3,4 Go  ~/.cache           │
│ 02/12/2026 10:12    257,0 Go     −3,0 Go  utilisateur      ││ A diminué :                    │
│ 25/11/2026 09:30    260,0 Go     +2,1 Go  sudo ⚠           ││    −2,0 Go  ~/Téléchargements  │
│ …                                                          ││                                │
└────────────────────────────────────────────────────────────┘└────────────────────────────────┘
```

- Une mesure par scan complet (rien pour un rescan `R`). Pour une partition entière, l'espace occupé est celui que donne `df` ; pour un dossier scanné seul, c'est ce que le scan a compté.
- La fiche compare le scan choisi au précédent : les dossiers qui ont changé d'au moins 10 Mo (le plus précis : `~/VMs/debian` plutôt que `~/VMs`), et l'espace libéré avec jdd entre les deux. Un scan `sudo` voit plus qu'un scan utilisateur : « ⚠ peu comparables ».
- `↑↓`, molette ou clic choisissent un scan ; `←→` (ou le bouton de la barre du bas) change de partition. La colonne Compté s'ajoute sur un grand écran ; à 80 colonnes, la colonne Scan s'efface (un scan `sudo` garde « ⚠ »).

---

## 10b. Applications (onglet `9`, D-26, D-34)

```
┌ Applications ──────────────────────────────────────────┐┌ Fiche ─────────────────────┐
│ [Paquets (16)]  Jeux (0)   À la main (1)   · ceux du menu (t : tous)                 │
│  Nom                         Origine     Taille  Traces ││ Google Chrome              │
│  Visual Studio Code          apt         1,0 Go 705,7 Mo││ apt · 158.0 · 460,1 Mo     │
│  Google Chrome               apt       460,1 Mo   6,9 Go││ Reconnue : paquet de la    │
│  Firefox                     snap      573,0 Mo   2,2 Go││ base dpkg, installé à la   │
│  …                                                      ││ demande ; fournit le       │
│                                                         ││ lanceur « Google Chrome ». │
│                                                         ││ Traces (6,9 Go) :          │
│                                                         ││ ▲ ~/.config/google-chrome  │
│                                                         ││ ● ~/.cache/google-chrome   │
│                                                         ││ Pour l'enlever :           │
│                                                         ││ sudo apt remove google-…   │
└─────────────────────────────────────────────────────────┘└────────────────────────────┘
```

Réalisé (2026-12-08, lecture seule) : trois sous-onglets (un quatrième, « Restes », le 2026-12-09, D-46 : dossiers de configuration, de cache et de données qu'aucune appli installée ne réclame), Jeux avec la colonne « Dernière partie », À la main avec la raison (« rangé dans /opt ; le lanceur « … » pointe dessus ; n'appartient à aucun paquet »). Méthodes : commande officielle, lanceur du jeu, ou corbeille.

Réalisé (2026-12-08, désinstallation, D-35) : `→` déplie une appli sur ses traces, chacune avec sa case `[ ]` du panier (`Espace`). Les applis à la main (et préfixes Wine, Minecraft, restes Steam) ont leur case : `Espace` met le dossier, son lanceur du menu et les caches ● au panier, et déplie l'appli pour montrer les traces ▲ à cocher une à une. `x` lance la commande officielle d'un paquet (fenêtre de confirmation, `sudo` dans le terminal) ; s'il réussit, le paquet reste affiché « (désinstallé) », déplié, ses traces non cochées. Sur un jeu Steam, `x` ouvre `steam://uninstall/<id>`. Les restes des jeux Steam désinstallés (préfixe Proton, cache de shaders) sont des lignes « reste Steam » du sous-onglet Jeux.

## 11. Aide (onglet `?`)

Un onglet de référence qui rappelle les commandes et raccourcis, la légende et les règles de sécurité. Il s'ouvre depuis n'importe quel écran avec `?`.

```
┌ J Disk Doctor ────────────────────────────────── / · 410/500 Go · 82 % ─── Panier : 12,4 Go (8) ─┐
│ 1 Explorer  2 Treemap  3 Gros fichiers  4 Caches  5 Dev  6 Docker  7 Doublons  8 Journal [? Aide]│
├──────────────────────────────────────────────────────────┬───────────────────────────────────────┤
│ Navigation                                               │ Légende des risques                   │
│   1…9, Tab      changer d'onglet                         │   ● régén.   se régénère              │
│   ↑ ↓, clic     sélectionner                             │   ▲ vérif.   peut contenir données    │
│   Entrée        ouvrir, double-clic                      │   ■ protégé  jamais proposé           │
│   Retour        remonter, clic droit                     │                                       │
│   molette       défiler                                  │ Sécurité                              │
│ Panier                                                   │   Rien n'est supprimé sans passer     │
│   Espace        ajouter ou retirer                       │   par le panier et une confirmation.  │
│   p             ouvrir le panier                         │   Corbeille par défaut : tout est     │
│ Affichage                                                │   restaurable depuis le Journal.      │
│   d             détaillé / épuré                         │   Chaque élément est revérifié juste  │
│   /             filtrer, s trier                         │   avant d'être traité.                │
│   t             bande treemap                            │                                       │
│ Commandes du terminal                                    │                                       │
│   sudo jdd scan --privileged   scan root, lecture seule  │                                       │
├──────────────────────────────────────────────────────────┴───────────────────────────────────────┤
│ Échap revenir à l'écran précédent                                                         q      │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 12. Réglages (touche `,`, E9-9, D-37)

Une fenêtre par-dessus l'écran. Chaque changement est enregistré aussitôt dans le fichier de préférences.

```
┌ Réglages ────────────────────────────────────────────────────────────────────┐
│ Affichage · thème                           ‹ automatique (sombre) ›         │
│ Affichage · défilement des noms coupés      ‹ activé ›                       │
│ Explorateur · mode                          ‹ épuré ›                        │
│ Explorateur · tri                           ‹ taille ›                       │
│ Gros fichiers · type                        ‹ tous ›                         │
│ Gros fichiers · taille minimum              ‹ tous ›                         │
│ Gros fichiers · non modifiés depuis         ‹ tous ›                         │
│ Gros fichiers · tri                         ‹ taille ›                       │
│ Docker · tags gardés par dépôt              ‹ 1 ›                            │
│ Docker · cache de construction gardé        ‹ 7 jours ›                      │
│                                                                              │
│ Exclusions des scans · dossiers jamais parcourus (e sur un dossier de l'Exp… │
│   ~/Archives                                                             [✕] │
│   /mnt/sauvegardes                                                       [✕] │
│                                                                              │
│ Fichier : ~/.config/j-disk-doctor/preferences.toml                           │
│ Enregistré dès qu'un réglage change. Le fichier s'édite aussi à la main (lu  │
│ au lancement).                                                               │
│                                                                              │
│ [Fermer]  Entrée ou clic : valeur suivante · Échap fermer                    │
└──────────────────────────────────────────────────────────────────────────────┘
```

Le thème (E9-1, D-52) : automatique → sombre → clair → sans couleur. En automatique, la parenthèse dit ce qui a été trouvé : « (sombre) », « (clair) », ou « (NO_COLOR : sans couleur) ». Sans couleur, la Treemap montre ses blocs en vidéo inverse et le bloc choisi en gras souligné, sans inversion.

Les exclusions (E1-9, D-38) : `Suppr` ou un clic sur `[✕]` en retire une ; une entrée refusée (`/`, dossier personnel entier, chemin relatif) est signalée par une ligne « ⚠ ». Dans l'Explorateur, un dossier exclu reste visible, sans taille :

```
│ [ ] ▸ VMs                       1,0 Mo  ████████████████                     │
│     ▸ Archives                       —                    ⊘ exclu            │
│ [ ] ▸ photos                    8,0 Ko                    ⊘ à exclure        │
```

« ⊘ à exclure » : exclu depuis le dernier scan (le contenu disparaîtra au prochain) ; « ⊘ à scanner » : n'est plus exclu.

Fichier illisible : la ligne d'état devient « ⚠ Fichier illisible (ligne 4 : …) : les changements ne sont pas enregistrés tant qu'il n'est pas corrigé ».

---

## Décisions prises sur les maquettes

1. ~~Onglet Journal~~ → **onglet + accès depuis le panier** (décidé le 2026-12-07), et ajout d'un onglet **Aide**.
2. ~~Treemap~~ → **bande en bas de l'Explorateur + onglet dédié** (décidé le 2026-12-07).
3. ~~Panier~~ → **fenêtre par-dessus l'écran** (décidé le 2026-12-07). Écartés : un onglet (barre déjà pleine, revue moins marquée) et un panneau latéral (prend de la largeur, contraire à l'épuré).
4. ~~Densité~~ → **mode épuré par défaut, mode détaillé avec `d`** (décidé le 2026-12-07).

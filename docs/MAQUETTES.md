# Maquettes de l'interface (vue d'ensemble)

Statut : **brouillon à valider** (tâche E0-5). Les chiffres sont fictifs mais réalistes (repris de la photographie de `SCOPE.md`).

Les maquettes sont dessinées pour un terminal de 92 colonnes. L'interface s'adapte : en dessous d'environ 100 colonnes, le panneau « Fiche » passe sous la liste ou devient une fenêtre.

## Conventions communes

### Disposition de tous les écrans

```
┌ ① Barre du haut : nom, disque, onglets, panier ──────────────────────────────────────────┐
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ ② Contenu de l'onglet (liste, tableau, arbre…)           │ ③ Fiche de l'élément          │
│                                                          │    sélectionné                │
├──────────────────────────────────────────────────────────┴───────────────────────────────┤
│ ④ Barre du bas : actions possibles ici (cliquables) + raccourcis clavier                 │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- La **fiche** (③) répond toujours aux trois questions du principe 3 : *qu'est-ce que c'est, que perd-on, comment le récupérer*.
- La **barre du bas** (④) liste uniquement les actions possibles à cet endroit. Chacune est cliquable, et son raccourci clavier est indiqué.

### Niveaux de risque

Dans l'interface, le risque est toujours indiqué par **un point de couleur suivi d'un mot**, jamais par la couleur seule. C'est plus lisible et accessible, et ça évite les émojis, dont la largeur varie selon le terminal et décale les colonnes.

| Affichage | Sens |
|---|---|
| `● régén.` (vert) | Régénérable : se retélécharge ou se reconstruit |
| `● vérif.` (orange) | À vérifier : peut contenir des données |
| `● protégé` (rouge) | Important : jamais proposé au nettoyage |

### Souris et clavier

| Action | Souris | Clavier |
|---|---|---|
| Changer d'onglet | clic sur l'onglet | `1` à `8`, ou `Tab` |
| Sélectionner une ligne | clic | `↑` `↓` |
| Ouvrir un dossier ou un détail | double-clic | `Entrée` |
| Remonter d'un niveau | clic sur le fil d'Ariane | `Retour arrière` |
| Défiler | molette | `PgUp` `PgDn` |
| Trier une colonne | clic sur l'en-tête | `s` |
| Ajouter ou retirer du panier | clic sur la case `[ ]` | `Espace` |
| Filtrer ou rechercher | clic sur le champ de filtre | `/` |
| Aide | clic sur `?` | `?` |
| Quitter | — | `q` |

Une case cochée `[x]` signifie que l'élément est dans le panier. Les éléments `● protégé` n'ont pas de case.

### Plan de navigation

```
                         ┌────────────────────┐
                         │ Accueil / scan     │
                         └─────────┬──────────┘
   ┌──────────┬────────────┬───────┴──┬─────────┬──────────┬──────────┐
   ▼          ▼            ▼          ▼         ▼          ▼          ▼
Explorer  Gros fichiers  Caches      Dev      Docker    Doublons   Journal
   │          │            │          │         │          │
   └──────────┴────────────┴────┬─────┴─────────┴──────────┘
                                ▼
                     Panier ─► Confirmation ─► Exécution ─► Journal
```

Tous les onglets alimentent **un seul panier global**. Le panier est toujours visible en haut à droite, avec le total récupérable.

---

## 1. Accueil et scan en cours

Au lancement, l'appli affiche le dernier scan s'il en existe un, sinon elle propose d'en lancer un.

```
┌ J Disk Doctor ───────────────────────────────────────────────────────────────────────────┐
│                                                                                          │
│   Disque /   ████████████████████████████████████████░░░░░░░░   410 / 500 Go · 82 %      │
│                                                                                          │
│   Scan en cours…                                                                         │
│   ██████████████████████░░░░░░░░░░░░░░░░░░░░░░░░   1 204 311 fichiers · 186 Go · 0:42    │
│   /home/anna/Android/Sdk/system-images/android-34/google_apis/x86_64/…                   │
│                                                                                          │
│   ┌ Plus gros dossiers déjà trouvés ──────────────────────────────────────────────┐      │
│   │ /var/lib/docker            ⚠ illisible sans droits root                       │      │
│   │ /home/anna/Archives        30,1 Go                                            │      │
│   │ /home/anna/Downloads       26,4 Go                                            │      │
│   │ /home/anna/Android         21,0 Go                                            │      │
│   └───────────────────────────────────────────────────────────────────────────────┘      │
│                                                                                          │
│   ⚠ 3 zones illisibles (14 Go estimés).  [Voir la liste]  [Comment les scanner ?]        │
│                                                                                          │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ [Annuler le scan]  Échap                                                     ? aide · q  │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

**[Comment les scanner ?]** ouvre une fenêtre qui explique la commande `sudo jdd scan --privileged` (lecture seule) et propose de la copier. L'interface ne demande jamais le mot de passe elle-même (D-11).

---

## 2. Explorateur

```
┌ J Disk Doctor ────────────────────────────────────────────────── / · 410/500 Go · 82 % ──┐
│ 1 Explorer │ 2 Gros fichiers │ 3 Caches │ 4 Dev │ 5 Docker │ 6 Doublons │ Panier 12,4 Go │
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ / › home › anna                    Filtre : [          ] │ ~/.gradle                     │
│     Nom ▼             Taille   Fich.   Récent   Risque   │ ───────────────────────────── │
│ [ ] ▸ Archives       30,1 Go    12 k   8 mois            │ Taille      14,2 Go           │
│ [ ] ▸ Downloads      26,4 Go     3 k   hier              │ Fichiers    92 341            │
│ [ ] ▸ Android        21,0 Go   184 k   3 j     ● vérif.  │ Plus récent il y a 2 jours    │
│ [x] ▸ .gradle        14,2 Go    92 k   2 j     ● régén.  │ Risque      ● régén.          │
│ [ ] ▸ .config        13,0 Go    41 k   auj.    ● vérif.  │                               │
│ [ ] ▸ .cache          8,4 Go    60 k   auj.    ● régén.  │ C'est quoi : caches et        │
│ [ ] ▸ .npm            4,1 Go   310 k   5 j     ● régén.  │ distributions de Gradle.      │
│     ▸ .ssh           12 Ko        6    1 an    ● protégé │ On perd : rien, sauf du       │
│ [ ] ▸ projets-dev     5,5 Go   420 k   auj.              │ temps au prochain build.      │
│       …                                                  │ Récupérer : relancer un       │
│ ──────────────────────────────────────────────────────── │ build Gradle.                 │
│ ██████████████ Archives ████████████ Downloads ██████████│                               │
│ ███████ Android ███████ .gradle ██████ .config ██ .cache │ [Ouvrir] [Dans Fichiers]      │
├──────────────────────────────────────────────────────────┴───────────────────────────────┤
│ Entrée ouvrir · Retour remonter · Espace panier · s trier · / filtrer · t treemap  ? · q │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- La **treemap** occupe le bas de la liste. Cliquer un bloc ouvre le dossier. `t` l'agrandit en plein écran ou la masque.
- La colonne **Récent** donne la date du fichier le plus récent du dossier, pour voir s'il est encore vivant.
- La colonne **Risque** reste vide quand aucune règle ne connaît le dossier.

---

## 3. Gros fichiers

```
┌ J Disk Doctor ────────────────────────────────────────────────── / · 410/500 Go · 82 % ──┐
│ 1 Explorer │ 2 Gros fichiers │ 3 Caches │ 4 Dev │ 5 Docker │ 6 Doublons │ Panier 12,4 Go │
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ Type [Tous ▾]  Taille ≥ [500 Mo]  Âge ≥ [6 mois]         │ ubuntu-22.04-desktop.iso      │
│ Dans [~ ▾]                                  42 fichiers  │ ───────────────────────────── │
│     Fichier                    Taille   Type     Modifié │ Taille   4,7 Go               │
│ [ ] ubuntu-22.04-desktop.iso   4,7 Go   ISO      2 ans   │ Modifié  il y a 2 ans         │
│ [ ] VID_20240612_181203.mp4    3,9 Go   vidéo    1 an    │ Ouvert   il y a 2 ans *       │
│ [ ] app-release-v1.2.aab       1,1 Go   APK/AAB  9 mois  │ Dossier  ~/Downloads          │
│ [ ] backup-db-2024.sql.gz      1,0 Go   archive  1 an    │                               │
│ [ ] pixel_7.avd/userdata.img   0,9 Go   image    7 mois  │ Image d'installation Ubuntu.  │
│       …                                                  │ Retéléchargeable sur          │
│                                                          │ ubuntu.com.                   │
│                                                          │ * date d'accès peu fiable     │
├──────────────────────────────────────────────────────────┴───────────────────────────────┤
│ Espace panier · clic sur un filtre pour le changer · s trier                     ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

Chaque filtre est un bouton : un clic ouvre une petite liste de valeurs (types, seuils de taille, âges, emplacements).

---

## 4. Caches

```
┌ J Disk Doctor ────────────────────────────────────────────────── / · 410/500 Go · 82 % ──┐
│ 1 Explorer │ 2 Gros fichiers │ 3 Caches │ 4 Dev │ 5 Docker │ 6 Doublons │ Panier 12,4 Go │
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ 23 caches détectés · 31,8 Go récupérables                │ npm (cache)                   │
│     Cache                   Taille   Risque    Méthode   │ ───────────────────────────── │
│ ▾ Développement                                 18,6 Go  │ ~/.npm/_cacache    4,1 Go     │
│ [x]  Gradle (caches)        9,8 Go   ● régén.  fichiers  │ Risque   ● régén.             │
│ [ ]  npm                    4,1 Go   ● régén.  commande  │                               │
│ [ ]  yarn                   2,3 Go   ● régén.  commande  │ Paquets npm téléchargés.      │
│ [ ]  playwright (nav.)      1,6 Go   ● régén.  fichiers  │ On perd : rien, les paquets   │
│ [ ]  typescript             0,8 Go   ● régén.  fichiers  │ seront retéléchargés.         │
│ ▾ Navigateurs                                    5,2 Go  │                               │
│ [ ]  Chrome (cache)         4,4 Go   ● régén.  fichiers  │ Nettoyage officiel :          │
│ ▾ Système (commandes sudo à copier)              8,0 Go  │   npm cache clean --force     │
│      journald               2,9 Go   ● régén.  [Copier]  │ Régénération : automatique    │
│      apt                    1,2 Go   ● régén.  [Copier]  │ au prochain npm install.      │
├──────────────────────────────────────────────────────────┴───────────────────────────────┤
│ Espace panier · Entrée détail · clic sur un groupe pour le replier               ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Méthode** indique comment le cache sera nettoyé : par la **commande officielle** quand elle existe, sinon par mise à la corbeille des **fichiers**.
- Les caches système n'entrent pas dans le panier. On copie la commande et on la lance soi-même (D-13, option A recommandée).

---

## 5. Dev (module phare)

Trois sous-onglets : **Outils installés**, **Projets**, **Inutilisés**.

### 5a. Outils installés → qui les utilise

```
┌ J Disk Doctor ────────────────────────────────────────────────── / · 410/500 Go · 82 % ──┐
│ 1 Explorer │ 2 Gros fichiers │ 3 Caches │ 4 Dev │ 5 Docker │ 6 Doublons │ Panier 12,4 Go │
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ [Outils installés]  Projets   Inutilisés (9 · 17,3 Go)   │ Node 16.20.2  (nvm)           │
│     Outil / version          Taille   Utilisé par        │ ───────────────────────────── │
│ ▾ Node (nvm)                                             │ Taille   92 Mo                │
│ [ ]  14.21.3                 85 Mo    aucun projet       │ Projets  1                    │
│ [ ]  16.0.0                  88 Mo    aucun projet       │   • vieux-site (.nvmrc)       │
│      16.20.2                 92 Mo    1 projet           │     dernier commit : 1 an     │
│      18.20.5   (défaut)      97 Mo    4 projets          │                               │
│      22.23.4                101 Mo    j-disk-doctor   │ Utilisé par un projet :       │
│ ▾ Android SDK                                            │ pas de case panier, mais on   │
│ [ ]  system-images;34        6,4 Go   aucun projet       │ peut ouvrir le projet pour    │
│      platforms;android-34    0,1 Go   2 projets          │ décider.                      │
│ ▸ Gradle (wrapper)  5 versions                           │                               │
│ ▸ Python  ▸ Java  ▸ Docker (images)                      │ [Voir le projet]              │
├──────────────────────────────────────────────────────────┴───────────────────────────────┤
│ Entrée détail · Espace panier · Tab sous-onglet suivant                          ? · q   │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### 5b. Projets

```
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│  Outils installés  [Projets]  Inutilisés                 │ vieux-site                    │
│     Projet            Dernier commit  Git     Régén.     │ ───────────────────────────── │
│     j-disk-doctor  auj.            propre    0 Mo     │ ~/projets-dev/vieux-site      │
│     appli-mobile      3 sem.          ⚠ non poussé 1,8 Go│ Dernier commit  il y a 1 an   │
│     vieux-site        1 an            propre    1,2 Go   │ Git  propre et poussé         │
│     api-django        5 mois          propre    0,6 Go   │                               │
│                                                          │ Utilise : Node 16.20.2        │
│                                                          │                               │
│                                                          │ Dossiers régénérables :       │
│                                                          │ [ ] node_modules   1,1 Go     │
│                                                          │ [ ] dist           0,1 Go     │
```

Un projet avec du travail **non commité ou non poussé** est signalé. Ses dossiers ne sont pas proposés tant que ce travail n'est pas réglé (principe 5, E4-4).

### 5c. Inutilisés

C'est la liste à plat de tout ce qui est installé mais n'est utilisé par aucun projet, triée par taille. C'est la vue « gain rapide » du module : versions Node, system-images Android, distributions Gradle, venvs orphelins, images Docker.

---

## 6. Docker

```
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ Images (14 · 18 Go)  Conteneurs (3)  Volumes (6)  [Build cache 45 Go]                    │
│     Dépôt:tag                   Taille   Créée    État   │ postgres:15.3                 │
│ ▾ postgres                                               │ ───────────────────────────── │
│      postgres:16.4              432 Mo   2 mois  ★ garder│ Taille   412 Mo               │
│ [x]  postgres:15.3              412 Mo   1 an            │ Créée    il y a 1 an          │
│ ▾ api-django                                             │ Conteneurs : aucun            │
│      api-django:latest          1,1 Go   5 mois  ★ garder│ Projets  : aucun              │
│ [ ]  api-django:<none>          1,1 Go   8 mois          │                               │
│                                                          │ Règle : garder le dernier tag │
│                                                          │ par dépôt (★).                │
```

- Le **build cache** a une action dédiée : garder ce qui a moins de N jours (valeur réglable).
- Les **volumes** sont toujours `● vérif.`, car ils peuvent contenir des données de bases de données.

---

## 7. Doublons

```
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ 128 groupes · 9,6 Go récupérables     Dans [~ ▾]         │ Groupe : IMG_2041.jpg         │
│ ▾ IMG_2041.jpg  ×3                     garder 1 · 8,1 Mo │ ───────────────────────────── │
│      ★ ~/Archives/DCIM/IMG_2041.jpg       4,0 Mo  2023   │ 3 copies identiques           │
│  [x]   ~/Downloads/IMG_2041.jpg           4,0 Mo  2024   │ (contenu vérifié par hash)    │
│  [x]   ~/Downloads/photos (1)/IMG_2041…   4,0 Mo  2024   │                               │
│ ▸ montage-final.mp4  ×2                garder 1 · 2,1 Go │ ★ = exemplaire gardé          │
│ ▸ android-studio.tar.gz  ×2            garder 1 · 1,2 Go │ Choisi car : chemin le plus   │
│                                                          │ court, dossier d'origine.     │
│                                                          │ Clic sur une ligne pour       │
│                                                          │ changer l'exemplaire gardé.   │
```

Le panier refuse de supprimer toutes les copies d'un groupe : au moins un exemplaire est toujours gardé.

---

## 8. Panier, confirmation, exécution

### 8a. Panier (clic sur « Panier » en haut à droite, ou `p`)

```
┌ Panier ──────────────────────────────────────────────────────────────────────────────────┐
│ 8 éléments · 12,4 Go                                                                     │
│     Élément                          Taille   Risque    Origine     Action               │
│ [x] ~/.gradle/caches                 9,8 Go   ● régén.  Caches      corbeille            │
│ [x] postgres:15.3                    412 Mo   ● régén.  Docker      docker rmi           │
│ [x] ~/Downloads/IMG_2041.jpg         4,0 Mo   ● vérif.  Doublons    corbeille            │
│     …                                                                                    │
│                                                                                          │
│ ⚠ La corbeille est sur le même disque : l'espace n'est libéré qu'une fois vidée.         │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│ [Vider le panier]  [Simuler]  [Exécuter…]                                    Échap fermer│
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### 8b. Confirmation (fenêtre)

```
          ┌ Confirmer ─────────────────────────────────────────────────┐
          │ 8 éléments · 12,4 Go                                       │
          │   7 → corbeille (restaurables)                             │
          │   1 → commande Docker (docker rmi postgres:15.3)           │
          │                                                            │
          │ Dont 1 élément ● vérif. : relisez-le avant de confirmer.   │
          │                                                            │
          │            [Annuler]            [Confirmer]                │
          └────────────────────────────────────────────────────────────┘
```

Le bouton **Confirmer** n'a pas le focus par défaut : appuyer sur `Entrée` par réflexe annule au lieu de confirmer.

### 8c. Exécution puis journal

```
│ Exécution  ████████████████████████░░░░░░░░   5/8 · 10,1 Go                              │
│ ✔ ~/.gradle/caches → corbeille                                                           │
│ ✔ postgres:15.3 supprimée                                                                │
│ ✘ ~/Downloads/x.zip : fichier modifié depuis le scan, ignoré                             │
```

Avant chaque action, l'élément est **revérifié** : s'il a changé depuis le scan, il est ignoré et signalé.

---

## 9. Journal

```
├──────────────────────────────────────────────────────────┬───────────────────────────────┤
│ Date             Action      Élément          Taille     │ 2026-12-07 15:42              │
│ 07/12 15:42      corbeille   ~/.gradle/caches  9,8 Go    │ ~/.gradle/caches → corbeille  │
│ 07/12 15:42      docker rmi  postgres:15.3     412 Mo    │ 9,8 Go                        │
│ 07/12 15:40      ignoré      ~/Downloads/x.zip  —        │                               │
│                                                          │ [Restaurer depuis corbeille]  │
├──────────────────────────────────────────────────────────┴───────────────────────────────┤
│ Corbeille : 10,2 Go   [Voir la corbeille]  [Vider la corbeille…]                         │
```

---

## 10. Aide (`?`)

Une fenêtre liste les raccourcis de l'écran courant, la légende des risques et un rappel des règles de sécurité : rien n'est supprimé sans passer par le panier, et la corbeille est utilisée par défaut.

---

## Questions ouvertes sur les maquettes

1. **Onglets** : 6 onglets en haut, avec le Journal accessible depuis le panier et par `j`. Faut-il aussi un onglet Journal ?
2. **Treemap dans l'Explorateur** : en bas de la liste (proposé), ou dans un onglet séparé ?
3. **Panier** : en fenêtre par-dessus l'écran (proposé), ou en onglet ?
4. **Densité** : ces maquettes sont assez chargées. Est-ce le bon niveau d'information, ou faut-il épurer ?

# Contribuer depuis un Mac

Ce plan s'adresse au contributeur qui a un Mac, et à l'agent (Claude) qui
l'aide. jdd a été adapté à macOS **sans Mac** (D-105 à D-114) : tout se
compile pour macOS et passe la CI sous Linux, mais rien n'a encore tourné
sur un vrai Mac. Le but est de l'essayer, de noter ce qui ne va pas, puis
de le corriger branche par branche.

La v0.1.0 sort **pour Linux seulement** (D-130). Les archives macOS
arriveront dans une version suivante, une fois l'essai fait et corrigé.

## À lire d'abord

- `CLAUDE.md` : les règles de travail du projet (langue française,
  discussion avant de faire, tests, données personnelles). Elles valent
  aussi sur le Mac.
- `CONTRIBUTING.md` : prérequis, organisation du code, règles des tests.
- `docs/ESSAI-MACOS.md` : **la fiche d'essai**, point par point, avec les
  commandes. C'est le cœur du travail.
- La carte des coutures en tête de `src/plateforme.rs` : où se trouve,
  dans le code, chaque version Mac d'une fonction.

## Règles qui ne se discutent pas

- **Jamais sur ses vrais dossiers.** Tout essai se fait dans un dossier
  jetable, les données de jdd redirigées (`XDG_DATA_HOME`,
  `XDG_CONFIG_HOME` : voir l'en-tête de `docs/ESSAI-MACOS.md`). Ne jamais
  vider sa vraie corbeille avec jdd, ne jamais lancer `sudo jdd` sur un
  vrai disque pour supprimer.
- **Aucune donnée personnelle dans le dépôt** (code, tests, doc, messages
  de commit, résultats d'essai) : ni son nom de compte, ni ses vrais
  chemins (`/Users/<lui>/…`), ni le nom de ses applications, projets ou
  fichiers. Dans les résultats, remplacer par des exemples inventés
  (utilisateur `ana`, `~/Documents/projet-a/…`). Une mesure ne se note
  qu'en chiffres (nombre de fichiers, durée, taille). Relire chaque commit
  avant de le pousser.
- **Jamais de push sur `main`.** Seulement des branches `mac/…`.
  L'auteur du projet relit, lance la CI complète sous Linux, et fusionne.

## Mise en place (une fois)

1. **Accès** : l'auteur l'invite comme collaborateur du dépôt
   `Corasec/j-disk-doctor` (GitHub › Settings › Collaborators) ; il accepte
   l'invitation.
2. **Outils** : les outils en ligne de commande d'Apple
   (`xcode-select --install`), Rust par [rustup](https://rustup.rs), git ;
   `gh` (GitHub CLI, `brew install gh`) pour ouvrir les pull requests.
3. **Clone et réglages du dépôt** :

   ```sh
   git clone https://github.com/Corasec/j-disk-doctor.git
   cd j-disk-doctor
   git config core.hooksPath .githooks   # refuse tout push sur main
   git config user.name  "<son pseudo>"
   git config user.email "<son adresse anonyme GitHub>"
   ```

   Le crochet `.githooks/pre-push` refuse de pousser `main` sans CI
   complète, qui ne tourne que sous Linux : c'est le garde-fou contre un
   push sur `main` par erreur. L'adresse anonyme GitHub
   (`<numéro>+<pseudo>@users.noreply.github.com`) évite de publier son
   adresse dans l'historique.

## Étape 1 : compiler et lancer les tests

Branche `mac/essai`, créée depuis `main` :

```sh
git switch -c mac/essai
cargo build --release
cargo test 2>&1 | tee "$BROUILLON/tests.txt"
```

Noter **chaque test qui échoue** (nom, message) dans `docs/ESSAI-MACOS.md`
§ 0. Certains tests sont propres à Linux (montages `/proc`, corbeille
freedesktop…) : les distinguer des vrais problèmes est l'un des buts.

La CI locale (`scripts/ci-locale.sh`) ne tourne pas sur un Mac (Docker en
root, `flock`, `dash`, essais Linux). Sur le Mac, les vérifications sont :

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Étape 2 : la fiche d'essai

Suivre `docs/ESSAI-MACOS.md` de § 1 à § 11, dans l'ordre, dans un dossier
jetable. Pour chaque point : cocher « ✅ », ou noter ce qui s'est passé
(message exact ; capture d'écran du terminal si l'affichage est en cause,
sans rien de personnel dessus), avec la version de macOS et le type de Mac
(Intel ou Apple). Les notes vont **dans la fiche elle-même**, sur la
branche `mac/essai`.

La corbeille (§ 6) est verrouillée sur macOS tant qu'elle n'est pas
essayée : elle ne marche qu'avec `JDD_ESSAI_MACOS=1`, à n'utiliser que
dans le dossier jetable, comme le dit la fiche.

Puis pousser la branche et ouvrir une pull request :

```sh
git push -u origin mac/essai
gh pr create --base main --title "Essai sur Mac : résultats" --body "…"
```

L'auteur relit les résultats ; on décide ensemble de l'ordre des
corrections.

## Étape 3 : les corrections

**Une branche par problème** (`mac/corbeille-…`, `mac/scan-…`), créée
depuis `main` à jour :

- discuter de la correction avant de la faire (c'est la méthode du
  projet) ;
- un test clair qui échouait avant et passe après, quand c'est possible
  (règles dans `CONTRIBUTING.md` § Tests) ; un test propre au Mac se marque
  `#[cfg(target_os = "macos")]` ;
- refaire le point de la fiche concerné et le cocher ;
- `cargo fmt`, `cargo clippy`, `cargo test` sur le Mac ;
- pousser, ouvrir une pull request qui dit le problème, la correction et
  l'essai fait.

De son côté, l'auteur lance la CI sous Linux (rapide sur la branche,
complète sur la fusion), fusionne avec `--no-ff` et pousse `main`. Le
contributeur repart alors de `main` à jour pour la branche suivante.

## Étape 4 : ouvrir macOS aux utilisateurs

Quand la fiche est entièrement cochée :

- retirer le verrou de la corbeille (`plateforme::corbeille_disponible`,
  plus besoin de `JDD_ESSAI_MACOS`), et chaque mention « essai réel » de
  la carte des coutures de `src/plateforme.rs` ;
- l'auteur publie une version avec les archives macOS (D-114 : elles sont
  déjà compilées et gardées par la CI complète, `scripts/publier.sh`) ;
- le contributeur essaie `install.sh` depuis la vraie Release sur son Mac
  (fiche § 10).

## Pour démarrer avec son agent

Une première demande possible à Claude, dans le dossier du dépôt :

> Lis `CLAUDE.md`, `CONTRIBUTING.md`, `docs/CONTRIBUER-MACOS.md` et
> `docs/ESSAI-MACOS.md`. On commence l'étape 1 sur la branche `mac/essai`.
> Rappelle-moi les règles sur les données personnelles et le dossier
> jetable avant de lancer quoi que ce soit.

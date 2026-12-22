# Règles : écrire les siennes

Une règle dit à J Disk Doctor ce qu'est un dossier connu : un cache qui se régénère, des données à vérifier, ou un élément à ne jamais toucher. L'Explorateur l'affiche dans la colonne **Risque** et dans la **fiche**.

- Les règles fournies sont dans [`src/regles/integrees/`](../src/regles/integrees/) et intégrées au binaire.
- Vos règles vont dans `~/.config/j-disk-doctor/regles/*.toml` (ou `$XDG_CONFIG_HOME/j-disk-doctor/regles/`). Elles sont lues au démarrage de `jdd`.
- Une de vos règles qui porte le même `id` qu'une règle fournie **la remplace**. Vous pouvez ainsi corriger une règle fournie.

Format : [TOML](https://toml.io/fr/) (décision D-24).

## Exemple

```toml
[[regle]]
id        = "gradle-caches"
nom       = "Caches de Gradle"
famille   = "Dev"
chemins   = ["~/.gradle/caches", "~/.gradle/wrapper/dists"]
risque    = "regenerable"
c_est_quoi = "Bibliothèques et versions de Gradle téléchargées."
on_perd    = "Rien, sauf du temps. Tout est retéléchargé au prochain build."
recuperer  = "Relancer un build."
fermer_avant = ["java"]

[[regle]]
id       = "go-modules"
nom      = "Modules Go"
famille  = "Dev"
chemins  = ["~/go/pkg/mod"]
risque   = "regenerable"
c_est_quoi = "Modules Go téléchargés."
methode  = "commande"
commande = ["go", "clean", "-modcache"]
```

## Champs

| Champ | Obligatoire | Rôle |
|---|---|---|
| `id` | oui | Identifiant unique : minuscules, chiffres et tirets |
| `nom` | oui | Nom affiché |
| `famille` | oui | Regroupement : `Dev`, `Navigateurs`, `Bureau`, `Système`… |
| `chemins` | oui (sauf avec `chemins_macos`) | Un ou plusieurs chemins (voir plus bas) |
| `chemins_macos` | non | Les chemins propres à macOS (`~/Library/Caches/pip`…), utilisés seulement sur un Mac (voir plus bas) |
| `risque` | oui | `regenerable` (● régén.), `a-verifier` (▲ vérif.) ou `protege` (■ protégé) |
| `c_est_quoi` | oui | Ce que c'est, en une phrase |
| `on_perd` | non | Ce qu'on perd en le supprimant. C'est la phrase affichée en mode épuré |
| `recuperer` | non | Comment le récupérer ou le régénérer |
| `methode` | non | `corbeille` (par défaut), `commande` ou `desinstaller` (zone tenue par un gestionnaire de logiciels : refusée au panier avec ce conseil ; souvent avec `risque = "protege"`, pour qu'un dossier qui la contient ne parte pas en entier) |
| `commande` | si `methode = "commande"` | La commande officielle, **sous forme de liste d'arguments** |
| `fermer_avant` | non | Programmes à fermer avant d'agir |
| `[regle.en]` | non | Les textes en anglais (voir plus bas) |

Un champ inconnu (faute de frappe) est une erreur : la règle n'est pas chargée et l'interface affiche pourquoi.

## Textes en anglais

Les champs `nom`, `c_est_quoi`, `on_perd` et `recuperer` sont le texte affiché par défaut, dans la langue où vous les écrivez. Pour qu'une règle s'affiche aussi en anglais quand l'interface est en anglais, ajoutez juste après elle une sous-table `[regle.en]` :

```toml
[[regle]]
id        = "gradle-caches"
nom       = "Caches de Gradle"
famille   = "Dev"
chemins   = ["~/.gradle/caches"]
risque    = "regenerable"
c_est_quoi = "Bibliothèques et versions de Gradle téléchargées."
on_perd    = "Rien, sauf du temps. Tout est retéléchargé au prochain build."

[regle.en]
nom        = "Gradle caches"
c_est_quoi = "Downloaded libraries and Gradle versions."
on_perd    = "Nothing but time. Everything is downloaded again on the next build."
```

- `[regle.en]` s'attache à la **dernière** règle `[[regle]]` écrite au-dessus : la placer juste après elle.
- Un champ absent de la sous-table reprend le texte de base. Une règle sans sous-table s'affiche avec ses textes de base dans les deux langues : si vous écrivez vos règles en anglais, mettez simplement l'anglais dans les champs de base.
- La sous-table n'accepte que ces quatre textes : une traduction ne peut changer ni les chemins, ni le risque, ni la commande.
- La `famille` ne se traduit pas dans la règle : c'est elle qui regroupe les caches. Les familles fournies (`Système`, `Navigateurs`, `Bureau`…) s'affichent en anglais d'elles-mêmes ; une famille à vous s'affiche telle qu'écrite.

## Chemins

Un chemin doit commencer par :
- `~` : votre dossier personnel ;
- une variable XDG : `$XDG_CACHE_HOME` (par défaut `~/.cache`), `$XDG_CONFIG_HOME` (`~/.config`), `$XDG_DATA_HOME` (`~/.local/share`), `$XDG_STATE_HOME` (`~/.local/state`) ;
- une variable d'outil (AUDIT P-11) : `$GNUPGHOME` (par défaut `~/.gnupg`), `$PASSWORD_STORE_DIR` (`~/.password-store`), `$CARGO_HOME` (`~/.cargo`), `$RUSTUP_HOME` (`~/.rustup`), `$GOPATH` (`~/go`, la première de la liste), `$GOMODCACHE` (`$GOPATH/pkg/mod`), `$GRADLE_USER_HOME` (`~/.gradle`) ; comme pour XDG, une valeur relative, vide ou `/` est ignorée ;
- `/` : un chemin absolu.

`*` remplace n'importe quelle suite de caractères **dans un seul niveau** : `$XDG_CONFIG_HOME/*/Cache` couvre `~/.config/Slack/Cache`, mais pas `~/.config/a/b/Cache`. `..` est interdit.

`**`, seul entre deux `/`, remplace **n'importe quel nombre de niveaux**, même aucun : `$XDG_CONFIG_HOME/**/GPUCache` couvre `~/.config/GPUCache`, `~/.config/appli-a/GPUCache` et `~/.config/appli-a/Partitions/compte-1/GPUCache`. Un seul `**` par chemin, jamais en dernier (`~/.config/**` est refusé), et au moins deux dossiers avant dans un chemin écrit en dur (`/**/Cache` désignerait tout le disque, `/home/**/Cache` les dossiers de tous les comptes) ; après `~` ou une variable XDG, le dossier désigné suffit, sauf s'il est la racine. À réserver aux noms sans ambiguïté : un `**/Cache` prendrait aussi le dossier « Cache » d'un projet.

Pour qu'une règle marche sur toutes les distributions, penser aux autres places d'une même appli : en flatpak (`~/.var/app/<id>/config`, `…/cache`, `…/data`), en snap (`~/snap/<appli>/<révision>/.config`, `~/snap/<appli>/common`), et aux variables XDG et d'outils, que certaines installations déplacent (écrire `$XDG_CONFIG_HOME` plutôt que `~/.config`, `$CARGO_HOME` plutôt que `~/.cargo`).

**macOS** : une appli range souvent ses fichiers ailleurs sur un Mac (`~/Library/Caches/<appli>`, `~/Library/Application Support/<appli>`). Ajoutez ces chemins dans `chemins_macos` : ils sont vérifiés partout (une faute se voit aussi sous Linux), mais ne servent que sur macOS. Une règle propre au Mac peut n'avoir que `chemins_macos`.

```toml
chemins       = ["$XDG_CACHE_HOME/pip"]
chemins_macos = ["~/Library/Caches/pip"]
```

Une règle couvre son chemin et tout ce qu'il contient. Le contenu affiche le risque **hérité**, atténué. Quand plusieurs règles couvrent un chemin, une règle `protege` l'emporte toujours ; sinon celle dont le dossier reconnu est le plus profond (à égalité, un chemin écrit sans `**`).

Les **exclusions des scans** (fenêtre Réglages, `[scan] exclusions` dans `preferences.toml`) s'écrivent de la même façon. Ne pas confondre : une règle `protege` laisse le dossier **parcouru et compté**, mais jamais proposé ; une exclusion le laisse **jamais parcouru** (rien de son contenu n'entre dans l'index). Voir D-38.

## Quand plusieurs règles s'appliquent

1. Une règle `protege` l'emporte toujours.
2. Sinon, la plus précise gagne (le chemin le plus long) : `~/.cache/pip` passe devant `~/.cache`.
3. Un dossier qui **contient** un élément protégé ne pourra pas aller au panier en entier (règle de sécurité S-6). La fiche le signale.

## Sécurité

- **Commandes** : toujours une liste d'arguments, jamais une ligne de shell. `commande = "npm cache clean; rm -rf ~"` est refusé par le format. La commande est affichée avant d'être exécutée, et jamais lancée en root (S-10). Elle est affichée échappée comme pour un shell : copiée, elle fait exactement ce que dit la liste (S-11). Un caractère de contrôle dans la commande fait refuser la règle.
- **Fichiers de règles** : un fichier ou un dossier de règles qui ne vous appartient pas, ou que d'autres peuvent modifier, est ignoré (S-12). Sinon, quelqu'un d'autre pourrait faire passer vos données pour un cache. Un fichier modifiable par votre propre groupe principal est accepté, car c'est le réglage par défaut de nombreuses distributions (umask 002). Corriger avec `chmod go-w <fichier>`.
- Les liens symboliques sont suivis (gestionnaires de dotfiles comme `stow`) ; c'est leur cible qui est vérifiée.

## Contribuer une règle

Ajouter la règle dans le bon fichier de `src/regles/integrees/`, avec sa sous-table `[regle.en]`, puis lancer `cargo test`. Le test `chaque_regle_fournie_a_sa_version_anglaise_complete` exige l'anglais de chaque texte écrit en français. Le test `les_regles_integrees_sont_toutes_valides` vérifie toutes les règles fournies. Pour un cache courant, ajouter son chemin d'exemple dans le test `les_caches_connus_sont_regenerables`. À profondeur égale, la règle du fichier chargé en premier gagne : `bureau.toml`, aux motifs génériques, est chargé en dernier. Penser à la portabilité (D-23) : chemins XDG plutôt que `~/.cache` en dur, variantes Flatpak (`~/.var/app/…`) et Snap (`~/snap/…`).

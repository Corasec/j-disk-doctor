//! Le contenu de l'onglet Aide (E9-7) : les raccourcis, les règles de
//! sécurité et le « Bon à savoir », une table par langue. La mise en page
//! reste dans `ui/aide.rs`.
//!
//! Les deux tables ont les mêmes sections et les mêmes touches, dans le même
//! ordre (sauf le nom des touches qui changent avec la langue : Entrée,
//! Échap…) : un test le vérifie.

use super::{Anglais, Francais};
use crate::risque::Risque;

/// Les raccourcis, groupés par section : (section, [(touche, description)]).
pub type Raccourcis = &'static [(&'static str, &'static [(&'static str, &'static str)])];

/// Les textes de l'aide, et les mots des risques qu'elle explique.
pub trait Aide {
    fn raccourcis(&self) -> Raccourcis;
    fn securite(&self) -> &'static [&'static str];
    fn bon_a_savoir(&self) -> &'static [&'static str];
    fn titre_legende(&self) -> &'static str;
    fn titre_securite(&self) -> &'static str;
    fn titre_bon_a_savoir(&self) -> &'static str;
    /// Le mot court après le symbole du risque (7 colonnes au plus : les
    /// listes lui gardent cette place).
    fn risque(&self, risque: Risque) -> &'static str;
    /// Une explication en une phrase, pour l'aide et les fiches.
    fn risque_explication(&self, risque: Risque) -> &'static str;
}

impl Aide for Francais {
    fn raccourcis(&self) -> Raccourcis {
        RACCOURCIS_FR
    }
    fn securite(&self) -> &'static [&'static str] {
        SECURITE_FR
    }
    fn bon_a_savoir(&self) -> &'static [&'static str] {
        BON_A_SAVOIR_FR
    }
    fn titre_legende(&self) -> &'static str {
        "Légende des risques"
    }
    fn titre_securite(&self) -> &'static str {
        "Sécurité"
    }
    fn titre_bon_a_savoir(&self) -> &'static str {
        "Bon à savoir"
    }
    fn risque(&self, risque: Risque) -> &'static str {
        match risque {
            Risque::Regenerable => "régén.",
            Risque::AVerifier => "vérif.",
            Risque::Protege => "protégé",
        }
    }
    fn risque_explication(&self, risque: Risque) -> &'static str {
        match risque {
            Risque::Regenerable => "se retélécharge ou se reconstruit",
            Risque::AVerifier => "peut contenir des données",
            Risque::Protege => "jamais proposé au nettoyage",
        }
    }
}

impl Aide for Anglais {
    fn raccourcis(&self) -> Raccourcis {
        RACCOURCIS_EN
    }
    fn securite(&self) -> &'static [&'static str] {
        SECURITE_EN
    }
    fn bon_a_savoir(&self) -> &'static [&'static str] {
        BON_A_SAVOIR_EN
    }
    fn titre_legende(&self) -> &'static str {
        "Risk legend"
    }
    fn titre_securite(&self) -> &'static str {
        "Safety"
    }
    fn titre_bon_a_savoir(&self) -> &'static str {
        "Good to know"
    }
    fn risque(&self, risque: Risque) -> &'static str {
        match risque {
            Risque::Regenerable => "regen.",
            Risque::AVerifier => "check",
            Risque::Protege => "guarded",
        }
    }
    fn risque_explication(&self, risque: Risque) -> &'static str {
        match risque {
            Risque::Regenerable => "downloads or builds again",
            Risque::AVerifier => "may hold data",
            Risque::Protege => "never offered for cleanup",
        }
    }
}

/// Les raccourcis, groupés par section : (section, [(touche, description)]).
const RACCOURCIS_FR: Raccourcis = &[
    (
        "Navigation",
        &[
            ("1 … 9", "ouvrir un onglet (ou clic sur l'onglet)"),
            ("?", "ouvrir cette aide"),
            (
                "M",
                "lire en entier le dernier message, s'il est coupé (« … M lire en entier », ou clic dessus)",
            ),
            ("Tab / Maj+Tab", "onglet suivant / précédent"),
            ("↑ ↓", "défiler d'une ligne (ou molette)"),
            ("PgUp PgDn", "défiler d'une page"),
            ("Début Fin", "aller en haut / en bas"),
            (
                "Maj+← →",
                "faire défiler les noms coupés (ou Maj+molette, molette horizontale) ; Maj+Début : revenir",
            ),
            (
                ",",
                "réglages : retenus d'une session à l'autre (ou clic sur « réglages »)",
            ),
            ("q, Ctrl+C", "quitter"),
            (
                "Ctrl+Z",
                "suspendre (le shell reprend la main ; fg pour revenir)",
            ),
        ],
    ),
    (
        "Explorateur",
        &[
            ("↑ ↓, molette", "choisir une ligne (ou clic)"),
            ("Entrée, →", "ouvrir le dossier (ou double-clic)"),
            (
                "Retour, ←",
                "remonter (ou clic droit, ou clic sur le fil d'Ariane)",
            ),
            (
                "s",
                "changer le tri : taille, nom, fichiers, récent (ou clic sur l'en-tête)",
            ),
            ("d", "mode détaillé / épuré (ou clic sur [Détails])"),
            (
                "o",
                "ouvrir avec l'application par défaut (aussi : Gros fichiers, Doublons)",
            ),
            (
                "O",
                "montrer dans son dossier, dans le gestionnaire de fichiers",
            ),
            (
                "e",
                "exclure le dossier des prochains scans, ou ne plus l'exclure (aussi : Treemap) ; \
                 un dossier exclu n'est jamais parcouru : « ⊘ exclu », sans taille",
            ),
        ],
    ),
    (
        "Scan",
        &[
            ("r", "lancer un scan du disque (lecture seule)"),
            (
                "R",
                "Explorateur, Treemap : rescanner seulement le dossier choisi (celui d'un fichier) ; \
                 l'index est mis à jour sans tout relire, et aussi tout seul après la corbeille",
            ),
            (
                "g",
                "Explorateur, Treemap : répartition de l'espace du dossier choisi (caches, Dev, \
                 corbeille, données d'applis, puis vidéos, images, archives…) ; dossiers de 1 Mo et plus",
            ),
            (
                "Échap",
                "annuler le scan en cours (l'index précédent est gardé)",
            ),
        ],
    ),
    (
        "Treemap",
        &[
            ("clic", "entrer dans le dossier (clic droit : remonter)"),
            (
                "←→↑↓",
                "bloc suivant ou précédent, du plus gros au plus petit",
            ),
            ("m", "couleur : par risque, par contenu ou par ancienneté"),
            ("t", "Explorateur : afficher ou masquer la bande de treemap"),
        ],
    ),
    (
        "Doublons",
        &[
            ("Entrée", "lancer la recherche ; sur un groupe : déplier"),
            (
                "Entrée",
                "sur une copie (ou double-clic) : la garder (★) à la place",
            ),
            ("Espace", "une copie, ou toutes celles du groupe, au panier"),
            (
                "A",
                "toutes les copies de tous les groupes au panier (★ gardés), puis p et Libérer",
            ),
            (
                "o",
                "sur un groupe : ouvrir toutes ses copies pour les comparer ; sur une copie : celle-là",
            ),
            (
                "O",
                "montrer la copie (ou l'exemplaire gardé) dans son dossier",
            ),
            ("Échap", "annuler la recherche en cours"),
            (
                "i",
                "images similaires : la même photo redimensionnée, recompressée ou convertie (à vérifier, o pour les regarder)",
            ),
            (
                "Espace",
                "dossiers presque identiques : déplier la paire (→), puis Espace sur le dossier à retirer",
            ),
            (
                "d",
                "sur une paire : la liste complète de ce que perdrait le dossier",
            ),
            (
                "f",
                "petits fichiers en double (16 Ko à 1 Mo) : relit le dossier personnel, plusieurs minutes parfois ; pour la session seulement",
            ),
        ],
    ),
    (
        "Dev",
        &[
            (
                "Tab",
                "sous-onglet suivant : Outils installés, Projets, Inutilisés (puis onglet suivant)",
            ),
            (
                "→ Entrée",
                "déplier un projet (ses dossiers régénérables) ou un outil (ses versions)",
            ),
            (
                "Espace",
                "un dossier, ou tous ceux du projet, au panier ; dépôt pas encore poussé : seulement les dossiers ignorés par git",
            ),
            ("o / O", "ouvrir le projet ou le dossier / le montrer"),
            (
                "Inutilisés",
                "versions qu'aucun projet ne peut utiliser alors que l'outil est demandé ; jamais la version par défaut ni le système",
            ),
            (
                "x",
                "Inutilisés : lancer la commande officielle (nvm, sdkmanager…), sinon Espace : au panier",
            ),
            (
                "s",
                "trier : plus gros régénérable, ou projets inactifs (6 mois et plus) d'abord",
            ),
        ],
    ),
    (
        "Applis",
        &[
            (
                "9",
                "applications installées : paquets, jeux, installations à la main",
            ),
            ("Tab", "sous-onglet suivant : Paquets, Jeux, À la main"),
            (
                "→",
                "déplier l'appli sur ses traces (configuration, cache, données)",
            ),
            (
                "Espace",
                "trace : au panier ; appli à la main : dossier, lanceur et caches ● au panier (le reste se coche à part)",
            ),
            (
                "x",
                "désinstaller : commande officielle (confirmée, sudo dans le terminal), ou Steam, qui demande confirmation",
            ),
            (
                "t",
                "Paquets : tous ceux installés à la demande, ou seulement ceux du menu",
            ),
            ("O", "montrer le dossier de l'appli"),
            ("a", "relire les gestionnaires et les lanceurs"),
        ],
    ),
    (
        "Docker",
        &[
            (
                "Tab",
                "sous-onglet suivant : Images, Conteneurs, Volumes, Build cache",
            ),
            (
                "g",
                "Images : nombre de tags gardés (★) par dépôt, 1, 2, 3 ou 5 (pour cette session)",
            ),
            (
                "Espace",
                "sélectionner une ligne proposée (un dépôt : toutes ses images proposées) ; hors panier",
            ),
            (
                "x",
                "nettoyer la sélection par les commandes du moteur, après confirmation (volumes : deux fois)",
            ),
            (
                "a",
                "réinterroger docker (ou podman) ; jamais de fichiers de /var/lib/docker",
            ),
            (
                "m",
                "Docker et Podman installés ensemble : passer de l'un à l'autre (sélection vidée)",
            ),
            (
                "j",
                "Build cache : durée gardée (1, 7, 30, 90 jours) et place libérée",
            ),
        ],
    ),
    (
        "Gros fichiers et Caches",
        &[
            (
                "t f a",
                "gros fichiers : filtre type, taille, âge (ou clic sur [ ])",
            ),
            ("s", "gros fichiers : ordre (taille, âge, nom)"),
            (
                "",
                "gros fichiers : ceux de la corbeille n'y figurent pas (c pour la voir)",
            ),
            ("Espace", "caches : tous les dossiers du cache au panier"),
            ("x", "lancer la commande officielle (après confirmation)"),
        ],
    ),
    (
        "Commandes",
        &[
            (
                "C",
                "copier la commande de l'élément choisi (règle, Dev, Applis, sélection Docker, \
                 fenêtre de confirmation) : wl-copy, xclip ou xsel, sinon OSC 52 via le terminal",
            ),
            (
                "↻",
                "la commande qui recrée un dossier régénérable ou réinstalle une version : \
                 fiche Dev, compte rendu, Journal ; C la copie",
            ),
            (
                "Maj+glisser",
                "sélectionner du texte à l'écran pour le copier à la main",
            ),
        ],
    ),
    (
        "Panier",
        &[
            (
                "Espace",
                "ajouter ou retirer l'élément du panier (ou clic sur [ ])",
            ),
            (
                "p",
                "ouvrir le panier (ou clic sur « Panier » dans le titre)",
            ),
            ("Échap", "fermer le panier"),
            (
                "s",
                "dans le panier : simuler (mêmes vérifications, rien n'est touché)",
            ),
            (
                "Entrée",
                "dans le panier : exécuter (confirmation, « Annuler » choisi)",
            ),
            ("l", "après l'exécution : libérer l'espace maintenant"),
            (
                "c",
                "voir la corbeille, depuis tous les onglets (r restaurer, Suppr, v vider)",
            ),
        ],
    ),
    (
        "Journal · Évolution",
        &[
            (
                "Tab",
                "onglet Journal : Actions, puis Évolution (l'historique des scans)",
            ),
            ("←→", "Évolution : partition suivante ou précédente"),
            (
                "↑ ↓, molette",
                "choisir un scan ; la fiche le compare au précédent (ce qui a grossi, diminué)",
            ),
        ],
    ),
];

/// Les règles de sécurité rappelées dans l'aide.
const SECURITE_FR: &[&str] = &[
    "Rien n'est supprimé sans passer par le panier et une confirmation.",
    "Corbeille par défaut : tout est restaurable.",
    "Chaque élément est revérifié juste avant d'être traité.",
    "L'interface ne tourne jamais en root ; seul `sudo jdd scan --privileged`",
    "lit les zones réservées, et en lecture seule.",
];

/// Ce qu'il faut savoir pour bien lire les fiches (un paragraphe chacun).
const BON_A_SAVOIR_FR: &[&str] = &[
    "Date d'ouverture d'un fichier (« Ouvert ») : Linux la note au plus une fois \
     par jour sur la plupart des partitions (« à un jour près »), jamais sur une \
     partition montée en noatime (« inconnu »). Une sauvegarde, un antivirus ou \
     l'indexation du bureau qui lit un fichier compte aussi comme une ouverture. \
     jdd lui-même lit vos fichiers sans changer cette date.",
    "Couleurs : jdd choisit son thème d'après le fond du terminal (clair ou \
     sombre) ; les Réglages (,) le fixent, ou le passent sans couleur. La variable \
     NO_COLOR, si elle est posée, retire les couleurs en automatique. Sans \
     couleur, les risques se lisent à leurs symboles : ● régénérable, ▲ à vérifier, \
     ■ protégé.",
    "Être prévenu quand le disque se remplit : jdd schedule (dans un terminal) \
     vérifie l'espace libre toutes les heures et envoie une notification quand il \
     reste moins de 10 % et moins de 5 Go (seuil dans les Réglages) ; il scanne \
     aussi le disque chaque semaine, en priorité basse, jamais pendant que \
     l'interface est ouverte. jdd schedule --stop retire tout.",
    "Disques réseau et instantanés : le scan complet ne parcourt ni les partages \
     réseau (NFS, Samba, sshfs) ni les instantanés (snapper, Timeshift, btrfs, \
     ZFS), dont les données sont déjà comptées ailleurs. jdd scan <dossier> sur un \
     partage NFS coupé peut rester bloqué, même à la fermeture : remontez le \
     partage, ou scannez-le quand il répond.",
];

/// The shortcuts, by section: (section, [(key, description)]).
const RACCOURCIS_EN: Raccourcis = &[
    (
        "Navigation",
        &[
            ("1 … 9", "open a tab (or click the tab)"),
            ("?", "open this help"),
            (
                "M",
                "read the last message in full, if it is cut (\"… M read in full\", or click it)",
            ),
            ("Tab / Shift+Tab", "next / previous tab"),
            ("↑ ↓", "scroll one line (or mouse wheel)"),
            ("PgUp PgDn", "scroll one page"),
            ("Home End", "go to the top / bottom"),
            (
                "Shift+← →",
                "scroll cut names (or Shift+wheel, horizontal wheel); Shift+Home: back",
            ),
            (
                ",",
                "settings: kept from one session to the next (or click \"settings\")",
            ),
            ("q, Ctrl+C", "quit"),
            ("Ctrl+Z", "suspend (back to the shell; fg to return)"),
        ],
    ),
    (
        "Explorer",
        &[
            ("↑ ↓, wheel", "select a line (or click)"),
            ("Enter, →", "open the folder (or double-click)"),
            (
                "Backspace, ←",
                "go up (or right-click, or click the breadcrumb)",
            ),
            (
                "s",
                "change the sort: size, name, files, recent (or click the header)",
            ),
            ("d", "detailed / simple mode (or click [Details])"),
            (
                "o",
                "open with the default application (also: Large files, Duplicates)",
            ),
            ("O", "show in its folder, in the file manager"),
            (
                "e",
                "exclude the folder from the next scans, or stop excluding it (also: Treemap); \
                 an excluded folder is never read: \"⊘ excluded\", no size",
            ),
        ],
    ),
    (
        "Scan",
        &[
            ("r", "scan the disk (read-only)"),
            (
                "R",
                "Explorer, Treemap: rescan only the selected folder (or a file's folder); \
                 the index is updated without reading everything again, and on its own after the trash",
            ),
            (
                "g",
                "Explorer, Treemap: breakdown of the selected folder's space (caches, Dev, \
                 trash, app data, then videos, images, archives…); folders of 1 MB and more",
            ),
            (
                "Esc",
                "cancel the running scan (the previous index is kept)",
            ),
        ],
    ),
    (
        "Treemap",
        &[
            ("click", "enter the folder (right-click: go up)"),
            ("←→↑↓", "next or previous block, from largest to smallest"),
            ("m", "colour: by risk, by content or by age"),
            ("t", "Explorer: show or hide the treemap strip"),
        ],
    ),
    (
        "Duplicates",
        &[
            ("Enter", "start the search; on a group: expand"),
            ("Enter", "on a copy (or double-click): keep it (★) instead"),
            (
                "Space",
                "one copy, or all those of the group, to the basket",
            ),
            (
                "A",
                "every copy of every group to the basket (★ kept), then p and Free",
            ),
            (
                "o",
                "on a group: open all its copies to compare them; on a copy: that one",
            ),
            ("O", "show the copy (or the kept one) in its folder"),
            ("Esc", "cancel the running search"),
            (
                "i",
                "similar images: the same photo resized, recompressed or converted (to check, o to look at them)",
            ),
            (
                "Space",
                "nearly identical folders: expand the pair (→), then Space on the folder to remove",
            ),
            (
                "d",
                "on a pair: the full list of what the folder would lose",
            ),
            (
                "f",
                "small duplicate files (16 KB to 1 MB): reads the home folder again, sometimes several minutes; for this session only",
            ),
        ],
    ),
    (
        "Dev",
        &[
            (
                "Tab",
                "next sub-tab: Installed tools, Projects, Unused (then next tab)",
            ),
            (
                "→ Enter",
                "expand a project (its regenerable folders) or a tool (its versions)",
            ),
            (
                "Space",
                "a folder, or all those of the project, to the basket; repository not pushed yet: only the folders ignored by git",
            ),
            ("o / O", "open the project or the folder / show it"),
            (
                "Unused",
                "versions no project can use while the tool is required; never the default version nor the system one",
            ),
            (
                "x",
                "Unused: run the official command (nvm, sdkmanager…), otherwise Space: to the basket",
            ),
            (
                "s",
                "sort: largest regenerable, or inactive projects (6 months and more) first",
            ),
        ],
    ),
    (
        "Apps",
        &[
            (
                "9",
                "installed applications: packages, games, manual installs",
            ),
            ("Tab", "next sub-tab: Packages, Games, Manual"),
            (
                "→",
                "expand the app into its traces (configuration, cache, data)",
            ),
            (
                "Space",
                "trace: to the basket; manual app: folder, launcher and ● caches to the basket (the rest is ticked separately)",
            ),
            (
                "x",
                "uninstall: official command (confirmed, sudo in the terminal), or Steam, which asks for confirmation",
            ),
            (
                "t",
                "Packages: all those installed on request, or only those in the menu",
            ),
            ("O", "show the app's folder"),
            ("a", "read the package managers and launchers again"),
        ],
    ),
    (
        "Docker",
        &[
            (
                "Tab",
                "next sub-tab: Images, Containers, Volumes, Build cache",
            ),
            (
                "g",
                "Images: number of tags kept (★) per repository, 1, 2, 3 or 5 (for this session)",
            ),
            (
                "Space",
                "select a proposed line (a repository: all its proposed images); not through the basket",
            ),
            (
                "x",
                "clean up the selection with the engine's commands, after confirmation (volumes: twice)",
            ),
            (
                "a",
                "ask docker (or podman) again; never any file of /var/lib/docker",
            ),
            (
                "m",
                "Docker and Podman installed together: switch from one to the other (selection cleared)",
            ),
            (
                "j",
                "Build cache: time kept (1, 7, 30, 90 days) and space freed",
            ),
        ],
    ),
    (
        "Large files and Caches",
        &[
            (
                "t f a",
                "large files: filter type, size, age (or click [ ])",
            ),
            ("s", "large files: order (size, age, name)"),
            (
                "",
                "large files: those in the trash are not listed (c to see it)",
            ),
            ("Space", "caches: every folder of the cache to the basket"),
            ("x", "run the official command (after confirmation)"),
        ],
    ),
    (
        "Commands",
        &[
            (
                "C",
                "copy the selected item's command (rule, Dev, Apps, Docker selection, \
                 confirmation window): wl-copy, xclip or xsel, otherwise OSC 52 through the terminal",
            ),
            (
                "↻",
                "the command that recreates a regenerable folder or reinstalls a version: \
                 Dev card, report, Log; C copies it",
            ),
            ("Shift+drag", "select text on screen to copy it by hand"),
        ],
    ),
    (
        "Basket",
        &[
            (
                "Space",
                "add the item to the basket or remove it (or click [ ])",
            ),
            ("p", "open the basket (or click \"Basket\" in the title)"),
            ("Esc", "close the basket"),
            (
                "s",
                "in the basket: simulate (same checks, nothing is touched)",
            ),
            (
                "Enter",
                "in the basket: run (confirmation, \"Cancel\" selected)",
            ),
            ("l", "after running: free the space now"),
            (
                "c",
                "see the trash, from every tab (r restore, Del, v empty)",
            ),
        ],
    ),
    (
        "Log · History",
        &[
            (
                "Tab",
                "Log tab: Actions, then History (the history of scans)",
            ),
            ("←→", "History: next or previous partition"),
            (
                "↑ ↓, wheel",
                "select a scan; the card compares it with the previous one (what grew, shrank)",
            ),
        ],
    ),
];

/// The safety rules recalled in the help.
const SECURITE_EN: &[&str] = &[
    "Nothing is deleted without going through the basket and a confirmation.",
    "Trash by default: everything can be restored.",
    "Each item is checked again just before it is handled.",
    "The interface never runs as root; only `sudo jdd scan --privileged`",
    "reads the reserved areas, and read-only.",
];

/// What to know to read the cards well (one paragraph each).
const BON_A_SAVOIR_EN: &[&str] = &[
    "Date a file was opened (\"Opened\"): Linux records it at most once a day \
     on most partitions (\"within a day\"), never on a partition mounted with \
     noatime (\"unknown\"). A backup, an antivirus or desktop indexing that \
     reads a file also counts as an opening. jdd itself reads your files \
     without changing this date.",
    "Colours: jdd picks its theme from the terminal background (light or dark); \
     the Settings (,) fix it, or turn colours off. The NO_COLOR variable, if \
     set, removes colours in automatic mode. Without colour, risks are read \
     from their symbols: ● regenerable, ▲ to check, ■ protected.",
    "Be warned when the disk fills up: jdd schedule (in a terminal) checks free \
     space every hour and sends a notification when less than 10% and less than \
     5 GB are free (threshold in the Settings); it also scans the disk every \
     week, at low priority, never while the interface is open. jdd schedule \
     --stop removes it all.",
    "Network disks and snapshots: the full scan reads neither network shares \
     (NFS, Samba, sshfs) nor snapshots (snapper, Timeshift, btrfs, ZFS), whose \
     data is already counted elsewhere. jdd scan <folder> on a cut NFS share may \
     hang, even when quitting: mount the share again, or scan it when it answers.",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Une touche telle qu'elle s'écrit en français : seuls les noms qui
    /// changent avec la langue diffèrent.
    fn en_francais(touche: &str) -> String {
        [
            ("Shift", "Maj"),
            ("Enter", "Entrée"),
            ("Esc", "Échap"),
            ("Space", "Espace"),
            ("Backspace", "Retour"),
            ("Home End", "Début Fin"),
            ("wheel", "molette"),
            ("click", "clic"),
            ("drag", "glisser"),
            ("Unused", "Inutilisés"),
        ]
        .iter()
        .fold(touche.to_string(), |t, (en, fr)| t.replace(en, fr))
    }

    #[test]
    fn les_deux_aides_ont_les_memes_sections_et_les_memes_touches() {
        let fr = Francais.raccourcis();
        let en = Anglais.raccourcis();
        assert_eq!(fr.len(), en.len(), "nombre de sections");
        for ((section_fr, touches_fr), (section_en, touches_en)) in fr.iter().zip(en) {
            let fr: Vec<&str> = touches_fr.iter().map(|(t, _)| *t).collect();
            let en: Vec<String> = touches_en.iter().map(|(t, _)| en_francais(t)).collect();
            assert_eq!(fr, en, "touches de \"{section_fr}\" / \"{section_en}\"");
        }
        assert_eq!(Francais.securite().len(), Anglais.securite().len());
        assert_eq!(Francais.bon_a_savoir().len(), Anglais.bon_a_savoir().len());
    }

    #[test]
    fn le_mot_d_un_risque_tient_en_sept_colonnes() {
        use unicode_width::UnicodeWidthStr;
        for risque in Risque::TOUS {
            for mot in [Francais.risque(risque), Anglais.risque(risque)] {
                assert!(mot.width() <= 7, "\"{mot}\" trop long");
            }
        }
    }
}

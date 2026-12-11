//! Contenu de l'onglet Aide : raccourcis, légende des risques, règles de sécurité.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::theme::Palette;
use crate::risque::Risque;

/// Les raccourcis, groupés par section : (section, [(touche, description)]).
const RACCOURCIS: &[(&str, &[(&str, &str)])] = &[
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
const SECURITE: &[&str] = &[
    "Rien n'est supprimé sans passer par le panier et une confirmation.",
    "Corbeille par défaut : tout est restaurable.",
    "Chaque élément est revérifié juste avant d'être traité.",
    "L'interface ne tourne jamais en root ; seul `sudo jdd scan --privileged`",
    "lit les zones réservées, et en lecture seule.",
];

/// Ce qu'il faut savoir pour bien lire les fiches (un paragraphe chacun).
const BON_A_SAVOIR: &[&str] = &[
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
];

/// Construit les lignes de l'aide.
///
/// `Line<'static>` : les textes viennent de constantes du programme, ils vivent
/// donc aussi longtemps que lui.
/// `largeur` : la place disponible ; une description trop longue continue
/// sur les lignes suivantes, alignée sous son début.
pub fn lignes(palette: Palette, largeur: usize) -> Vec<Line<'static>> {
    let titre = Style::new().add_modifier(Modifier::BOLD);
    let mut lignes = Vec::new();

    for (section, raccourcis) in RACCOURCIS {
        lignes.push(Line::from(Span::styled(*section, titre)));
        for (touche, description) in *raccourcis {
            let morceaux = couper(description, largeur.saturating_sub(RETRAIT));
            for (i, morceau) in morceaux.into_iter().enumerate() {
                // `{:<16}` : aligne la touche à gauche sur 16 colonnes.
                let touche = if i == 0 { *touche } else { "" };
                lignes.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(format!("{touche:<16}"), palette.touche()),
                    Span::raw(morceau),
                ]));
            }
        }
        lignes.push(Line::default());
    }

    lignes.push(Line::from(Span::styled("Légende des risques", titre)));
    for risque in Risque::TOUS {
        let retrait = 2 + 2 + 10;
        let morceaux = couper(risque.explication(), largeur.saturating_sub(retrait));
        for (i, morceau) in morceaux.into_iter().enumerate() {
            let mut spans = vec![Span::raw("  ")];
            if i == 0 {
                spans.push(palette.span_risque(risque));
                spans.push(Span::raw(" ".repeat(10 - risque.libelle().chars().count())));
            } else {
                spans.push(Span::raw(" ".repeat(retrait - 2)));
            }
            spans.push(Span::raw(morceau));
            lignes.push(Line::from(spans));
        }
    }
    lignes.push(Line::default());

    lignes.push(Line::from(Span::styled("Sécurité", titre)));
    for regle in SECURITE {
        for morceau in couper(regle, largeur.saturating_sub(2)) {
            lignes.push(Line::from(format!("  {morceau}")));
        }
    }
    lignes.push(Line::default());

    lignes.push(Line::from(Span::styled("Bon à savoir", titre)));
    for paragraphe in BON_A_SAVOIR {
        for morceau in couper(paragraphe, largeur.saturating_sub(2)) {
            lignes.push(Line::from(format!("  {morceau}")));
        }
    }

    lignes
}

/// Colonnes avant une description : 2 de marge, 16 pour la touche.
const RETRAIT: usize = 18;

/// Coupe un texte en lignes de `largeur` colonnes au plus, entre les mots
/// (un mot plus long que la ligne reste entier).
fn couper(texte: &str, largeur: usize) -> Vec<String> {
    let largeur = largeur.max(10);
    let mut lignes = Vec::new();
    let mut ligne = String::new();
    for mot in texte.split_whitespace() {
        if !ligne.is_empty() && ligne.width() + 1 + mot.width() > largeur {
            lignes.push(std::mem::take(&mut ligne));
        }
        if !ligne.is_empty() {
            ligne.push(' ');
        }
        ligne.push_str(mot);
    }
    lignes.push(ligne);
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le texte brut de toutes les lignes, pour chercher dedans.
    fn texte() -> String {
        lignes(Palette::COULEURS_256, 500)
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn l_aide_contient_la_legende_des_trois_risques() {
        let texte = texte();

        for risque in Risque::TOUS {
            let attendu = format!("{} {}", risque.symbole(), risque.libelle());
            assert!(texte.contains(&attendu), "« {attendu} » absent de l'aide");
        }
    }

    #[test]
    fn une_description_trop_longue_continue_sous_son_debut() {
        let lignes: Vec<String> = lignes(Palette::COULEURS_256, 60)
            .iter()
            .map(|l| l.to_string())
            .collect();
        assert!(lignes.iter().all(|l| l.width() <= 60), "{lignes:#?}");
        // La ligne de `e` continue : la suite commence à la colonne 18.
        let i = lignes.iter().position(|l| l.starts_with("  e ")).unwrap();
        assert!(
            lignes[i + 1].starts_with(&" ".repeat(RETRAIT)),
            "{lignes:#?}"
        );
        assert!(lignes[i + 1].trim_start().len() > 1);
    }

    #[test]
    fn couper_garde_les_mots_entiers() {
        assert_eq!(
            couper("un deux trois quatre", 10),
            ["un deux", "trois", "quatre"]
        );
    }

    #[test]
    fn l_aide_explique_la_date_d_ouverture() {
        let texte = texte();
        assert!(texte.contains("noatime"), "{texte}");
        assert!(texte.contains("antivirus"), "{texte}");
    }

    #[test]
    fn l_aide_explique_les_couleurs_et_no_color() {
        let texte = texte();
        assert!(texte.contains("NO_COLOR"), "{texte}");
        assert!(texte.contains("sans couleur"), "{texte}");
    }

    #[test]
    fn l_aide_rappelle_comment_quitter() {
        assert!(texte().contains("quitter"));
    }

    #[test]
    fn l_aide_rappelle_la_regle_du_panier() {
        assert!(texte().contains("Rien n'est supprimé sans passer par le panier"));
    }
}

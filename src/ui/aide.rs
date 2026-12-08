//! Contenu de l'onglet Aide : raccourcis, légende des risques, règles de sécurité.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::theme::Palette;
use crate::risque::Risque;

/// Les raccourcis, groupés par section : (section, [(touche, description)]).
const RACCOURCIS: &[(&str, &[(&str, &str)])] = &[
    (
        "Navigation",
        &[
            ("1 … 8", "ouvrir un onglet (ou clic sur l'onglet)"),
            ("?", "ouvrir cette aide"),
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
            ("c", "couleur : par risque ou par ancienneté"),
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
                "Espace",
                "dossiers presque identiques : déplier la paire (→), puis Espace sur le dossier à retirer",
            ),
            (
                "d",
                "sur une paire : la liste complète de ce que perdrait le dossier",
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
                "un dossier, ou tous ceux du projet, au panier (jamais si le travail git n'est pas poussé)",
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
            ("Espace", "caches : tous les dossiers du cache au panier"),
            ("x", "lancer la commande officielle (après confirmation)"),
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
                "Entrée",
                "dans le panier : exécuter (confirmation, « Annuler » choisi)",
            ),
            ("l", "après l'exécution : libérer l'espace maintenant"),
            (
                "c",
                "onglet Journal : voir la corbeille (r restaurer, Suppr, v vider)",
            ),
        ],
    ),
    ("Affichage (à venir)", &[("/", "filtrer")]),
];

/// Les règles de sécurité rappelées dans l'aide.
const SECURITE: &[&str] = &[
    "Rien n'est supprimé sans passer par le panier et une confirmation.",
    "Corbeille par défaut : tout est restaurable.",
    "Chaque élément est revérifié juste avant d'être traité.",
    "L'interface ne tourne jamais en root ; seul `sudo jdd scan --privileged`",
    "lit les zones réservées, et en lecture seule.",
];

/// Construit les lignes de l'aide.
///
/// `Line<'static>` : les textes viennent de constantes du programme, ils vivent
/// donc aussi longtemps que lui.
pub fn lignes(palette: Palette) -> Vec<Line<'static>> {
    let titre = Style::new().add_modifier(Modifier::BOLD);
    let mut lignes = Vec::new();

    for (section, raccourcis) in RACCOURCIS {
        lignes.push(Line::from(Span::styled(*section, titre)));
        for (touche, description) in *raccourcis {
            lignes.push(Line::from(vec![
                Span::raw("  "),
                // `{:<16}` : aligne la touche à gauche sur 16 colonnes.
                Span::styled(format!("{touche:<16}"), palette.touche()),
                Span::raw(*description),
            ]));
        }
        lignes.push(Line::default());
    }

    lignes.push(Line::from(Span::styled("Légende des risques", titre)));
    for risque in Risque::TOUS {
        lignes.push(Line::from(vec![
            Span::raw("  "),
            palette.span_risque(risque),
            Span::raw(" ".repeat(10 - risque.libelle().chars().count())),
            Span::raw(risque.explication()),
        ]));
    }
    lignes.push(Line::default());

    lignes.push(Line::from(Span::styled("Sécurité", titre)));
    for regle in SECURITE {
        lignes.push(Line::from(format!("  {regle}")));
    }

    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le texte brut de toutes les lignes, pour chercher dedans.
    fn texte() -> String {
        lignes(Palette::Couleurs256)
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
    fn l_aide_rappelle_comment_quitter() {
        assert!(texte().contains("quitter"));
    }

    #[test]
    fn l_aide_rappelle_la_regle_du_panier() {
        assert!(texte().contains("Rien n'est supprimé sans passer par le panier"));
    }
}

//! Dessin de l'écran à partir de l'état de l'application.
//!
//! En plus de dessiner, la vue enregistre les zones cliquables (`Zones`) et la
//! limite de défilement dans l'`App` : ce sont des informations qui dépendent
//! de la taille de l'écran, connue seulement au moment du dessin.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::aide;
use super::app::App;
use super::onglet::Onglet;
use super::zones::{Action, Cible, Zones};

/// Dessine tout l'écran : titre, onglets, contenu, barre du bas.
pub fn dessiner(frame: &mut Frame, app: &mut App) {
    // On découpe l'écran en quatre bandes horizontales.
    let [titre, onglets, contenu, bas] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let mut zones = Zones::default();

    dessiner_titre(frame, titre);
    dessiner_onglets(frame, onglets, app, &mut zones);
    zones.ajouter(contenu, Cible::Contenu);
    dessiner_contenu(frame, contenu, app);
    dessiner_bas(frame, bas, app, &mut zones);

    app.zones = zones;
}

/// Dessine une ligne faite de morceaux, dont certains sont cliquables.
///
/// Chaque morceau est un `Span` (texte + style) accompagné d'une cible
/// facultative. On avance de gauche à droite en mesurant la largeur de chaque
/// morceau, ce qui donne le rectangle exact de chaque élément cliquable.
fn ligne_cliquable(
    frame: &mut Frame,
    zone: Rect,
    morceaux: Vec<(Span<'static>, Option<Cible>)>,
    zones: &mut Zones,
) {
    let mut x = zone.x;
    let mut spans = Vec::with_capacity(morceaux.len());

    for (span, cible) in morceaux {
        // `u16::try_from` : conversion qui peut échouer (texte gigantesque) ;
        // on se rabat alors sur la largeur maximale.
        let largeur = u16::try_from(span.width()).unwrap_or(u16::MAX);
        if let Some(cible) = cible {
            // On ne garde que la partie visible à l'écran.
            let visible = largeur.min(zone.right().saturating_sub(x));
            zones.ajouter(Rect::new(x, zone.y, visible, 1), cible);
        }
        x = x.saturating_add(largeur);
        spans.push(span);
    }

    frame.render_widget(Line::from(spans), zone);
}

fn dessiner_titre(frame: &mut Frame, zone: Rect) {
    let titre = Line::from(vec![
        Span::styled(" J Disk Doctor ", Style::new().bold()),
        Span::styled("· aucun scan pour l'instant", Style::new().dim()),
    ]);
    frame.render_widget(titre, zone);
}

fn dessiner_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    // `map` transforme chaque onglet en un morceau de ligne cliquable ;
    // `collect` rassemble le tout dans un `Vec`.
    let morceaux = Onglet::TOUS
        .iter()
        .map(|&onglet| {
            let cible = Cible::Onglet(onglet);
            let style = if onglet == app.onglet_actif {
                app.palette.onglet_actif()
            } else if app.survol == Some(cible) {
                app.palette.survol()
            } else {
                Style::new()
            };
            // Une espace de chaque côté du libellé : les 9 onglets tiennent en
            // 98 colonnes, la largeur de référence des maquettes étant 100.
            let libelle = format!(" {} {} ", onglet.touche(), onglet.titre());
            (Span::styled(libelle, style), Some(cible))
        })
        .collect();

    ligne_cliquable(frame, zone, morceaux, zones);
}

fn dessiner_contenu(frame: &mut Frame, zone: Rect, app: &mut App) {
    let actif = app.onglet_actif;
    let cadre = Block::bordered().title(format!(" {} ", actif.titre()));

    let lignes = match actif {
        Onglet::Aide => aide::lignes(app.palette),
        _ => vec![Line::from(format!("Onglet « {} » : à venir.", actif.titre())).centered()],
    };

    // Limite de défilement : nombre de lignes moins la hauteur visible
    // (la hauteur du cadre moins ses deux bordures).
    let hauteur_visible = zone.height.saturating_sub(2);
    let nb_lignes = u16::try_from(lignes.len()).unwrap_or(u16::MAX);
    app.defilement_max = nb_lignes.saturating_sub(hauteur_visible);
    app.defilement = app.defilement.min(app.defilement_max);

    let cadre = if app.defilement_max > 0 {
        cadre.title_bottom(
            Line::from(format!(
                " ↑↓ molette · {}/{} ",
                app.defilement, app.defilement_max
            ))
            .alignment(Alignment::Right),
        )
    } else {
        cadre
    };

    let texte = Paragraph::new(lignes)
        .block(cadre)
        .scroll((app.defilement, 0));
    frame.render_widget(texte, zone);
}

fn dessiner_bas(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let palette = app.palette;
    let mut morceaux: Vec<(Span<'static>, Option<Cible>)> = vec![(Span::raw(" "), None)];

    // Chaque action : (touche, description, action déclenchée par un clic).
    let actions = [
        ("Tab", "onglet suivant", Action::OngletSuivant),
        ("?", "aide", Action::Aide),
        ("q", "quitter", Action::Quitter),
    ];
    for (i, (touche, description, action)) in actions.into_iter().enumerate() {
        if i > 0 {
            morceaux.push((Span::styled(" · ", Style::new().dim()), None));
        }
        let cible = Cible::Action(action);
        let style_texte = if app.survol == Some(cible) {
            palette.survol()
        } else {
            Style::new()
        };
        morceaux.push((Span::styled(touche, palette.touche()), Some(cible)));
        morceaux.push((
            Span::styled(format!(" {description}"), style_texte),
            Some(cible),
        ));
    }
    morceaux.push((Span::styled(" · 1…8 onglets", Style::new().dim()), None));

    ligne_cliquable(frame, zone, morceaux, zones);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

    /// Dessine l'application dans un faux terminal et renvoie le texte affiché.
    fn rendu_texte(app: &mut App, largeur: u16, hauteur: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(largeur, hauteur)).unwrap();
        terminal.draw(|frame| dessiner(frame, app)).unwrap();

        let buffer = terminal.backend().buffer();
        // On reconstruit les lignes du faux écran, cellule par cellule.
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn clic_sur(app: &mut App, rect: Rect) {
        app.gerer_souris(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + rect.width / 2,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        });
    }

    #[test]
    fn l_ecran_affiche_le_nom_de_l_application() {
        let texte = rendu_texte(&mut App::default(), 100, 20);

        assert!(
            texte.contains("J Disk Doctor"),
            "écran obtenu :\n{texte}"
        );
    }

    #[test]
    fn la_barre_affiche_tous_les_onglets_en_100_colonnes() {
        let texte = rendu_texte(&mut App::default(), 100, 20);

        for onglet in Onglet::TOUS {
            assert!(
                texte.contains(onglet.titre()),
                "l'onglet {:?} manque dans :\n{texte}",
                onglet.titre()
            );
        }
    }

    #[test]
    fn le_contenu_suit_l_onglet_actif() {
        // Préparer
        let mut app = App {
            onglet_actif: Onglet::Docker,
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&mut app, 100, 20);

        // Vérifier
        assert!(
            texte.contains("Onglet « Docker »"),
            "écran obtenu :\n{texte}"
        );
    }

    #[test]
    fn chaque_onglet_dessine_est_cliquable() {
        let mut app = App::default();
        rendu_texte(&mut app, 100, 20);

        for onglet in Onglet::TOUS {
            assert!(
                app.zones.rect_de(Cible::Onglet(onglet)).is_some(),
                "pas de zone cliquable pour {onglet:?}"
            );
        }
    }

    #[test]
    fn cliquer_sur_un_onglet_dessine_l_ouvre_reellement() {
        // Préparer : dessiner, puis retrouver où est l'onglet Doublons
        let mut app = App::default();
        rendu_texte(&mut app, 100, 20);
        let rect = app
            .zones
            .rect_de(Cible::Onglet(Onglet::Doublons))
            .expect("onglet Doublons à l'écran");

        // Agir
        clic_sur(&mut app, rect);
        let texte = rendu_texte(&mut app, 100, 20);

        // Vérifier
        assert_eq!(app.onglet_actif, Onglet::Doublons);
        assert!(texte.contains("Onglet « Doublons »"));
    }

    #[test]
    fn la_zone_cliquable_d_un_onglet_couvre_exactement_son_libelle() {
        let mut app = App::default();
        let texte = rendu_texte(&mut app, 100, 20);
        let rect = app.zones.rect_de(Cible::Onglet(Onglet::Caches)).unwrap();

        // Le texte affiché à l'emplacement de la zone est bien « 4 Caches ».
        let ligne: Vec<char> = texte
            .lines()
            .nth(usize::from(rect.y))
            .unwrap()
            .chars()
            .collect();
        let debut = usize::from(rect.x);
        let fin = debut + usize::from(rect.width);
        let sous_la_zone: String = ligne[debut..fin].iter().collect();
        assert_eq!(sous_la_zone, " 4 Caches ");
    }

    #[test]
    fn cliquer_sur_quitter_dans_la_barre_du_bas_ferme_l_application() {
        let mut app = App::default();
        rendu_texte(&mut app, 100, 20);
        let rect = app
            .zones
            .rect_de(Cible::Action(Action::Quitter))
            .expect("action quitter à l'écran");

        clic_sur(&mut app, rect);

        assert!(app.doit_quitter);
    }

    #[test]
    fn l_aide_affiche_les_symboles_de_risque() {
        let mut app = App {
            onglet_actif: Onglet::Aide,
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 100, 40);

        assert!(texte.contains("● régén."), "écran obtenu :\n{texte}");
        assert!(texte.contains("▲ vérif."));
        assert!(texte.contains("■ protégé"));
    }

    #[test]
    fn l_aide_devient_defilable_quand_l_ecran_est_trop_petit() {
        // Préparer : un écran de 12 lignes, trop petit pour toute l'aide
        let mut app = App {
            onglet_actif: Onglet::Aide,
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&mut app, 100, 12);

        // Vérifier
        assert!(app.defilement_max > 0, "l'aide devrait dépasser l'écran");
        assert!(texte.contains("molette"), "indicateur de défilement absent");
    }

    #[test]
    fn un_defilement_trop_grand_est_ramene_a_la_limite_au_dessin() {
        // Cas d'une fenêtre agrandie : la limite diminue, la position doit suivre.
        let mut app = App {
            onglet_actif: Onglet::Aide,
            defilement: 500,
            ..App::default()
        };

        rendu_texte(&mut app, 100, 12);

        assert_eq!(app.defilement, app.defilement_max);
    }
}

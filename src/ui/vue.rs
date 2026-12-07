//! Dessin de l'écran à partir de l'état de l'application.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph, Tabs};

use super::app::App;
use super::onglet::Onglet;

/// Dessine tout l'écran : titre, onglets, contenu, barre du bas.
pub fn dessiner(frame: &mut Frame, app: &App) {
    // On découpe l'écran en quatre bandes horizontales.
    let [titre, onglets, contenu, bas] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    dessiner_titre(frame, titre);
    dessiner_onglets(frame, onglets, app.onglet_actif);
    dessiner_contenu(frame, contenu, app.onglet_actif);
    dessiner_bas(frame, bas);
}

fn dessiner_titre(frame: &mut Frame, zone: Rect) {
    let titre = Line::from(vec![
        " J Disk Doctor ".bold(),
        "· aucun scan pour l'instant".dim(),
    ]);
    frame.render_widget(titre, zone);
}

fn dessiner_onglets(frame: &mut Frame, zone: Rect, actif: Onglet) {
    // `map` transforme chaque onglet en son libellé ; `collect` rassemble le tout.
    let libelles: Vec<String> = Onglet::TOUS
        .iter()
        .map(|o| format!("{} {}", o.touche(), o.titre()))
        .collect();

    let onglets = Tabs::new(libelles)
        .select(actif.position())
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD))
        // Une espace de chaque côté du libellé, sans séparateur : les 9 onglets
        // tiennent en 98 colonnes, la largeur de référence des maquettes étant 100.
        .padding(" ", " ")
        .divider("");
    frame.render_widget(onglets, zone);
}

fn dessiner_contenu(frame: &mut Frame, zone: Rect, actif: Onglet) {
    let cadre = Block::bordered().title(format!(" {} ", actif.titre()));
    let texte = Paragraph::new(format!("Onglet « {} » : à venir.", actif.titre()))
        .alignment(Alignment::Center)
        .block(cadre);
    frame.render_widget(texte, zone);
}

fn dessiner_bas(frame: &mut Frame, zone: Rect) {
    let aide = Line::from(" Tab onglet suivant · 1…8 onglets · ? aide · q quitter").dim();
    frame.render_widget(aide, zone);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    /// Dessine l'application dans un faux terminal et renvoie le texte affiché.
    fn rendu_texte(app: &App, largeur: u16, hauteur: u16) -> String {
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

    #[test]
    fn l_ecran_affiche_le_nom_de_l_application() {
        let texte = rendu_texte(&App::default(), 100, 20);

        assert!(
            texte.contains("J Disk Doctor"),
            "écran obtenu :\n{texte}"
        );
    }

    #[test]
    fn la_barre_affiche_tous_les_onglets_en_100_colonnes() {
        let texte = rendu_texte(&App::default(), 100, 20);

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
        let app = App {
            onglet_actif: Onglet::Docker,
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&app, 100, 20);

        // Vérifier
        assert!(
            texte.contains("Onglet « Docker »"),
            "écran obtenu :\n{texte}"
        );
    }
}

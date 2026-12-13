//! Le défilement vertical du texte des fenêtres (comptes rendus,
//! confirmations, liste de ce que perdrait un dossier) : quand le texte est
//! plus haut que la fenêtre, ↑↓, Page↑↓, Début, Fin et la molette le font
//! défiler, et une ligne en bas dit ce qui reste à lire.
//!
//! Comme pour [`super::colonne`], la fenêtre note pendant son dessin de
//! combien on peut défiler (et la hauteur d'une page) ; l'application lit
//! cette mesure après le dessin pour ne jamais aller au-delà de la fin.

use std::cell::Cell;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};

/// Ce que la fenêtre dessinée permet : la première ligne la plus basse
/// qu'on puisse montrer (`maximum`, 0 si tout tient) et la hauteur visible.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mesure {
    pub maximum: usize,
    pub page: usize,
}

thread_local! {
    static MESURE: Cell<Mesure> = const { Cell::new(Mesure { maximum: 0, page: 0 }) };
}

/// Au début du dessin d'un écran : on oublie la mesure du précédent.
pub fn nouvel_ecran() {
    MESURE.with(|m| m.set(Mesure::default()));
}

/// La mesure notée depuis [`nouvel_ecran`].
pub fn mesure() -> Mesure {
    MESURE.with(Cell::get)
}

/// Note ce que permet la fenêtre : `total` lignes, dont `visible` à l'écran.
pub fn noter(total: usize, visible: usize) {
    MESURE.with(|m| {
        m.set(Mesure {
            maximum: total.saturating_sub(visible),
            page: visible.max(1),
        });
    });
}

/// La première ligne à montrer : celle demandée, sans dépasser la fin.
pub fn debut(demande: usize, total: usize, visible: usize) -> usize {
    demande.min(total.saturating_sub(visible))
}

/// Dessine des lignes (repliées à la largeur de `zone`) à partir de la
/// ligne `demande`. Si elles ne tiennent pas, la dernière ligne de la zone
/// dit combien il en reste au-dessus et en dessous.
pub fn texte(frame: &mut Frame, zone: Rect, lignes: Vec<Line<'_>>, demande: usize) {
    // La marge d'une colonne vient de la zone, plus de l'espace de tête des
    // lignes : une ligne repliée la garde aussi (AUDIT C-6).
    let zone = Rect {
        x: zone.x + 1,
        width: zone.width.saturating_sub(2),
        ..zone
    };
    let lignes: Vec<Line<'_>> = lignes.into_iter().map(sans_espace_de_tete).collect();
    let paragraphe = Paragraph::new(lignes).wrap(Wrap { trim: false });
    let total = paragraphe.line_count(zone.width);
    let hauteur = usize::from(zone.height);
    // Trop petit pour une ligne de texte et l'indication : le texte seul.
    if total <= hauteur || hauteur < 2 {
        noter(total, hauteur);
        let debut = debut(demande, total, hauteur);
        frame.render_widget(paragraphe.scroll((vers_u16(debut), 0)), zone);
        return;
    }
    let visible = hauteur - 1;
    noter(total, visible);
    let debut = debut(demande, total, visible);
    let corps = Rect {
        height: zone.height - 1,
        ..zone
    };
    frame.render_widget(paragraphe.scroll((vers_u16(debut), 0)), corps);
    let bas = Rect {
        y: zone.y + zone.height - 1,
        height: 1,
        ..zone
    };
    frame.render_widget(
        Line::from(indication(debut, total - debut - visible)).style(Style::new().dim()),
        bas,
    );
}

/// La ligne sans la première espace de son premier morceau, s'il en a une.
fn sans_espace_de_tete(mut ligne: Line<'_>) -> Line<'_> {
    if let Some(premier) = ligne.spans.first_mut()
        && premier.content.starts_with(' ')
    {
        // `Cow` : le texte est emprunté ou possédé ; `to_mut` le copie
        // seulement s'il était emprunté.
        premier.content.to_mut().remove(0);
    }
    ligne
}

/// « ▴ 3 lignes au-dessus · ▾ 12 lignes de plus · ↑↓ ou molette ».
pub fn indication(au_dessus: usize, en_dessous: usize) -> String {
    let t = crate::textes::t();
    let mut morceaux = Vec::new();
    if au_dessus > 0 {
        morceaux.push(t.lignes_au_dessus(au_dessus));
    }
    if en_dessous > 0 {
        morceaux.push(t.lignes_de_plus(en_dessous));
    }
    morceaux.push(t.fleches_ou_molette().into());
    format!(" {}", morceaux.join(" · "))
}

/// `scroll` de Ratatui compte en `u16` ; un texte plus haut est ramené au
/// plus grand décalage possible.
fn vers_u16(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_ligne_repliee_garde_la_marge_de_la_premiere() {
        // AUDIT C-6 : Simulation, Compte rendu…
        use ratatui::{Terminal, backend::TestBackend};
        let mut terminal = Terminal::new(TestBackend::new(20, 4)).unwrap();

        terminal
            .draw(|frame| {
                texte(
                    frame,
                    frame.area(),
                    vec![Line::from(" un texte assez long pour se replier")],
                    0,
                );
            })
            .unwrap();

        let buffer = terminal.backend().buffer();
        let ligne = |y: u16| -> String { (0..20).map(|x| buffer[(x, y)].symbol()).collect() };
        assert!(ligne(0).starts_with(" un texte"), "{}", ligne(0));
        assert!(
            ligne(1).starts_with(" ") && !ligne(1).starts_with("  "),
            "{}",
            ligne(1)
        );
    }

    #[test]
    fn le_debut_ne_depasse_jamais_la_derniere_page() {
        // 20 lignes, 5 visibles : la dernière page commence à la ligne 15.
        assert_eq!(debut(0, 20, 5), 0);
        assert_eq!(debut(7, 20, 5), 7);
        assert_eq!(debut(99, 20, 5), 15);
        // Tout tient : on reste en haut.
        assert_eq!(debut(3, 4, 5), 0);
    }

    #[test]
    fn l_indication_dit_ce_qui_reste_a_lire() {
        assert_eq!(indication(0, 12), " ▾ 12 lignes de plus · ↑↓ ou molette");
        assert_eq!(
            indication(1, 1),
            " ▴ 1 ligne au-dessus · ▾ 1 ligne de plus · ↑↓ ou molette"
        );
        assert_eq!(indication(3, 0), " ▴ 3 lignes au-dessus · ↑↓ ou molette");
    }

    #[test]
    fn l_indication_de_defilement_est_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!(
            indication(1, 12),
            " ▴ 1 line above · ▾ 12 more lines · ↑↓ or wheel"
        );
        let _francais = crate::textes::pour_ce_test(crate::textes::Langue::Francais);
        assert_eq!(
            indication(3, 1),
            " ▴ 3 lignes au-dessus · ▾ 1 ligne de plus · ↑↓ ou molette"
        );
    }
}

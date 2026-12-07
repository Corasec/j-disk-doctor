//! Couleurs et styles de l'interface.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

use crate::risque::Risque;

/// Les couleurs que le terminal sait afficher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    /// 16 millions de couleurs (couleurs 24 bits) : teintes exactes.
    VraiesCouleurs,
    /// 256 couleurs : teintes approchées, compatibles avec presque tous les terminaux.
    Couleurs256,
}

impl Palette {
    /// Choisit la palette d'après la variable d'environnement `COLORTERM`.
    pub fn detecter() -> Self {
        // `.ok()` transforme le `Result` en `Option` (variable absente = `None`),
        // `.as_deref()` passe de `Option<String>` à `Option<&str>` pour le `match`.
        Self::depuis_colorterm(std::env::var("COLORTERM").ok().as_deref())
    }

    /// Logique de choix, séparée de la lecture de l'environnement pour être testable.
    pub fn depuis_colorterm(valeur: Option<&str>) -> Self {
        match valeur {
            Some("truecolor" | "24bit") => Palette::VraiesCouleurs,
            _ => Palette::Couleurs256,
        }
    }

    /// La couleur d'un niveau de risque : vert, orange, rouge.
    pub fn couleur_risque(self, risque: Risque) -> Color {
        match (self, risque) {
            (Palette::VraiesCouleurs, Risque::Regenerable) => Color::Rgb(102, 187, 106),
            (Palette::VraiesCouleurs, Risque::AVerifier) => Color::Rgb(255, 167, 38),
            (Palette::VraiesCouleurs, Risque::Protege) => Color::Rgb(239, 83, 80),
            (Palette::Couleurs256, Risque::Regenerable) => Color::Indexed(71),
            (Palette::Couleurs256, Risque::AVerifier) => Color::Indexed(214),
            (Palette::Couleurs256, Risque::Protege) => Color::Indexed(203),
        }
    }

    /// Fond d'un bloc de treemap sans risque connu. `fichier` : un fichier
    /// (ou les petits fichiers) plutôt qu'un dossier, un peu plus sombre.
    pub fn fond_neutre(self, fichier: bool) -> Color {
        match (self, fichier) {
            (Palette::VraiesCouleurs, false) => Color::Rgb(96, 104, 120),
            (Palette::VraiesCouleurs, true) => Color::Rgb(70, 74, 84),
            (Palette::Couleurs256, false) => Color::Indexed(60),
            (Palette::Couleurs256, true) => Color::Indexed(238),
        }
    }

    /// Fond d'un bloc selon l'ancienneté de son contenu le plus récent :
    /// bleu vif si récent, de plus en plus sombre en vieillissant.
    pub fn couleur_age(self, jours: Option<i64>) -> Color {
        // Paliers : 1 mois, 6 mois, 1 an, 2 ans ; inconnu = le plus sombre.
        let palier = match jours {
            Some(j) if j < 31 => 0,
            Some(j) if j < 183 => 1,
            Some(j) if j < 365 => 2,
            Some(j) if j < 730 => 3,
            _ => 4,
        };
        match self {
            Palette::VraiesCouleurs => [
                Color::Rgb(66, 135, 245),
                Color::Rgb(70, 110, 170),
                Color::Rgb(80, 90, 125),
                Color::Rgb(72, 72, 88),
                Color::Rgb(52, 52, 58),
            ][palier],
            Palette::Couleurs256 => [
                Color::Indexed(33),
                Color::Indexed(67),
                Color::Indexed(60),
                Color::Indexed(239),
                Color::Indexed(236),
            ][palier],
        }
    }

    /// La couleur d'accent : touches de raccourci, éléments survolés.
    pub fn accent(self) -> Color {
        match self {
            Palette::VraiesCouleurs => Color::Rgb(100, 181, 246),
            Palette::Couleurs256 => Color::Indexed(75),
        }
    }

    /// `● régén.`, `▲ vérif.` ou `■ protégé`, dans la couleur du niveau.
    pub fn span_risque(self, risque: Risque) -> Span<'static> {
        Span::styled(
            format!("{} {}", risque.symbole(), risque.libelle()),
            Style::new().fg(self.couleur_risque(risque)),
        )
    }

    /// Style de l'onglet actif.
    pub fn onglet_actif(self) -> Style {
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    }

    /// Style d'un élément cliquable survolé par la souris.
    pub fn survol(self) -> Style {
        Style::new()
            .fg(self.accent())
            .add_modifier(Modifier::UNDERLINED)
    }

    /// Style de la ligne sélectionnée dans un tableau.
    pub fn selection(self) -> Style {
        Style::new().add_modifier(Modifier::REVERSED)
    }

    /// Style d'une touche de raccourci dans la barre du bas.
    pub fn touche(self) -> Style {
        Style::new().fg(self.accent()).add_modifier(Modifier::BOLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorterm_truecolor_ou_24bit_active_les_vraies_couleurs() {
        assert_eq!(
            Palette::depuis_colorterm(Some("truecolor")),
            Palette::VraiesCouleurs
        );
        assert_eq!(
            Palette::depuis_colorterm(Some("24bit")),
            Palette::VraiesCouleurs
        );
    }

    #[test]
    fn sans_colorterm_on_se_replie_sur_256_couleurs() {
        assert_eq!(Palette::depuis_colorterm(None), Palette::Couleurs256);
        assert_eq!(Palette::depuis_colorterm(Some("")), Palette::Couleurs256);
    }

    #[test]
    fn les_trois_risques_ont_des_couleurs_differentes_dans_chaque_palette() {
        for palette in [Palette::VraiesCouleurs, Palette::Couleurs256] {
            let [a, b, c] = Risque::TOUS.map(|r| palette.couleur_risque(r));

            assert!(
                a != b && b != c && a != c,
                "{palette:?} : {a:?} {b:?} {c:?}"
            );
        }
    }

    #[test]
    fn le_libelle_de_risque_combine_symbole_et_mot() {
        let span = Palette::VraiesCouleurs.span_risque(Risque::AVerifier);

        assert_eq!(span.content, "▲ vérif.");
    }
}

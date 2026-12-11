//! Couleurs et styles de l'interface (E9-1, D-52 pour les thèmes).
//!
//! Le texte garde les couleurs du terminal (jdd n'impose ni fond ni couleur
//! de texte) : seules quelques couleurs sont choisies ici, l'accent et celles
//! des risques. Le thème sombre les veut claires, le thème clair foncées (le
//! contraste sur fond blanc) ; « sans couleur » n'en met aucune (convention
//! `NO_COLOR`) : les risques se lisent à leurs symboles ● ▲ ■ et à leurs mots.

use std::path::Path;
use std::time::{Duration, Instant};

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

use crate::preferences::ChoixTheme;
use crate::risque::Risque;

/// Les couleurs que le terminal sait afficher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profondeur {
    /// 16 millions de couleurs (couleurs 24 bits) : teintes exactes.
    VraiesCouleurs,
    /// 256 couleurs : teintes approchées, compatibles avec presque tous les terminaux.
    Couleurs256,
}

/// Le thème en vigueur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Pour un terminal à fond sombre (le plus courant).
    #[default]
    Sombre,
    /// Pour un terminal à fond clair.
    Clair,
    /// Aucune couleur : gras, souligné et vidéo inverse seulement.
    SansCouleur,
}

impl Theme {
    pub fn libelle(self) -> &'static str {
        match self {
            Theme::Sombre => "sombre",
            Theme::Clair => "clair",
            Theme::SansCouleur => "sans couleur",
        }
    }

    /// Le thème à appliquer : le choix de l'utilisateur, ou en automatique
    /// celui du terminal, sauf si `NO_COLOR` demande de se passer de couleurs.
    pub fn resoudre(choix: ChoixTheme, detecte: Theme, no_color: bool) -> Theme {
        match choix {
            ChoixTheme::Automatique if no_color => Theme::SansCouleur,
            ChoixTheme::Automatique => detecte,
            ChoixTheme::Sombre => Theme::Sombre,
            ChoixTheme::Clair => Theme::Clair,
            ChoixTheme::SansCouleur => Theme::SansCouleur,
        }
    }
}

/// Les couleurs de l'interface : ce que sait le terminal, et le thème.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub profondeur: Profondeur,
    pub theme: Theme,
}

impl Palette {
    /// 24 bits, thème sombre.
    pub const VRAIES_COULEURS: Palette = Palette {
        profondeur: Profondeur::VraiesCouleurs,
        theme: Theme::Sombre,
    };
    /// 256 couleurs, thème sombre.
    pub const COULEURS_256: Palette = Palette {
        profondeur: Profondeur::Couleurs256,
        theme: Theme::Sombre,
    };

    /// Choisit la profondeur d'après la variable d'environnement
    /// `COLORTERM` ; le thème est sombre jusqu'à ce qu'on en sache plus.
    pub fn detecter() -> Self {
        // `.ok()` transforme le `Result` en `Option` (variable absente = `None`),
        // `.as_deref()` passe de `Option<String>` à `Option<&str>` pour le `match`.
        Self::depuis_colorterm(std::env::var("COLORTERM").ok().as_deref())
    }

    /// Logique de choix, séparée de la lecture de l'environnement pour être testable.
    pub fn depuis_colorterm(valeur: Option<&str>) -> Self {
        match valeur {
            Some("truecolor" | "24bit") => Palette::VRAIES_COULEURS,
            _ => Palette::COULEURS_256,
        }
    }

    /// La même palette avec ce thème.
    pub fn avec_theme(self, theme: Theme) -> Self {
        Self { theme, ..self }
    }

    pub fn sans_couleur(self) -> bool {
        self.theme == Theme::SansCouleur
    }

    /// La couleur d'un niveau de risque : vert, orange, rouge (plus foncés
    /// en thème clair).
    pub fn couleur_risque(self, risque: Risque) -> Color {
        use Profondeur::*;
        match (self.theme, self.profondeur, risque) {
            (Theme::SansCouleur, ..) => Color::Reset,
            (Theme::Sombre, VraiesCouleurs, Risque::Regenerable) => Color::Rgb(102, 187, 106),
            (Theme::Sombre, VraiesCouleurs, Risque::AVerifier) => Color::Rgb(255, 167, 38),
            (Theme::Sombre, VraiesCouleurs, Risque::Protege) => Color::Rgb(239, 83, 80),
            (Theme::Sombre, Couleurs256, Risque::Regenerable) => Color::Indexed(71),
            (Theme::Sombre, Couleurs256, Risque::AVerifier) => Color::Indexed(214),
            (Theme::Sombre, Couleurs256, Risque::Protege) => Color::Indexed(203),
            (Theme::Clair, VraiesCouleurs, Risque::Regenerable) => Color::Rgb(46, 125, 50),
            (Theme::Clair, VraiesCouleurs, Risque::AVerifier) => Color::Rgb(178, 84, 0),
            (Theme::Clair, VraiesCouleurs, Risque::Protege) => Color::Rgb(198, 40, 40),
            (Theme::Clair, Couleurs256, Risque::Regenerable) => Color::Indexed(28),
            (Theme::Clair, Couleurs256, Risque::AVerifier) => Color::Indexed(130),
            (Theme::Clair, Couleurs256, Risque::Protege) => Color::Indexed(160),
        }
    }

    /// Le texte posé sur une couleur de risque (blocs de la Treemap) :
    /// foncé sur les teintes vives du thème sombre, blanc sur celles,
    /// foncées, du thème clair.
    pub fn texte_sur_risque(self) -> Color {
        match self.theme {
            Theme::Sombre => Color::Black,
            Theme::Clair => Color::White,
            Theme::SansCouleur => Color::Reset,
        }
    }

    /// Le texte posé sur un fond neutre ou d'ancienneté (Treemap).
    pub fn texte_sur_fond(self) -> Color {
        if self.sans_couleur() {
            Color::Reset
        } else {
            Color::White
        }
    }

    /// Fond d'un bloc de treemap sans risque connu. `fichier` : un fichier
    /// (ou les petits fichiers) plutôt qu'un dossier, un peu plus sombre.
    /// Les mêmes dans les deux thèmes : le texte y est blanc.
    pub fn fond_neutre(self, fichier: bool) -> Color {
        match (self.theme, self.profondeur, fichier) {
            (Theme::SansCouleur, ..) => Color::Reset,
            (_, Profondeur::VraiesCouleurs, false) => Color::Rgb(96, 104, 120),
            (_, Profondeur::VraiesCouleurs, true) => Color::Rgb(70, 74, 84),
            (_, Profondeur::Couleurs256, false) => Color::Indexed(60),
            (_, Profondeur::Couleurs256, true) => Color::Indexed(238),
        }
    }

    /// Fond d'un bloc selon l'ancienneté de son contenu le plus récent :
    /// bleu vif si récent, de plus en plus sombre en vieillissant.
    pub fn couleur_age(self, jours: Option<i64>) -> Color {
        if self.sans_couleur() {
            return Color::Reset;
        }
        // Paliers : 1 mois, 6 mois, 1 an, 2 ans ; inconnu = le plus sombre.
        let palier = match jours {
            Some(j) if j < 31 => 0,
            Some(j) if j < 183 => 1,
            Some(j) if j < 365 => 2,
            Some(j) if j < 730 => 3,
            _ => 4,
        };
        match self.profondeur {
            Profondeur::VraiesCouleurs => [
                Color::Rgb(66, 135, 245),
                Color::Rgb(70, 110, 170),
                Color::Rgb(80, 90, 125),
                Color::Rgb(72, 72, 88),
                Color::Rgb(52, 52, 58),
            ][palier],
            Profondeur::Couleurs256 => [
                Color::Indexed(33),
                Color::Indexed(67),
                Color::Indexed(60),
                Color::Indexed(239),
                Color::Indexed(236),
            ][palier],
        }
    }

    /// Fond d'un bloc selon son contenu principal (Treemap « par contenu »).
    /// Teintes moyennes, les mêmes dans les deux thèmes : le texte y est
    /// blanc, comme sur les fonds d'ancienneté. « Mélangé » est le gris des
    /// blocs sans risque connu.
    pub fn couleur_contenu(self, contenu: crate::ui::treemap::Contenu) -> Color {
        use crate::ui::treemap::Contenu::*;
        if self.sans_couleur() {
            return Color::Reset;
        }
        match (self.profondeur, contenu) {
            (_, Melange) => self.fond_neutre(false),
            (Profondeur::VraiesCouleurs, Medias) => Color::Rgb(123, 77, 186),
            (Profondeur::VraiesCouleurs, Archives) => Color::Rgb(160, 90, 30),
            (Profondeur::VraiesCouleurs, Documents) => Color::Rgb(30, 105, 180),
            (Profondeur::VraiesCouleurs, Bases) => Color::Rgb(170, 50, 120),
            (Profondeur::VraiesCouleurs, Regenerable) => Color::Rgb(46, 125, 50),
            (Profondeur::VraiesCouleurs, OutilsApplis) => Color::Rgb(0, 115, 125),
            (Profondeur::VraiesCouleurs, Corbeille) => Color::Rgb(160, 40, 40),
            (Profondeur::Couleurs256, Medias) => Color::Indexed(97),
            (Profondeur::Couleurs256, Archives) => Color::Indexed(130),
            (Profondeur::Couleurs256, Documents) => Color::Indexed(25),
            (Profondeur::Couleurs256, Bases) => Color::Indexed(125),
            (Profondeur::Couleurs256, Regenerable) => Color::Indexed(28),
            (Profondeur::Couleurs256, OutilsApplis) => Color::Indexed(30),
            (Profondeur::Couleurs256, Corbeille) => Color::Indexed(124),
        }
    }

    /// La couleur d'accent : touches de raccourci, éléments survolés.
    pub fn accent(self) -> Color {
        match (self.theme, self.profondeur) {
            (Theme::SansCouleur, _) => Color::Reset,
            (Theme::Sombre, Profondeur::VraiesCouleurs) => Color::Rgb(100, 181, 246),
            (Theme::Sombre, Profondeur::Couleurs256) => Color::Indexed(75),
            (Theme::Clair, Profondeur::VraiesCouleurs) => Color::Rgb(21, 101, 192),
            (Theme::Clair, Profondeur::Couleurs256) => Color::Indexed(25),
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

    /// Style du bouton choisi d'une fenêtre (celui qu'Entrée valide) : en
    /// vidéo inverse, comme la ligne sélectionnée, donc lisible même sans
    /// couleur ; le survol de la souris, lui, souligne (AUDIT A-6).
    pub fn bouton_choisi(self) -> Style {
        Style::new()
            .fg(self.accent())
            .add_modifier(Modifier::REVERSED | Modifier::BOLD)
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

// --- Le fond du terminal ------------------------------------------------------

/// Le thème qui convient au fond du terminal : on le lui demande, sinon on
/// lit `COLORFGBG`, sinon sombre (le cas le plus courant).
pub fn theme_du_terminal() -> Theme {
    interroger_terminal(Duration::from_millis(300))
        .or_else(|| {
            std::env::var("COLORFGBG")
                .ok()
                .and_then(|v| theme_de_colorfgbg(&v))
        })
        .unwrap_or_default()
}

/// Demande au terminal la couleur de son fond (séquence OSC 11), suivie
/// d'une question à laquelle tous répondent (DA1, « qui es-tu ? ») : quand
/// cette réponse-là arrive, on sait que le terminal a fini de parler, et
/// rien de tardif ne viendra se mêler aux touches. À faire en mode brut,
/// avant de lire le clavier. `None` : pas de réponse utilisable.
fn interroger_terminal(delai: Duration) -> Option<Theme> {
    use std::io::{Read, Write};
    let mut tty = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(Path::new("/dev/tty"))
        .ok()?;
    tty.write_all(b"\x1b]11;?\x1b\\\x1b[c").ok()?;
    tty.flush().ok()?;
    let fin = Instant::now() + delai;
    let mut recu: Vec<u8> = Vec::new();
    let mut morceau = [0_u8; 256];
    while !reponse_da1_recue(&recu) {
        let reste = fin.saturating_duration_since(Instant::now());
        if reste.is_zero() {
            break;
        }
        let attente = rustix::time::Timespec {
            tv_sec: reste.as_secs() as i64,
            tv_nsec: i64::from(reste.subsec_nanos()),
        };
        let mut attendus = [rustix::event::PollFd::new(
            &tty,
            rustix::event::PollFlags::IN,
        )];
        match rustix::event::poll(&mut attendus, Some(&attente)) {
            Ok(n) if n > 0 => match tty.read(&mut morceau) {
                Ok(0) | Err(_) => break,
                Ok(lus) => recu.extend_from_slice(&morceau[..lus]),
            },
            _ => break,
        }
    }
    analyser_osc11(&recu).map(theme_de_rgb)
}

/// La réponse à DA1 (`ESC [ ? … c`) est-elle arrivée ?
fn reponse_da1_recue(recu: &[u8]) -> bool {
    recu.windows(3)
        .position(|f| f == b"\x1b[?")
        .is_some_and(|debut| recu[debut + 3..].contains(&b'c'))
}

/// La couleur dans une réponse OSC 11 : `ESC ] 11 ; rgb:RRRR/GGGG/BBBB`
/// suivi de BEL ou ESC \. Chaque composante a 1 à 4 chiffres hexadécimaux ;
/// on la ramène entre 0 et 1.
pub fn analyser_osc11(recu: &[u8]) -> Option<(f64, f64, f64)> {
    let debut = recu.windows(9).position(|f| f == b"\x1b]11;rgb:")? + 9;
    let fin = recu[debut..]
        .iter()
        .position(|&o| o == 0x07 || o == 0x1b)
        .map_or(recu.len(), |i| debut + i);
    let texte = std::str::from_utf8(&recu[debut..fin]).ok()?;
    let mut composantes = texte.split('/').map(|c| {
        let valeur = u32::from_str_radix(c, 16).ok()?;
        let maximum = 16_u32.checked_pow(u32::try_from(c.len()).ok()?)? - 1;
        (1..=4)
            .contains(&c.len())
            .then(|| f64::from(valeur) / f64::from(maximum))
    });
    let r = composantes.next()??;
    let v = composantes.next()??;
    let b = composantes.next()??;
    Some((r, v, b))
}

/// Clair si la luminance du fond dépasse la moitié.
pub fn theme_de_rgb((r, v, b): (f64, f64, f64)) -> Theme {
    if 0.2126 * r + 0.7152 * v + 0.0722 * b > 0.5 {
        Theme::Clair
    } else {
        Theme::Sombre
    }
}

/// `COLORFGBG` (« texte;fond », posée par rxvt, Konsole…) : le fond est le
/// dernier nombre ; 7 (gris clair) et 15 (blanc) sont clairs.
pub fn theme_de_colorfgbg(valeur: &str) -> Option<Theme> {
    let fond: u8 = valeur.rsplit(';').next()?.trim().parse().ok()?;
    Some(if matches!(fond, 7 | 15) {
        Theme::Clair
    } else {
        Theme::Sombre
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorterm_truecolor_ou_24bit_active_les_vraies_couleurs() {
        assert_eq!(
            Palette::depuis_colorterm(Some("truecolor")),
            Palette::VRAIES_COULEURS
        );
        assert_eq!(
            Palette::depuis_colorterm(Some("24bit")),
            Palette::VRAIES_COULEURS
        );
    }

    #[test]
    fn sans_colorterm_on_se_replie_sur_256_couleurs() {
        assert_eq!(Palette::depuis_colorterm(None), Palette::COULEURS_256);
        assert_eq!(Palette::depuis_colorterm(Some("")), Palette::COULEURS_256);
    }

    /// Toutes les palettes en couleur : deux profondeurs, deux thèmes.
    fn palettes_en_couleur() -> Vec<Palette> {
        [Palette::VRAIES_COULEURS, Palette::COULEURS_256]
            .into_iter()
            .flat_map(|p| [p, p.avec_theme(Theme::Clair)])
            .collect()
    }

    #[test]
    fn les_trois_risques_ont_des_couleurs_differentes_dans_chaque_palette() {
        for palette in palettes_en_couleur() {
            let [a, b, c] = Risque::TOUS.map(|r| palette.couleur_risque(r));

            assert!(
                a != b && b != c && a != c,
                "{palette:?} : {a:?} {b:?} {c:?}"
            );
        }
    }

    /// Le rapport de contraste WCAG entre une couleur 24 bits et un fond.
    fn contraste(couleur: Color, fond: (u8, u8, u8)) -> f64 {
        let lum = |(r, v, b): (u8, u8, u8)| {
            let canal = |c: u8| {
                let c = f64::from(c) / 255.0;
                if c <= 0.03928 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * canal(r) + 0.7152 * canal(v) + 0.0722 * canal(b)
        };
        let Color::Rgb(r, v, b) = couleur else {
            panic!("{couleur:?}")
        };
        let (a, b) = (lum((r, v, b)), lum(fond));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn les_couleurs_se_lisent_sur_le_fond_de_leur_theme() {
        // Au moins 4,5 (texte courant, WCAG AA) sur un fond blanc ou noir.
        for (theme, fond) in [(Theme::Clair, (255, 255, 255)), (Theme::Sombre, (0, 0, 0))] {
            let p = Palette::VRAIES_COULEURS.avec_theme(theme);
            let couleurs = Risque::TOUS
                .map(|r| p.couleur_risque(r))
                .into_iter()
                .chain([p.accent()]);
            for c in couleurs {
                let rapport = contraste(c, fond);
                assert!(rapport >= 4.5, "{theme:?} {c:?} : {rapport:.2}");
            }
        }
    }

    #[test]
    fn les_huit_contenus_ont_des_couleurs_distinctes_ou_le_texte_blanc_se_lit() {
        use crate::ui::treemap::Contenu;
        for palette in palettes_en_couleur() {
            let couleurs: Vec<Color> = Contenu::TOUS
                .iter()
                .map(|&c| palette.couleur_contenu(c))
                .collect();
            for (i, a) in couleurs.iter().enumerate() {
                for b in &couleurs[i + 1..] {
                    assert_ne!(a, b, "{palette:?}");
                }
            }
        }
        // Texte blanc des blocs : au moins 4,5 de contraste (WCAG AA).
        let p = Palette::VRAIES_COULEURS;
        for c in Contenu::TOUS {
            let rapport = contraste(p.couleur_contenu(c), (255, 255, 255));
            assert!(rapport >= 4.5, "{c:?} : {rapport:.2}");
        }
    }

    #[test]
    fn sans_couleur_rien_n_est_colore() {
        for p in [Palette::VRAIES_COULEURS, Palette::COULEURS_256] {
            let p = p.avec_theme(Theme::SansCouleur);
            assert!(
                Risque::TOUS
                    .iter()
                    .all(|&r| p.couleur_risque(r) == Color::Reset)
            );
            assert_eq!(p.accent(), Color::Reset);
            assert_eq!(p.fond_neutre(false), Color::Reset);
            assert_eq!(p.couleur_age(Some(3)), Color::Reset);
            assert_eq!(
                p.couleur_contenu(crate::ui::treemap::Contenu::Medias),
                Color::Reset
            );
        }
    }

    #[test]
    fn le_libelle_de_risque_combine_symbole_et_mot() {
        let span = Palette::VRAIES_COULEURS.span_risque(Risque::AVerifier);

        assert_eq!(span.content, "▲ vérif.");
    }

    #[test]
    fn no_color_ne_s_impose_qu_en_automatique() {
        use ChoixTheme::*;
        assert_eq!(
            Theme::resoudre(Automatique, Theme::Clair, false),
            Theme::Clair
        );
        assert_eq!(
            Theme::resoudre(Automatique, Theme::Clair, true),
            Theme::SansCouleur
        );
        assert_eq!(Theme::resoudre(Clair, Theme::Sombre, true), Theme::Clair);
        assert_eq!(
            Theme::resoudre(SansCouleur, Theme::Sombre, false),
            Theme::SansCouleur
        );
    }

    #[test]
    fn la_reponse_du_terminal_donne_la_couleur_du_fond() {
        // Fond blanc sur 4 chiffres, fin par ESC \ ; puis la réponse DA1.
        let blanc = b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\\x1b[?62;22c";
        assert_eq!(analyser_osc11(blanc), Some((1.0, 1.0, 1.0)));
        assert_eq!(theme_de_rgb(analyser_osc11(blanc).unwrap()), Theme::Clair);
        // Fond sombre sur 2 chiffres, fin par BEL.
        let sombre = b"\x1b]11;rgb:1e/1e/2e\x07";
        assert_eq!(theme_de_rgb(analyser_osc11(sombre).unwrap()), Theme::Sombre);
        // Pas de réponse OSC 11 (terminal qui ne la connaît pas) : DA1 seul.
        assert_eq!(analyser_osc11(b"\x1b[?1;2c"), None);
        assert_eq!(analyser_osc11(b"\x1b]11;rgb:zz/00/00\x07"), None);
        assert!(reponse_da1_recue(b"\x1b]11;rgb:0/0/0\x07\x1b[?62;4c"));
        assert!(!reponse_da1_recue(b"\x1b]11;rgb:0/0/0\x07\x1b[?62"));
    }

    #[test]
    fn colorfgbg_dit_si_le_fond_est_clair() {
        assert_eq!(theme_de_colorfgbg("0;15"), Some(Theme::Clair));
        assert_eq!(theme_de_colorfgbg("15;0"), Some(Theme::Sombre));
        assert_eq!(theme_de_colorfgbg("12;default;7"), Some(Theme::Clair));
        assert_eq!(theme_de_colorfgbg("n'importe quoi"), None);
    }

    #[test]
    fn le_bouton_choisi_est_en_video_inverse_et_se_distingue_sans_couleur() {
        // AUDIT A-6 : le choix ne doit pas se lire à l'envers (souligné
        // contre gras) ; la vidéo inverse se voit même sans couleur.
        let toutes = palettes_en_couleur()
            .into_iter()
            .chain([Palette::VRAIES_COULEURS.avec_theme(Theme::SansCouleur)]);
        for palette in toutes {
            let choisi = palette.bouton_choisi();

            assert!(
                choisi.add_modifier.contains(Modifier::REVERSED),
                "{palette:?}"
            );
            assert_ne!(choisi, palette.touche(), "{palette:?}");
            assert_ne!(choisi, palette.survol(), "{palette:?}");
        }
    }
}

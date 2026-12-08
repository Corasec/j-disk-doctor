//! La fenêtre Réglages (E9-9) : chaque préférence, sa valeur, et de quoi
//! la changer. Un changement est enregistré aussitôt dans le fichier de
//! préférences (voir `crate::preferences`).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use super::app::App;
use super::gros_fichiers::{SEUILS_AGE, SEUILS_TAILLE};
use super::vue::ligne_cliquable;
use super::vue_explorateur::ajuster;
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};

/// Un réglage de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reglage {
    Defilement,
    ExplorateurMode,
    ExplorateurTri,
    GrosType,
    GrosTaille,
    GrosAge,
    GrosTri,
    DockerTags,
    DockerRetention,
}

impl Reglage {
    /// Tous les réglages, dans l'ordre de la fenêtre.
    pub const TOUS: [Reglage; 9] = [
        Reglage::Defilement,
        Reglage::ExplorateurMode,
        Reglage::ExplorateurTri,
        Reglage::GrosType,
        Reglage::GrosTaille,
        Reglage::GrosAge,
        Reglage::GrosTri,
        Reglage::DockerTags,
        Reglage::DockerRetention,
    ];

    /// Le groupe (onglet) et le nom du réglage.
    pub fn libelle(self) -> (&'static str, &'static str) {
        match self {
            Reglage::Defilement => ("Affichage", "défilement des noms coupés"),
            Reglage::ExplorateurMode => ("Explorateur", "mode"),
            Reglage::ExplorateurTri => ("Explorateur", "tri"),
            Reglage::GrosType => ("Gros fichiers", "type"),
            Reglage::GrosTaille => ("Gros fichiers", "taille minimum"),
            Reglage::GrosAge => ("Gros fichiers", "non modifiés depuis"),
            Reglage::GrosTri => ("Gros fichiers", "tri"),
            Reglage::DockerTags => ("Docker", "tags gardés par dépôt"),
            Reglage::DockerRetention => ("Docker", "cache de construction gardé"),
        }
    }

    /// La valeur actuelle, telle qu'affichée.
    pub fn valeur(self, app: &App) -> String {
        match self {
            Reglage::Defilement => if app.defilement_horizontal {
                "activé"
            } else {
                "désactivé"
            }
            .into(),
            Reglage::ExplorateurMode => if app.explorateur.detaille {
                "détaillé"
            } else {
                "épuré"
            }
            .into(),
            Reglage::ExplorateurTri => app.explorateur.tri.libelle().into(),
            Reglage::GrosType => app.gros.type_choisi.map_or("tous", |t| t.libelle()).into(),
            Reglage::GrosTaille => SEUILS_TAILLE[app.gros.seuil_taille].1.into(),
            Reglage::GrosAge => SEUILS_AGE[app.gros.seuil_age].1.into(),
            Reglage::GrosTri => app.gros.tri.libelle().into(),
            Reglage::DockerTags => app.docker.garder.to_string(),
            Reglage::DockerRetention => match app.docker.jours_cache {
                1 => "1 jour".into(),
                j => format!("{j} jours"),
            },
        }
    }
}

impl App {
    /// Passe le réglage à sa valeur suivante, comme le ferait sa touche dans
    /// son onglet.
    pub fn changer_reglage(&mut self, reglage: Reglage) {
        match reglage {
            Reglage::Defilement => {
                self.defilement_horizontal = !self.defilement_horizontal;
                if !self.defilement_horizontal {
                    self.decalage = 0;
                }
            }
            Reglage::ExplorateurMode => self.explorateur.basculer_details(),
            Reglage::ExplorateurTri => self.explorateur.trier_par(self.explorateur.tri.suivant()),
            Reglage::GrosType => self.gros.type_suivant(),
            Reglage::GrosTaille => self.gros.taille_suivante(),
            Reglage::GrosAge => self.gros.age_suivant(),
            Reglage::GrosTri => self.gros.tri_suivant(),
            Reglage::DockerTags => self.docker.tags_suivants(),
            Reglage::DockerRetention => self.docker.retention_suivante(),
        }
    }
}

/// La hauteur intérieure de la fenêtre : les réglages, puis le fichier,
/// son état et le bouton.
pub const HAUTEUR: u16 = Reglage::TOUS.len() as u16 + 6;

/// Dessine l'intérieur de la fenêtre Réglages.
pub fn dessiner(frame: &mut Frame, zone: Rect, app: &App, selection: usize, zones: &mut Zones) {
    let [liste, _, fichier, etat, bas] = Layout::vertical([
        Constraint::Length(Reglage::TOUS.len() as u16),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(zone);

    let largeur_nom = 42usize.min(usize::from(zone.width).saturating_sub(16));
    for (i, reglage) in Reglage::TOUS.iter().enumerate() {
        let (groupe, nom) = reglage.libelle();
        let rect = Rect {
            y: liste.y + i as u16,
            height: 1,
            ..liste
        };
        zones.ajouter(rect, Cible::LigneReglage(i));
        let style = if i == selection {
            app.palette.selection()
        } else if app.survol == Some(Cible::LigneReglage(i)) {
            app.palette.survol()
        } else {
            Style::new()
        };
        let ligne = Line::from(vec![
            Span::raw(" "),
            Span::raw(ajuster(&format!("{groupe} · {nom}"), largeur_nom)),
            Span::raw("  "),
            Span::styled(format!("‹ {} ›", reglage.valeur(app)), app.palette.touche()),
        ])
        .style(style);
        frame.render_widget(ligne, rect);
    }

    let home = app.environnement.as_ref().map(|e| e.home.as_path());
    let chemin = app.preferences.as_ref().map_or(
        "(non enregistrés pendant cette session)".to_string(),
        |f| abreger(&f.chemin, home),
    );
    let chemin = super::colonne::milieu(&chemin, usize::from(fichier.width).saturating_sub(11));
    frame.render_widget(
        Line::from(vec![
            Span::styled(" Fichier : ", Style::new().dim()),
            Span::raw(chemin),
        ]),
        fichier,
    );
    let (texte, style) = match (&app.preferences, &app.erreur_preferences) {
        (Some(f), _) if f.abime.is_some() => (
            format!(
                " ⚠ Fichier illisible ({}) : les changements ne sont pas enregistrés tant qu'il \
                 n'est pas corrigé ; ils restent valables jusqu'à la fermeture.",
                f.abime.as_deref().unwrap_or_default()
            ),
            Style::new().fg(app.palette.accent()),
        ),
        (_, Some(erreur)) => (
            format!(" ⚠ Non enregistré : {erreur}. Valable jusqu'à la fermeture."),
            Style::new().fg(app.palette.accent()),
        ),
        (Some(_), None) => (
            " Enregistré dès qu'un réglage change. Le fichier s'édite aussi à la main \
             (lu au lancement)."
                .to_string(),
            Style::new().dim(),
        ),
        (None, None) => (String::new(), Style::new()),
    };
    // Une marge d'une colonne, aussi pour les lignes suivantes du texte.
    let etat = Rect {
        x: etat.x + 1,
        width: etat.width.saturating_sub(2),
        ..etat
    };
    frame.render_widget(
        Paragraph::new(Span::styled(texte.trim_start().to_string(), style))
            .wrap(Wrap { trim: true }),
        etat,
    );
    ligne_cliquable(
        frame,
        bas,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Fermer", Action::FermerReglages, false),
            (
                Span::styled(
                    "  Entrée ou clic : valeur suivante · Échap fermer",
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

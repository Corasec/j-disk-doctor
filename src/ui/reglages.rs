//! La fenêtre Réglages (E9-9) : chaque préférence, sa valeur, et de quoi
//! la changer. Un changement est enregistré aussitôt dans le fichier de
//! préférences (voir `crate::preferences`).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use super::app::App;
use super::theme::Theme;
use super::vue::ligne_cliquable;
use super::vue_explorateur::ajuster;
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::preferences::{ChoixLangue, ChoixTheme};
use crate::textes::{self, Langue, Mot};

/// Un réglage de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reglage {
    Theme,
    Langue,
    Defilement,
    ExplorateurMode,
    ExplorateurTri,
    GrosType,
    GrosTaille,
    GrosAge,
    GrosTri,
    DockerTags,
    DockerRetention,
    /// Alerte « disque presque plein » (E9-2) : pourcentage libre.
    AlertePourcent,
    /// Et espace libre, en Go.
    AlerteGo,
}

/// Les valeurs proposées par la fenêtre ; le fichier en accepte d'autres
/// (voir `crate::preferences`).
pub const POURCENTS_ALERTE: [u64; 5] = [5, 10, 15, 20, 25];
pub const GO_ALERTE: [u64; 7] = [1, 2, 5, 10, 20, 50, 100];

/// La valeur suivante d'un cycle : la première plus grande, sinon la
/// première (une valeur écrite à la main hors de la liste y rentre).
fn suivante(cycle: &[u64], actuelle: u64) -> u64 {
    cycle
        .iter()
        .copied()
        .find(|v| *v > actuelle)
        .unwrap_or(cycle[0])
}

impl Reglage {
    /// Tous les réglages, dans l'ordre de la fenêtre.
    pub const TOUS: [Reglage; 13] = [
        Reglage::Theme,
        Reglage::Langue,
        Reglage::Defilement,
        Reglage::ExplorateurMode,
        Reglage::ExplorateurTri,
        Reglage::GrosType,
        Reglage::GrosTaille,
        Reglage::GrosAge,
        Reglage::GrosTri,
        Reglage::DockerTags,
        Reglage::DockerRetention,
        Reglage::AlertePourcent,
        Reglage::AlerteGo,
    ];

    /// Le groupe (onglet) et le nom du réglage, dans la langue de
    /// l'interface.
    pub fn libelle(self) -> (&'static str, &'static str) {
        textes::t().reglage(self)
    }

    /// La valeur actuelle, telle qu'affichée.
    pub fn valeur(self, app: &App) -> String {
        let t = textes::t();
        match self {
            // En automatique, le thème trouvé (ou « sans couleur » si
            // NO_COLOR est posée).
            Reglage::Theme => match app.choix_theme {
                ChoixTheme::Automatique if app.no_color => t.theme_no_color().into(),
                ChoixTheme::Automatique => t.automatique(app.theme_terminal.libelle()),
                ChoixTheme::Sombre => Theme::Sombre.libelle().into(),
                ChoixTheme::Clair => Theme::Clair.libelle().into(),
                ChoixTheme::SansCouleur => Theme::SansCouleur.libelle().into(),
            },
            // Le nom de chaque langue dans sa propre langue ; en
            // automatique, celle trouvée dans l'environnement.
            Reglage::Langue => match app.choix_langue {
                ChoixLangue::Automatique => {
                    crate::textes::t().langue_automatique(app.langue_environnement)
                }
                ChoixLangue::Francais => Langue::Francais.nom().into(),
                ChoixLangue::Anglais => Langue::Anglais.nom().into(),
            },
            Reglage::Defilement => t.active(app.defilement_horizontal).into(),
            Reglage::ExplorateurMode => if app.explorateur.detaille {
                t.detaille()
            } else {
                t.mot(Mot::Epure)
            }
            .into(),
            Reglage::ExplorateurTri => app.explorateur.tri.libelle().into(),
            Reglage::GrosType => app
                .gros
                .type_choisi
                .map_or(t.mot(Mot::Tous), |t| t.libelle())
                .into(),
            Reglage::GrosTaille => t.seuil_taille(app.gros.seuil_taille).into(),
            Reglage::GrosAge => t.seuil_age(app.gros.seuil_age).into(),
            Reglage::GrosTri => app.gros.tri.libelle().into(),
            Reglage::DockerTags => app.docker.garder.to_string(),
            Reglage::DockerRetention => t.jours(app.docker.jours_cache),
            Reglage::AlertePourcent => t.pour_cent(&app.alerte_pourcent.to_string()),
            Reglage::AlerteGo => {
                crate::format::taille(app.alerte_go.saturating_mul(1024 * 1024 * 1024))
            }
        }
    }
}

impl App {
    /// Passe le réglage à sa valeur suivante, comme le ferait sa touche dans
    /// son onglet.
    pub fn changer_reglage(&mut self, reglage: Reglage) {
        match reglage {
            Reglage::Theme => {
                self.choix_theme = self.choix_theme.suivant();
                self.appliquer_theme();
            }
            Reglage::Langue => {
                self.choix_langue = self.choix_langue.suivant();
                self.appliquer_langue();
                // Les raisons et les notes des applis s'écrivent à la
                // lecture : relues dans la nouvelle langue.
                if !matches!(
                    self.applis.lecture,
                    super::onglet_applis::LectureApplis::AFaire
                ) {
                    self.charger_applis();
                }
            }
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
            Reglage::AlertePourcent => {
                self.alerte_pourcent = suivante(&POURCENTS_ALERTE, self.alerte_pourcent);
            }
            Reglage::AlerteGo => self.alerte_go = suivante(&GO_ALERTE, self.alerte_go),
        }
    }
}

impl App {
    /// Retire la `j`-ième exclusion (E1-9) : le dossier sera parcouru au
    /// prochain scan.
    pub fn retirer_exclusion(&mut self, j: usize) {
        if j >= self.exclusions.len() {
            return;
        }
        let mut liste = self.exclusions.clone();
        let texte = liste.remove(j);
        self.regler_exclusions(liste);
        self.message = Some(textes::t().plus_exclu(&texte));
    }
}

/// Nombre de lignes qu'on peut choisir : les réglages, puis les exclusions.
pub fn nombre_lignes(app: &App) -> usize {
    Reglage::TOUS.len() + app.exclusions.len()
}

/// La hauteur intérieure souhaitée : les réglages, le titre et la liste des
/// exclusions (au moins une ligne), un avertissement éventuel, puis le
/// fichier, son état et le bouton.
pub fn hauteur(app: &App) -> u16 {
    let refus = usize::from(!app.exclusions_resolues.refusees.is_empty());
    let lignes = Reglage::TOUS.len() + 2 + app.exclusions.len().max(1) + refus + 6;
    u16::try_from(lignes).unwrap_or(u16::MAX)
}

/// Dessine l'intérieur de la fenêtre Réglages.
pub fn dessiner(frame: &mut Frame, zone: Rect, app: &App, selection: usize, zones: &mut Zones) {
    let t = textes::t();
    let refus = u16::from(!app.exclusions_resolues.refusees.is_empty());
    // Le titre des exclusions passe sur deux lignes s'il ne tient pas sur une
    // (AUDIT A-10) : jamais coupé net.
    let hauteur_titre = if 1 + t.titre_exclusions().width() + 3 + t.detail_exclusions().width()
        <= usize::from(zone.width)
    {
        1
    } else {
        2
    };
    let nombre_exclusions = u16::try_from(app.exclusions.len().max(1)).unwrap_or(u16::MAX);
    let [
        liste,
        _,
        titre,
        exclusions,
        avertissement,
        _,
        fichier,
        etat,
        bas,
    ] = Layout::vertical([
        Constraint::Length(Reglage::TOUS.len() as u16),
        Constraint::Length(1),
        Constraint::Length(hauteur_titre),
        Constraint::Max(nombre_exclusions),
        Constraint::Length(refus),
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

    dessiner_exclusions(frame, titre, exclusions, app, selection, zones);
    if let Some(premier) = app.exclusions_resolues.refusees.first() {
        let autres = app.exclusions_resolues.refusees.len() - 1;
        frame.render_widget(
            Line::from(Span::styled(
                format!(
                    " ⚠ {premier}{}",
                    if autres > 0 {
                        t.et_autres(autres)
                    } else {
                        String::new()
                    }
                ),
                Style::new().fg(app.palette.accent()),
            )),
            avertissement,
        );
    }

    let home = app.environnement.as_ref().map(|e| e.home.as_path());
    let chemin = app
        .preferences
        .as_ref()
        .map_or(t.non_enregistres().to_string(), |f| {
            abreger(&f.chemin, home)
        });
    let etiquette = format!(" {} ", t.fichier_preferences());
    let chemin = super::colonne::milieu(
        &chemin,
        usize::from(fichier.width).saturating_sub(etiquette.width() + 1),
    );
    frame.render_widget(
        Line::from(vec![
            Span::styled(etiquette, Style::new().dim()),
            Span::raw(chemin),
        ]),
        fichier,
    );
    let (texte, style) = match (&app.preferences, &app.erreur_preferences) {
        (Some(f), _) if f.abime.is_some() => (
            format!(
                " ⚠ {}",
                t.preferences_illisibles(f.abime.as_deref().unwrap_or_default())
            ),
            Style::new().fg(app.palette.accent()),
        ),
        (_, Some(erreur)) => (
            format!(" ⚠ {}", t.preferences_non_enregistrees(&erreur.to_string())),
            Style::new().fg(app.palette.accent()),
        ),
        (Some(_), None) => (
            format!(" {}", t.preferences_enregistrees()),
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
            bouton(app, t.fermer(), Action::FermerReglages, false),
            (
                Span::styled(format!("  {}", t.aide_reglages()), Style::new().dim()),
                None,
            ),
        ],
        zones,
    );
}

/// La partie « Exclusions » : le titre, puis une ligne par dossier exclu,
/// avec `✕` pour le retirer. Si la liste dépasse la place, elle défile pour
/// garder la ligne choisie visible.
fn dessiner_exclusions(
    frame: &mut Frame,
    titre: Rect,
    zone: Rect,
    app: &App,
    selection: usize,
    zones: &mut Zones,
) {
    // Repliée, la suite garde la marge d'une colonne.
    let titre = Rect {
        x: titre.x + 1,
        width: titre.width.saturating_sub(1),
        ..titre
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(textes::t().titre_exclusions(), Style::new().bold()),
            Span::styled(
                format!(" · {}", textes::t().detail_exclusions()),
                Style::new().dim(),
            ),
        ]))
        .wrap(Wrap { trim: true }),
        titre,
    );
    if app.exclusions.is_empty() {
        frame.render_widget(
            Line::from(Span::styled(
                format!("   {}", textes::t().aucune_exclusion()),
                Style::new().dim(),
            )),
            zone,
        );
        return;
    }
    let hauteur = usize::from(zone.height).max(1);
    let choisie = selection.checked_sub(Reglage::TOUS.len());
    let debut = choisie.map_or(0, |j| (j + 1).saturating_sub(hauteur));
    let largeur = usize::from(zone.width).saturating_sub(8);
    for (k, texte) in app.exclusions.iter().enumerate().skip(debut).take(hauteur) {
        let i = Reglage::TOUS.len() + k;
        let y = zone.y + u16::try_from(k - debut).unwrap_or(u16::MAX);
        let rect = Rect {
            y,
            height: 1,
            ..zone
        };
        zones.ajouter(rect, Cible::LigneReglage(i));
        let style = if i == selection {
            app.palette.selection()
        } else if app.survol == Some(Cible::LigneReglage(i)) {
            app.palette.survol()
        } else {
            Style::new()
        };
        frame.render_widget(
            Line::from(vec![
                Span::raw("   "),
                Span::raw(super::colonne::milieu(texte, largeur)),
                Span::raw(" "),
            ])
            .style(style),
            rect,
        );
        // Le bouton ✕, ajouté après la ligne pour passer devant.
        let x = zone.x + zone.width.saturating_sub(4);
        let bouton = Rect {
            x,
            y,
            width: 3,
            height: 1,
        };
        zones.ajouter(bouton, Cible::RetirerExclusion(k));
        frame.render_widget(Span::styled("[✕]", app.palette.touche()), bouton);
    }
}

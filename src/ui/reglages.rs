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
use super::gros_fichiers::{SEUILS_AGE, SEUILS_TAILLE};
use super::vue::ligne_cliquable;
use super::vue_explorateur::ajuster;
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::preferences::{ChoixLangue, ChoixTheme};
use crate::textes::Langue;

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
}

impl Reglage {
    /// Tous les réglages, dans l'ordre de la fenêtre.
    pub const TOUS: [Reglage; 11] = [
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
    ];

    /// Le groupe (onglet) et le nom du réglage.
    pub fn libelle(self) -> (&'static str, &'static str) {
        match self {
            Reglage::Theme => ("Affichage", "thème"),
            Reglage::Langue => ("Affichage", crate::textes::t().reglage_langue()),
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
            // En automatique, le thème trouvé (ou « sans couleur » si
            // NO_COLOR est posée).
            Reglage::Theme => match app.choix_theme {
                ChoixTheme::Automatique if app.no_color => {
                    "automatique (NO_COLOR : sans couleur)".into()
                }
                ChoixTheme::Automatique => {
                    format!("automatique ({})", app.theme_terminal.libelle())
                }
                ChoixTheme::Sombre => "sombre".into(),
                ChoixTheme::Clair => "clair".into(),
                ChoixTheme::SansCouleur => "sans couleur".into(),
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
            Reglage::Theme => {
                self.choix_theme = self.choix_theme.suivant();
                self.appliquer_theme();
            }
            Reglage::Langue => {
                self.choix_langue = self.choix_langue.suivant();
                self.appliquer_langue();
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
        self.message = Some(format!(
            "{texte} n'est plus exclu : il sera parcouru au prochain scan (r), ou tout de suite avec R."
        ));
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
    let refus = u16::from(!app.exclusions_resolues.refusees.is_empty());
    // Le titre des exclusions passe sur deux lignes s'il ne tient pas sur une
    // (AUDIT A-10) : jamais coupé net.
    let hauteur_titre =
        if TITRE_EXCLUSIONS.width() + DETAIL_EXCLUSIONS.width() <= usize::from(zone.width) {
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
                        format!(" (+{autres} autres)")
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
                    "  Entrée ou clic : valeur suivante · Suppr : retirer une exclusion",
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

const TITRE_EXCLUSIONS: &str = " Exclusions des scans";
const DETAIL_EXCLUSIONS: &str = " · dossiers jamais parcourus (e dans l'Explorateur)";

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
            Span::styled(TITRE_EXCLUSIONS.trim_start(), Style::new().bold()),
            Span::styled(DETAIL_EXCLUSIONS, Style::new().dim()),
        ]))
        .wrap(Wrap { trim: true }),
        titre,
    );
    if app.exclusions.is_empty() {
        frame.render_widget(
            Line::from(Span::styled("   aucune", Style::new().dim())),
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

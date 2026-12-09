//! Dessin de l'onglet Caches (maquette 5) : familles, caches, fiche.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};

use super::app::App;
use super::colonne;
use super::onglet_caches::{self, LigneCaches};
use super::vue_explorateur::{
    Case, NOM_MAX, ajuster, case_pour, largeur_fiche, lignes_regle, span_case,
};
use super::vue_panier::abreger;
use super::zones::{Cible, Zones};
use crate::caches::{self, Cache};
use crate::format;
use crate::panier::Etat;
use crate::regles::{Correspondance, Environnement, Methode};

const LARGEUR_TAILLE: usize = 10;
const LARGEUR_RISQUE: usize = 11;
const LARGEUR_DOSSIERS: usize = 9;
const LARGEUR_CASE: usize = 6;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    dessiner_liste(frame, liste, app, zones);
    if fiche.width > 0 {
        dessiner_fiche(frame, fiche, app);
    }
}

/// La case d'un cache : cochée si tous ses dossiers sont au panier.
fn case_de(cache: &Cache, app: &App) -> Case {
    let candidats: Vec<_> = cache
        .emplacements
        .iter()
        .map(onglet_caches::candidat)
        .collect();
    let Some(premier) = candidats.first() else {
        return Case::Aucune;
    };
    if candidats
        .iter()
        .all(|c| app.panier.etat(&c.chemin) != Etat::Absent)
    {
        return Case::Cochee;
    }
    match case_pour(premier, &app.regles, &app.panier) {
        Case::Aucune => Case::Aucune,
        _ => Case::Vide,
    }
}

fn dessiner_liste(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let cadre = Block::bordered().title(" Caches ");
    let interieur = cadre.inner(zone);
    frame.render_widget(cadre, zone);
    let [resume, entete, corps] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(interieur);

    let onglet = &app.caches;
    if let Some(erreur) = &onglet.erreur {
        frame.render_widget(Paragraph::new(erreur.clone()), corps);
        return;
    }
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                " {} cache{} régénérable{} · {} récupérables",
                onglet.caches.len(),
                crate::format::pluriel(onglet.caches.len()),
                crate::format::pluriel(onglet.caches.len()),
                format::taille(onglet.total())
            ),
            Style::new().bold(),
        )),
        resume,
    );
    let largeur = usize::from(corps.width);
    // Sur un petit écran, la colonne Dossiers (redite dans la fiche)
    // s'efface pour laisser au nom 20 colonnes ; sur un grand, le nom est borné.
    let dispo = largeur.saturating_sub(LARGEUR_CASE + LARGEUR_TAILLE + 2 + LARGEUR_RISQUE);
    let dossiers = if dispo >= 20 + LARGEUR_DOSSIERS {
        LARGEUR_DOSSIERS
    } else {
        0
    };
    let largeur_nom = (dispo - dossiers).clamp(8, NOM_MAX);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "{:LARGEUR_CASE$}{}{:>LARGEUR_TAILLE$}  {:<LARGEUR_RISQUE$}{:>dossiers$}",
                "",
                ajuster("Cache", largeur_nom),
                "Taille",
                "Risque",
                if dossiers == 0 { "" } else { "Dossiers" }
            ),
            Style::new().dim(),
        )),
        entete,
    );
    if onglet.caches.is_empty() {
        frame.render_widget(
            Paragraph::new(" Aucun cache reconnu dans le dernier scan.").style(Style::new().dim()),
            corps,
        );
        return;
    }

    // Défilement : la ligne du cache choisi doit être visible, titres compris.
    let lignes = onglet.lignes();
    let hauteur = usize::from(corps.height).max(1);
    let position = lignes
        .iter()
        .position(|l| *l == LigneCaches::Cache(onglet.curseur.selection))
        .unwrap_or(0);
    let mut debut = app.caches.defilement_lignes;
    if position < debut {
        // Remonter jusqu'au titre de la famille s'il est juste au-dessus.
        debut = position.saturating_sub(1);
    } else if position >= debut + hauteur {
        debut = position + 1 - hauteur;
    }
    debut = debut.min(lignes.len().saturating_sub(hauteur));
    app.caches.defilement_lignes = debut;
    app.caches.curseur.hauteur = hauteur;

    let onglet = &app.caches;
    for (rang, ligne) in lignes.iter().skip(debut).take(hauteur).enumerate() {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        match ligne {
            LigneCaches::Famille { nom, taille } => {
                let texte = format!(
                    " ▾ {}{:>LARGEUR_TAILLE$}",
                    colonne::nom(nom, largeur_nom + LARGEUR_CASE - 3, app.decalage),
                    format::taille(*taille)
                );
                frame.render_widget(Line::from(Span::styled(texte, Style::new().bold())), rect);
            }
            LigneCaches::Cache(i) => {
                let cache = &onglet.caches[*i];
                let case = case_de(cache, app);
                let risque = app.palette.span_risque(cache.regle.risque);
                let largeur_risque = risque.width();
                let spans = vec![
                    Span::raw("  "),
                    span_case(case, app.palette),
                    Span::raw(" "),
                    Span::raw(colonne::nom(
                        &nom_affiche(cache, &onglet.caches),
                        largeur_nom,
                        app.decalage,
                    )),
                    Span::raw(format!(
                        "{:>LARGEUR_TAILLE$}  ",
                        format::taille(cache.taille_propre(&onglet.caches))
                    )),
                    risque,
                    Span::raw(" ".repeat(LARGEUR_RISQUE.saturating_sub(largeur_risque))),
                    Span::styled(
                        if dossiers == 0 {
                            String::new()
                        } else {
                            format!("{:>dossiers$}", cache.emplacements.len())
                        },
                        Style::new().dim(),
                    ),
                ];
                let cible = Cible::Ligne(*i);
                let style = if *i == onglet.curseur.selection {
                    app.palette.selection()
                } else if app.survol == Some(cible) {
                    Style::new().fg(app.palette.accent())
                } else {
                    Style::new()
                };
                frame.render_widget(Line::from(spans).style(style), rect);
                zones.ajouter(rect, cible);
                if case != Case::Aucune {
                    zones.ajouter(Rect::new(rect.x + 2, y, 3, 1), Cible::Case(*i));
                }
            }
        }
    }
}

fn dessiner_fiche(frame: &mut Frame, zone: Rect, app: &App) {
    let cadre = Block::bordered()
        .title(" Fiche ")
        .padding(Padding::horizontal(1));
    let largeur = usize::from(cadre.inner(zone).width);
    let lignes = match app.caches.selection() {
        Some(cache) => lignes_fiche(cache, app, largeur),
        None => Vec::new(),
    };
    frame.render_widget(
        Paragraph::new(lignes)
            .block(cadre)
            .wrap(Wrap { trim: false }),
        zone,
    );
}

/// Le nom d'un cache dans la liste : « (le reste) » quand une partie de ses
/// dossiers est listée à part (AUDIT A-7).
fn nom_affiche(cache: &Cache, caches: &[Cache]) -> String {
    if cache.liste_a_part(caches) > 0 {
        format!("{} (le reste)", cache.regle.nom)
    } else {
        cache.regle.nom.clone()
    }
}

fn lignes_fiche(cache: &Cache, app: &App, largeur: usize) -> Vec<Line<'static>> {
    let home = Environnement::actuel().map(|e| e.home);
    let regle = &cache.regle;
    let nombre = cache.emplacements.len();
    let a_part = cache.liste_a_part(&app.caches.caches);
    let mut lignes = vec![
        Line::from(Span::styled(
            format::nom_affichable(&regle.nom),
            Style::new().bold(),
        )),
        Line::from(format!(
            "{} · {} dossier{}",
            format::taille(cache.taille_propre(&app.caches.caches)),
            nombre,
            crate::format::pluriel(nombre)
        )),
    ];
    if a_part > 0 {
        // AUDIT A-7 : la ligne ne compte pas ce qui a sa propre ligne, mais
        // la cocher prend tout le dossier.
        lignes.push(Line::from(Span::styled(
            format!(
                "Sans les {} des caches listés à part. Au panier, le dossier part en entier ({}).",
                format::taille(a_part),
                format::taille(cache.taille())
            ),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    // Le détail de la règle (risque, c'est quoi, on perd, récupérer, méthode).
    lignes.extend(lignes_regle(
        Correspondance {
            regle,
            exacte: true,
        },
        true,
        app.palette,
    ));
    lignes.push(Line::default());
    for emplacement in cache.emplacements.iter().take(6) {
        let taille = format::taille(emplacement.dossier.totaux.taille_disque);
        let place = largeur.saturating_sub(taille.chars().count() + 1);
        lignes.push(Line::from(format!(
            "{} {taille}",
            colonne::milieu(&abreger(&emplacement.chemin, home.as_deref()), place)
        )));
        if let Some(parent) = caches::contenu_dans(&app.caches.caches, &emplacement.chemin) {
            lignes.push(Line::from(Span::styled(
                format!(
                    "  déjà compris dans {}",
                    format::nom_affichable(&abreger(parent, home.as_deref()))
                ),
                Style::new().dim(),
            )));
        }
    }
    if nombre > 6 {
        lignes.push(Line::from(Span::styled(
            format!("… et {} autres", nombre - 6),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    lignes.push(match regle.methode {
        Methode::Commande if regle.integree => Line::from(Span::styled(
            "x : lancer la commande officielle (après confirmation) ; C : la copier.",
            Style::new().fg(app.palette.accent()),
        )),
        Methode::Commande => Line::from(Span::styled(
            "Commande d'une règle personnelle : à lancer vous-même ; C pour la copier.",
            Style::new().dim(),
        )),
        _ => match case_de(cache, app) {
            Case::Cochee => Line::from(Span::styled(
                "[x] Dans le panier. Espace pour le retirer.",
                Style::new().fg(app.palette.accent()),
            )),
            Case::Aucune => Line::from(Span::styled(
                "Ne peut pas aller au panier.",
                Style::new().dim(),
            )),
            _ => Line::from(Span::styled(
                "Espace : ajouter au panier.",
                Style::new().dim(),
            )),
        },
    });
    lignes
}

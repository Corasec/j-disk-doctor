//! Dessin de l'onglet Applications (E10) : Paquets, Jeux, À la main, et
//! une fiche qui dit comment chaque appli a été reconnue, ses traces et
//! la méthode pour l'enlever.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};

use super::app::App;
use super::onglet_applis::{LectureApplis, SousOngletApplis};
use super::vue_explorateur::{ajuster, largeur_fiche};
use super::zones::{Cible, Zones};
use crate::applis::{self, Appli};
use crate::format;

const LARGEUR_ORIGINE: usize = 11;
const LARGEUR_TAILLE: usize = 10;
const LARGEUR_DERNIERE: usize = 16;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    let cadre = Block::bordered().title(" Applications ");
    let interieur = cadre.inner(liste);
    frame.render_widget(cadre, liste);
    let [titres, entete, corps] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(interieur);
    if !matches!(app.applis.lecture, LectureApplis::Prete(_)) {
        frame.render_widget(
            Paragraph::new(" Lecture des paquets, des jeux et des applications installées…"),
            titres,
        );
        return;
    }
    dessiner_sous_onglets(frame, titres, app, zones);
    let sous_onglet = app.applis.sous_onglet;
    let largeur = usize::from(corps.width);
    let derniere_colonne = match sous_onglet {
        SousOngletApplis::Jeux => "Dernière partie",
        _ => "Traces",
    };
    let place = largeur.saturating_sub(2 + LARGEUR_ORIGINE + LARGEUR_TAILLE + LARGEUR_DERNIERE + 4);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "  {:<place$}  {:<LARGEUR_ORIGINE$}{:>LARGEUR_TAILLE$}  {:<LARGEUR_DERNIERE$}",
                "Nom", "Origine", "Taille", derniere_colonne
            ),
            Style::new().dim(),
        )),
        entete,
    );
    let maintenant = format::maintenant();
    let lignes: Vec<Line<'static>> = app
        .applis
        .visibles(sous_onglet)
        .iter()
        .map(|a| {
            let derniere = match sous_onglet {
                SousOngletApplis::Jeux => a
                    .derniere_partie
                    .map(|t| format!("il y a {}", format::age_court(t, maintenant)))
                    .unwrap_or_default(),
                _ if a.traces.is_empty() => String::new(),
                _ => format::taille(a.taille_traces()),
            };
            Line::from(vec![
                Span::raw("  "),
                Span::raw(ajuster(&a.nom, place)),
                Span::raw("  "),
                Span::styled(
                    format!("{:<LARGEUR_ORIGINE$}", a.origine.nom()),
                    Style::new().dim(),
                ),
                Span::raw(format!("{:>LARGEUR_TAILLE$}", format::taille(a.taille))),
                Span::raw("  "),
                Span::styled(format!("{derniere:<LARGEUR_DERNIERE$}"), Style::new().dim()),
            ])
        })
        .collect();
    if lignes.is_empty() {
        frame.render_widget(
            Paragraph::new(message_vide(app)).wrap(Wrap { trim: false }),
            corps,
        );
    } else {
        dessiner_lignes(frame, corps, app, zones, lignes);
    }
    if fiche.width > 0 {
        let cadre = Block::bordered()
            .title(" Fiche ")
            .padding(Padding::horizontal(1));
        frame.render_widget(
            Paragraph::new(lignes_fiche(app))
                .block(cadre)
                .wrap(Wrap { trim: false }),
            fiche,
        );
    }
}

/// Ce que dit un sous-onglet vide.
fn message_vide(app: &App) -> String {
    match app.applis.sous_onglet {
        SousOngletApplis::Paquets if !app.applis.tous_les_paquets => {
            " Aucun paquet n'apporte de lanceur au menu. t : voir tous les paquets installés à la demande."
                .into()
        }
        SousOngletApplis::Paquets => " Aucun gestionnaire de paquets reconnu.".into(),
        SousOngletApplis::Jeux => {
            " Aucun jeu trouvé (Steam, Lutris, Heroic, Bottles, Wine, itch, Minecraft).".into()
        }
        SousOngletApplis::Manuelles => {
            " Rien d'installé à la main (/opt, ~/Applications, AppImage, lanceurs sans paquet)."
                .into()
        }
    }
}

fn dessiner_sous_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let paquets = app.applis.visibles(SousOngletApplis::Paquets).len();
    let titres = [
        (SousOngletApplis::Paquets, format!("Paquets ({paquets})")),
        (
            SousOngletApplis::Jeux,
            format!("Jeux ({})", app.applis.liste(SousOngletApplis::Jeux).len()),
        ),
        (
            SousOngletApplis::Manuelles,
            format!(
                "À la main ({})",
                app.applis.liste(SousOngletApplis::Manuelles).len()
            ),
        ),
    ];
    let mut spans = vec![Span::raw(" ")];
    let mut x = zone.x + 1;
    for (sous_onglet, titre) in titres {
        let choisi = sous_onglet == app.applis.sous_onglet;
        let texte = if choisi {
            format!("[{titre}]")
        } else {
            format!(" {titre} ")
        };
        let largeur = u16::try_from(texte.chars().count()).unwrap_or(0);
        if x + largeur <= zone.right() {
            zones.ajouter(
                Rect::new(x, zone.y, largeur, 1),
                Cible::SousOngletApplis(sous_onglet),
            );
        }
        x += largeur + 1;
        spans.push(if choisi {
            Span::styled(texte, Style::new().bold())
        } else {
            Span::raw(texte)
        });
        spans.push(Span::raw(" "));
    }
    if app.applis.sous_onglet == SousOngletApplis::Paquets {
        spans.push(Span::styled(
            if app.applis.tous_les_paquets {
                " · tous ceux installés à la demande (t)"
            } else {
                " · ceux du menu (t : tous)"
            },
            Style::new().dim(),
        ));
    }
    frame.render_widget(Line::from(spans), zone);
}

/// Dessine les lignes avec sélection, défilement et zones cliquables.
fn dessiner_lignes(
    frame: &mut Frame,
    corps: Rect,
    app: &mut App,
    zones: &mut Zones,
    lignes: Vec<Line<'static>>,
) {
    let n = lignes.len();
    let hauteur = usize::from(corps.height);
    let curseur = app.applis.curseur();
    curseur.hauteur = hauteur;
    curseur.assurer_visible(n);
    let (debut, selection) = (curseur.defilement, curseur.selection);
    for (rang, (i, ligne)) in lignes
        .into_iter()
        .enumerate()
        .skip(debut)
        .take(hauteur)
        .enumerate()
    {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let cible = Cible::Ligne(i);
        let style = if i == selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(ligne.style(style), rect);
        zones.ajouter(rect, cible);
    }
}

/// Un chemin, avec `~` pour le dossier personnel.
fn court(app: &App, chemin: &Path) -> String {
    match app
        .environnement
        .as_ref()
        .and_then(|e| chemin.strip_prefix(&e.home).ok())
    {
        Some(reste) => format!("~/{}", reste.display()),
        None => chemin.display().to_string(),
    }
}

fn lignes_fiche(app: &App) -> Vec<Line<'static>> {
    let Some(appli) = app.applis.selection() else {
        let mut lignes = Vec::new();
        if let Some(inv) = app.applis.inventaire() {
            lignes.push(Line::from(format!(
                "Gestionnaires trouvés : {}",
                if inv.gestionnaires.is_empty() {
                    "aucun".to_string()
                } else {
                    inv.gestionnaires.join(", ")
                }
            )));
            for a in &inv.avertissements {
                lignes.push(Line::from(Span::styled(
                    format!("▲ {a}"),
                    Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
                )));
            }
        }
        return lignes;
    };
    fiche(app, appli)
}

fn fiche(app: &App, appli: &Appli) -> Vec<Line<'static>> {
    let maintenant = format::maintenant();
    let mut entete = vec![appli.origine.nom().to_string()];
    entete.extend(appli.version.clone());
    entete.push(format::taille(appli.taille));
    let mut lignes = vec![
        Line::from(Span::styled(appli.nom.clone(), Style::new().bold())),
        Line::from(entete.join(" · ")),
    ];
    if appli.id != appli.nom {
        lignes.push(Line::from(Span::styled(
            format!("identifiant : {}", appli.id),
            Style::new().dim(),
        )));
    }
    if let Some(note) = &appli.note {
        lignes.push(Line::from(Span::styled(
            note.clone(),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
        )));
    }
    if let Some(t) = appli.derniere_partie {
        lignes.push(Line::from(format!(
            "dernière partie il y a {}",
            format::age_court(t, maintenant)
        )));
    }
    if let Some(c) = &appli.chemin {
        lignes.push(Line::from(Span::styled(court(app, c), Style::new().dim())));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(format!("Reconnue : {}.", appli.raison)));
    lignes.push(Line::default());
    if appli.traces.is_empty() {
        lignes.push(Line::from(Span::styled(
            "Aucune trace trouvée hors de son dossier.",
            Style::new().dim(),
        )));
    } else {
        lignes.push(Line::from(format!(
            "Traces ({}) :",
            format::taille(appli.taille_traces())
        )));
        for t in &appli.traces {
            lignes.push(Line::from(vec![
                Span::styled(
                    format!("{} ", t.risque.symbole()),
                    Style::new().fg(app.palette.couleur_risque(t.risque)),
                ),
                Span::raw(format!(
                    "{} {} ({})",
                    court(app, &t.chemin),
                    format::taille(t.taille),
                    t.nature
                )),
            ]));
        }
    }
    lignes.push(Line::default());
    let path = app
        .chemins_programmes
        .clone()
        .or_else(|| std::env::var_os("PATH"))
        .unwrap_or_default();
    lignes.push(Line::from("Pour l'enlever :"));
    lignes.push(Line::from(Span::styled(
        applis::methode(appli, &path).texte(),
        Style::new().bold(),
    )));
    lignes.push(Line::from(Span::styled(
        "(lecture seule pour l'instant : rien n'est lancé)",
        Style::new().dim(),
    )));
    lignes
}

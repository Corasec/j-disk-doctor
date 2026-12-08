//! Dessin de l'onglet Dev, sous-onglet Projets (maquette 6b) : les projets,
//! leur activité, leur état git et leurs dossiers régénérables, avec une
//! fiche.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};

use super::app::App;
use super::onglet_dev::{Git, LigneDev};
use super::vue_explorateur::{Case, ajuster, largeur_fiche, span_case};
use super::vue_panier::abreger;
use super::zones::{Cible, Zones};
use crate::dev::projets::Projet;
use crate::format;
use crate::panier::Etat;
use crate::regles::Environnement;
use crate::risque::Risque;

const LARGEUR_ACTIVITE: usize = 9;
const LARGEUR_GIT: usize = 15;
const LARGEUR_TAILLE: usize = 10;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    let cadre = Block::bordered().title(" Dev ");
    let interieur = cadre.inner(liste);
    frame.render_widget(cadre, liste);
    dessiner_liste(frame, interieur, app, zones);
    if fiche.width > 0 {
        dessiner_fiche(frame, fiche, app);
    }
}

/// La colonne Git : propre, travail en danger, pas de git, ou en cours.
fn colonne_git(git: &Git) -> (String, bool) {
    match git {
        Git::Aucun => ("—".into(), false),
        Git::EnCours => ("…".into(), false),
        Git::Connu(etat) => match &etat.probleme {
            None => ("propre".into(), false),
            Some(p) if p.contains("commité") || p.contains("stash") => {
                ("⚠ non commité".into(), true)
            }
            Some(p) if p.contains("pouss") => ("⚠ non poussé".into(), true),
            Some(_) => ("⚠ à vérifier".into(), true),
        },
    }
}

/// La case d'un projet : cochée si tous ses dossiers régénérables sont au panier.
fn case_projet(projet: &Projet, app: &App) -> Case {
    if projet.regenerables.is_empty() {
        Case::Aucune
    } else if projet
        .regenerables
        .iter()
        .all(|r| app.panier.etat(&r.chemin) != Etat::Absent)
    {
        Case::Cochee
    } else {
        Case::Vide
    }
}

fn dessiner_liste(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [sous_onglets, entete, corps] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(zone);
    let total: u64 = app.dev.projets.iter().map(Projet::regenerable).sum();
    let mut titre = vec![
        Span::styled(" [Projets]", Style::new().bold()),
        Span::raw(format!(
            " {} · {} régénérables",
            format::nombre(app.dev.projets.len() as u64),
            format::taille(total)
        )),
    ];
    titre.push(Span::styled(
        format!(" · tri : {}", app.dev.tri.libelle()),
        Style::new().dim(),
    ));
    if app.dev.analyse_en_cours() {
        titre.push(Span::styled(" · git…", Style::new().dim()));
    }
    titre.push(Span::styled(
        "   Outils installés · Inutilisés : à venir",
        Style::new().dim(),
    ));
    frame.render_widget(Line::from(titre), sous_onglets);

    if let Some(erreur) = &app.dev.erreur {
        frame.render_widget(Paragraph::new(format!(" {erreur}")), corps);
        return;
    }
    if app.dev.projets.is_empty() {
        frame.render_widget(
            Paragraph::new(
                " Aucun projet trouvé (dépôt git, package.json, Cargo.toml…). Le scan \
                 couvre-t-il vos dossiers de travail ?",
            )
            .style(Style::new().dim())
            .wrap(Wrap { trim: false }),
            corps,
        );
        return;
    }

    let largeur = usize::from(corps.width);
    let place_nom = largeur.saturating_sub(7 + LARGEUR_ACTIVITE + LARGEUR_GIT + LARGEUR_TAILLE + 1);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "       {:<place_nom$}{:<LARGEUR_ACTIVITE$}{:<LARGEUR_GIT$}{:>LARGEUR_TAILLE$}",
                "Projet", "Activité", "Git", "Régén."
            ),
            Style::new().dim(),
        )),
        entete,
    );

    let lignes = app.dev.lignes();
    app.dev.curseur.hauteur = usize::from(corps.height);
    app.dev.curseur.assurer_visible(lignes.len());
    let maintenant = format::maintenant();
    let home = Environnement::actuel().map(|e| e.home);
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    for (rang, (i, ligne)) in lignes
        .iter()
        .enumerate()
        .skip(app.dev.curseur.defilement)
        .take(usize::from(corps.height))
        .enumerate()
    {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let (spans, case) = match *ligne {
            LigneDev::Projet(p) => {
                let projet = &app.dev.projets[p];
                let case = case_projet(projet, app);
                let fleche = if projet.regenerables.is_empty() {
                    " "
                } else if app.dev.deplies.contains(&p) {
                    "▾"
                } else {
                    "▸"
                };
                let (git, danger) = colonne_git(&app.dev.git[p]);
                (
                    vec![
                        Span::raw(" "),
                        span_case(case, app.palette),
                        Span::raw(format!(" {fleche} ")),
                        Span::styled(
                            ajuster(&format::nom_affichable(&projet.nom()), place_nom),
                            Style::new().bold(),
                        ),
                        // Un projet inactif ressort : ses dossiers sont les
                        // premiers candidats (E5-11).
                        Span::styled(
                            format!(
                                "{:<LARGEUR_ACTIVITE$}",
                                format::age_court(app.dev.activite(p), maintenant)
                            ),
                            if app.dev.inactif(p, maintenant) {
                                Style::new().fg(app.palette.accent())
                            } else {
                                Style::new()
                            },
                        ),
                        Span::styled(
                            format!("{:<LARGEUR_GIT$}", git),
                            if danger { attention } else { Style::new() },
                        ),
                        Span::raw(format!(
                            "{:>LARGEUR_TAILLE$}",
                            format::taille(projet.regenerable())
                        )),
                    ],
                    case,
                )
            }
            LigneDev::Regenerable(p, r) => {
                let projet = &app.dev.projets[p];
                let reg = &projet.regenerables[r];
                let case = if app.panier.etat(&reg.chemin) != Etat::Absent {
                    Case::Cochee
                } else {
                    Case::Vide
                };
                let relatif = reg
                    .chemin
                    .strip_prefix(&projet.chemin)
                    .map(|c| c.display().to_string())
                    .unwrap_or_else(|_| abreger(&reg.chemin, home.as_deref()));
                let place = largeur.saturating_sub(9 + LARGEUR_TAILLE + 1);
                (
                    vec![
                        Span::raw("    "),
                        span_case(case, app.palette),
                        Span::raw("  "),
                        Span::raw(ajuster(&format::nom_affichable(&relatif), place)),
                        Span::raw(format!(
                            "{:>LARGEUR_TAILLE$}",
                            format::taille(reg.taille_disque)
                        )),
                    ],
                    case,
                )
            }
        };
        let cible = Cible::Ligne(i);
        let style = if i == app.dev.curseur.selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(spans).style(style), rect);
        zones.ajouter(rect, cible);
        if case != Case::Aucune {
            let decalage = if matches!(ligne, LigneDev::Projet(_)) {
                1
            } else {
                4
            };
            zones.ajouter(Rect::new(rect.x + decalage, y, 3, 1), Cible::Case(i));
        }
    }
}

fn dessiner_fiche(frame: &mut Frame, zone: Rect, app: &App) {
    let cadre = Block::bordered()
        .title(" Fiche ")
        .padding(Padding::horizontal(1));
    let lignes = app
        .dev
        .projet_choisi()
        .map(|p| lignes_fiche(app, p))
        .unwrap_or_default();
    frame.render_widget(
        Paragraph::new(lignes)
            .block(cadre)
            .wrap(Wrap { trim: false }),
        zone,
    );
}

/// La fiche d'un projet : où il est, son activité, git, ses dossiers
/// régénérables et comment les recréer.
pub(super) fn lignes_fiche(app: &App, p: usize) -> Vec<Line<'static>> {
    let projet = &app.dev.projets[p];
    let home = Environnement::actuel().map(|e| e.home);
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let mut lignes = vec![
        Line::from(Span::styled(
            format::nom_affichable(&projet.nom()),
            Style::new().bold(),
        )),
        Line::from(format::nom_affichable(&abreger(
            &projet.chemin,
            home.as_deref(),
        ))),
        Line::from(format!("{} au total", format::taille(projet.taille_disque))),
    ];
    let types: Vec<&str> = projet.reperes.noms().collect();
    if !types.is_empty() {
        lignes.push(Line::from(Span::styled(
            format!("Repères : {}", types.join(", ")),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    match &app.dev.git[p] {
        Git::Aucun => {
            lignes.push(Line::from("Pas de dépôt git."));
            lignes.push(Line::from(format!(
                "Dernière modification {}",
                super::vue_explorateur::date(projet.plus_recent)
            )));
        }
        Git::EnCours => lignes.push(Line::from("Git : vérification en cours…")),
        Git::Connu(etat) => {
            lignes.push(Line::from(match etat.dernier_commit {
                Some(d) => format!("Dernier commit {}", super::vue_explorateur::date(d)),
                None => "Aucun commit.".into(),
            }));
            lignes.push(match &etat.probleme {
                None => Line::from("Git propre et poussé."),
                Some(probleme) => Line::from(Span::styled(format!("⚠ {probleme}"), attention)),
            });
        }
    }
    if app.dev.inactif(p, format::maintenant()) && !projet.regenerables.is_empty() {
        lignes.push(Line::from(Span::styled(
            "Inactif depuis plus de 6 mois : ses dossiers régénérables sont de bons candidats.",
            Style::new().fg(app.palette.accent()),
        )));
    }
    lignes.push(Line::default());
    if projet.regenerables.is_empty() {
        lignes.push(Line::from("Aucun dossier régénérable."));
        return lignes;
    }
    lignes.push(Line::from(Span::styled(
        format!(
            "Dossiers régénérables ({}) :",
            format::taille(projet.regenerable())
        ),
        Style::new().bold(),
    )));
    for reg in &projet.regenerables {
        let relatif = reg
            .chemin
            .strip_prefix(&projet.chemin)
            .map(|c| c.display().to_string())
            .unwrap_or_default();
        lignes.push(Line::from(format!(
            "{:>9}  {}",
            format::taille(reg.taille_disque),
            format::nom_affichable(&relatif)
        )));
        lignes.push(Line::from(Span::styled(
            format!(
                "           {} · {}",
                reg.sorte.libelle(),
                reg.sorte.recreer()
            ),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        match app.dev.blocage(p) {
            Some(raison) => format!(
                "Pas de panier pour l'instant : {raison}. Le travail git passe d'abord."
            ),
            None => "Espace : au panier (sur le projet : tous ses dossiers). → : les voir un par un. Un dossier suivi par git n'est jamais pris.".into(),
        },
        Style::new().dim(),
    )));
    lignes
}

//! L'onglet Journal (maquette 10) : les dernières actions, et l'accès à la corbeille.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::App;
use super::colonne;
use super::onglet_journal::SousOngletJournal;
use super::vue::ligne_cliquable;
use super::vue_explorateur::{ajuster, largeur_fiche};
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::format;
use crate::journal::{Entree, Resultat};
use crate::regles::Environnement;
use crate::risque::Risque;

const LARGEUR_DATE: usize = 16;
const LARGEUR_ACTION: usize = 12;
const LARGEUR_TAILLE: usize = 10;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    // Évolution : une fiche à droite, comme dans les autres onglets.
    let evolution = app.sous_onglet_journal == SousOngletJournal::Evolution;
    let largeur_fiche = if evolution {
        largeur_fiche(zone.width)
    } else {
        0
    };
    let [gauche, fiche] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(largeur_fiche)]).areas(zone);
    let cadre = Block::bordered().title(" Journal ");
    let interieur = cadre.inner(gauche);
    frame.render_widget(cadre, gauche);
    let [titres, reste] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(interieur);
    dessiner_sous_onglets(frame, titres, app, zones);
    if evolution {
        super::vue_evolution::dessiner(frame, reste, fiche, app, zones);
        return;
    }
    let [entete, liste, barre] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(reste);

    let largeur = usize::from(liste.width);
    let largeur_nom = largeur
        .saturating_sub(1 + LARGEUR_DATE + 2 + LARGEUR_ACTION + 2 + LARGEUR_TAILLE + 2 + 2)
        .max(10)
        / 2;
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                " {:<LARGEUR_DATE$}  {:<LARGEUR_ACTION$}  {}  {:>LARGEUR_TAILLE$}  Résultat",
                "Date",
                "Action",
                ajuster("Élément", largeur_nom),
                "Taille"
            ),
            Style::new().dim(),
        )),
        entete,
    );

    let lignes: Vec<Line> = if app.journal.is_empty() {
        vec![Line::from(Span::styled(
            " Aucune action pour l'instant.",
            Style::new().dim(),
        ))]
    } else {
        let home = Environnement::actuel().map(|e| e.home);
        // Sous une commande, son texte (E3-11) ; sous une action faite, la
        // commande qui la défait (E5-12).
        app.journal
            .iter()
            .flat_map(|e| {
                // Docker note déjà la commande comme élément : pas deux fois.
                let lancee = e
                    .commande
                    .as_ref()
                    .filter(|c| e.chemin.as_os_str() != c.as_str())
                    .map(|commande| {
                        Line::from(Span::styled(
                            format!(
                                " {:LARGEUR_DATE$}  $ {}",
                                "",
                                format::nom_affichable(commande)
                            ),
                            Style::new().dim(),
                        ))
                    });
                let recette = match (&e.resultat, &e.reinstaller) {
                    (Resultat::Fait { .. }, Some(commande)) => Some(Line::from(Span::styled(
                        format!(
                            " {:LARGEUR_DATE$}  ↻ {}",
                            "",
                            format::nom_affichable(commande)
                        ),
                        Style::new().dim(),
                    ))),
                    _ => None,
                };
                std::iter::once(ligne(e, largeur_nom, home.as_deref(), app))
                    .chain(lancee)
                    .chain(recette)
            })
            .collect()
    };
    // Défilement commun aux onglets (↑↓, molette).
    let nb_lignes = u16::try_from(lignes.len()).unwrap_or(u16::MAX);
    app.defilement_max = nb_lignes.saturating_sub(liste.height);
    app.defilement = app.defilement.min(app.defilement_max);
    frame.render_widget(Paragraph::new(lignes).scroll((app.defilement, 0)), liste);

    ligne_cliquable(
        frame,
        barre,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Voir la corbeille", Action::OuvrirCorbeille, false),
            (Span::raw("  "), None),
            bouton(app, "Vider la corbeille…", Action::ViderLaCorbeille, false),
            (Span::styled("   c corbeille", Style::new().dim()), None),
        ],
        zones,
    );
}

/// « [Actions (n)]  Évolution (n scans) », cliquables.
fn dessiner_sous_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let scans = app.evolution.scans.len();
    let titres = [
        (
            SousOngletJournal::Actions,
            format!("Actions ({})", app.journal.len()),
        ),
        (
            SousOngletJournal::Evolution,
            format!("Évolution ({scans} scan{})", format::pluriel(scans)),
        ),
    ];
    let mut spans = vec![Span::raw(" ")];
    let mut x = zone.x + 1;
    for (sous_onglet, titre) in titres {
        let choisi = sous_onglet == app.sous_onglet_journal;
        let texte = if choisi {
            format!("[{titre}]")
        } else {
            format!(" {titre} ")
        };
        let largeur = u16::try_from(texte.chars().count()).unwrap_or(0);
        if x + largeur <= zone.right() {
            zones.ajouter(
                Rect::new(x, zone.y, largeur, 1),
                Cible::SousOngletJournal(sous_onglet),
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
    frame.render_widget(Line::from(spans), zone);
}

/// Une ligne : date locale, action, élément, taille, résultat.
fn ligne(
    entree: &Entree,
    largeur_nom: usize,
    home: Option<&std::path::Path>,
    app: &App,
) -> Line<'static> {
    let date = chrono::DateTime::from_timestamp(entree.date, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format(format::FORMAT_DATE_HEURE)
                .to_string()
        })
        .unwrap_or_default();
    let debut = format!(
        " {date:<LARGEUR_DATE$}  {:<LARGEUR_ACTION$}  {}  {:>LARGEUR_TAILLE$}  ",
        ajuster(&entree.action, LARGEUR_ACTION),
        colonne::chemin(&abreger(&entree.chemin, home), largeur_nom, app.decalage),
        format::taille(entree.taille)
    );
    let resultat = match &entree.resultat {
        Resultat::Fait { .. } => Span::styled(
            "fait",
            Style::new().fg(app.palette.couleur_risque(Risque::Regenerable)),
        ),
        Resultat::Refuse { raison } => Span::styled(
            format!("refusé : {}", format::nom_affichable(raison)),
            Style::new().fg(app.palette.couleur_risque(Risque::AVerifier)),
        ),
    };
    Line::from(vec![Span::raw(debut), resultat])
}

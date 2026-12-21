//! Dessin de l'onglet Applications (E10) : Paquets, Jeux, À la main, et
//! une fiche qui dit comment chaque appli a été reconnue, ses traces et
//! la méthode pour l'enlever.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use super::app::App;
use super::colonne;
use super::onglet_applis::{LectureApplis, LigneApplis, SousOngletApplis};
use super::vue_explorateur::{Case, ajuster, largeur_fiche, span_case};
use super::zones::{Cible, Zones};
use crate::applis::{self, Appli, Methode, Origine};
use crate::format;
use crate::panier::Etat;
use crate::textes;

/// Largeur de « ␣[x]␣▸␣ » devant le nom d'une appli.
const DEBUT_APPLI: usize = 7;
/// Largeur de « ␣␣␣␣[x]␣●␣ » devant une trace.
const DEBUT_TRACE: usize = 10;

const LARGEUR_ORIGINE: usize = 11;
const LARGEUR_TAILLE: usize = 10;
const LARGEUR_DERNIERE: usize = 16;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    // Les installations manuelles se mesurent après la lecture (L6-7).
    let t = textes::t();
    let titre = match app.applis.mesure_en_cours() {
        Some((faites, total)) => format!(" {} ", t.mesure_applis(faites, total)),
        None => format!(" {} ", t.titre_applis()),
    };
    let cadre = Block::bordered().title(titre);
    let interieur = cadre.inner(liste);
    frame.render_widget(cadre, liste);
    let [titres, entete, corps] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(interieur);
    if !matches!(app.applis.lecture, LectureApplis::Prete(_)) {
        frame.render_widget(Paragraph::new(format!(" {}", t.lecture_applis())), titres);
        return;
    }
    dessiner_sous_onglets(frame, titres, app, zones);
    let sous_onglet = app.applis.sous_onglet;
    let largeur = usize::from(corps.width);
    let derniere_colonne = t.derniere_colonne_applis(sous_onglet);
    let [col_nom, col_origine, col_taille] = t.colonnes_applis();
    // Sur un petit écran, le nom garde 14 colonnes : la dernière colonne
    // (Traces ou Dernière partie), puis Origine s'effacent (redites dans la
    // fiche). Sur un grand, le nom est borné.
    let dispo = largeur.saturating_sub(DEBUT_APPLI + 2 + LARGEUR_TAILLE);
    let derniere = if dispo >= 14 + LARGEUR_ORIGINE + 2 + LARGEUR_DERNIERE {
        LARGEUR_DERNIERE
    } else {
        0
    };
    let espace_derniere = if derniere > 0 { 2 } else { 0 };
    let reste = dispo - derniere - espace_derniere;
    let origine = if reste >= 14 + LARGEUR_ORIGINE {
        LARGEUR_ORIGINE
    } else {
        0
    };
    let place = (reste - origine).min(super::vue_explorateur::NOM_MAX);
    // Une trace occupe le nom et la colonne Origine.
    let place_trace = (DEBUT_APPLI + place + 2 + origine).saturating_sub(DEBUT_TRACE);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "{:DEBUT_APPLI$}{}  {}{:>LARGEUR_TAILLE$}{:espace_derniere$}{}",
                "",
                ajuster(col_nom, place),
                ajuster(col_origine, origine),
                col_taille,
                "",
                ajuster(derniere_colonne, derniere)
            ),
            Style::new().dim(),
        )),
        entete,
    );
    let maintenant = format::maintenant();
    let liste = app.applis.liste(sous_onglet);
    let mut cases = Vec::new();
    let lignes: Vec<Line<'static>> = app
        .applis
        .lignes(sous_onglet)
        .into_iter()
        .map(|ligne| match ligne {
            LigneApplis::Appli(i) => {
                let a = &liste[i];
                let desinstalle = app.applis.desinstalle(sous_onglet, i);
                let case = case_appli(app, a);
                cases.push((case, 1));
                let fleche = if a.traces.is_empty() {
                    " "
                } else if app.applis.deplies[sous_onglet.rang()].contains(&i) {
                    "▾"
                } else {
                    "▸"
                };
                let derniere_valeur = match sous_onglet {
                    SousOngletApplis::Jeux => a
                        .derniere_partie
                        .map(|t| format::il_y_a(t, maintenant))
                        .unwrap_or_default(),
                    SousOngletApplis::Restes => a
                        .modifie
                        .map(|t| format::il_y_a(t, maintenant))
                        .unwrap_or_default(),
                    _ if a.traces.is_empty() => String::new(),
                    _ => format::taille(a.taille_traces()),
                };
                let nom = if desinstalle {
                    t.desinstalle_marque(&a.nom)
                } else {
                    a.nom.clone()
                };
                Line::from(vec![
                    Span::raw(" "),
                    span_case(case, app.palette),
                    Span::raw(format!(" {fleche} ")),
                    Span::styled(
                        colonne::nom(&nom, place, app.decalage),
                        if desinstalle {
                            Style::new().dim()
                        } else {
                            Style::new()
                        },
                    ),
                    Span::raw("  "),
                    Span::styled(ajuster(a.origine.nom(), origine), Style::new().dim()),
                    if a.taille_a_venir {
                        Span::styled(
                            format!("{:>LARGEUR_TAILLE$}", t.mesure_court()),
                            Style::new().dim(),
                        )
                    } else {
                        Span::raw(format!("{:>LARGEUR_TAILLE$}", format::taille(a.taille)))
                    },
                    Span::raw(" ".repeat(espace_derniere)),
                    Span::styled(ajuster(&derniere_valeur, derniere), Style::new().dim()),
                ])
            }
            LigneApplis::Trace(i, t) => {
                let trace = &liste[i].traces[t];
                let case = match app.panier.etat(&trace.chemin) {
                    Etat::Coche => Case::Cochee,
                    Etat::Couvert(_) => Case::Couverte,
                    Etat::Absent => Case::Vide,
                };
                cases.push((case, 4));
                Line::from(vec![
                    Span::raw("    "),
                    span_case(case, app.palette),
                    Span::styled(
                        format!(" {} ", trace.risque.symbole()),
                        Style::new().fg(app.palette.couleur_risque(trace.risque)),
                    ),
                    Span::raw(colonne::chemin(
                        &format!("{} ({})", court(app, &trace.chemin), trace.nature.libelle()),
                        place_trace,
                        app.decalage,
                    )),
                    Span::raw(format!("{:>LARGEUR_TAILLE$}", format::taille(trace.taille))),
                ])
            }
        })
        .collect();
    if lignes.is_empty() {
        frame.render_widget(
            // Une marge à gauche sur toutes les lignes, même coupées
            // (AUDIT L4-4) : une espace en tête du texte n'en donnait qu'à
            // la première.
            Paragraph::new(t.applis_vide(app.applis.sous_onglet, app.applis.tous_les_paquets))
                .block(Block::new().padding(Padding::horizontal(1)))
                .wrap(Wrap { trim: true }),
            corps,
        );
    } else {
        dessiner_lignes(frame, corps, app, zones, lignes, &cases);
    }
    if fiche.width > 0 {
        let cadre = Block::bordered()
            .title(format!(" {} ", t.titre_fiche()))
            .padding(Padding::horizontal(1));
        frame.render_widget(
            Paragraph::new(lignes_fiche(app))
                .block(cadre)
                .wrap(Wrap { trim: false }),
            fiche,
        );
    }
}

fn dessiner_sous_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let t = textes::t();
    let titres = [
        SousOngletApplis::Paquets,
        SousOngletApplis::Jeux,
        SousOngletApplis::Manuelles,
        SousOngletApplis::Restes,
    ]
    .map(|o| {
        let n = if o == SousOngletApplis::Paquets {
            app.applis.visibles(o).len()
        } else {
            app.applis.liste(o).len()
        };
        (o, t.sous_onglet_applis(o, n))
    });
    // Trop large (petit écran) : le nombre seulement pour le sous-onglet
    // choisi, les autres réduits à leur nom.
    let largeur_totale: usize = 1 + titres
        .iter()
        .map(|(_, t)| t.chars().count() + 3)
        .sum::<usize>();
    let titres = titres.map(|(sous_onglet, titre)| {
        if largeur_totale > usize::from(zone.width) && sous_onglet != app.applis.sous_onglet {
            (
                sous_onglet,
                t.sous_onglet_applis_court(sous_onglet).to_string(),
            )
        } else {
            (sous_onglet, titre)
        }
    });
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
    // Le filtre des paquets, s'il reste la place (la barre du bas a `t`).
    let occupe = usize::from(x.saturating_sub(zone.x));
    let filtre = t.filtre_paquets(app.applis.tous_les_paquets);
    if app.applis.sous_onglet == SousOngletApplis::Paquets
        && occupe + filtre.width() <= usize::from(zone.width)
    {
        spans.push(Span::styled(filtre, Style::new().dim()));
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
    cases: &[(Case, u16)],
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
        if let Some(&(case, decalage)) = cases.get(i)
            && case != Case::Aucune
        {
            zones.ajouter(Rect::new(rect.x + decalage, y, 3, 1), Cible::Case(i));
        }
    }
}

/// La case d'une appli : seulement pour celles qui s'enlèvent par le
/// panier ; cochée quand son dossier y est.
fn case_appli(app: &App, appli: &Appli) -> Case {
    if !appli.origine.par_corbeille() {
        return Case::Aucune;
    }
    match appli.chemin.as_ref().map(|c| app.panier.etat(c)) {
        Some(Etat::Coche) => Case::Cochee,
        Some(Etat::Couvert(_)) => Case::Couverte,
        Some(Etat::Absent) => Case::Vide,
        None => Case::Aucune,
    }
}

/// La fiche d'un reste d'appli désinstallée (E3-6, partie C) : une
/// supposition, qui se vérifie avant de cocher.
fn fiche_reste(app: &App, appli: &Appli, mut lignes: Vec<Line<'static>>) -> Vec<Line<'static>> {
    let t = textes::t();
    let maintenant = format::maintenant();
    let attention = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    if let Some(m) = appli.modifie {
        lignes.push(Line::from(t.modifie_il_y_a(&format::il_y_a(m, maintenant))));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(vec![
        Span::styled("▲ ", attention),
        Span::raw(t.suppose(&appli.raison)),
    ]));
    lignes.push(Line::from(Span::styled(
        t.reste_prudence(),
        Style::new().dim(),
    )));
    lignes.push(Line::default());
    lignes.push(Line::from(
        t.dossiers_taille(&format::taille(appli.taille_traces())),
    ));
    for trace in &appli.traces {
        lignes.push(Line::from(vec![
            Span::styled(format!("{} ", trace.risque.symbole()), attention),
            Span::raw(format!(
                "{} ({})",
                format::taille(trace.taille),
                trace.nature.libelle()
            )),
        ]));
        lignes.push(Line::from(format!("  {}", court(app, &trace.chemin))));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        t.reste_consigne(),
        Style::new().dim(),
    )));
    lignes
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
            let liste = inv.gestionnaires.join(", ");
            lignes.push(Line::from(textes::t().gestionnaires_trouves(
                (!liste.is_empty()).then_some(liste.as_str()),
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
    let t = textes::t();
    let maintenant = format::maintenant();
    let mut entete = vec![appli.origine.nom().to_string()];
    entete.extend(appli.version.clone());
    entete.push(if appli.taille_a_venir {
        t.taille_en_mesure().to_string()
    } else {
        format::taille(appli.taille)
    });
    let mut lignes = vec![
        Line::from(Span::styled(appli.nom.clone(), Style::new().bold())),
        Line::from(entete.join(" · ")),
    ];
    if appli.id != appli.nom {
        lignes.push(Line::from(Span::styled(
            t.identifiant(&appli.id),
            Style::new().dim(),
        )));
    }
    if let Some(note) = &appli.note {
        lignes.push(Line::from(Span::styled(
            note.clone(),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
        )));
    }
    if let Some(quand) = appli.derniere_partie {
        lignes.push(Line::from(
            t.derniere_partie(&format::il_y_a(quand, maintenant)),
        ));
    }
    if let Some(c) = &appli.chemin {
        lignes.push(Line::from(Span::styled(court(app, c), Style::new().dim())));
    }
    if appli.origine == Origine::Reste {
        return fiche_reste(app, appli, lignes);
    }
    lignes.push(Line::default());
    lignes.push(Line::from(t.reconnue(&appli.raison)));
    lignes.push(Line::default());
    if appli.traces.is_empty() {
        lignes.push(Line::from(Span::styled(
            t.aucune_trace(),
            Style::new().dim(),
        )));
    } else {
        lignes.push(Line::from(
            t.traces_taille(&format::taille(appli.taille_traces())),
        ));
        // Le symbole, la taille et la nature, puis le chemin en retrait :
        // un long chemin passe ainsi à la ligne sans laisser le symbole seul.
        for trace in &appli.traces {
            lignes.push(Line::from(vec![
                Span::styled(
                    format!("{} ", trace.risque.symbole()),
                    Style::new().fg(app.palette.couleur_risque(trace.risque)),
                ),
                Span::raw(format!(
                    "{} ({})",
                    format::taille(trace.taille),
                    trace.nature.libelle()
                )),
            ]));
            lignes.push(Line::from(format!("  {}", court(app, &trace.chemin))));
        }
    }
    lignes.push(Line::default());
    let rang = app.applis.rang_choisi().unwrap_or(usize::MAX);
    if app.applis.desinstalle(app.applis.sous_onglet, rang) {
        lignes.push(Line::from(Span::styled(
            t.desinstalle_session(),
            Style::new().bold(),
        )));
        lignes.push(Line::from(Span::styled(
            t.traces_restent(),
            Style::new().dim(),
        )));
        return lignes;
    }
    let path = app
        .chemins_programmes
        .clone()
        .or_else(|| std::env::var_os("PATH"))
        .unwrap_or_default();
    let methode = applis::methode(appli, &path);
    lignes.push(Line::from(t.pour_l_enlever()));
    lignes.push(Line::from(Span::styled(
        methode.texte(),
        Style::new().bold(),
    )));
    let consigne = match &methode {
        Methode::Commande(arguments) if arguments.first().is_some_and(|a| a == "sudo") => {
            Some(t.consigne_sudo())
        }
        Methode::Commande(_) => Some(t.consigne_commande()),
        Methode::Lanceur(_) if appli.origine == Origine::Steam => Some(t.consigne_steam()),
        Methode::Lanceur(_) => None,
        Methode::Corbeille => Some(t.consigne_corbeille()),
        Methode::Finder => Some(t.consigne_finder()),
    };
    if let Some(c) = consigne {
        lignes.push(Line::from(Span::styled(c, Style::new().dim())));
    }
    lignes
}

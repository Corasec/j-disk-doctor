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
    let titre = match app.applis.mesure_en_cours() {
        Some((faites, total)) => format!(" Applications · mesure : {faites} sur {total} "),
        None => " Applications ".to_string(),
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
        SousOngletApplis::Restes => "Modifié",
        _ => "Traces",
    };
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
                ajuster("Nom", place),
                ajuster("Origine", origine),
                "Taille",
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
                    format!("{} (désinstallé)", a.nom)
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
                            format!("{:>LARGEUR_TAILLE$}", "mesure…"),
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
                        &format!("{} ({})", court(app, &trace.chemin), trace.nature),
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
            Paragraph::new(message_vide(app))
                .block(Block::new().padding(Padding::horizontal(1)))
                .wrap(Wrap { trim: true }),
            corps,
        );
    } else {
        dessiner_lignes(frame, corps, app, zones, lignes, &cases);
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
            "Aucun paquet n'apporte de lanceur au menu. t : voir tous les paquets installés à la demande."
                .into()
        }
        SousOngletApplis::Paquets => "Aucun gestionnaire de paquets reconnu.".into(),
        SousOngletApplis::Jeux => {
            "Aucun jeu trouvé (Steam, Lutris, Heroic, Bottles, Wine, itch, Minecraft).".into()
        }
        SousOngletApplis::Manuelles => {
            "Rien d'installé à la main (/opt, ~/Applications, AppImage, lanceurs sans paquet)."
                .into()
        }
        SousOngletApplis::Restes => {
            "Aucun reste d'appli désinstallée de plus de 1 Mo dans ~/.config, ~/.cache et ~/.local/share."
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
        (
            SousOngletApplis::Restes,
            format!(
                "Restes ({})",
                app.applis.liste(SousOngletApplis::Restes).len()
            ),
        ),
    ];
    // Trop large (petit écran) : le nombre seulement pour le sous-onglet
    // choisi, les autres réduits à leur nom.
    let largeur_totale: usize = 1 + titres
        .iter()
        .map(|(_, t)| t.chars().count() + 3)
        .sum::<usize>();
    let titres = titres.map(|(sous_onglet, titre)| {
        if largeur_totale > usize::from(zone.width) && sous_onglet != app.applis.sous_onglet {
            let court = titre.split(" (").next().unwrap_or(&titre).to_string();
            (sous_onglet, court)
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
    let filtre = if app.applis.tous_les_paquets {
        " · tous ceux installés à la demande (t)"
    } else {
        " · ceux du menu (t : tous)"
    };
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
    let maintenant = format::maintenant();
    let attention = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    if let Some(t) = appli.modifie {
        lignes.push(Line::from(format!(
            "modifié {}",
            format::il_y_a(t, maintenant)
        )));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(vec![
        Span::styled("▲ ", attention),
        Span::raw(format!("Supposé : {}.", appli.raison)),
    ]));
    lignes.push(Line::from(Span::styled(
        "Un logiciel que l'inventaire ne voit pas (compilé, lancé par un script…) peut encore s'en servir. Une modification récente le laisse penser.",
        Style::new().dim(),
    )));
    lignes.push(Line::default());
    lignes.push(Line::from(format!(
        "Dossiers ({}) :",
        format::taille(appli.taille_traces())
    )));
    for t in &appli.traces {
        lignes.push(Line::from(vec![
            Span::styled(format!("{} ", t.risque.symbole()), attention),
            Span::raw(format!("{} ({})", format::taille(t.taille), t.nature)),
        ]));
        lignes.push(Line::from(format!("  {}", court(app, &t.chemin))));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        "→ puis Espace sur un dossier : au panier (rien n'est coché d'avance) ; o : l'ouvrir pour regarder.",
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
    entete.push(if appli.taille_a_venir {
        "taille en cours de mesure".to_string()
    } else {
        format::taille(appli.taille)
    });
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
            "dernière partie {}",
            format::il_y_a(t, maintenant)
        )));
    }
    if let Some(c) = &appli.chemin {
        lignes.push(Line::from(Span::styled(court(app, c), Style::new().dim())));
    }
    if appli.origine == Origine::Reste {
        return fiche_reste(app, appli, lignes);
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
        // Le symbole, la taille et la nature, puis le chemin en retrait :
        // un long chemin passe ainsi à la ligne sans laisser le symbole seul.
        for t in &appli.traces {
            lignes.push(Line::from(vec![
                Span::styled(
                    format!("{} ", t.risque.symbole()),
                    Style::new().fg(app.palette.couleur_risque(t.risque)),
                ),
                Span::raw(format!("{} ({})", format::taille(t.taille), t.nature)),
            ]));
            lignes.push(Line::from(format!("  {}", court(app, &t.chemin))));
        }
    }
    lignes.push(Line::default());
    let rang = app.applis.rang_choisi().unwrap_or(usize::MAX);
    if app.applis.desinstalle(app.applis.sous_onglet, rang) {
        lignes.push(Line::from(Span::styled(
            "Désinstallé pendant cette session.",
            Style::new().bold(),
        )));
        lignes.push(Line::from(Span::styled(
            "Ses traces restent : Espace sur une trace pour la mettre au panier.",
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
    lignes.push(Line::from("Pour l'enlever :"));
    lignes.push(Line::from(Span::styled(
        methode.texte(),
        Style::new().bold(),
    )));
    let consigne = match &methode {
        Methode::Commande(arguments) if arguments.first().is_some_and(|a| a == "sudo") => Some(
            "x : lancer, après confirmation ; sudo demande le mot de passe dans le terminal. Ses traces sont proposées ensuite.",
        ),
        Methode::Commande(_) => {
            Some("x : lancer, après confirmation. Ses traces sont proposées ensuite.")
        }
        Methode::Lanceur(_) if appli.origine == Origine::Steam => {
            Some("x : ouvrir sa désinstallation dans Steam, qui demande confirmation.")
        }
        Methode::Lanceur(_) => None,
        Methode::Corbeille => Some(
            "Espace : le dossier, son lanceur et ses caches ● au panier ; les autres traces se cochent une à une (→).",
        ),
    };
    if let Some(c) = consigne {
        lignes.push(Line::from(Span::styled(c, Style::new().dim())));
    }
    lignes
}

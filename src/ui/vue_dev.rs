//! Dessin de l'onglet Dev : sous-onglets Outils installés (maquette 6a) et
//! Projets (6b), chacun avec sa fiche.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use super::app::App;
use super::colonne;
use super::onglet_dev::{Git, LigneDev, LigneOutil, SousOnglet};
use super::vue_explorateur::{Case, NOM_MAX, ajuster, largeur_fiche, span_case};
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
    let [titres, reste] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(interieur);
    dessiner_sous_onglets(frame, titres, app, zones);
    match app.dev.sous_onglet {
        SousOnglet::Projets => dessiner_liste(frame, reste, app, zones),
        SousOnglet::Outils => dessiner_outils(frame, reste, app, zones),
        SousOnglet::Inutilises => dessiner_inutilises(frame, reste, app, zones),
    }
    if fiche.width > 0 {
        dessiner_fiche(frame, fiche, app);
    }
}

/// La ligne des sous-onglets : le choisi entre crochets, chacun cliquable.
fn dessiner_sous_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let taille_outils: u64 = app.dev.outils.iter().map(|g| g.taille()).sum();
    let taille_projets: u64 = app.dev.projets.iter().map(Projet::regenerable).sum();
    let taille_inutilises: u64 = app
        .dev
        .inutilises
        .iter()
        .map(|&(g, v)| app.dev.outils[g].versions[v].taille_disque)
        .sum();
    let n_projets = format::nombre(app.dev.projets.len() as u64);
    let n_inutilises = app.dev.inutilises.len();
    // Trois façons d'écrire chaque titre, de la plus longue à la plus courte.
    let titre = |sous_onglet: SousOnglet, niveau: usize| -> String {
        match (sous_onglet, niveau) {
            (SousOnglet::Outils, 0) => {
                format!("Outils installés ({})", format::taille(taille_outils))
            }
            (SousOnglet::Outils, 1) => format!("Outils ({})", format::taille(taille_outils)),
            (SousOnglet::Outils, _) => "Outils".into(),
            (SousOnglet::Projets, 0) => format!(
                "Projets ({n_projets} · {} régén.)",
                format::taille(taille_projets)
            ),
            (SousOnglet::Projets, 1) => {
                format!("Projets ({n_projets} · {})", format::taille(taille_projets))
            }
            (SousOnglet::Projets, _) => "Projets".into(),
            (SousOnglet::Inutilises, 0 | 1) => format!(
                "Inutilisés ({n_inutilises} · {})",
                format::taille(taille_inutilises)
            ),
            (SousOnglet::Inutilises, _) => "Inutilisés".into(),
        }
    };
    let ordre = [
        SousOnglet::Outils,
        SousOnglet::Projets,
        SousOnglet::Inutilises,
    ];
    // Les niveaux essayés : (niveau des autres, niveau du choisi). Sur un
    // petit écran, le sous-onglet choisi garde ses chiffres le plus longtemps.
    let niveaux = [(0, 0), (1, 1), (2, 1), (2, 2)];
    let textes = |(autres, choisi): (usize, usize)| -> Vec<(SousOnglet, String)> {
        ordre
            .iter()
            .map(|&o| {
                if o == app.dev.sous_onglet {
                    (o, format!("[{}]", titre(o, choisi)))
                } else {
                    (o, format!(" {} ", titre(o, autres)))
                }
            })
            .collect()
    };
    let largeur_de = |t: &[(SousOnglet, String)]| -> usize {
        1 + t.iter().map(|(_, s)| s.width() + 1).sum::<usize>()
    };
    let place = usize::from(zone.width);
    let titres = niveaux
        .iter()
        .map(|&n| textes(n))
        .find(|t| largeur_de(t) <= place)
        .unwrap_or_else(|| textes((2, 2)));
    let occupe = largeur_de(&titres);
    let mut spans = Vec::new();
    let mut x = zone.x + 1;
    spans.push(Span::raw(" "));
    for (sous_onglet, texte) in titres {
        let largeur = u16::try_from(texte.width()).unwrap_or(0);
        if x + largeur <= zone.right() {
            zones.ajouter(
                Rect::new(x, zone.y, largeur, 1),
                Cible::SousOngletDev(sous_onglet),
            );
        }
        x += largeur + 1;
        spans.push(if sous_onglet == app.dev.sous_onglet {
            Span::styled(texte, Style::new().bold())
        } else {
            Span::raw(texte)
        });
        spans.push(Span::raw(" "));
    }
    // Le tri, s'il reste la place (la barre du bas le dit aussi : `s`).
    let tri = format!(" · tri : {}", app.dev.tri.libelle());
    if app.dev.sous_onglet == SousOnglet::Projets && occupe + tri.width() <= place {
        spans.push(Span::styled(tri, Style::new().dim()));
    }
    if app.dev.analyse_en_cours() {
        spans.push(Span::styled(" · git…", Style::new().dim()));
    }
    frame.render_widget(Line::from(spans), zone);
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
    let [entete, corps] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(zone);

    if let Some(erreur) = &app.dev.erreur {
        frame.render_widget(
            Paragraph::new(erreur.as_str())
                .block(Block::new().padding(Padding::horizontal(1)))
                .wrap(Wrap { trim: true }),
            corps,
        );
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
    // Sur un petit écran, la colonne Activité (redite dans la fiche) s'efface
    // pour laisser au nom au moins 16 colonnes ; sur un grand, le nom est borné.
    let dispo = largeur.saturating_sub(7 + LARGEUR_GIT + LARGEUR_TAILLE + 1);
    let activite = if dispo >= 16 + LARGEUR_ACTIVITE {
        LARGEUR_ACTIVITE
    } else {
        0
    };
    let place_nom = (dispo - activite).min(NOM_MAX);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "       {}{}{:<LARGEUR_GIT$}{:>LARGEUR_TAILLE$}",
                ajuster("Projet", place_nom),
                ajuster("Activité", activite),
                "Git",
                "Régén."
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
                        // Une colonne gardée vide après le nom : un nom long ne
                        // se colle jamais à la colonne suivante (AUDIT A-9).
                        Span::styled(
                            colonne::nom(&projet.nom(), place_nom.saturating_sub(1), app.decalage),
                            Style::new().bold(),
                        ),
                        Span::raw(" "),
                        // Un projet inactif ressort : ses dossiers sont les
                        // premiers candidats (E5-11).
                        Span::styled(
                            ajuster(
                                &format::age_court(app.dev.activite(p), maintenant),
                                activite,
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
                        Span::raw(colonne::chemin(&relatif, place, app.decalage)),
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
    let largeur = usize::from(cadre.inner(zone).width);
    let lignes = match app.dev.sous_onglet {
        SousOnglet::Projets => app
            .dev
            .projet_choisi()
            .map(|p| lignes_fiche(app, p, largeur))
            .unwrap_or_default(),
        SousOnglet::Outils => app
            .dev
            .selection_outil()
            .map(|l| lignes_fiche_outil(app, l))
            .unwrap_or_default(),
        SousOnglet::Inutilises => app
            .dev
            .selection_inutilise()
            .map(|(g, v)| lignes_fiche_inutilise(app, g, v))
            .unwrap_or_default(),
    };
    frame.render_widget(
        Paragraph::new(lignes)
            .block(cadre)
            .wrap(Wrap { trim: false }),
        zone,
    );
}

/// La fiche d'un projet : où il est, son activité, git, ses dossiers
/// régénérables et comment les recréer.
pub(super) fn lignes_fiche(app: &App, p: usize, largeur: usize) -> Vec<Line<'static>> {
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
    lignes.extend(lignes_besoins(app, p));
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
        // La commande exacte qui le recrée, d'après les fichiers du projet (E5-12).
        let recette = reg.recette();
        // Sous le nom, aligné même replié (AUDIT C-5).
        let detail = format!(
            "{} · {}{}",
            reg.sorte.libelle(),
            if recette.etapes.is_empty() {
                ""
            } else {
                "↻ "
            },
            format::nom_affichable(&recette.etapes_texte())
        );
        for texte in colonne::avec_retrait(&detail, 11, largeur) {
            lignes.push(Line::from(Span::styled(texte, Style::new().dim())));
        }
        if let Some(note) = recette.note {
            for texte in colonne::avec_retrait(&format!("⚠ {note}"), 11, largeur) {
                lignes.push(Line::from(Span::styled(texte, attention)));
            }
        }
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        match app.dev.probleme_git(p) {
            // La raison est déjà dans la fiche, plus haut.
            Some(_) => "Espace : au panier, seulement les dossiers ignorés par git (le code \
                 reste) ; les autres attendent un dépôt commité et poussé.",
            None => "Espace : au panier (sur le projet : tous ses dossiers). → : les voir un par un. Un dossier suivi par git n'est jamais pris.",
        },
        Style::new().dim(),
    )));
    lignes
}

const LARGEUR_AGE: usize = 9;
const LARGEUR_PROJETS: usize = 7;

/// Le sous-onglet Outils installés (maquette 6a) : chaque outil vu par son
/// gestionnaire, puis ses versions.
fn dessiner_outils(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [entete, corps] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(zone);
    if app.dev.outils.is_empty() {
        frame.render_widget(
            Paragraph::new(
                " Aucun outil trouvé (nvm, pyenv, SDK Android, Gradle, rustup, SDKMAN, asdf…). \
                 Le scan couvre-t-il le dossier personnel, dossiers cachés compris ?",
            )
            .style(Style::new().dim())
            .wrap(Wrap { trim: false }),
            corps,
        );
        return;
    }
    let largeur = usize::from(corps.width);
    let place = largeur
        .saturating_sub(5 + LARGEUR_TAILLE + LARGEUR_AGE + LARGEUR_PROJETS + 2)
        .min(NOM_MAX);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "     {}{:>LARGEUR_TAILLE$}  {:<LARGEUR_AGE$}{:>LARGEUR_PROJETS$}",
                ajuster("Outil / version", place),
                "Taille",
                "Modifié",
                "Projets"
            ),
            Style::new().dim(),
        )),
        entete,
    );
    let lignes = app.dev.lignes_outils();
    app.dev.curseur_outils.hauteur = usize::from(corps.height);
    app.dev.curseur_outils.assurer_visible(lignes.len());
    let maintenant = format::maintenant();
    for (rang, (i, ligne)) in lignes
        .iter()
        .enumerate()
        .skip(app.dev.curseur_outils.defilement)
        .take(usize::from(corps.height))
        .enumerate()
    {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let spans = match *ligne {
            LigneOutil::Groupe(g) => {
                let groupe = &app.dev.outils[g];
                let fleche = if app.dev.replies.contains(&g) {
                    "▸"
                } else {
                    "▾"
                };
                let mut titre = groupe.titre();
                if groupe.versions.len() > 1 {
                    let mot = if groupe.outil == "Android SDK" {
                        "paquets"
                    } else {
                        "versions"
                    };
                    titre.push_str(&format!(" · {} {mot}", groupe.versions.len()));
                }
                vec![
                    Span::raw(format!(" {fleche} ")),
                    Span::styled(
                        colonne::nom(&titre, place + 2, app.decalage),
                        Style::new().bold(),
                    ),
                    Span::raw(format!(
                        "{:>LARGEUR_TAILLE$}",
                        format::taille(groupe.taille())
                    )),
                ]
            }
            LigneOutil::Version(g, v) => {
                let version = &app.dev.outils[g].versions[v];
                let mut nom = format::nom_affichable(&version.libelle);
                if version.defaut {
                    nom.push_str("  (défaut)");
                }
                vec![
                    Span::raw("     "),
                    Span::raw(colonne::nom(&nom, place, app.decalage)),
                    Span::raw(format!(
                        "{:>LARGEUR_TAILLE$}  ",
                        format::taille(version.taille_disque)
                    )),
                    Span::styled(
                        format!(
                            "{:<LARGEUR_AGE$}",
                            format::age_court(version.plus_recent, maintenant)
                        ),
                        Style::new().dim(),
                    ),
                    // Combien de projets elle peut servir (E5-9).
                    match version.utilisateurs.len() {
                        0 => Span::styled(
                            format!("{:>LARGEUR_PROJETS$}", "aucun"),
                            Style::new().dim(),
                        ),
                        n => Span::raw(format!("{n:>LARGEUR_PROJETS$}")),
                    },
                ]
            }
        };
        let cible = Cible::Ligne(i);
        let style = if i == app.dev.curseur_outils.selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(spans).style(style), rect);
        zones.ajouter(rect, cible);
    }
}

/// La fiche d'un outil ou d'une version : où, combien, par défaut ou non,
/// paquets globaux (Node), et comment le désinstaller proprement.
pub(super) fn lignes_fiche_outil(app: &App, ligne: LigneOutil) -> Vec<Line<'static>> {
    let home = Environnement::actuel().map(|e| e.home);
    let (g, v) = match ligne {
        LigneOutil::Groupe(g) => (g, None),
        LigneOutil::Version(g, v) => (g, Some(v)),
    };
    let groupe = &app.dev.outils[g];
    let Some(v) = v else {
        let mut lignes = vec![
            Line::from(Span::styled(groupe.titre(), Style::new().bold())),
            Line::from(format!(
                "{} version{} · {}",
                groupe.versions.len(),
                format::pluriel(groupe.versions.len()),
                format::taille(groupe.taille())
            )),
            Line::default(),
        ];
        for version in &groupe.versions {
            lignes.push(Line::from(format!(
                "{:>9}  {}{}",
                format::taille(version.taille_disque),
                format::nom_affichable(&version.libelle),
                if version.defaut { " (défaut)" } else { "" }
            )));
        }
        return lignes;
    };
    let version = &groupe.versions[v];
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(
                "{} {}",
                groupe.outil,
                format::nom_affichable(&version.libelle)
            ),
            Style::new().bold(),
        )),
        Line::from(format!("par {}", groupe.gestionnaire)),
        Line::from(format::nom_affichable(&abreger(
            &version.chemin,
            home.as_deref(),
        ))),
        Line::from(format!(
            "{} · modifié {}",
            format::taille(version.taille_disque),
            super::vue_explorateur::date(version.plus_recent)
        )),
    ];
    if version.defaut {
        lignes.push(Line::from("Version par défaut du gestionnaire."));
    }
    if !version.globaux.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(format!(
            "Paquets globaux ({}) :",
            version.globaux.len()
        )));
        lignes.push(Line::from(Span::styled(
            version.globaux.join(", "),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    if groupe.systeme {
        lignes.push(Line::from(
            "Installé par la distribution : à désinstaller avec son gestionnaire de paquets, \
             jamais à la main.",
        ));
    } else if version.desinstaller.is_empty() {
        lignes.push(Line::from(
            "Pas de commande officielle : le dossier lui-même peut partir à la corbeille.",
        ));
    } else {
        lignes.push(Line::from("Désinstaller proprement :"));
        lignes.push(Line::from(Span::styled(
            crate::commande::texte_shell(&version.desinstaller),
            Style::new().fg(app.palette.accent()),
        )));
        lignes.push(ligne_reinstaller(&version.reinstaller));
    }
    lignes.push(Line::default());
    lignes.extend(lignes_utilisateurs(app, groupe, version));
    lignes
}

/// Comment remettre une version désinstallée (E5-12), ou pourquoi on ne
/// le peut pas.
fn ligne_reinstaller(reinstaller: &[String]) -> Line<'static> {
    Line::from(Span::styled(
        if reinstaller.is_empty() {
            "Pas de commande pour la réinstaller : son contenu serait perdu.".to_string()
        } else {
            format!(
                "↻ Réinstaller : {}",
                crate::commande::texte_shell(reinstaller)
            )
        },
        Style::new().dim(),
    ))
}

/// Les projets qu'une version peut servir, avec ce qu'ils demandent et où.
fn lignes_utilisateurs(
    app: &App,
    groupe: &crate::dev::outils::Groupe,
    version: &crate::dev::outils::Installe,
) -> Vec<Line<'static>> {
    let maintenant = format::maintenant();
    if version.utilisateurs.is_empty() {
        let mut lignes = vec![Line::from("Aucun projet ne la demande.")];
        if version.defaut {
            lignes.push(Line::from(Span::styled(
                "C'est la version par défaut : celle des projets qui ne précisent rien.",
                Style::new().dim(),
            )));
        }
        return lignes;
    }
    let mut lignes = vec![Line::from(format!(
        "Utilisée par {} projet{} :",
        version.utilisateurs.len(),
        format::pluriel(version.utilisateurs.len())
    ))];
    for &p in &version.utilisateurs {
        let projet = &app.dev.projets[p];
        let demandes: Vec<String> = app.dev.besoins[p]
            .iter()
            .filter(|b| b.satisfait_par(groupe, version))
            .map(|b| format!("{} dans {}", b.texte, b.source))
            .collect();
        lignes.push(Line::from(format!(
            "• {} ({})",
            format::nom_affichable(&projet.nom()),
            format::age_court(app.dev.activite(p), maintenant)
        )));
        if !demandes.is_empty() {
            lignes.push(Line::from(Span::styled(
                format!("  {}", demandes.join(", ")),
                Style::new().dim(),
            )));
        }
    }
    lignes
}

/// Les outils que demande un projet, et la version installée qui y répond
/// (ou ⚠ si aucune).
fn lignes_besoins(app: &App, p: usize) -> Vec<Line<'static>> {
    let besoins = &app.dev.besoins[p];
    if besoins.is_empty() {
        return Vec::new();
    }
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let mut lignes = vec![
        Line::default(),
        Line::from(Span::styled("Outils demandés :", Style::new().bold())),
    ];
    for besoin in besoins {
        let installees: Vec<String> = app
            .dev
            .outils
            .iter()
            .flat_map(|g| {
                g.versions
                    .iter()
                    .filter(|v| besoin.satisfait_par(g, v))
                    .map(|v| {
                        format!(
                            "{} ({})",
                            format::nom_affichable(&v.libelle),
                            g.gestionnaire
                        )
                    })
            })
            .collect();
        // `platforms;android-34` se suffit ; sinon « Node 16 ».
        let quoi = if besoin.outil == "Android SDK" {
            besoin.texte.clone()
        } else {
            format!("{} {}", besoin.outil, besoin.texte)
        };
        // La source en court : le fichier, et son dossier s'il y en a un
        // (`app/build.gradle`, pas `gradle/wrapper/…`).
        let source = besoin
            .source
            .rsplit('/')
            .next()
            .filter(|_| besoin.source.matches('/').count() > 1)
            .unwrap_or(&besoin.source);
        lignes.push(Line::from(vec![
            Span::raw(format::nom_affichable(&quoi)),
            Span::styled(format!(" ({source})"), Style::new().dim()),
        ]));
        lignes.push(if installees.is_empty() {
            Line::from(Span::styled("  ⚠ pas installé (ou pas repéré)", attention))
        } else {
            Line::from(Span::styled(
                format!("  → {}", installees.join(", ")),
                Style::new().dim(),
            ))
        });
    }
    lignes
}

/// Le sous-onglet Inutilisés (maquette 6c) : à plat, du plus gros au plus
/// petit, avec la case du panier.
fn dessiner_inutilises(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [entete, corps] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(zone);
    if app.dev.inutilises.is_empty() {
        frame.render_widget(
            Paragraph::new(
                " Rien à proposer. Une version n'apparaît ici que si aucun projet ne peut \
                 l'utiliser, alors que son outil est demandé par d'autres projets ; jamais la \
                 version par défaut, ni celle du système. La fiche de l'onglet Outils installés \
                 dit pourquoi une version est gardée.",
            )
            .style(Style::new().dim())
            .wrap(Wrap { trim: false }),
            corps,
        );
        return;
    }
    // La colonne Outil se réduit sur un petit écran (la version garde 16
    // colonnes) ; la version est bornée sur un grand.
    let largeur = usize::from(corps.width);
    let dispo = largeur.saturating_sub(7 + LARGEUR_TAILLE + 1);
    let largeur_outil = dispo.saturating_sub(16).min(26);
    let place = (dispo - largeur_outil).min(NOM_MAX);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "       {}{}{:>LARGEUR_TAILLE$}",
                ajuster("Version", place),
                ajuster("Outil", largeur_outil),
                "Taille"
            ),
            Style::new().dim(),
        )),
        entete,
    );
    let n = app.dev.inutilises.len();
    app.dev.curseur_inutilises.hauteur = usize::from(corps.height);
    app.dev.curseur_inutilises.assurer_visible(n);
    for (rang, (i, &(g, v))) in app
        .dev
        .inutilises
        .iter()
        .enumerate()
        .skip(app.dev.curseur_inutilises.defilement)
        .take(usize::from(corps.height))
        .enumerate()
    {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let groupe = &app.dev.outils[g];
        let version = &groupe.versions[v];
        let case = if app.panier.etat(&version.chemin) != Etat::Absent {
            Case::Cochee
        } else {
            Case::Vide
        };
        let spans = vec![
            Span::raw(" "),
            span_case(case, app.palette),
            Span::raw("   "),
            Span::raw(colonne::nom(
                &version.libelle,
                place.saturating_sub(1),
                app.decalage,
            )),
            Span::raw(" "),
            Span::styled(ajuster(&groupe.titre(), largeur_outil), Style::new().dim()),
            Span::raw(format!(
                "{:>LARGEUR_TAILLE$}",
                format::taille(version.taille_disque)
            )),
        ];
        let cible = Cible::Ligne(i);
        let style = if i == app.dev.curseur_inutilises.selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(spans).style(style), rect);
        zones.ajouter(rect, cible);
        zones.ajouter(Rect::new(rect.x + 1, y, 3, 1), Cible::Case(i));
    }
}

/// La fiche d'une version inutilisée : pourquoi elle est proposée, et
/// comment s'en défaire (commande officielle, sinon corbeille).
fn lignes_fiche_inutilise(app: &App, g: usize, v: usize) -> Vec<Line<'static>> {
    let groupe = &app.dev.outils[g];
    let version = &groupe.versions[v];
    let home = Environnement::actuel().map(|e| e.home);
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(
                "{} {}",
                groupe.outil,
                format::nom_affichable(&version.libelle)
            ),
            Style::new().bold(),
        )),
        Line::from(format!("par {}", groupe.gestionnaire)),
        Line::from(format::nom_affichable(&abreger(
            &version.chemin,
            home.as_deref(),
        ))),
        Line::from(format!(
            "{} · modifié {}",
            format::taille(version.taille_disque),
            super::vue_explorateur::date(version.plus_recent)
        )),
        Line::default(),
    ];
    if version.libelle.starts_with("system-images;") {
        lignes.push(Line::from("Aucun émulateur (AVD) ne l'utilise."));
    } else {
        lignes.push(Line::from(
            "Aucun projet ne peut l'utiliser. Les projets demandent :",
        ));
        let demandes =
            crate::dev::inutilises::demandes_de_la_famille(&app.dev.outils, &app.dev.besoins, g, v);
        for (p, besoin) in demandes.iter().take(6) {
            lignes.push(Line::from(Span::styled(
                format!(
                    "• {} {} ({})",
                    format::nom_affichable(&app.dev.projets[*p].nom()),
                    besoin.texte,
                    besoin.source.rsplit('/').next().unwrap_or_default()
                ),
                Style::new().dim(),
            )));
        }
        if demandes.len() > 6 {
            lignes.push(Line::from(Span::styled(
                format!("… et {} autres", demandes.len() - 6),
                Style::new().dim(),
            )));
        }
    }
    lignes.push(Line::default());
    match app.preparer_desinstallation(g, v) {
        Ok(demande) => {
            lignes.push(Line::from("x : lancer la commande officielle"));
            lignes.push(Line::from(Span::styled(
                demande.texte(),
                Style::new().fg(app.palette.accent()),
            )));
            lignes.push(ligne_reinstaller(
                &app.dev.outils[g].versions[v].reinstaller,
            ));
        }
        Err(raison) => {
            lignes.push(Line::from(format!(
                "Espace : au panier, puis à la corbeille. {raison}"
            )));
        }
    }
    lignes
}

//! Dessin de l'onglet Doublons (maquette 8) : la recherche, puis les groupes
//! et leurs copies, avec une fiche.

use std::sync::atomic::Ordering;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::App;
use super::onglet_doublons::LigneDoublons;
use super::vue::ligne_cliquable;
use super::vue_explorateur::{Case, ajuster, date, largeur_fiche, span_case};
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::doublons::Groupe;
use crate::format;
use crate::panier::Etat;
use crate::regles::Environnement;

const LARGEUR_TAILLE: usize = 10;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    let cadre = Block::bordered().title(" Doublons ");
    let interieur = cadre.inner(liste);
    frame.render_widget(cadre, liste);

    if app.doublons.recherche.is_some() {
        dessiner_recherche(frame, interieur, app, zones);
    } else if !app.doublons.faite {
        dessiner_accueil(frame, interieur, app, zones);
    } else {
        dessiner_liste(frame, interieur, app, zones);
    }
    if fiche.width > 0 {
        dessiner_fiche(frame, fiche, app);
    }
}

/// Avant toute recherche : ce qu'elle fait, et le bouton pour la lancer.
fn dessiner_accueil(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let mut lignes = vec![
        Line::default(),
        Line::from(
            " Chercher les fichiers au contenu identique, parmi ceux de l'index (1 Mo et plus).",
        ),
        Line::from(Span::styled(
            " Les fichiers sont seulement lus : rien n'est modifié. Les outils installés, les",
            Style::new().dim(),
        )),
        Line::from(Span::styled(
            " dépôts git et les caches ne sont pas examinés : leurs copies sont voulues.",
            Style::new().dim(),
        )),
        Line::default(),
    ];
    if let Some(erreur) = &app.doublons.erreur {
        lignes.push(Line::from(format!(" {erreur}")));
        lignes.push(Line::default());
    }
    let [texte, rect_bouton] = Layout::vertical([
        Constraint::Length(lignes.len() as u16),
        Constraint::Length(1),
    ])
    .areas(zone);
    frame.render_widget(Paragraph::new(lignes), texte);
    ligne_cliquable(
        frame,
        rect_bouton,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Chercher les doublons", Action::ChercherDoublons, true),
            (Span::styled("  (Entrée)", Style::new().dim()), None),
        ],
        zones,
    );
}

/// Pendant la recherche : où elle en est.
fn dessiner_recherche(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let Some(recherche) = &app.doublons.recherche else {
        return;
    };
    let a = &recherche.avancement;
    let total = a.fichiers_total.load(Ordering::Relaxed);
    let faits = a.fichiers_faits.load(Ordering::Relaxed);
    let lignes = vec![
        Line::default(),
        Line::from(Span::styled(
            " Recherche des doublons…",
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(
            " Fichiers : {} examinés sur {} · dossiers : {} sur {}",
            format::nombre(faits),
            format::nombre(total),
            format::nombre(a.dossiers_faits.load(Ordering::Relaxed)),
            format::nombre(a.dossiers_total.load(Ordering::Relaxed)),
        )),
        Line::from(format!(
            " {} lus · {} groupe(s) trouvé(s) · {}",
            format::taille(a.octets_lus.load(Ordering::Relaxed)),
            format::nombre(a.groupes.load(Ordering::Relaxed)),
            format::duree(recherche.debut.elapsed())
        )),
        Line::default(),
    ];
    let [texte, rect_bouton] = Layout::vertical([
        Constraint::Length(lignes.len() as u16),
        Constraint::Length(1),
    ])
    .areas(zone);
    frame.render_widget(Paragraph::new(lignes), texte);
    ligne_cliquable(
        frame,
        rect_bouton,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Annuler", Action::AnnulerDoublons, false),
            (Span::styled("  (Échap)", Style::new().dim()), None),
        ],
        zones,
    );
}

/// La case d'un groupe : cochée si toutes ses copies supprimables sont au panier.
fn case_groupe(groupe: &Groupe, app: &App) -> Case {
    let mut copies = groupe.copies_supprimables().peekable();
    if copies.peek().is_none() {
        return Case::Aucune;
    }
    if copies.all(|c| app.panier.etat(&c.chemin) != Etat::Absent) {
        Case::Cochee
    } else {
        Case::Vide
    }
}

fn dessiner_liste(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [resume, corps] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(zone);
    let onglet = &app.doublons;
    let nombre = onglet.groupes.len();
    let partiel = if onglet.interrompue {
        " (recherche annulée : résultats partiels)"
    } else {
        ""
    };
    let titre = format!(
        " {} groupe{} · {} récupérables{partiel}",
        format::nombre(nombre as u64),
        if nombre > 1 { "s" } else { "" },
        format::taille(onglet.total())
    );
    let largeur_titre = u16::try_from(titre.chars().count()).unwrap_or(0);
    let [rect_titre, rect_bouton] =
        Layout::horizontal([Constraint::Length(largeur_titre), Constraint::Min(0)]).areas(resume);
    frame.render_widget(
        Line::from(Span::styled(titre, Style::new().bold())),
        rect_titre,
    );
    ligne_cliquable(
        frame,
        rect_bouton,
        {
            let mut boutons = vec![
                (Span::raw("  "), None),
                bouton(app, "Relancer", Action::ChercherDoublons, false),
            ];
            if !onglet.groupes.is_empty() {
                // Libellé selon l'état : tout est-il déjà au panier ?
                let tout = onglet.groupes.iter().all(|g| {
                    g.copies_supprimables()
                        .all(|c| app.panier.etat(&c.chemin) != Etat::Absent)
                });
                let libelle = if tout {
                    "Tout retirer du panier"
                } else {
                    "Tout au panier"
                };
                boutons.push((Span::raw("  "), None));
                boutons.push(bouton(app, libelle, Action::ToutAuPanier, false));
                boutons.push((Span::styled(" (A)", Style::new().dim()), None));
            }
            boutons
        },
        zones,
    );

    if onglet.groupes.is_empty() {
        frame.render_widget(
            Paragraph::new(" Aucun doublon trouvé dans vos fichiers.").style(Style::new().dim()),
            corps,
        );
        return;
    }

    let lignes = onglet.lignes();
    app.doublons.curseur.hauteur = usize::from(corps.height);
    app.doublons.curseur.assurer_visible(lignes.len());
    let home = Environnement::actuel().map(|e| e.home);
    let onglet = &app.doublons;
    let largeur = usize::from(corps.width);
    for (rang, (i, ligne)) in lignes
        .iter()
        .enumerate()
        .skip(onglet.curseur.defilement)
        .take(usize::from(corps.height))
        .enumerate()
    {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let (spans, case, decalage) = match *ligne {
            LigneDoublons::Groupe(g) => {
                let groupe = &onglet.groupes[g];
                let case = case_groupe(groupe, app);
                let fleche = if onglet.deplies.contains(&g) {
                    "▾"
                } else {
                    "▸"
                };
                let mut nom = groupe
                    .exemplaire_garde()
                    .chemin
                    .file_name()
                    .map(|n| format::nom_affichable(&n.to_string_lossy()))
                    .unwrap_or_default();
                // Un dossier se reconnaît à la barre finale, comme dans `ls -F`.
                if groupe.est_dossier() {
                    nom.push('/');
                }
                let gain = format!("gain {}", format::taille(groupe.gain()));
                let place = largeur.saturating_sub(5 + 2 + gain.chars().count() + 7);
                (
                    vec![
                        Span::raw(" "),
                        span_case(case, app.palette),
                        Span::raw(format!(" {fleche} ")),
                        Span::styled(ajuster(&nom, place), Style::new().bold()),
                        Span::styled(format!(" ×{:<4}", groupe.copies.len()), Style::new().dim()),
                        Span::raw(gain),
                    ],
                    case,
                    1,
                )
            }
            LigneDoublons::Copie(g, c) => {
                let groupe = &onglet.groupes[g];
                let copie = &groupe.copies[c];
                let (marque, case) = if c == groupe.garde {
                    (
                        Span::styled(" ★ ", Style::new().fg(app.palette.accent())),
                        Case::Aucune,
                    )
                } else if !copie.supprimable() {
                    (Span::raw(" ■ "), Case::Aucune)
                } else if app.panier.etat(&copie.chemin) != Etat::Absent {
                    (span_case(Case::Cochee, app.palette), Case::Cochee)
                } else {
                    (span_case(Case::Vide, app.palette), Case::Vide)
                };
                let chemin = format::nom_affichable(&abreger(&copie.chemin, home.as_deref()));
                // 8 colonnes avant le chemin, une marge après la taille.
                let place = largeur.saturating_sub(8 + LARGEUR_TAILLE + 1);
                (
                    vec![
                        Span::raw("    "),
                        marque,
                        Span::raw(" "),
                        Span::raw(ajuster_milieu(&chemin, place)),
                        Span::raw(format!(
                            "{:>LARGEUR_TAILLE$} ",
                            format::taille(copie.taille_disque)
                        )),
                    ],
                    case,
                    4,
                )
            }
        };
        let cible = Cible::Ligne(i);
        let style = if i == onglet.curseur.selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(spans).style(style), rect);
        zones.ajouter(rect, cible);
        if case != Case::Aucune {
            zones.ajouter(Rect::new(rect.x + decalage, y, 3, 1), Cible::Case(i));
        }
    }
}

fn dessiner_fiche(frame: &mut Frame, zone: Rect, app: &App) {
    let cadre = Block::bordered()
        .title(" Fiche ")
        .padding(Padding::horizontal(1));
    let lignes = match app.doublons.groupe_choisi() {
        Some(g) if app.doublons.recherche.is_none() => lignes_fiche(app, g),
        _ => Vec::new(),
    };
    frame.render_widget(
        Paragraph::new(lignes)
            .block(cadre)
            .wrap(Wrap { trim: false }),
        zone,
    );
}

/// La fiche d'un groupe : l'exemplaire gardé, puis **toutes les copies à
/// supprimer**, chemins complets (renvoyés à la ligne, jamais coupés), pour
/// les consulter avant de les mettre au panier.
pub(super) fn lignes_fiche(app: &App, g: usize) -> Vec<Line<'static>> {
    let groupe = &app.doublons.groupes[g];
    let garde = groupe.exemplaire_garde();
    let home = Environnement::actuel().map(|e| e.home);
    let chemin =
        |c: &crate::doublons::Copie| format::nom_affichable(&abreger(&c.chemin, home.as_deref()));
    let date_si_details = |c: &crate::doublons::Copie| {
        app.explorateur.detaille.then(|| {
            Line::from(Span::styled(
                format!("    modifié {}", date(c.modifie)),
                Style::new().dim(),
            ))
        })
    };
    let nom = garde
        .chemin
        .file_name()
        .map(|n| format::nom_affichable(&n.to_string_lossy()))
        .unwrap_or_default();
    let quoi = match garde.dossier {
        Some(d) => format!(
            "{} dossiers identiques de {} ({} fichiers, {} sous-dossiers)",
            groupe.copies.len(),
            format::taille(groupe.taille()),
            format::nombre(d.fichiers),
            format::nombre(d.sous_dossiers)
        ),
        None => format!(
            "{} copies de {}",
            groupe.copies.len(),
            format::taille(groupe.taille())
        ),
    };
    let nom = if groupe.est_dossier() {
        format!("{nom}/")
    } else {
        nom
    };
    let mut lignes = vec![
        Line::from(Span::styled(nom, Style::new().bold())),
        Line::from(format!("{quoi} · gain {}", format::taille(groupe.gain()))),
        Line::default(),
        Line::from(vec![
            Span::styled("★ gardé : ", Style::new().fg(app.palette.accent())),
            Span::raw(groupe.raison.explication().to_string()),
        ]),
        Line::from(format!("  {}", chemin(garde))),
    ];
    lignes.extend(date_si_details(garde));

    let autres: Vec<(usize, &crate::doublons::Copie)> = groupe
        .copies
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != groupe.garde)
        .collect();
    let a_supprimer = autres.iter().filter(|(_, c)| c.supprimable()).count();
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        format!("À supprimer ({a_supprimer}) :"),
        Style::new().bold(),
    )));
    for (_, copie) in &autres {
        let marque = if !copie.supprimable() {
            Span::raw("■")
        } else if app.panier.etat(&copie.chemin) != Etat::Absent {
            span_case(Case::Cochee, app.palette)
        } else {
            span_case(Case::Vide, app.palette)
        };
        // Espace insécable entre la case et le chemin : le renvoi à la ligne
        // ne les sépare pas (Ratatui ne coupe pas sur U+00A0).
        let mut spans = vec![
            Span::raw("  "),
            marque,
            Span::raw("\u{a0}"),
            Span::raw(chemin(copie)),
        ];
        if copie.protegee {
            spans.push(Span::styled(
                " (protégée : gardée aussi)",
                Style::new().dim(),
            ));
        }
        lignes.push(Line::from(spans));
        lignes.extend(date_si_details(copie));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        if groupe.est_dossier() {
            "Arborescence et contenu identiques, petits fichiers compris. Avant la corbeille, chaque fichier est encore comparé octet par octet à l'exemplaire ★."
        } else {
            "Avant la corbeille, chaque copie est encore comparée octet par octet à l'exemplaire ★."
        },
        Style::new().dim(),
    )));
    lignes.push(Line::from(Span::styled(
        "Vérifier : o sur le groupe ouvre toutes les copies ; dépliez (→) pour en ouvrir une seule (o) ou voir son dossier (O). Entrée sur une copie : la garder à la place. Espace : panier. d : dates.",
        Style::new().dim(),
    )));
    lignes
}

/// Ajuste un chemin à `largeur` colonnes en le coupant **au milieu** : le
/// début (où il commence) et la fin (dossier et nom) restent lisibles.
fn ajuster_milieu(texte: &str, largeur: usize) -> String {
    if texte.width() <= largeur || largeur < 5 {
        return ajuster(texte, largeur);
    }
    let fin_max = (largeur - 1) * 3 / 5;
    let debut_max = largeur - 1 - fin_max;
    let mut debut = String::new();
    let mut occupe = 0;
    for c in texte.chars() {
        let w = c.width().unwrap_or(0);
        if occupe + w > debut_max {
            break;
        }
        debut.push(c);
        occupe += w;
    }
    let mut fin: Vec<char> = Vec::new();
    let mut occupe_fin = 0;
    for c in texte.chars().rev() {
        let w = c.width().unwrap_or(0);
        if occupe_fin + w > fin_max {
            break;
        }
        fin.push(c);
        occupe_fin += w;
    }
    let fin: String = fin.into_iter().rev().collect();
    ajuster(&format!("{debut}…{fin}"), largeur)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_chemin_trop_long_est_coupe_au_milieu() {
        let coupe = ajuster_milieu("~/Documents/projet-a/archives/rapport final.pdf", 30);

        assert_eq!(coupe.width(), 30);
        assert!(coupe.starts_with("~/Documents"), "{coupe}");
        assert!(coupe.trim_end().ends_with("rapport final.pdf"), "{coupe}");
        assert!(coupe.contains('…'), "{coupe}");
    }

    #[test]
    fn un_chemin_court_reste_entier() {
        assert_eq!(ajuster_milieu("~/a.pdf", 10), "~/a.pdf   ");
    }
}

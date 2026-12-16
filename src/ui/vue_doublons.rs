//! Dessin de l'onglet Doublons (maquette 8) : la recherche, puis les groupes
//! et leurs copies, puis les dossiers presque identiques (E7-9), avec une
//! fiche ; et la liste complète de ce que perdrait un dossier.

use std::sync::atomic::Ordering;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use super::app::App;
use super::colonne;
use super::onglet_doublons::LigneDoublons;
use super::vue::ligne_cliquable;
use super::vue_explorateur::{Case, date, largeur_fiche, span_case};
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::doublons::Groupe;
use crate::doublons::images::GroupeImages;
use crate::doublons::presque::{Cote, Etat as EtatFichier, Rapprochement};
use crate::format;
use crate::panier::Etat;
use crate::regles::Environnement;
use crate::textes::{self, Bouton};

const LARGEUR_TAILLE: usize = 10;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    let cadre = Block::bordered().title(format!(" {} ", textes::t().titre_doublons()));
    let interieur = cadre.inner(liste);
    frame.render_widget(cadre, liste);

    if app.doublons.recherche.is_some() {
        dessiner_recherche(frame, interieur, app, zones);
    } else if app.doublons.recherche_images.is_some() {
        dessiner_recherche_images(frame, interieur, app, zones);
    } else if app.doublons.recherche_petits.is_some() {
        dessiner_recherche_petits(frame, interieur, app, zones);
    } else if !app.doublons.resultats() {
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
    // Des paragraphes repliés à la largeur, avec une marge d'une colonne :
    // rien n'est coupé sur un petit écran.
    let discret = Style::new().dim();
    let t = textes::t();
    // Trois paragraphes de deux lignes (la seconde discrète), séparés par
    // une ligne vide ; `serre` : sans ces lignes vides, pour un petit écran.
    let construire = |serre: bool| {
        let mut lignes = Vec::new();
        if !serre {
            lignes.push(Line::default());
        }
        for (texte, est_discret) in t.accueil_doublons() {
            lignes.push(if est_discret {
                Line::from(Span::styled(texte, discret))
            } else {
                Line::from(texte)
            });
            if est_discret && !serre {
                lignes.push(Line::default());
            }
        }
        if let Some(erreur) = &app.doublons.erreur {
            lignes.push(Line::from(erreur.clone()));
            lignes.push(Line::default());
        }
        Paragraph::new(lignes).wrap(Wrap { trim: true })
    };
    let marge = Rect {
        x: zone.x + 1,
        width: zone.width.saturating_sub(2),
        ..zone
    };
    // Les deux boutons tiennent-ils sur une ligne (60 colonnes) ? Sinon,
    // « Images similaires » passe dessous.
    let deux_lignes = marge.width < 60;
    let hauteur_de = |p: &Paragraph| u16::try_from(p.line_count(marge.width)).unwrap_or(u16::MAX);
    // Le texte entier et les boutons ne tiennent pas (80×24) : le texte se
    // serre, plutôt que de perdre sa fin sous les boutons.
    let place = marge.height.saturating_sub(1 + u16::from(deux_lignes));
    let mut paragraphe = construire(false);
    if hauteur_de(&paragraphe) > place {
        paragraphe = construire(true);
    }
    let hauteur = hauteur_de(&paragraphe);
    let [texte, rect_bouton, rect_images] = Layout::vertical([
        Constraint::Length(hauteur),
        Constraint::Length(1),
        Constraint::Length(u16::from(deux_lignes)),
    ])
    .areas(marge);
    frame.render_widget(paragraphe, texte);
    let images = [
        bouton(
            app,
            t.bouton_images_similaires(),
            Action::ChercherImages,
            false,
        ),
        (Span::styled("  (i)", Style::new().dim()), None),
    ];
    let mut premiere = vec![
        bouton(
            app,
            t.bouton_chercher_doublons(),
            Action::ChercherDoublons,
            true,
        ),
        (
            Span::styled(
                format!("  ({})", t.touche(textes::Touche::Entree)),
                Style::new().dim(),
            ),
            None,
        ),
    ];
    if deux_lignes {
        ligne_cliquable(frame, rect_images, images.to_vec(), zones);
    } else {
        premiere.push((Span::raw("   "), None));
        premiere.extend(images);
    }
    ligne_cliquable(frame, rect_bouton, premiere, zones);
}

/// La fenêtre qui prévient avant de relire le disque (AUDIT D-2) : pourquoi
/// (l'index ne garde que 1 Mo et plus), combien de temps, ce qui n'est pas
/// relu. [Lancer] [Annuler].
pub fn dessiner_lancer_petits(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    lancer_choisi: bool,
    zones: &mut Zones,
) {
    let home = Environnement::actuel().map(|e| e.home);
    let racine = app
        .config
        .as_ref()
        .and_then(|c| c.racine_scan.clone())
        .or_else(|| home.clone())
        .map(|r| format::nom_affichable(&abreger(&r, home.as_deref())))
        .unwrap_or_else(|| "~".into());
    let discret = Style::new().dim();
    let t = textes::t();
    let lignes = vec![
        Line::from(Span::styled(
            format!(" {}", t.petits_question()),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(" {}", t.petits_explication(&racine))),
        Line::default(),
        Line::from(Span::styled(format!(" {}", t.petits_pas_relus()), discret)),
    ];
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, t.bouton_lancer(), Action::LancerPetits, lancer_choisi),
            (Span::raw("  "), None),
            bouton(
                app,
                t.bouton(Bouton::Annuler),
                Action::AnnulerPetits,
                !lancer_choisi,
            ),
        ],
        zones,
    );
}

/// Pendant la relecture des petits fichiers : où elle en est.
fn dessiner_recherche_petits(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let Some(recherche) = &app.doublons.recherche_petits else {
        return;
    };
    let a = &recherche.avancement;
    let dossiers = a.dossiers_parcourus.load(Ordering::Relaxed);
    let trouves = a.petits_trouves.load(Ordering::Relaxed);
    let total = a.fichiers_total.load(Ordering::Relaxed);
    let faits = a.fichiers_faits.load(Ordering::Relaxed);
    // Deux étapes : la relecture (le total à comparer n'est pas encore
    // connu), puis la comparaison des contenus.
    let t = textes::t();
    let etape = if total == 0 {
        t.relecture_petits(
            &format::nombre(dossiers),
            dossiers,
            &format::nombre(trouves),
            trouves,
            &format::duree(recherche.debut.elapsed()),
        )
    } else {
        t.comparaison_petits(
            &format::nombre(faits),
            faits,
            &format::nombre(total),
            &format::taille(a.octets_lus.load(Ordering::Relaxed)),
            &format::duree(recherche.debut.elapsed()),
        )
    };
    let lignes = vec![
        Line::default(),
        Line::from(Span::styled(
            format!(" {}", t.recherche_petits_en_cours()),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(" {etape}")),
        Line::from(Span::styled(
            format!(" {}", t.seulement_lus_echap()),
            Style::new().dim(),
        )),
        Line::default(),
    ];
    let marge = Rect {
        x: zone.x,
        width: zone.width,
        ..zone
    };
    let paragraphe = Paragraph::new(lignes).wrap(Wrap { trim: false });
    let hauteur = u16::try_from(paragraphe.line_count(marge.width)).unwrap_or(u16::MAX);
    let [texte, rect_bouton] =
        Layout::vertical([Constraint::Length(hauteur), Constraint::Length(1)]).areas(marge);
    frame.render_widget(paragraphe, texte);
    ligne_cliquable(
        frame,
        rect_bouton,
        vec![
            (Span::raw(" "), None),
            bouton(
                app,
                textes::t().bouton(Bouton::Annuler),
                Action::AnnulerDoublons,
                false,
            ),
            (
                Span::styled(
                    format!("  ({})", textes::t().touche(textes::Touche::Echap)),
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

/// Pendant la recherche d'images similaires : où elle en est.
fn dessiner_recherche_images(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let Some(recherche) = &app.doublons.recherche_images else {
        return;
    };
    let a = &recherche.avancement;
    let total = a.images_total.load(Ordering::Relaxed);
    let faites = a.images_faites.load(Ordering::Relaxed);
    let decodees = a.decodees.load(Ordering::Relaxed);
    let t = textes::t();
    let lignes = vec![
        Line::default(),
        Line::from(Span::styled(
            format!(" {}", t.recherche_images_en_cours()),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(
            " {}",
            t.images_analysees(
                &format::nombre(faites),
                &format::nombre(total),
                &format::duree(recherche.debut.elapsed())
            )
        )),
        Line::from(Span::styled(
            format!(
                " {}",
                t.images_decodees(&format::nombre(decodees), decodees)
            ),
            Style::new().dim(),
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
            bouton(
                app,
                textes::t().bouton(Bouton::Annuler),
                Action::AnnulerDoublons,
                false,
            ),
            (
                Span::styled(
                    format!("  ({})", textes::t().touche(textes::Touche::Echap)),
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

/// La case d'un groupe d'images : cochée si toutes ses images supprimables
/// sont au panier.
fn case_groupe_images(groupe: &GroupeImages, app: &App) -> Case {
    let mut images = groupe.supprimables().peekable();
    if images.peek().is_none() {
        return Case::Aucune;
    }
    if images.all(|im| app.panier.etat(&im.copie.chemin) != Etat::Absent) {
        Case::Cochee
    } else {
        Case::Vide
    }
}

/// Pendant la recherche : où elle en est.
fn dessiner_recherche(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let Some(recherche) = &app.doublons.recherche else {
        return;
    };
    let a = &recherche.avancement;
    let total = a.fichiers_total.load(Ordering::Relaxed);
    let faits = a.fichiers_faits.load(Ordering::Relaxed);
    let t = textes::t();
    let lignes = vec![
        Line::default(),
        Line::from(Span::styled(
            format!(" {}", t.recherche_doublons_en_cours()),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(
            " {}",
            t.fichiers_examines(
                &format::nombre(faits),
                &format::nombre(total),
                &format::nombre(a.dossiers_faits.load(Ordering::Relaxed)),
                &format::nombre(a.dossiers_total.load(Ordering::Relaxed)),
            )
        )),
        Line::from({
            let groupes = a.groupes.load(Ordering::Relaxed);
            format!(
                " {}",
                t.lus_groupes_trouves(
                    &format::taille(a.octets_lus.load(Ordering::Relaxed)),
                    &format::nombre(groupes),
                    groupes,
                    &format::duree(recherche.debut.elapsed())
                )
            )
        }),
        Line::from({
            let mesurees = a.paires_mesurees.load(Ordering::Relaxed);
            let trouvees = a.paires_trouvees.load(Ordering::Relaxed);
            format!(
                " {}",
                t.paires_comparees(
                    &format::nombre(mesurees),
                    mesurees,
                    &format::nombre(trouvees),
                    trouvees
                )
            )
        }),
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
            bouton(
                app,
                textes::t().bouton(Bouton::Annuler),
                Action::AnnulerDoublons,
                false,
            ),
            (
                Span::styled(
                    format!("  ({})", textes::t().touche(textes::Touche::Echap)),
                    Style::new().dim(),
                ),
                None,
            ),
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
    let t = textes::t();
    let nombre = onglet.groupes.len();
    let partiel = if onglet.interrompue {
        t.resultats_partiels()
    } else {
        ""
    };
    let mut paires = match onglet.presque.len() {
        0 => String::new(),
        n => t.n_presque_identiques(n as u64),
    };
    if onglet.bilan_images.is_some() {
        paires.push_str(&t.n_images_similaires(onglet.images.len() as u64));
    }
    let groupes = format!(
        " {}",
        t.n_groupes(&format::nombre(nombre as u64), nombre as u64)
    );
    let recuperables = t.recuperables(&format::taille(onglet.total()));
    let titre_long = format!("{groupes} · {recuperables}{paires}{partiel}");
    // Sans le décompte des presque identiques et des images (redit dans la
    // liste) : « récupérables » reste (AUDIT C-8).
    let titre_moyen = format!("{groupes} · {recuperables}{partiel}");
    let titre_court = format!("{groupes} · {}{partiel}", format::taille(onglet.total()));
    // Seulement les images cherchées : pas de « 0 groupe » qui laisserait
    // croire qu'il n'y a aucun doublon.
    let (titre_long, titre_moyen, titre_court) = if onglet.faite {
        (titre_long, titre_moyen, titre_court)
    } else {
        // Seulement les recherches à la demande : ce qu'elles ont trouvé.
        let mut trouve = Vec::new();
        if onglet.bilan_petits.is_some() {
            let n = onglet.groupes.iter().filter(|g| g.petit).count();
            trouve.push(t.n_groupes_petits(n as u64, &format::taille(onglet.total())));
        }
        if onglet.bilan_images.is_some() {
            trouve.push(t.n_groupes_images(onglet.images.len() as u64));
        }
        let titre = format!(" {}{partiel}", trouve.join(" · "));
        // Court : le nombre de groupes et ce qu'ils libèrent, pour laisser
        // la place aux boutons à 80 colonnes.
        let n = onglet.groupes.len() + onglet.images.len();
        let court = format!(
            " {} · {}{partiel}",
            t.n_groupes(&n.to_string(), n as u64),
            format::taille(onglet.total())
        );
        (titre.clone(), titre, court)
    };
    // Libellé selon l'état : tout est-il déjà au panier ?
    let tout_au_panier = (!onglet.groupes.is_empty()).then(|| {
        let tout = onglet.groupes.iter().all(|g| {
            g.copies_supprimables()
                .all(|c| app.panier.etat(&c.chemin) != Etat::Absent)
        });
        // (libellé, libellé court)
        if tout {
            t.bouton_tout_retirer()
        } else {
            t.bouton_tout_au_panier()
        }
    });
    // `images` : le bouton des images similaires, le premier à disparaître
    // si la place manque (la touche i reste rappelée en bas et dans l'aide).
    let boutons = |espace: &'static str, touche: bool, court: bool, images: bool| {
        // Pas encore de recherche de doublons (seulement les images) : le
        // bouton la lance, il ne la « relance » pas.
        let relancer = match (onglet.faite, court) {
            (true, _) => t.bouton_relancer(),
            (false, false) => t.bouton_chercher_doublons(),
            (false, true) => t.bouton_doublons_court(),
        };
        let mut boutons = vec![
            (Span::raw(espace), None),
            bouton(app, relancer, Action::ChercherDoublons, false),
        ];
        if let Some((long, abrege)) = tout_au_panier {
            let libelle = if court { abrege } else { long };
            boutons.push((Span::raw(espace), None));
            boutons.push(bouton(app, libelle, Action::ToutAuPanier, false));
            if touche {
                boutons.push((Span::styled(" (A)", Style::new().dim()), None));
            }
        }
        if images {
            boutons.push((Span::raw(espace), None));
            boutons.push(bouton(
                app,
                t.bouton_images_similaires(),
                Action::ChercherImages,
                false,
            ));
            boutons.push((Span::styled(" (i)", Style::new().dim()), None));
        }
        boutons
    };
    // Du plus complet au plus court, jusqu'à ce que la ligne tienne : titre
    // abrégé, puis sans le rappel de la touche, puis boutons plus serrés.
    let essais = [
        (&titre_long, "  ", true, false, true),
        (&titre_long, "  ", true, false, false),
        (&titre_moyen, "  ", true, false, false),
        (&titre_moyen, "  ", false, false, false),
        (&titre_court, "  ", true, false, false),
        (&titre_court, "  ", false, false, false),
        (&titre_court, " ", false, false, false),
        (&titre_court, " ", false, true, false),
    ];
    let place = usize::from(resume.width);
    let (titre, morceaux) = essais
        .iter()
        .map(|&(t, e, a, c, i)| (t.clone(), boutons(e, a, c, i)))
        .find(|(t, b)| t.width() + b.iter().map(|(s, _)| s.width()).sum::<usize>() <= place)
        .unwrap_or_else(|| (titre_court.clone(), boutons(" ", false, true, false)));
    let largeur_titre = u16::try_from(titre.width()).unwrap_or(0);
    let [rect_titre, rect_bouton] =
        Layout::horizontal([Constraint::Length(largeur_titre), Constraint::Min(0)]).areas(resume);
    frame.render_widget(
        Line::from(Span::styled(titre, Style::new().bold())),
        rect_titre,
    );
    ligne_cliquable(frame, rect_bouton, morceaux, zones);

    if onglet.groupes.is_empty()
        && onglet.presque.is_empty()
        && onglet.bilan_images.is_none()
        && onglet.bilan_petits.is_none()
    {
        frame.render_widget(
            Paragraph::new(format!(" {}", t.aucun_doublon())).style(Style::new().dim()),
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
                let gain = texte_gain(groupe);
                let place = largeur.saturating_sub(5 + 2 + gain.chars().count() + 7);
                (
                    vec![
                        Span::raw(" "),
                        span_case(case, app.palette),
                        Span::raw(format!(" {fleche} ")),
                        Span::styled(colonne::nom(&nom, place, app.decalage), Style::new().bold()),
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
                        Span::raw(colonne::chemin(&chemin, place, app.decalage)),
                        Span::raw(format!(
                            "{:>LARGEUR_TAILLE$} ",
                            format::taille(copie.taille_disque)
                        )),
                    ],
                    case,
                    4,
                )
            }
            LigneDoublons::Section => {
                // AUDIT D-3 : le seuil est annoncé.
                let titre = textes::t().section_presque(onglet.presque.len());
                let reste = largeur.saturating_sub(titre.chars().count());
                (
                    vec![Span::styled(
                        format!("{titre}{}", "─".repeat(reste)),
                        Style::new().dim(),
                    )],
                    Case::Aucune,
                    0,
                )
            }
            LigneDoublons::SectionPetits => {
                let n = onglet.groupes.iter().filter(|g| g.petit).count();
                let titre = textes::t().section_petits(n);
                let reste = largeur.saturating_sub(titre.chars().count());
                (
                    vec![Span::styled(
                        format!("{titre}{}", "─".repeat(reste)),
                        Style::new().dim(),
                    )],
                    Case::Aucune,
                    0,
                )
            }
            LigneDoublons::SectionImages => {
                let titre = textes::t().section_images(onglet.images.len());
                let reste = largeur.saturating_sub(titre.chars().count());
                (
                    vec![Span::styled(
                        format!("{titre}{}", "─".repeat(reste)),
                        Style::new().dim(),
                    )],
                    Case::Aucune,
                    0,
                )
            }
            LigneDoublons::GroupeImages(g) => {
                let groupe = &onglet.images[g];
                let case = case_groupe_images(groupe, app);
                let fleche = if onglet.images_deplies.contains(&g) {
                    "▾"
                } else {
                    "▸"
                };
                let nom = groupe
                    .exemplaire_garde()
                    .copie
                    .chemin
                    .file_name()
                    .map(|n| format::nom_affichable(&n.to_string_lossy()))
                    .unwrap_or_default();
                let gain = textes::t().gain(&format::taille(groupe.gain()));
                let place = largeur.saturating_sub(5 + 2 + gain.chars().count() + 9);
                (
                    vec![
                        Span::raw(" "),
                        span_case(case, app.palette),
                        Span::raw(format!(" {fleche} ")),
                        Span::styled(colonne::nom(&nom, place, app.decalage), Style::new().bold()),
                        Span::styled(format!(" ×{:<4}", groupe.images.len()), Style::new().dim()),
                        Span::styled(
                            "▲ ",
                            Style::new()
                                .fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
                        ),
                        Span::raw(gain),
                    ],
                    case,
                    1,
                )
            }
            LigneDoublons::Image(g, i) => {
                let groupe = &onglet.images[g];
                let image = &groupe.images[i];
                let (marque, case) = if i == groupe.garde {
                    (
                        Span::styled(" ★ ", Style::new().fg(app.palette.accent())),
                        Case::Aucune,
                    )
                } else if !image.copie.supprimable() {
                    (Span::raw(" ■ "), Case::Aucune)
                } else if app.panier.etat(&image.copie.chemin) != Etat::Absent {
                    (span_case(Case::Cochee, app.palette), Case::Cochee)
                } else {
                    (span_case(Case::Vide, app.palette), Case::Vide)
                };
                let chemin = format::nom_affichable(&abreger(&image.copie.chemin, home.as_deref()));
                // Dimensions, taille, et ressemblance avec l'exemplaire gardé.
                let ressemblance = if i == groupe.garde {
                    "      ".to_string()
                } else {
                    format!(
                        " {:>5}",
                        textes::t().pour_cent(&groupe.ressemblance(i).to_string())
                    )
                };
                // Liste étroite : les dimensions restent dans la fiche, le
                // chemin garde la place.
                let dimensions = if largeur >= 70 {
                    format!(
                        " {:>11}",
                        format!("{}×{}", image.empreinte.largeur, image.empreinte.hauteur)
                    )
                } else {
                    String::new()
                };
                let details = format!(
                    "{dimensions}{:>LARGEUR_TAILLE$}{ressemblance} ",
                    format::taille(image.copie.taille_disque)
                );
                let place = largeur.saturating_sub(8 + details.chars().count());
                (
                    vec![
                        Span::raw("    "),
                        marque,
                        Span::raw(" "),
                        Span::raw(colonne::chemin(&chemin, place, app.decalage)),
                        Span::raw(details),
                    ],
                    case,
                    4,
                )
            }
            LigneDoublons::Paire(p) => {
                let r = &onglet.presque[p];
                let fleche = if onglet.paires_depliees.contains(&p) {
                    "▾"
                } else {
                    "▸"
                };
                let nom = |c: &Cote| {
                    c.chemin
                        .file_name()
                        .map(|n| format::nom_affichable(&n.to_string_lossy()))
                        .unwrap_or_default()
                };
                let commun = textes::t()
                    .pourcent_commun(&textes::t().pour_cent(&r.recouvrement().to_string()));
                let place = largeur.saturating_sub(5 + 2 + commun.chars().count() + 1);
                (
                    vec![
                        Span::raw("     "),
                        Span::raw(format!("{fleche} ")),
                        Span::styled(
                            colonne::nom(
                                &format!("{}/ ↔ {}/", nom(&r.a), nom(&r.b)),
                                place,
                                app.decalage,
                            ),
                            Style::new().bold(),
                        ),
                        Span::raw(commun),
                    ],
                    Case::Aucune,
                    0,
                )
            }
            LigneDoublons::Version(p, part_a) => {
                let cote = onglet.presque[p].cotes(part_a).0;
                let case = if app.panier.etat(&cote.chemin) != Etat::Absent {
                    Case::Cochee
                } else {
                    Case::Vide
                };
                let chemin = format::nom_affichable(&abreger(&cote.chemin, home.as_deref()));
                let tailles = format!(
                    "{:>LARGEUR_TAILLE$} · {} ",
                    format::taille(cote.total()),
                    textes::t().perd(&format::taille(cote.a_perdre().map(|f| f.taille).sum()))
                );
                let place = largeur.saturating_sub(8 + tailles.chars().count());
                (
                    vec![
                        Span::raw("    "),
                        span_case(case, app.palette),
                        Span::raw(" "),
                        Span::raw(colonne::chemin(&chemin, place, app.decalage)),
                        Span::raw(tailles),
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
    let t = textes::t();
    let cadre = Block::bordered()
        .title(format!(" {} ", t.titre_fiche()))
        .padding(Padding::horizontal(1));
    let largeur = usize::from(cadre.inner(zone).width);
    let lignes = if app.doublons.recherche.is_some() {
        Vec::new()
    } else if let Some(g) = app.doublons.groupe_choisi() {
        lignes_fiche(app, g, largeur)
    } else if let Some(g) = app.doublons.groupe_images_choisi() {
        lignes_fiche_images(app, &app.doublons.images[g], largeur)
    } else if app.doublons.selection() == Some(LigneDoublons::SectionImages) {
        lignes_bilan_images(app)
    } else if app.doublons.selection() == Some(LigneDoublons::SectionPetits) {
        lignes_bilan_petits(app)
    } else if let Some(p) = app.doublons.paire_choisie() {
        let version = match app.doublons.selection() {
            Some(LigneDoublons::Version(_, part_a)) => Some(part_a),
            _ => None,
        };
        lignes_fiche_paire(app, &app.doublons.presque[p], version)
    } else if !app.doublons.faite {
        // Avant la recherche : à quoi servira la fiche.
        vec![Line::from(Span::styled(
            t.fiche_avant_recherche(),
            Style::new().dim(),
        ))]
    } else {
        Vec::new()
    };
    frame.render_widget(
        Paragraph::new(lignes)
            .block(cadre)
            .wrap(Wrap { trim: false }),
        zone,
    );
}

/// Une copie dans une fiche : sa case, puis son chemin complet, replié sous
/// lui-même (AUDIT C-5) : la case n'est jamais coupée, la suite du chemin
/// reste alignée.
fn lignes_copie(
    marque: Span<'static>,
    chemin: &str,
    protegee: bool,
    largeur: usize,
) -> Vec<Line<'static>> {
    let mut lignes: Vec<Line<'static>> = colonne::avec_retrait(chemin, 6, largeur)
        .into_iter()
        .map(Line::from)
        .collect();
    if let Some(premiere) = lignes.first_mut() {
        let texte = premiere.to_string().trim_start().to_string();
        *premiere = Line::from(vec![
            Span::raw("  "),
            marque.clone(),
            // « ■ » (protégée) ne prend qu'une colonne : le chemin reste aligné.
            Span::raw(" ".repeat(4usize.saturating_sub(marque.width()))),
            Span::raw(texte),
        ]);
    }
    if protegee {
        lignes.push(Line::from(Span::styled(
            format!("      {}", textes::t().protegee_gardee()),
            Style::new().dim(),
        )));
    }
    lignes
}

/// Le gain d'un groupe dans la liste ; « partagé, gain 0 » quand ses copies
/// partagent tous leurs blocs avec l'exemplaire gardé (D-105).
fn texte_gain(groupe: &crate::doublons::Groupe) -> String {
    let gain = groupe.gain();
    if gain == 0 && groupe.gain_brut() > 0 {
        textes::t().gain_partage().to_string()
    } else {
        textes::t().gain(&format::taille(gain))
    }
}

/// Ce que la fiche dit des blocs partagés (D-105) : rien quand il n'y a
/// rien à dire.
fn lignes_partage(
    mesure: &crate::partage::Mesure,
    avec_dossier: bool,
    app: &App,
) -> Vec<Line<'static>> {
    let t = textes::t();
    let attention = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let mut lignes = Vec::new();
    if mesure.commun > 0 {
        let taille = format::taille(mesure.commun);
        lignes.push(Line::from(Span::styled(
            if mesure.apfs {
                t.partage_commun_apfs(&taille)
            } else {
                t.partage_commun(&taille, avec_dossier)
            },
            attention,
        )));
    }
    if mesure.incertain {
        let texte = if mesure.apfs {
            t.partage_incertain_apfs()
        } else {
            t.partage_incertain()
        };
        lignes.push(Line::from(Span::styled(texte, attention)));
    }
    if mesure.non_verifiable {
        lignes.push(Line::from(Span::styled(
            t.partage_non_verifiable(),
            Style::new().dim(),
        )));
    }
    lignes
}

/// La fiche d'un groupe : l'exemplaire gardé, puis **toutes les copies à
/// supprimer**, chemins complets (renvoyés à la ligne, jamais coupés), pour
/// les consulter avant de les mettre au panier.
pub(super) fn lignes_fiche(app: &App, g: usize, largeur: usize) -> Vec<Line<'static>> {
    let groupe = &app.doublons.groupes[g];
    let garde = groupe.exemplaire_garde();
    let t = textes::t();
    let home = Environnement::actuel().map(|e| e.home);
    let chemin =
        |c: &crate::doublons::Copie| format::nom_affichable(&abreger(&c.chemin, home.as_deref()));
    let date_si_details = |c: &crate::doublons::Copie| {
        app.explorateur.detaille.then(|| {
            Line::from(Span::styled(
                format!("    {}", t.modifie_le(&date(c.modifie))),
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
        Some(d) => t.dossiers_identiques(
            groupe.copies.len(),
            &format::taille(groupe.taille()),
            d.fichiers,
            d.sous_dossiers,
        ),
        None => t.copies_de(groupe.copies.len(), &format::taille(groupe.taille())),
    };
    let nom = if groupe.est_dossier() {
        format!("{nom}/")
    } else {
        nom
    };
    let mut lignes = vec![
        Line::from(Span::styled(nom, Style::new().bold())),
        Line::from(format!(
            "{quoi} · {}",
            t.gain(&format::taille(groupe.gain()))
        )),
    ];
    lignes.extend(lignes_partage(&groupe.mesure(), false, app));
    lignes.extend([
        Line::default(),
        Line::from(vec![
            Span::styled(t.garde(), Style::new().fg(app.palette.accent())),
            Span::raw(groupe.raison.explication().to_string()),
        ]),
    ]);
    lignes.extend(
        colonne::avec_retrait(&chemin(garde), 2, largeur)
            .into_iter()
            .map(Line::from),
    );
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
        t.a_supprimer(a_supprimer),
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
        lignes.extend(lignes_copie(
            marque,
            &chemin(copie),
            copie.protegee,
            largeur,
        ));
        lignes.extend(date_si_details(copie));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        if groupe.est_dossier() {
            t.verification_dossier()
        } else {
            t.verification_copie()
        },
        Style::new().dim(),
    )));
    lignes.push(Line::from(Span::styled(
        t.verifier_groupe(),
        Style::new().dim(),
    )));
    lignes
}

/// La fiche d'un groupe d'images similaires : l'exemplaire gardé et
/// pourquoi, puis chaque image proposée avec ses dimensions, sa taille et
/// sa ressemblance ; et l'avertissement : ressembler n'est pas être identique.
pub(super) fn lignes_fiche_images(
    app: &App,
    groupe: &GroupeImages,
    largeur: usize,
) -> Vec<Line<'static>> {
    let home = Environnement::actuel().map(|e| e.home);
    let garde = groupe.exemplaire_garde();
    let t = textes::t();
    let chemin =
        |c: &crate::doublons::Copie| format::nom_affichable(&abreger(&c.chemin, home.as_deref()));
    let mesures = |im: &crate::doublons::images::ImageSimilaire| {
        let mut texte = format!(
            "{}×{} · {}",
            im.empreinte.largeur,
            im.empreinte.hauteur,
            format::taille(im.copie.taille)
        );
        if app.explorateur.detaille {
            texte.push_str(&format!(" · {}", t.modifiee_le(&date(im.copie.modifie))));
        }
        texte
    };
    let nom = garde
        .copie
        .chemin
        .file_name()
        .map(|n| format::nom_affichable(&n.to_string_lossy()))
        .unwrap_or_default();
    let avertissement =
        Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let mut lignes = vec![
        Line::from(Span::styled(nom, Style::new().bold())),
        Line::from(t.images_similaires_gain(groupe.images.len(), &format::taille(groupe.gain()))),
        Line::from(Span::styled(t.a_verifier_ressemblent(), avertissement)),
        Line::default(),
        Line::from(vec![
            Span::styled(t.gardee(), Style::new().fg(app.palette.accent())),
            Span::raw(groupe.raison.explication().to_string()),
        ]),
    ];
    lignes.extend(
        colonne::avec_retrait(&chemin(&garde.copie), 2, largeur)
            .into_iter()
            .map(Line::from),
    );
    lignes.extend([
        Line::from(Span::styled(
            format!("  {}", mesures(garde)),
            Style::new().dim(),
        )),
        Line::default(),
    ]);
    let autres: Vec<usize> = (0..groupe.images.len())
        .filter(|&i| i != groupe.garde)
        .collect();
    let a_supprimer = autres
        .iter()
        .filter(|&&i| groupe.images[i].copie.supprimable())
        .count();
    lignes.push(Line::from(Span::styled(
        t.proposees(a_supprimer),
        Style::new().bold(),
    )));
    for i in autres {
        let image = &groupe.images[i];
        let marque = if !image.copie.supprimable() {
            Span::raw("■")
        } else if app.panier.etat(&image.copie.chemin) != Etat::Absent {
            span_case(Case::Cochee, app.palette)
        } else {
            span_case(Case::Vide, app.palette)
        };
        lignes.extend(lignes_copie(
            marque,
            &chemin(&image.copie),
            image.copie.protegee,
            largeur,
        ));
        lignes.push(Line::from(Span::styled(
            format!(
                "    {}",
                t.ressemble_a(
                    &mesures(image),
                    &t.pour_cent(&groupe.ressemblance(i).to_string())
                )
            ),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        t.regardez_les_avant(),
        Style::new().dim(),
    )));
    lignes.push(Line::from(Span::styled(
        t.image_redecodee(),
        Style::new().dim(),
    )));
    lignes
}

/// La fiche de la section des images : ce qui a été examiné, et ce qui ne
/// l'a pas été (formats non décodés, images écartées).
fn lignes_bilan_images(app: &App) -> Vec<Line<'static>> {
    let Some(bilan) = &app.doublons.bilan_images else {
        return Vec::new();
    };
    let t = textes::t();
    let groupes = app.doublons.images.len() as u64;
    let mut lignes = vec![
        Line::from(Span::styled(t.images_similaires(), Style::new().bold())),
        Line::from(t.images_examinees(
            &format::nombre(bilan.examinees),
            bilan.examinees,
            &format::nombre(groupes),
            groupes,
        )),
    ];
    if bilan.interrompue {
        lignes.push(Line::from(t.recherche_annulee()));
    }
    if !bilan.non_examinees.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            t.non_examinees(),
            Style::new().bold(),
        )));
        for (sorte, n) in &bilan.non_examinees {
            lignes.push(Line::from(format!(
                "  {}",
                t.format_non_decode(&format::nombre(*n), sorte)
            )));
        }
    }
    if !bilan.ecartees.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(t.ecartees(), Style::new().bold())));
        for (ecart, n) in &bilan.ecartees {
            lignes.push(Line::from(format!(
                "  {}{}{}",
                format::nombre(*n),
                t.deux_points(),
                ecart.explication()
            )));
        }
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        t.seuil_images(),
        Style::new().dim(),
    )));
    lignes
}

/// La fiche de la section des petits fichiers : ce qui a été relu, et ce qui
/// ne l'a pas été.
fn lignes_bilan_petits(app: &App) -> Vec<Line<'static>> {
    let Some(bilan) = &app.doublons.bilan_petits else {
        return Vec::new();
    };
    let home = Environnement::actuel().map(|e| e.home);
    let t = textes::t();
    let groupes = app.doublons.groupes.iter().filter(|g| g.petit).count() as u64;
    let mut lignes = vec![
        Line::from(Span::styled(
            t.petits_fichiers_en_double(),
            Style::new().bold(),
        )),
        Line::from(t.petits_relus(
            &format::nom_affichable(&abreger(&bilan.racine, home.as_deref())),
            bilan.dossiers,
            bilan.fichiers,
            groupes,
        )),
    ];
    if bilan.interrompue {
        lignes.push(Line::from(t.recherche_annulee()));
    }
    if !bilan.sautes.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            t.dossiers_non_relus(),
            Style::new().bold(),
        )));
        for (saute, n) in &bilan.sautes {
            lignes.push(Line::from(format!(
                "  {}{}{}",
                format::nombre(*n),
                t.deux_points(),
                saute.libelle()
            )));
        }
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        t.petits_session(),
        Style::new().dim(),
    )));
    lignes
}

/// Les plus gros fichiers perdus montrés dans la fiche.
const PERDUS_DANS_LA_FICHE: usize = 6;

fn nom_dossier(c: &Cote) -> String {
    c.chemin
        .file_name()
        .map(|n| format!("{}/", format::nom_affichable(&n.to_string_lossy())))
        .unwrap_or_default()
}

/// Ce que perdrait un dossier, du plus gros au plus petit fichier.
fn perdus_par_taille(cote: &Cote) -> Vec<&crate::doublons::presque::FichierCompare> {
    let mut perdus: Vec<_> = cote.a_perdre().collect();
    perdus.sort_by(|x, y| {
        y.taille
            .cmp(&x.taille)
            .then_with(|| x.relatif.cmp(&y.relatif))
    });
    perdus
}

/// Une ligne « fichier perdu » : taille, chemin relatif, et « modifié » si
/// une autre version existe de l'autre côté.
fn ligne_perdu(f: &crate::doublons::presque::FichierCompare) -> Line<'static> {
    let mut spans = vec![
        Span::raw(format!("{:>8}  ", format::taille(f.taille))),
        Span::raw(format::nom_affichable(&f.relatif.to_string_lossy())),
    ];
    if f.etat == EtatFichier::Modifie {
        spans.push(Span::styled(
            textes::t().modifie_marque(),
            Style::new().dim(),
        ));
    }
    Line::from(spans)
}

/// La fiche d'une paire de dossiers presque identiques : le recouvrement,
/// puis, pour le dossier choisi (`version`), le détail de ses fichiers et
/// les plus gros qu'il perdrait ; sur la ligne de la paire, un résumé des deux.
pub(super) fn lignes_fiche_paire(
    app: &App,
    r: &Rapprochement,
    version: Option<bool>,
) -> Vec<Line<'static>> {
    let home = Environnement::actuel().map(|e| e.home);
    let t = textes::t();
    let chemin = |c: &Cote| format::nom_affichable(&abreger(&c.chemin, home.as_deref()));
    // Le nombre de fichiers perdus et leur taille.
    let compte = |c: &Cote| {
        let n = c.a_perdre().count() as u64;
        (
            format::nombre(n),
            n,
            format::taille(c.a_perdre().map(|f| f.taille).sum()),
        )
    };
    let perte = |c: &Cote| {
        let (nombre, n, taille) = compte(c);
        t.perdrait(&nombre, n, &taille)
    };
    let mut lignes = vec![
        Line::from(Span::styled(
            format!("{} ↔ {}", nom_dossier(&r.a), nom_dossier(&r.b)),
            Style::new().bold(),
        )),
        Line::from(t.contenu_en_commun(&t.pour_cent(&r.recouvrement().to_string()))),
        Line::from(Span::styled(
            t.presque_a_vous_de_choisir(),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
        )),
        Line::default(),
    ];
    match version {
        None => {
            for c in [&r.a, &r.b] {
                lignes.push(Line::from(Span::styled(chemin(c), Style::new().bold())));
                lignes.push(Line::from(format!(
                    "  {} · {}",
                    format::taille(c.total()),
                    perte(c)
                )));
                lignes.extend(lignes_partage(&c.partage, true, app));
            }
            lignes.push(Line::default());
            lignes.push(Line::from(Span::styled(
                t.depliez_pour_choisir(),
                Style::new().dim(),
            )));
        }
        Some(part_a) => {
            let (cote, autre) = r.cotes(part_a);
            lignes.push(Line::from(vec![
                Span::styled(chemin(cote), Style::new().bold()),
                Span::raw(format!(" · {}", format::taille(cote.total()))),
            ]));
            lignes.extend(lignes_partage(&cote.partage, true, app));
            for etat in [
                EtatFichier::Identique,
                EtatFichier::Deplace,
                EtatFichier::Modifie,
                EtatFichier::Propre,
            ] {
                let libelle = t.etat_fichier(etat);
                let (n, octets) = cote
                    .fichiers
                    .iter()
                    .filter(|f| f.etat == etat)
                    .fold((0u64, 0u64), |(n, o), f| (n + 1, o + f.taille));
                // Une catégorie vide n'est pas montrée : la fiche reste courte.
                if n == 0 {
                    continue;
                }
                lignes.push(Line::from(format!(
                    "  {libelle} {:>6} {} {:>8}",
                    format::nombre(n),
                    t.abreviation_fichiers(),
                    format::taille(octets)
                )));
            }
            lignes.push(Line::default());
            let perdus = perdus_par_taille(cote);
            lignes.push(Line::from(Span::styled(
                {
                    let (nombre, n, taille) = compte(cote);
                    t.serait_perdu(&nombre, n, &taille)
                },
                Style::new().bold(),
            )));
            lignes.extend(
                perdus
                    .iter()
                    .take(PERDUS_DANS_LA_FICHE)
                    .map(|f| ligne_perdu(f)),
            );
            if perdus.len() > PERDUS_DANS_LA_FICHE {
                lignes.push(Line::from(Span::styled(
                    t.n_autres_liste(&format::nombre(
                        (perdus.len() - PERDUS_DANS_LA_FICHE) as u64,
                    )),
                    Style::new().dim(),
                )));
            }
            lignes.push(Line::default());
            lignes.push(Line::from(Span::styled(
                t.autres_fichiers_dans(&chemin(autre)),
                Style::new().dim(),
            )));
            lignes.push(Line::from(Span::styled(
                t.raccourcis_version(),
                Style::new().dim(),
            )));
        }
    }
    lignes
}

/// La fenêtre « Ce que perdrait ce dossier » : tous ses fichiers perdus,
/// du plus gros au plus petit, à partir de la ligne `app.defilement_fenetre`.
pub fn dessiner_perdus(
    frame: &mut Frame,
    zone: Rect,
    app: &App,
    r: &Rapprochement,
    part_a: bool,
    zones: &mut Zones,
) {
    let home = Environnement::actuel().map(|e| e.home);
    let t = textes::t();
    let (cote, autre) = r.cotes(part_a);
    let perdus = perdus_par_taille(cote);
    let [entete, corps, bas] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(zone);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                format!(
                    " {}",
                    t.perdus_entete(
                        &format::nom_affichable(&abreger(&cote.chemin, home.as_deref())),
                        &format::nombre(perdus.len() as u64),
                        perdus.len() as u64,
                        &format::taille(perdus.iter().map(|f| f.taille).sum())
                    )
                ),
                Style::new().bold(),
            )),
            Line::from(format!(
                " {}",
                t.perdus_absents_de(&format::nom_affichable(&abreger(
                    &autre.chemin,
                    home.as_deref()
                )))
            )),
        ]),
        entete,
    );
    let hauteur = usize::from(corps.height);
    super::defilement::noter(perdus.len(), hauteur);
    let debut = super::defilement::debut(app.defilement_fenetre, perdus.len(), hauteur);
    let lignes: Vec<Line> = perdus
        .iter()
        .skip(debut)
        .take(hauteur)
        .map(|f| ligne_perdu(f))
        .collect();
    frame.render_widget(Paragraph::new(lignes), corps);
    ligne_cliquable(
        frame,
        bas,
        vec![
            (Span::raw(" "), None),
            bouton(app, t.bouton(Bouton::Fermer), Action::FermerPerdus, true),
            (
                Span::styled(
                    format!(
                        "  {}",
                        t.perdus_lignes(
                            if perdus.is_empty() { 0 } else { debut + 1 },
                            (debut + hauteur).min(perdus.len()),
                            perdus.len()
                        )
                    ),
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

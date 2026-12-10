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
    let mut lignes = vec![
        Line::default(),
        Line::from(
            "Chercher les fichiers au contenu identique, parmi ceux de l'index (1 Mo et plus), \
             puis les dossiers identiques ou presque identiques de 10 Mo et plus.",
        ),
        Line::from(Span::styled(
            "Les fichiers sont seulement lus : rien n'est modifié. Les outils installés, les \
             dépôts git et les caches ne sont pas examinés : leurs copies sont voulues.",
            discret,
        )),
        Line::default(),
        Line::from(
            "Images similaires (i) : la même photo redimensionnée, recompressée ou convertie.",
        ),
        Line::from(Span::styled(
            "Plus longue la première fois (chaque image est décodée), puis rapide.",
            discret,
        )),
        Line::default(),
        Line::from("Petits fichiers en double (f) : de 16 Ko à 1 Mo, hors de l'index."),
        Line::from(Span::styled(
            "Relit le dossier personnel : plusieurs minutes parfois. Jamais automatique.",
            discret,
        )),
        Line::default(),
    ];
    if let Some(erreur) = &app.doublons.erreur {
        lignes.push(Line::from(erreur.clone()));
        lignes.push(Line::default());
    }
    let marge = Rect {
        x: zone.x + 1,
        width: zone.width.saturating_sub(2),
        ..zone
    };
    let paragraphe = Paragraph::new(lignes).wrap(Wrap { trim: true });
    let hauteur = u16::try_from(paragraphe.line_count(marge.width)).unwrap_or(u16::MAX);
    // Les deux boutons tiennent-ils sur une ligne (60 colonnes) ? Sinon,
    // « Images similaires » passe dessous.
    let deux_lignes = marge.width < 60;
    let [texte, rect_bouton, rect_images] = Layout::vertical([
        Constraint::Length(hauteur),
        Constraint::Length(1),
        Constraint::Length(u16::from(deux_lignes)),
    ])
    .areas(marge);
    frame.render_widget(paragraphe, texte);
    let images = [
        bouton(app, "Images similaires", Action::ChercherImages, false),
        (Span::styled("  (i)", Style::new().dim()), None),
    ];
    let mut premiere = vec![
        bouton(app, "Chercher les doublons", Action::ChercherDoublons, true),
        (Span::styled("  (Entrée)", Style::new().dim()), None),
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
    let lignes = vec![
        Line::from(Span::styled(
            " Chercher aussi les petits fichiers en double ?",
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(
            " L'index ne garde que les fichiers de 1 Mo et plus. Pour comparer ceux de \
             16 Ko à 1 Mo, il faut relire tout le dossier {racine} : cela peut prendre \
             plusieurs minutes. Échap arrête la recherche."
        )),
        Line::default(),
        Line::from(Span::styled(
            " Fichiers seulement lus, rien n'est modifié. Pas relus : dossiers cachés, \
             projets et dépôts git, outils (node_modules…), caches, vos exclusions, \
             autres disques. Résultats pour cette session seulement.",
            discret,
        )),
    ];
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Lancer", Action::LancerPetits, lancer_choisi),
            (Span::raw("  "), None),
            bouton(app, "Annuler", Action::AnnulerPetits, !lancer_choisi),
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
    let etape = if total == 0 {
        format!(
            " Relecture : {} dossier{} · {} fichier{} de 16 Ko à 1 Mo · {}",
            format::nombre(dossiers),
            format::pluriel(dossiers as usize),
            format::nombre(trouves),
            format::pluriel(trouves as usize),
            format::duree(recherche.debut.elapsed())
        )
    } else {
        format!(
            " Comparaison : {} fichier{} sur {} · {} lus · {}",
            format::nombre(faits),
            format::pluriel(faits as usize),
            format::nombre(total),
            format::taille(a.octets_lus.load(Ordering::Relaxed)),
            format::duree(recherche.debut.elapsed())
        )
    };
    let lignes = vec![
        Line::default(),
        Line::from(Span::styled(
            " Recherche des petits fichiers en double…",
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(etape),
        Line::from(Span::styled(
            " Fichiers seulement lus. Échap arrête : les groupes déjà trouvés restent.",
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
            bouton(app, "Annuler", Action::AnnulerDoublons, false),
            (Span::styled("  (Échap)", Style::new().dim()), None),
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
    let lignes = vec![
        Line::default(),
        Line::from(Span::styled(
            " Recherche des images similaires…",
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(
            " Images : {} analysées sur {} · {}",
            format::nombre(faites),
            format::nombre(total),
            format::duree(recherche.debut.elapsed())
        )),
        Line::from(Span::styled(
            format!(
                " {} décodée{} ; les autres viennent de la mémoire des empreintes.",
                format::nombre(decodees),
                format::pluriel(decodees as usize)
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
            bouton(app, "Annuler", Action::AnnulerDoublons, false),
            (Span::styled("  (Échap)", Style::new().dim()), None),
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
        Line::from({
            let groupes = a.groupes.load(Ordering::Relaxed);
            let s = format::pluriel(groupes);
            format!(
                " {} lus · {} groupe{s} trouvé{s} · {}",
                format::taille(a.octets_lus.load(Ordering::Relaxed)),
                format::nombre(groupes),
                format::duree(recherche.debut.elapsed())
            )
        }),
        Line::from({
            let mesurees = a.paires_mesurees.load(Ordering::Relaxed);
            let trouvees = a.paires_trouvees.load(Ordering::Relaxed);
            let (s, t) = (format::pluriel(mesurees), format::pluriel(trouvees));
            format!(
                " Dossiers presque identiques : {} paire{s} comparée{s}, {} retenue{t}",
                format::nombre(mesurees),
                format::nombre(trouvees),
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
    let mut paires = match onglet.presque.len() {
        0 => String::new(),
        n => format!(" · {n} presque identique{}", crate::format::pluriel(n)),
    };
    if onglet.bilan_images.is_some() {
        let n = onglet.images.len();
        paires.push_str(&format!(
            " · {n} image{} similaire{}",
            format::pluriel(n),
            format::pluriel(n)
        ));
    }
    let groupes = format!(
        " {} groupe{}",
        format::nombre(nombre as u64),
        crate::format::pluriel(nombre)
    );
    let titre_long = format!(
        "{groupes} · {} récupérables{paires}{partiel}",
        format::taille(onglet.total())
    );
    // Sans le décompte des presque identiques et des images (redit dans la
    // liste) : « récupérables » reste (AUDIT C-8).
    let titre_moyen = format!(
        "{groupes} · {} récupérables{partiel}",
        format::taille(onglet.total())
    );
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
            trouve.push(format!(
                "{n} groupe{} de petits fichiers · {}",
                format::pluriel(n),
                format::taille(onglet.total())
            ));
        }
        if onglet.bilan_images.is_some() {
            let n = onglet.images.len();
            trouve.push(format!(
                "{n} groupe{} d'images similaires",
                format::pluriel(n)
            ));
        }
        let titre = format!(" {}{partiel}", trouve.join(" · "));
        // Court : le nombre de groupes et ce qu'ils libèrent, pour laisser
        // la place aux boutons à 80 colonnes.
        let n = onglet.groupes.len() + onglet.images.len();
        let court = format!(
            " {n} groupe{} · {}{partiel}",
            format::pluriel(n),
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
            ("Tout retirer du panier", "Tout retirer")
        } else {
            ("Tout au panier", "Tout au panier")
        }
    });
    // `images` : le bouton des images similaires, le premier à disparaître
    // si la place manque (la touche i reste rappelée en bas et dans l'aide).
    let boutons = |espace: &'static str, touche: bool, court: bool, images: bool| {
        // Pas encore de recherche de doublons (seulement les images) : le
        // bouton la lance, il ne la « relance » pas.
        let relancer = match (onglet.faite, court) {
            (true, _) => "Relancer",
            (false, false) => "Chercher les doublons",
            (false, true) => "Doublons",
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
                "Images similaires",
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
                let titre = format!(
                    " ── Dossiers presque identiques ({}) · 10 Mo et plus ",
                    onglet.presque.len()
                );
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
                let titre = format!(" ── Petits fichiers en double ({n}) · 16 Ko à 1 Mo ");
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
                let titre = format!(
                    " ── Images similaires ({}) · à vérifier ",
                    onglet.images.len()
                );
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
                let gain = format!("gain {}", format::taille(groupe.gain()));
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
                    format!(" {:>3} %", groupe.ressemblance(i))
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
                let commun = format!("{} % commun", r.recouvrement());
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
                    "{:>LARGEUR_TAILLE$} · perd {} ",
                    format::taille(cote.total()),
                    format::taille(cote.a_perdre().map(|f| f.taille).sum())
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
    let cadre = Block::bordered()
        .title(" Fiche ")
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
            "Après la recherche, la fiche montre chaque groupe : l'exemplaire gardé (★), \
             les copies à supprimer et le gain.",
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
            "      (protégée : gardée aussi)",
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
            "{} dossiers identiques de {} ({} fichier{}, {} sous-dossier{})",
            groupe.copies.len(),
            format::taille(groupe.taille()),
            format::nombre(d.fichiers),
            format::pluriel(d.fichiers),
            format::nombre(d.sous_dossiers),
            format::pluriel(d.sous_dossiers)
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
    ];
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
            texte.push_str(&format!(" · modifiée {}", date(im.copie.modifie)));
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
        Line::from(format!(
            "{} images similaires · gain {}",
            groupe.images.len(),
            format::taille(groupe.gain())
        )),
        Line::from(Span::styled(
            "▲ À vérifier : elles se ressemblent, sans être identiques.",
            avertissement,
        )),
        Line::default(),
        Line::from(vec![
            Span::styled("★ gardée : ", Style::new().fg(app.palette.accent())),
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
        format!("Proposées ({a_supprimer}) :"),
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
                "    {} · ressemble à {} %",
                mesures(image),
                groupe.ressemblance(i)
            ),
            Style::new().dim(),
        )));
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        "Regardez-les avant : o sur le groupe ouvre toutes les images (★ en premier). Entrée sur une image : la garder à la place. Espace : panier.",
        Style::new().dim(),
    )));
    lignes.push(Line::from(Span::styled(
        "Avant la corbeille, chaque image est redécodée et doit encore ressembler à l'exemplaire ★ ; sinon elle reste.",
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
    let mut lignes = vec![
        Line::from(Span::styled("Images similaires", Style::new().bold())),
        Line::from(format!(
            "{} image{} examinée{} · {} groupe{}",
            format::nombre(bilan.examinees),
            format::pluriel(bilan.examinees as usize),
            format::pluriel(bilan.examinees as usize),
            format::nombre(app.doublons.images.len() as u64),
            format::pluriel(app.doublons.images.len())
        )),
    ];
    if bilan.interrompue {
        lignes.push(Line::from("Recherche annulée : résultats partiels."));
    }
    if !bilan.non_examinees.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            "Non examinées :",
            Style::new().bold(),
        )));
        for (sorte, n) in &bilan.non_examinees {
            lignes.push(Line::from(format!(
                "  {} {sorte} (format non décodé)",
                format::nombre(*n)
            )));
        }
    }
    if !bilan.ecartees.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled("Écartées :", Style::new().bold())));
        for (raison, n) in &bilan.ecartees {
            lignes.push(Line::from(format!("  {} : {raison}", format::nombre(*n))));
        }
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        "Seulement la même photo redimensionnée, recompressée, convertie ou pivotée (seuil strict) ; ni recadrage, ni photos d'une même rafale. Images de 1 Mo et plus, hors applications et projets. Rien n'est coché d'office.",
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
    let groupes = app.doublons.groupes.iter().filter(|g| g.petit).count();
    let mut lignes = vec![
        Line::from(Span::styled(
            "Petits fichiers en double",
            Style::new().bold(),
        )),
        Line::from(format!(
            "{} relu : {} dossier{}, {} fichier{} de 16 Ko à 1 Mo · {} groupe{}",
            format::nom_affichable(&abreger(&bilan.racine, home.as_deref())),
            format::nombre(bilan.dossiers),
            format::pluriel(bilan.dossiers as usize),
            format::nombre(bilan.fichiers),
            format::pluriel(bilan.fichiers as usize),
            format::nombre(groupes as u64),
            format::pluriel(groupes)
        )),
    ];
    if bilan.interrompue {
        lignes.push(Line::from("Recherche annulée : résultats partiels."));
    }
    if !bilan.sautes.is_empty() {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            "Dossiers non relus :",
            Style::new().bold(),
        )));
        for (raison, n) in &bilan.sautes {
            lignes.push(Line::from(format!("  {} : {raison}", format::nombre(*n))));
        }
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        "Résultats pour cette session seulement : ils ne sont pas gardés dans l'index. \
         Avant la corbeille, chaque copie est recomparée octet par octet à l'exemplaire ★.",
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
        spans.push(Span::styled("  (modifié)", Style::new().dim()));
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
    let chemin = |c: &Cote| format::nom_affichable(&abreger(&c.chemin, home.as_deref()));
    let perte = |c: &Cote| {
        let n = c.a_perdre().count();
        format!(
            "perdrait {} fichier{}, {}",
            format::nombre(n as u64),
            format::pluriel(n),
            format::taille(c.a_perdre().map(|f| f.taille).sum())
        )
    };
    let mut lignes = vec![
        Line::from(Span::styled(
            format!("{} ↔ {}", nom_dossier(&r.a), nom_dossier(&r.b)),
            Style::new().bold(),
        )),
        Line::from(format!("{} % du contenu en commun", r.recouvrement())),
        Line::from(Span::styled(
            "Presque identiques : à vous de choisir lequel retirer, rien n'est garanti.",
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
            }
            lignes.push(Line::default());
            lignes.push(Line::from(Span::styled(
                "Dépliez (→) pour choisir le dossier à retirer. o : ouvrir les deux dossiers.",
                Style::new().dim(),
            )));
        }
        Some(part_a) => {
            let (cote, autre) = r.cotes(part_a);
            lignes.push(Line::from(vec![
                Span::styled(chemin(cote), Style::new().bold()),
                Span::raw(format!(" · {}", format::taille(cote.total()))),
            ]));
            for (etat, libelle) in [
                (EtatFichier::Identique, "identiques"),
                (EtatFichier::Deplace, "déplacés  "),
                (EtatFichier::Modifie, "modifiés  "),
                (EtatFichier::Propre, "propres   "),
            ] {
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
                    "  {libelle} {:>6} f. {:>8}",
                    format::nombre(n),
                    format::taille(octets)
                )));
            }
            lignes.push(Line::default());
            let perdus = perdus_par_taille(cote);
            lignes.push(Line::from(Span::styled(
                format!(
                    "Serait perdu ({}) :",
                    perte(cote).trim_start_matches("perdrait ")
                ),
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
                    format!(
                        "  … {} autres · d : liste complète",
                        format::nombre((perdus.len() - PERDUS_DANS_LA_FICHE) as u64)
                    ),
                    Style::new().dim(),
                )));
            }
            lignes.push(Line::default());
            lignes.push(Line::from(Span::styled(
                format!(
                    "Les autres fichiers se retrouvent dans {}. Avant la corbeille, chacun y est encore comparé octet par octet ; si l'un a changé, ou si un fichier est apparu ici, rien ne part.",
                    chemin(autre)
                ),
                Style::new().dim(),
            )));
            lignes.push(Line::from(Span::styled(
                "Espace : panier · o : ouvrir · O : montrer · d : liste complète.",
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
                    " {} : {} fichier{}, {}",
                    format::nom_affichable(&abreger(&cote.chemin, home.as_deref())),
                    format::nombre(perdus.len() as u64),
                    format::pluriel(perdus.len()),
                    format::taille(perdus.iter().map(|f| f.taille).sum())
                ),
                Style::new().bold(),
            )),
            Line::from(format!(
                " absents de {}, ou présents dans une autre version (modifié).",
                format::nom_affichable(&abreger(&autre.chemin, home.as_deref()))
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
            bouton(app, "Fermer", Action::FermerPerdus, true),
            (
                Span::styled(
                    format!(
                        "  lignes {}–{} sur {} · ↑↓ Page↑↓ molette · Échap fermer",
                        if perdus.is_empty() { 0 } else { debut + 1 },
                        (debut + hauteur).min(perdus.len()),
                        perdus.len()
                    ),
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

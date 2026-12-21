//! Dessin de l'Explorateur : fil d'Ariane, tableau des dossiers et fiche.
//!
//! Le tableau est dessiné ligne par ligne (et non avec le widget `Table` de
//! Ratatui) pour connaître le rectangle exact de chaque ligne et de chaque
//! en-tête, et les rendre cliquables.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};
// Ces deux « traits » ajoutent la méthode `.width()` aux textes et aux
// caractères : la largeur affichée, qui n'est pas le nombre d'octets (« é »
// fait 2 octets mais 1 colonne, « 日 » fait 3 octets et 2 colonnes).
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::App;
use super::colonne;
use super::explorateur::{Explorateur, Ligne, Tri};
use super::theme::Palette;
use super::vue::ligne_cliquable;
use super::vue_treemap;
use super::zones::{Action, Cible, Zones};
use crate::dev::projets::{Projet, Reconnu, reconnaitre};
use crate::format;
use crate::panier::admissibilite::Candidat;
use crate::panier::{Etat, Panier};
use crate::regles::{Correspondance, Methode, Regles};
use crate::risque::Risque;
use crate::scan::exclusions::Exclusions;
use crate::textes::{self, Champ, ChampRegle, Exclusion};

const LARGEUR_TAILLE: usize = 10;
const LARGEUR_BARRE: usize = 16;
// Assez pour « Fich. ▾ » et « Récent ▾ » quand la colonne est celle du tri.
const LARGEUR_FICHIERS: usize = 7;
const LARGEUR_RECENT: usize = 8;
/// Le nom garde au moins cette largeur : sur un petit écran, la barre puis
/// les colonnes du mode détaillé s'effacent d'abord.
const NOM_MIN: usize = 20;
/// En mode détaillé, demandé exprès, ses colonnes cèdent moins vite.
const NOM_MIN_DETAILLE: usize = 14;
/// Au-delà, sur un grand écran, la taille resterait loin du nom.
pub(super) const NOM_MAX: usize = 60;
const LARGEUR_RISQUE: usize = 11;
/// Marge, case du panier `[ ]`, puis alerte et symbole `▸ ` devant le nom.
const LARGEUR_MARQUE: usize = 7;

/// La case du panier d'une ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Case {
    /// Ne peut pas aller au panier : pas de case.
    Aucune,
    Vide,
    Cochee,
    /// Un dossier parent est dans le panier : elle partira avec lui.
    Couverte,
}

/// Où en est un dossier vis-à-vis des exclusions (E1-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EtatExclusion {
    /// Exclu au dernier scan, et toujours exclu.
    Exclu,
    /// Exclu depuis : son contenu disparaîtra au prochain scan.
    AExclure,
    /// Exclu au dernier scan, mais plus maintenant : il sera parcouru.
    AScanner,
    /// Instantané non monté (AUDIT P-3) : jamais parcouru.
    Instantane,
}

impl EtatExclusion {
    /// Pour la colonne Risque (11 colonnes au plus).
    fn etiquette(self) -> &'static str {
        textes::t().exclusion_etiquette(self.dans_le_catalogue())
    }

    /// Le même état, tel que le connaît le catalogue des textes.
    fn dans_le_catalogue(self) -> Exclusion {
        match self {
            EtatExclusion::Exclu => Exclusion::Exclu,
            EtatExclusion::AExclure => Exclusion::AExclure,
            EtatExclusion::AScanner => Exclusion::AScanner,
            EtatExclusion::Instantane => Exclusion::Instantane,
        }
    }

    /// Pour la fiche.
    fn phrase(self) -> &'static str {
        textes::t().exclusion_phrase(self.dans_le_catalogue())
    }
}

/// L'état d'exclusion d'une ligne : d'après l'index (exclu au dernier scan)
/// et d'après les exclusions actuelles.
pub(super) fn etat_exclusion(
    exclusions: &Exclusions,
    ex: &Explorateur,
    ligne: &Ligne,
) -> Option<EtatExclusion> {
    if !matches!(ligne, Ligne::Dossier(_) | Ligne::Partition { .. }) {
        return None;
    }
    if ligne.est_instantane() {
        return Some(EtatExclusion::Instantane);
    }
    let maintenant = ex.chemin_de(ligne).is_some_and(|c| exclusions.exclut(&c));
    match (ligne.est_exclu(), maintenant) {
        (true, true) => Some(EtatExclusion::Exclu),
        (false, true) => Some(EtatExclusion::AExclure),
        (true, false) => Some(EtatExclusion::AScanner),
        (false, false) => None,
    }
}

/// Dessine l'Explorateur dans `zone` : le tableau à gauche, la fiche à droite
/// (si l'écran est assez large).
pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let largeur_fiche = largeur_fiche(zone.width);
    let [liste, fiche] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(largeur_fiche)]).areas(zone);

    dessiner_liste(frame, liste, app, zones);
    if largeur_fiche > 0 {
        // S-13 : à quel paquet appartient l'élément choisi (hors du dossier
        // personnel).
        let paquet = app
            .explorateur
            .ligne_selectionnee()
            .filter(|l| !matches!(l, Ligne::PetitsFichiers(_) | Ligne::Partition { .. }))
            .map(|l| !matches!(l, Ligne::Fichier(_)))
            .zip(app.explorateur.chemin_selection())
            .and_then(|(dossier, chemin)| app.ligne_paquet(&chemin, dossier));
        let exclusion = app
            .explorateur
            .ligne_selectionnee()
            .and_then(|l| etat_exclusion(&app.exclusions_resolues, &app.explorateur, l));
        // E2-7 : la répartition du dossier choisi (pas d'un fichier).
        let repartition = app
            .explorateur
            .ligne_selectionnee()
            .filter(|l| matches!(l, Ligne::Dossier(_) | Ligne::Partition { .. }))
            .and_then(|_| app.repartition_selection())
            .map(|(_, r)| r);
        // E1-7 : le dossier (ou celui du fichier) a-t-il été rescanné seul ?
        let rescanne = app
            .explorateur
            .ligne_selectionnee()
            .and_then(|l| match l {
                Ligne::Dossier(d) | Ligne::Partition { dossier: d, .. } => Some(d.id),
                Ligne::Fichier(_) | Ligne::PetitsFichiers(_) => {
                    app.explorateur.dossier_courant().map(|(_, d)| d.id)
                }
            })
            .zip(app.explorateur.index())
            .and_then(|(id, index)| index.rescanne_le(id).ok().flatten());
        // E1-10 : ce que vaut la date d'ouverture sur la partition du fichier.
        let atime = app
            .explorateur
            .chemin_selection()
            .map_or(crate::atime::Fiabilite::Inconnue, |c| app.atime.pour(&c));
        dessiner_fiche(
            frame,
            fiche,
            app,
            Complements {
                rescanne,
                exclusion,
                paquet,
                repartition,
                atime,
            },
        );
    }
}

// --- Tableau -------------------------------------------------------------------

fn dessiner_liste(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let palette = app.palette;
    let survol = app.survol;
    let decalage = app.decalage;
    // On emprunte deux champs différents de `app` en même temps : l'un en
    // lecture (`message`), l'autre en écriture (`explorateur`). Rust l'accepte
    // car il voit qu'ils ne se chevauchent pas.
    let message = &app.message;
    let regles = &app.regles;
    let projets = &app.dev.projets;
    let repartitions = &app.repartitions;
    let panier = &app.panier;
    let exclusions = &app.exclusions_resolues;
    let couleur = app.couleur_treemap;
    let avec_bande = app.bande_treemap;
    let ex = &mut app.explorateur;

    let mut cadre = Block::bordered().title(format!(" {} ", super::Onglet::Explorer.titre()));
    let interieur = cadre.inner(zone);
    // La bande de treemap (`t`) prend les deux dernières lignes, s'il reste
    // assez de place pour le tableau.
    let (interieur, rect_bande) = if avec_bande && interieur.height >= 10 {
        let [haut, bande] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(interieur);
        (haut, Some(bande))
    } else {
        (interieur, None)
    };

    // Hauteur du corps : l'intérieur moins le fil d'Ariane et l'en-tête.
    ex.hauteur = usize::from(interieur.height.saturating_sub(2)).max(1);
    ex.assurer_visible();

    if let Some(message) = message {
        // Coupé avec « … » s'il est trop long, en laissant la place du
        // compteur de lignes à droite.
        let compteur = if ex.lignes.len() > ex.hauteur { 16 } else { 0 };
        let place = usize::from(zone.width).saturating_sub(4 + compteur);
        if message.width() <= place {
            cadre = cadre.title_bottom(Line::from(format!(" {message} ")).left_aligned());
        } else {
            // Coupé : « … M lire en entier », et un clic l'ouvre en entier
            // (AUDIT L3-3).
            let complet = super::vue::lire_en_entier();
            let lire = if place >= complet.width() + super::vue::TEXTE_AVANT_DESCRIPTION {
                complet
            } else {
                " M".to_string()
            };
            let texte = ajuster(message, place.saturating_sub(lire.width()));
            let ligne = Line::from(vec![
                Span::raw(format!(" {}", texte.trim_end())),
                Span::styled(" M", palette.touche()),
                Span::raw(format!("{} ", &lire[2..])),
            ]);
            let largeur = u16::try_from(ligne.width()).unwrap_or(0);
            if zone.height > 0 {
                let rect = Rect::new(zone.x + 1, zone.bottom() - 1, largeur, 1).intersection(zone);
                zones.ajouter(rect, Cible::Action(Action::LireMessage));
            }
            cadre = cadre.title_bottom(ligne.left_aligned());
        }
    }
    if ex.lignes.len() > ex.hauteur {
        let fin = (ex.defilement + ex.hauteur).min(ex.lignes.len());
        cadre = cadre.title_bottom(
            Line::from(format!(
                " {}–{} / {} ",
                ex.defilement + 1,
                fin,
                ex.lignes.len()
            ))
            .right_aligned(),
        );
    }
    frame.render_widget(cadre, zone);
    if interieur.height < 3 {
        return;
    }

    let [rect_fil, rect_entete, corps] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(interieur);

    dessiner_fil(frame, rect_fil, ex, palette, survol, zones);
    dessiner_entete(frame, rect_entete, ex, palette, survol, zones);
    if let Some(rect_bande) = rect_bande {
        let ctx = vue_treemap::Contexte {
            ex,
            regles,
            projets,
            repartitions,
            palette,
            couleur,
            survol,
        };
        vue_treemap::dessiner_bande(frame, rect_bande, &ctx, zones);
    }

    if let Some(erreur) = &ex.erreur {
        let texte = Paragraph::new(erreur.as_str()).wrap(Wrap { trim: true });
        frame.render_widget(texte, corps);
        return;
    }
    if ex.lignes.is_empty() {
        let texte = if ex.dossier_courant().is_some_and(|(_, d)| d.instantane) {
            format!("   {}", textes::t().instantane_non_lu())
        } else if ex.dossier_courant().is_some_and(|(_, d)| d.exclu) {
            format!("   {}", textes::t().dossier_exclu_non_lu())
        } else {
            format!("   {}", textes::t().dossier_vide())
        };
        frame.render_widget(Span::styled(texte, Style::new().dim()), corps);
        return;
    }

    let largeur = usize::from(corps.width);
    let tableau = Tableau {
        largeur,
        detaille: ex.detaille,
        plus_gros: ex.lignes.iter().map(Ligne::taille).max().unwrap_or(0),
        maintenant: format::maintenant(),
        palette,
        decalage,
    };

    // `skip` saute les lignes défilées, `take` s'arrête au bas de l'écran.
    for (i, ligne) in ex
        .lignes
        .iter()
        .enumerate()
        .skip(ex.defilement)
        .take(usize::from(corps.height))
    {
        let y = corps.y + u16::try_from(i - ex.defilement).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let cible = Cible::Ligne(i);

        let risque = risque_affiche(ex, regles, projets, ligne);
        let case = case_de(ex, regles, panier, ligne);
        let exclusion = etat_exclusion(exclusions, ex, ligne);
        let spans = cellules(ligne, case, risque, exclusion, &tableau);
        let style = if i == ex.selection {
            palette.selection()
        } else if survol == Some(cible) {
            Style::new().fg(palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(spans).style(style), rect);
        zones.ajouter(rect, cible);
        if case != Case::Aucune {
            // La case elle-même, ajoutée après la ligne pour passer devant.
            zones.ajouter(Rect::new(rect.x + 1, y, 3, 1), Cible::Case(i));
        }
    }
}

/// La case du panier d'une ligne. Seules les vérifications rapides (règles)
/// décident ici ; les droits et les dépôts git sont vérifiés à l'ajout.
fn case_de(ex: &Explorateur, regles: &Regles, panier: &Panier, ligne: &Ligne) -> Case {
    match ex.candidat(ligne) {
        Some(candidat) => case_pour(&candidat, regles, panier),
        None => Case::Aucune,
    }
}

/// La case du panier pour un élément proposé (commune aux onglets).
pub(super) fn case_pour(candidat: &Candidat, regles: &Regles, panier: &Panier) -> Case {
    match panier.etat(&candidat.chemin) {
        Etat::Coche => Case::Cochee,
        Etat::Couvert(_) => Case::Couverte,
        Etat::Absent if candidat.refus_immediat(regles).is_some() => Case::Aucune,
        Etat::Absent => Case::Vide,
    }
}

/// La case dessinée : `[ ]`, `[x]`, ou rien si l'élément ne peut pas y aller.
pub(super) fn span_case(case: Case, palette: Palette) -> Span<'static> {
    match case {
        Case::Aucune => Span::raw("   "),
        Case::Vide => Span::styled("[ ]", Style::new().dim()),
        Case::Cochee => Span::styled("[x]", Style::new().fg(palette.accent()).bold()),
        Case::Couverte => Span::styled("[x]", Style::new().dim()),
    }
}

/// Largeur de la fiche à droite selon la largeur disponible (0 : pas de fiche).
pub(super) fn largeur_fiche(largeur: u16) -> u16 {
    match largeur {
        // Au-delà de 140 colonnes, la fiche grandit (d'une colonne pour
        // deux, 70 au plus) : les colonnes de la liste ont une largeur bornée.
        w if w >= 90 => (36 + w.saturating_sub(140) / 2).min(70),
        w if w >= 72 => 30,
        _ => 0,
    }
}

/// La règle qui s'applique à une ligne. Le résumé des petits fichiers hérite
/// de la règle de son dossier.
fn risque_de<'a>(
    ex: &Explorateur,
    regles: &'a Regles,
    ligne: &Ligne,
) -> Option<Correspondance<'a>> {
    let chemin = ex.chemin_de(ligne)?;
    let mut correspondance = regles.pour(&chemin)?;
    if matches!(ligne, Ligne::PetitsFichiers(_)) {
        correspondance.exacte = false;
    }
    Some(correspondance)
}

/// Le risque montré dans la colonne Risque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RisqueAffiche {
    pub risque: Risque,
    /// Faux : hérité d'un dossier parent (affiché atténué).
    pub exacte: bool,
}

/// Le risque d'une ligne : celui de la règle qui s'applique, sinon ce que
/// sait l'onglet Dev (dossier régénérable d'un projet, historique git :
/// AUDIT A-2, A-3).
pub(super) fn risque_affiche(
    ex: &Explorateur,
    regles: &Regles,
    projets: &[Projet],
    ligne: &Ligne,
) -> Option<RisqueAffiche> {
    let chemin = ex.chemin_de(ligne)?;
    risque_au_chemin(
        regles,
        projets,
        &chemin,
        matches!(ligne, Ligne::PetitsFichiers(_)),
    )
}

/// Le risque de ce qui est à `chemin` : d'après les règles, sinon d'après
/// l'onglet Dev. `petits` : le résumé des petits fichiers d'un dossier, qui
/// n'est jamais une correspondance exacte. Sert aussi aux sous-blocs de la
/// Treemap, qui ne sont pas des lignes du niveau courant.
pub(super) fn risque_au_chemin(
    regles: &Regles,
    projets: &[Projet],
    chemin: &std::path::Path,
    petits: bool,
) -> Option<RisqueAffiche> {
    if let Some(c) = regles.pour(chemin) {
        return Some(RisqueAffiche {
            risque: c.regle.risque,
            exacte: c.exacte && !petits,
        });
    }
    let reconnu = reconnaitre(projets, chemin)?;
    Some(RisqueAffiche {
        risque: reconnu.risque(),
        exacte: reconnu.exact() && !petits,
    })
}

/// Ce que sait l'onglet Dev d'une ligne. Le résumé des petits fichiers
/// hérite de son dossier.
fn reconnu_de<'a>(ex: &Explorateur, projets: &'a [Projet], ligne: &Ligne) -> Option<Reconnu<'a>> {
    let chemin = ex.chemin_de(ligne)?;
    reconnaitre(projets, &chemin)
}

/// Les lignes de fiche de ce que sait l'onglet Dev (AUDIT A-2, A-3).
fn lignes_reconnu(reconnu: &Reconnu, palette: Palette) -> Vec<Line<'static>> {
    let risque = reconnu.risque();
    let entete = |texte: String| {
        Line::from(vec![
            palette.span_risque(risque),
            Span::raw(format!(" · {texte}")),
        ])
    };
    match reconnu {
        Reconnu::Regenerable {
            projet,
            dossier,
            exact,
        } => {
            let nom = format::nom_affichable(&projet.nom());
            let quoi = dossier.sorte.libelle();
            if *exact {
                let recette = dossier.recette();
                vec![
                    entete(textes::t().dev_du_projet(quoi, &nom)),
                    Line::from(textes::t().se_recree(&recette.etapes_texte())),
                ]
            } else {
                let parent = format::nom_affichable(
                    &dossier
                        .chemin
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                );
                vec![entete(textes::t().dev_fait_partie(&parent, quoi, &nom))]
            }
        }
        Reconnu::HistoriqueGit { depot, exact } => {
            let nom =
                format::nom_affichable(&depot.file_name().unwrap_or_default().to_string_lossy());
            if *exact {
                vec![
                    entete(textes::t().historique_git(&nom)),
                    Line::from(textes::t().historique_git_explication()),
                ]
            } else {
                vec![entete(textes::t().fait_partie_historique_git(&nom))]
            }
        }
    }
}

/// Les colonnes du tableau, selon la place : le nom d'abord (entre
/// [`NOM_MIN`] et [`NOM_MAX`]), puis la barre (épuré) ou les colonnes
/// Fichiers et Récent (détaillé) si elles tiennent ; la taille et le risque
/// sont toujours là.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Colonnes {
    nom: usize,
    /// 0 : pas de barre.
    barre: usize,
    fichiers: bool,
    recent: bool,
}

fn colonnes(largeur: usize, detaille: bool) -> Colonnes {
    // Marque et case, nom, espace, taille, … , deux espaces, risque.
    let dispo = largeur.saturating_sub(LARGEUR_MARQUE + 1 + LARGEUR_TAILLE + 2 + LARGEUR_RISQUE);
    let mut c = Colonnes {
        nom: 0,
        barre: 0,
        fichiers: false,
        recent: false,
    };
    let mut reste = dispo;
    if detaille {
        // Fichiers d'abord, Récent ensuite : chacune prend sa largeur et une espace.
        if reste > NOM_MIN_DETAILLE + LARGEUR_FICHIERS {
            c.fichiers = true;
            reste -= LARGEUR_FICHIERS + 1;
        }
        if reste > NOM_MIN_DETAILLE + LARGEUR_RECENT {
            c.recent = true;
            reste -= LARGEUR_RECENT + 1;
        }
    } else {
        // La barre et ses deux espaces ; trop courte (moins de 4), elle ne
        // dirait rien.
        let barre = reste.saturating_sub(NOM_MIN + 2).min(LARGEUR_BARRE);
        if barre >= 4 {
            c.barre = barre;
            reste -= barre + 2;
        }
    }
    c.nom = reste.clamp(6, NOM_MAX);
    // Grand écran (AUDIT C-12) : le nom reste borné pour que la taille reste
    // près de lui, et la place libre va à la barre, qui gagne en précision,
    // plutôt qu'à un vide à droite. Le risque finit au bord de la liste.
    if c.barre > 0 {
        c.barre += reste.saturating_sub(c.nom);
    }
    c
}

/// Les cellules d'une ligne du tableau.
/// Ce qui vaut pour toutes les lignes du tableau.
#[derive(Clone, Copy)]
struct Tableau {
    largeur: usize,
    detaille: bool,
    /// Taille de la plus grosse ligne (pour les barres de proportion).
    plus_gros: u64,
    maintenant: i64,
    palette: Palette,
    /// Défilement horizontal des noms (E9-4).
    decalage: usize,
}

fn cellules(
    ligne: &Ligne,
    case: Case,
    risque: Option<RisqueAffiche>,
    exclusion: Option<EtatExclusion>,
    tableau: &Tableau,
) -> Vec<Span<'static>> {
    // On « déstructure » la structure : chaque champ devient une variable locale.
    let Tableau {
        largeur,
        detaille,
        plus_gros,
        maintenant,
        palette,
        decalage,
    } = *tableau;
    let cols = colonnes(largeur, detaille);
    let attenue = matches!(ligne, Ligne::PetitsFichiers(_));
    let style_nom = if attenue {
        Style::new().dim()
    } else if ligne.est_ouvrable() {
        Style::new().bold()
    } else {
        Style::new()
    };
    // Un dossier illisible qui a aussi une règle : l'alerte passe devant le nom,
    // la colonne Risque montrant la règle. Une alerte n'est jamais masquée.
    let alerte = ligne.est_illisible() && risque.is_some();
    let marque = match (alerte, ligne.est_ouvrable()) {
        (true, true) => "⚠▸ ",
        (true, false) => "⚠  ",
        (false, true) => " ▸ ",
        (false, false) => "   ",
    };

    let mut spans = vec![
        Span::raw(" "),
        span_case(case, palette),
        Span::raw(marque),
        Span::styled(colonne::nom(&ligne.nom(), cols.nom, decalage), style_nom),
        Span::raw(" "),
        // Un dossier exclu : sa taille est inconnue.
        Span::raw(a_droite(
            &if ligne.est_exclu() {
                "—".to_string()
            } else {
                format::taille(ligne.taille())
            },
            LARGEUR_TAILLE,
        )),
    ];

    if detaille {
        let age = format::age_court(ligne.recent(), maintenant);
        let (fichiers, recent) = match ligne {
            Ligne::PetitsFichiers(t) => (format::nombre_court(t.fichiers), String::new()),
            Ligne::Fichier(_) => (String::new(), age),
            _ => (format::nombre_court(ligne.fichiers()), age),
        };
        if cols.fichiers {
            spans.push(Span::raw(format!(
                " {}",
                a_droite(&fichiers, LARGEUR_FICHIERS)
            )));
        }
        if cols.recent {
            spans.push(Span::raw(format!(" {}", a_droite(&recent, LARGEUR_RECENT))));
        }
        spans.push(Span::raw("  "));
    } else if cols.barre == 0 {
        spans.push(Span::raw("  "));
    } else {
        let proportion = if plus_gros > 0 {
            ligne.taille() as f64 / plus_gros as f64
        } else {
            0.0
        };
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            barre(proportion, cols.barre),
            Style::new().fg(palette.accent()),
        ));
        spans.push(Span::raw("  "));
    }

    // Colonne Risque : vide quand ni une règle ni l'onglet Dev ne connaissent
    // l'élément. Un risque hérité du dossier parent est atténué.
    match risque {
        // L'exclusion passe devant : elle dit ce que vaut la ligne elle-même.
        _ if exclusion.is_some() => spans.push(Span::styled(
            exclusion.map(EtatExclusion::etiquette).unwrap_or_default(),
            Style::new().dim(),
        )),
        Some(r) => {
            let mut span = palette.span_risque(r.risque);
            if !r.exacte {
                span.style = span.style.add_modifier(Modifier::DIM);
            }
            spans.push(span);
        }
        None if ligne.est_illisible() => spans.push(Span::styled(
            textes::t().illisible(),
            Style::new().fg(palette.couleur_risque(Risque::AVerifier)),
        )),
        None => {}
    }
    spans
}

/// Le fil d'Ariane (`Partitions › / › home › ana`) et le bouton du mode.
pub(super) fn dessiner_fil(
    frame: &mut Frame,
    zone: Rect,
    ex: &Explorateur,
    palette: Palette,
    survol: Option<Cible>,
    zones: &mut Zones,
) {
    // Le bouton à droite.
    let libelle_bouton = if ex.detaille {
        textes::t().bouton_epure()
    } else {
        textes::t().bouton_details()
    };
    let largeur_bouton = u16::try_from(libelle_bouton.width()).unwrap_or(0);
    let cible_bouton = Cible::Action(Action::Details);
    let style_bouton = if survol == Some(cible_bouton) {
        palette.survol()
    } else {
        palette.touche()
    };
    let [rect_fil, rect_bouton] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(largeur_bouton + 1)])
            .areas(zone);
    ligne_cliquable(
        frame,
        rect_bouton,
        vec![(
            Span::styled(libelle_bouton, style_bouton),
            Some(cible_bouton),
        )],
        zones,
    );

    // Le fil : si trop long, on remplace les premiers dossiers par « … ».
    let fil: Vec<String> = ex.fil().iter().map(|s| format::nom_affichable(s)).collect();
    let place = usize::from(rect_fil.width).saturating_sub(2);
    let mut premier = 1;
    let largeur_depuis = |debut: usize| -> usize {
        fil[0].width()
            + fil[debut..].iter().map(|s| s.width() + 3).sum::<usize>()
            + if debut > 1 { 4 } else { 0 }
    };
    while premier + 1 < fil.len() && largeur_depuis(premier) > place {
        premier += 1;
    }
    // Encore trop long (un seul dossier au nom interminable, ou la racine
    // d'un scan) : le dernier élément garde sa fin, précédée de « … ».
    let depasse = largeur_depuis(premier).saturating_sub(place);
    // `let mut fil = fil` : « redéclarer » la variable pour pouvoir la
    // modifier ; la fermeture qui l'empruntait n'est plus utilisée.
    let mut fil = fil;
    if depasse > 0 && fil.len() > 1 {
        let dernier = fil.len() - 1;
        let garde = fil[dernier].width().saturating_sub(depasse + 1).max(4);
        fil[dernier] = fin_visible(&fil[dernier], garde);
    }

    let separateur = || (Span::styled(" › ", Style::new().dim()), None);
    let mut morceaux = vec![(Span::raw(" "), None)];
    let dernier = fil.len() - 1;
    // `chain` met deux itérateurs bout à bout : la racine, puis la fin du fil.
    for (n, libelle) in std::iter::once((0, &fil[0])).chain(fil.iter().enumerate().skip(premier)) {
        if n > 0 {
            morceaux.push(separateur());
        }
        if n == premier && premier > 1 {
            morceaux.push((Span::styled("… › ", Style::new().dim()), None));
        }
        if n == dernier {
            morceaux.push((Span::styled(libelle.clone(), Style::new().bold()), None));
        } else {
            let cible = Cible::Fil(n);
            let style = if survol == Some(cible) {
                palette.survol()
            } else {
                Style::new().fg(palette.accent())
            };
            morceaux.push((Span::styled(libelle.clone(), style), Some(cible)));
        }
    }
    ligne_cliquable(frame, rect_fil, morceaux, zones);
}

/// Les en-têtes de colonnes, cliquables pour trier. Le tri actif porte une flèche.
fn dessiner_entete(
    frame: &mut Frame,
    zone: Rect,
    ex: &Explorateur,
    palette: Palette,
    survol: Option<Cible>,
    zones: &mut Zones,
) {
    let titre = |tri: Tri, texte: &str| -> String {
        match (ex.tri == tri, tri) {
            (true, Tri::Nom) => format!("{texte} ▴"),
            (true, _) => format!("{texte} ▾"),
            (false, _) => texte.to_string(),
        }
    };
    let colonne = |tri: Tri, texte: String| -> (Span<'static>, Option<Cible>) {
        let cible = Cible::Colonne(tri);
        let style = if survol == Some(cible) {
            palette.survol()
        } else if ex.tri == tri {
            Style::new().bold()
        } else {
            Style::new().dim()
        };
        (Span::styled(texte, style), Some(cible))
    };

    let largeur = usize::from(zone.width);
    let cols = colonnes(largeur, ex.detaille);
    let mut morceaux = vec![
        (Span::raw(" ".repeat(LARGEUR_MARQUE)), None),
        colonne(
            Tri::Nom,
            ajuster(&titre(Tri::Nom, textes::t().colonne_nom()), cols.nom),
        ),
        (Span::raw(" "), None),
        colonne(
            Tri::Taille,
            a_droite(
                &titre(Tri::Taille, textes::t().colonne_taille()),
                LARGEUR_TAILLE,
            ),
        ),
    ];
    // Le tri sur une colonne qui n'est pas affichée (mode épuré, petit
    // écran) : on le dit à la place de la barre, cliquable pour en changer.
    let tri_cache = match ex.tri {
        Tri::Fichiers if !cols.fichiers => Some(Tri::Fichiers.libelle()),
        Tri::Recent if !cols.recent => Some(Tri::Recent.libelle()),
        _ => None,
    };
    if ex.detaille {
        if cols.fichiers {
            morceaux.push((Span::raw(" "), None));
            morceaux.push(colonne(
                Tri::Fichiers,
                a_droite(
                    &titre(Tri::Fichiers, textes::t().colonne_fichiers()),
                    LARGEUR_FICHIERS,
                ),
            ));
        }
        if cols.recent {
            morceaux.push((Span::raw(" "), None));
            morceaux.push(colonne(
                Tri::Recent,
                a_droite(
                    &titre(Tri::Recent, textes::t().colonne_recent()),
                    LARGEUR_RECENT,
                ),
            ));
        }
        morceaux.push((Span::raw("  "), None));
    } else if cols.barre > 0 {
        morceaux.push((Span::raw("  "), None));
        let texte = tri_cache.map_or(String::new(), |t| textes::t().tri_cache(t));
        morceaux.push((
            Span::styled(ajuster(&texte, cols.barre), Style::new().bold()),
            Some(Cible::Action(Action::TriSuivant)),
        ));
        morceaux.push((Span::raw("  "), None));
    } else {
        morceaux.push((Span::raw("  "), None));
    }
    morceaux.push((
        Span::styled(textes::t().colonne_risque(), Style::new().dim()),
        None,
    ));

    ligne_cliquable(frame, zone, morceaux, zones);
}

// --- Fiche ---------------------------------------------------------------------

/// Ce que la fiche montre en plus de l'élément lui-même : son état
/// d'exclusion (E1-9) et le paquet qui le possède (S-13).
struct Complements {
    /// Date du rescan ciblé qui a mis ces chiffres à jour (E1-7).
    rescanne: Option<i64>,
    exclusion: Option<EtatExclusion>,
    paquet: Option<String>,
    repartition: Option<crate::repartition::Repartition>,
    /// Ce que vaut la date d'ouverture de l'élément (E1-10).
    atime: crate::atime::Fiabilite,
}

fn dessiner_fiche(frame: &mut Frame, zone: Rect, app: &App, complements: Complements) {
    let ex = &app.explorateur;
    let (regles, projets, panier, palette) =
        (&app.regles, &app.dev.projets[..], &app.panier, app.palette);
    let Complements {
        rescanne,
        exclusion,
        paquet,
        repartition,
        atime,
    } = complements;
    let cadre = Block::bordered()
        .title(format!(" {} ", textes::t().titre_fiche()))
        .padding(Padding::horizontal(1));
    let largeur = usize::from(cadre.inner(zone).width);
    let lignes = match ex.ligne_selectionnee() {
        Some(ligne) => {
            let mut lignes = lignes_fiche(ex, ligne, largeur, regles, projets, palette, atime);
            if let Some(date_rescan) = rescanne {
                lignes.push(Line::from(Span::styled(
                    textes::t().rescanne_le(&date(date_rescan)),
                    Style::new().dim(),
                )));
            }
            if let Some(exclusion) = exclusion {
                lignes.push(Line::default());
                lignes.push(Line::from(exclusion.phrase()));
            }
            if let Some(paquet) = paquet {
                lignes.push(Line::default());
                lignes.push(Line::from(Span::styled(
                    format!("■ {paquet}"),
                    Style::new().fg(palette.couleur_risque(Risque::Protege)),
                )));
                if !paquet.ends_with('…') {
                    lignes.push(Line::from(Span::styled(
                        textes::t().paquet_applis(),
                        Style::new().dim(),
                    )));
                }
            }
            lignes.push(Line::default());
            lignes.push(etat_panier(ex, ligne, regles, panier, palette));
            // E2-7 : la répartition, avant l'état du panier, avec autant de
            // parts (5 au plus) que la place laissée par le reste en permet ;
            // l'état du panier doit rester visible.
            let hauteur = usize::from(cadre.inner(zone).height);
            let occupees: usize = lignes.iter().map(|l| lignes_occupees(l, largeur)).sum();
            // Au moins la ligne vide et le titre (qui rappelle `g`).
            if let Some(r) = repartition.filter(|_| hauteur >= occupees + 2) {
                // Titre, ligne vide avant, « + n autres ».
                let nombre = hauteur.saturating_sub(occupees + 3).min(5);
                let mut ajout = vec![Line::default()];
                ajout.extend(super::vue_repartition::lignes_fiche(
                    &r, largeur, nombre, palette,
                ));
                let position = lignes.len() - 2;
                lignes.splice(position..position, ajout);
            }
            lignes
        }
        None => Vec::new(),
    };
    let texte = Paragraph::new(lignes)
        .block(cadre)
        .wrap(Wrap { trim: false });
    frame.render_widget(texte, zone);
}

/// Le nombre de lignes d'écran qu'occupe `ligne` une fois coupée entre les
/// mots à `largeur` colonnes, comme le fait `Paragraph` avec `Wrap`.
fn lignes_occupees(ligne: &Line, largeur: usize) -> usize {
    let largeur = largeur.max(1);
    let texte: String = ligne.spans.iter().map(|s| s.content.as_ref()).collect();
    let mut lignes = 1;
    let mut colonne = 0;
    for mot in texte.split(' ') {
        let w = mot.width();
        if colonne == 0 {
            // Un mot plus long que la ligne est coupé où il faut.
            lignes += w.saturating_sub(1) / largeur;
            colonne = w % largeur;
            if w > 0 && colonne == 0 {
                colonne = largeur;
            }
        } else if colonne + 1 + w <= largeur {
            colonne += 1 + w;
        } else {
            lignes += 1 + w.saturating_sub(1) / largeur;
            colonne = w % largeur;
        }
    }
    lignes
}

/// Le contenu de la fiche de l'élément sélectionné.
pub fn lignes_fiche(
    ex: &Explorateur,
    ligne: &Ligne,
    largeur: usize,
    regles: &Regles,
    projets: &[Projet],
    palette: Palette,
    atime: crate::atime::Fiabilite,
) -> Vec<Line<'static>> {
    let risque = risque_de(ex, regles, ligne);
    let maintenant = format::maintenant();
    let total = ex.taille_totale();
    let part = if total > 0 {
        textes::t().pour_cent(&format::nombre(
            (ligne.taille() as f64 * 100.0 / total as f64).round() as u64,
        ))
    } else {
        "—".to_string()
    };
    let de_quoi = match ex.dossier_courant() {
        Some((chemin, _)) => {
            textes::t().part_de(&format::nom_affichable(&chemin.file_name().map_or_else(
                || chemin.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )))
        }
        None => textes::t().part_des_partitions().to_string(),
    };

    let mut lignes = vec![Line::from(Span::styled(
        format::nom_affichable(&ligne.nom()),
        Style::new().bold(),
    ))];

    // Un dossier exclu (E1-9) : rien n'a été lu, pas de taille ni de
    // nombre de fichiers à montrer, qui seraient faux.
    if ligne.est_exclu() {
        if ex.detaille
            && let Some(chemin) = ex.chemin_selection()
        {
            lignes.push(Line::from(vec![
                Span::styled(
                    format!("{:<13}", textes::t().champ(Champ::Chemin)),
                    Style::new().dim(),
                ),
                Span::raw(format::nom_affichable(&chemin.display().to_string())),
            ]));
        }
        lignes.push(Line::from(textes::t().taille_inconnue_exclu()));
        return lignes;
    }

    if ex.detaille {
        lignes.push(Line::from(Span::styled(
            "─".repeat(largeur),
            Style::new().dim(),
        )));
        let mut champ = |cle: Champ, valeur: String| {
            let cle = textes::t().champ(cle);
            lignes.push(Line::from(vec![
                Span::styled(format!("{cle:<13}"), Style::new().dim()),
                Span::raw(valeur),
            ]));
        };
        if let Some(chemin) = ex.chemin_selection() {
            champ(
                Champ::Chemin,
                format::nom_affichable(&chemin.display().to_string()),
            );
        }
        champ(Champ::Taille, format::taille(ligne.taille()));
        champ(Champ::Part, format!("{part} {de_quoi}"));
        match ligne {
            Ligne::Partition {
                type_fs, dossier, ..
            } => {
                champ(Champ::Systeme, type_fs.clone());
                champ(
                    Champ::Apparente,
                    format::taille(dossier.totaux.taille_apparente),
                );
                champ(Champ::Fichiers, format::nombre(dossier.totaux.fichiers));
                champ(Champ::Dossiers, format::nombre(dossier.totaux.dossiers));
            }
            Ligne::Dossier(dossier) => {
                champ(
                    Champ::Apparente,
                    format::taille(dossier.totaux.taille_apparente),
                );
                champ(Champ::Fichiers, format::nombre(dossier.totaux.fichiers));
                champ(Champ::Dossiers, format::nombre(dossier.totaux.dossiers));
                champ(Champ::PlusRecent, date(dossier.plus_recent));
            }
            Ligne::Fichier(f) => {
                champ(Champ::Apparente, format::taille(f.taille_apparente));
                champ(Champ::Modifie, date(f.modifie));
                // E1-10 : selon le montage, à un jour près, ou inconnue.
                champ(Champ::Ouvert, atime.texte(&date(f.accede)));
                if f.liens > 1 {
                    champ(Champ::Liens, textes::t().noms_pour_ce_fichier(f.liens));
                }
            }
            Ligne::PetitsFichiers(t) => {
                champ(Champ::Fichiers, format::nombre(t.fichiers));
                champ(Champ::Apparente, format::taille(t.taille_apparente));
            }
        }
    } else {
        lignes.push(Line::from(format!(
            "{} · {part} {de_quoi}",
            format::taille(ligne.taille())
        )));
    }

    lignes.push(Line::default());
    match (risque, reconnu_de(ex, projets, ligne)) {
        (Some(c), _) => lignes.extend(lignes_regle(c, ex.detaille, palette)),
        (None, Some(reconnu)) => {
            lignes.push(Line::from(phrase(ligne, maintenant)));
            lignes.push(Line::default());
            lignes.extend(lignes_reconnu(&reconnu, palette));
        }
        (None, None) => lignes.push(Line::from(phrase(ligne, maintenant))),
    }

    // Règle S-6 : un dossier qui contient un élément protégé.
    let protege_lui_meme = risque.is_some_and(|c| c.regle.risque == Risque::Protege);
    if ligne.est_ouvrable()
        && !protege_lui_meme
        && let Some(chemin) = ex.chemin_de(ligne)
        && let Some(protege) = regles.protege_present_dedans(&chemin)
    {
        lignes.push(Line::default());
        lignes.push(Line::from(textes::t().contient_protege(protege.nom())));
    }

    if ligne.est_illisible() {
        lignes.push(Line::default());
        lignes.push(Line::from(textes::t().partie_illisible()));
    }
    lignes
}

/// Où en est l'élément par rapport au panier, en une ligne.
fn etat_panier(
    ex: &Explorateur,
    ligne: &Ligne,
    regles: &Regles,
    panier: &Panier,
    palette: Palette,
) -> Line<'static> {
    match ex.candidat(ligne) {
        Some(candidat) => etat_panier_pour(&candidat, regles, panier, palette),
        None => Line::default(),
    }
}

/// Où en est un élément proposé par rapport au panier (commun aux onglets).
pub(super) fn etat_panier_pour(
    candidat: &Candidat,
    regles: &Regles,
    panier: &Panier,
    palette: Palette,
) -> Line<'static> {
    match panier.etat(&candidat.chemin) {
        Etat::Coche => Line::from(Span::styled(
            textes::t().dans_le_panier(),
            Style::new().fg(palette.accent()),
        )),
        Etat::Couvert(parent) => Line::from(
            textes::t().partira_avec(&format::nom_affichable(&parent.display().to_string())),
        ),
        Etat::Absent => match candidat.refus_immediat(regles) {
            Some(refus) => Line::from(Span::styled(
                textes::t().pas_de_panier(&refus.explication()),
                Style::new().dim(),
            )),
            None => Line::from(Span::styled(
                textes::t().espace_ajouter(),
                Style::new().dim(),
            )),
        },
    }
}

/// Ce que dit la règle : une phrase en mode épuré, le détail sinon.
pub(super) fn lignes_regle(
    c: Correspondance,
    detaille: bool,
    palette: Palette,
) -> Vec<Line<'static>> {
    let r = c.regle;
    let mut risque = palette.span_risque(r.risque);
    risque.style = risque.style.add_modifier(Modifier::BOLD);
    let titre = if c.exacte {
        r.nom().to_string()
    } else {
        textes::t().fait_partie_de(r.nom())
    };
    let mut lignes = vec![Line::from(vec![risque, Span::raw(format!(" · {titre}"))])];

    if !detaille {
        let phrase = if r.on_perd().is_empty() {
            r.c_est_quoi()
        } else {
            r.on_perd()
        };
        lignes.push(Line::from(phrase.to_string()));
        return lignes;
    }

    let paragraphe = |cle: ChampRegle, texte: &str| {
        let cle = textes::t().champ_regle(cle);
        Line::from(vec![
            Span::styled(
                format!("{cle}{}", textes::t().deux_points()),
                Style::new().dim(),
            ),
            Span::raw(texte.to_string()),
        ])
    };
    lignes.push(Line::default());
    lignes.push(paragraphe(ChampRegle::Famille, r.famille_affichee()));
    lignes.push(paragraphe(ChampRegle::CEstQuoi, r.c_est_quoi()));
    if !r.on_perd().is_empty() {
        lignes.push(paragraphe(ChampRegle::OnPerd, r.on_perd()));
    }
    if !r.recuperer().is_empty() {
        lignes.push(paragraphe(ChampRegle::Recuperer, r.recuperer()));
    }
    if r.risque != Risque::Protege {
        let methode = match r.methode {
            Methode::Commande => format!(
                "{}{}{}",
                r.methode.libelle(),
                textes::t().deux_points(),
                crate::commande::texte_shell(&r.commande)
            ),
            autre => autre.libelle().to_string(),
        };
        lignes.push(paragraphe(ChampRegle::Methode, &methode));
    }
    if !r.fermer_avant.is_empty() {
        lignes.push(paragraphe(
            ChampRegle::FermerAvant,
            &r.fermer_avant.join(", "),
        ));
    }
    lignes
}

/// La phrase qui résume l'élément, en mode épuré comme détaillé.
fn phrase(ligne: &Ligne, maintenant: i64) -> String {
    let modifie = |date: i64| {
        if date > 0 {
            format::depuis(maintenant.saturating_sub(date))
        } else {
            textes::t().date_inconnue().to_string()
        }
    };
    match ligne {
        Ligne::Partition {
            type_fs, dossier, ..
        } => textes::t().phrase_partition(type_fs, dossier.totaux.fichiers),
        Ligne::Dossier(d) => textes::t().phrase_dossier(d.totaux.fichiers, &modifie(d.plus_recent)),
        Ligne::Fichier(f) => textes::t().phrase_fichier(&modifie(f.modifie)),
        Ligne::PetitsFichiers(_) => textes::t().phrase_petits_fichiers().to_string(),
    }
}

/// Une date relative (`il y a 3 j`), ou `—` si inconnue.
pub(super) fn date(secondes: i64) -> String {
    if secondes > 0 {
        format::depuis(format::secondes_depuis(secondes))
    } else {
        "—".to_string()
    }
}

// --- Petits outils de mise en forme ------------------------------------------------

/// Un texte grisé à la place d'une liste vide (« Aucun projet trouvé… »),
/// avec une colonne de marge à gauche **sur chaque ligne** : une espace en
/// tête du texte ne décalerait que la première, les suivantes repartant au
/// bord du cadre une fois le texte replié.
pub(super) fn texte_liste_vide(texte: &str) -> Paragraph<'_> {
    Paragraph::new(texte)
        .style(Style::new().dim())
        .block(Block::new().padding(Padding::horizontal(1)))
        .wrap(Wrap { trim: true })
}

/// Met un texte à la largeur exacte demandée : coupé avec `…` s'il est trop
/// long, complété par des espaces sinon. Les caractères de contrôle sont neutralisés.
pub fn ajuster(texte: &str, largeur: usize) -> String {
    let texte = format::nom_affichable(texte);
    let mut resultat = String::new();
    let mut occupe = 0;
    if texte.width() <= largeur {
        resultat.push_str(&texte);
        occupe = texte.width();
    } else if largeur > 0 {
        for c in texte.chars() {
            let w = c.width().unwrap_or(0);
            if occupe + w + 1 > largeur {
                break;
            }
            resultat.push(c);
            occupe += w;
        }
        resultat.push('…');
        occupe += 1;
    }
    resultat.push_str(&" ".repeat(largeur.saturating_sub(occupe)));
    resultat
}

/// La fin d'un texte sur `largeur` colonnes, précédée de `…` s'il est coupé :
/// `…/projets/site`.
pub(super) fn fin_visible(texte: &str, largeur: usize) -> String {
    if texte.width() <= largeur {
        return texte.to_string();
    }
    let mut fin: Vec<char> = Vec::new();
    let mut occupe = 1;
    for c in texte.chars().rev() {
        let w = c.width().unwrap_or(0);
        if occupe + w > largeur {
            break;
        }
        fin.push(c);
        occupe += w;
    }
    std::iter::once('…').chain(fin.into_iter().rev()).collect()
}

/// Aligne un texte court à droite sur `largeur` colonnes.
fn a_droite(texte: &str, largeur: usize) -> String {
    format!(
        "{}{texte}",
        " ".repeat(largeur.saturating_sub(texte.width()))
    )
}

/// Une barre de proportion précise au huitième de caractère : `█████▍`.
pub fn barre(proportion: f64, largeur: usize) -> String {
    const HUITIEMES: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
    let total = (proportion.clamp(0.0, 1.0) * (largeur * 8) as f64).round() as usize;
    let pleins = total / 8;
    let mut s = "█".repeat(pleins);
    if pleins < largeur {
        s.push(HUITIEMES[total % 8]);
        s.push_str(&" ".repeat(largeur - pleins - 1));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_compte_des_lignes_coupees_suit_le_rendu_de_ratatui() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let textes = [
            "",
            "court",
            "Pas de panier : contient un élément protégé (Profils Firefox et Thunderbird) : choisissez plutôt ses sous-dossiers.",
            "■ Contient un élément protégé (Clés SSH) : ne pourra pas aller au panier en entier.",
            "/tmp/un-chemin-tres-long-sans-espaces-qui-depasse-la-largeur/et/encore",
            "exactement vingt-six colon",
            "Dossier de 4 fichiers, modifié à l'instant.",
        ];
        for largeur in [26_u16, 34, 62] {
            for texte in textes {
                let mut terminal = Terminal::new(TestBackend::new(largeur, 20)).unwrap();
                terminal
                    .draw(|f| {
                        f.render_widget(
                            Paragraph::new(vec![Line::from(texte), Line::from("FIN")])
                                .wrap(Wrap { trim: false }),
                            f.area(),
                        )
                    })
                    .unwrap();
                let buffer = terminal.backend().buffer();
                let rang_fin = (0..20)
                    .find(|&y| {
                        (0..largeur)
                            .map(|x| buffer[(x, y)].symbol())
                            .collect::<String>()
                            .starts_with("FIN")
                    })
                    .unwrap();
                assert_eq!(
                    lignes_occupees(&Line::from(texte), usize::from(largeur)),
                    usize::from(rang_fin),
                    "{largeur} : {texte}"
                );
            }
        }
    }

    #[test]
    fn a_80_colonnes_le_nom_passe_avant_la_barre() {
        // Liste de 50 colonnes : terminal de 80, fiche de 30.
        // La barre s'efface : toute la place restante va au nom.
        let c = colonnes(48, false);
        assert_eq!(c.barre, 0, "{c:?}");
        assert_eq!(
            c.nom,
            48 - (LARGEUR_MARQUE + 1 + LARGEUR_TAILLE + 2 + LARGEUR_RISQUE)
        );
        // En mode détaillé, la colonne Fichiers et Récent cèdent.
        let c = colonnes(48, true);
        assert!(c.nom >= NOM_MIN_DETAILLE, "{c:?}");
        assert!(!c.recent, "{c:?}");
    }

    #[test]
    fn sur_un_ecran_moyen_tout_tient() {
        let c = colonnes(82, false);
        assert_eq!(c.barre, LARGEUR_BARRE, "{c:?}");
        assert!(c.nom >= NOM_MIN, "{c:?}");
        let c = colonnes(82, true);
        assert!(c.fichiers && c.recent, "{c:?}");
    }

    #[test]
    fn sur_un_grand_ecran_le_nom_est_borne_et_la_barre_prend_le_reste() {
        let c = colonnes(140, false);
        assert_eq!(c.nom, NOM_MAX, "{c:?}");
        // Plus de vide à droite : marque, nom, taille, barre et risque
        // remplissent exactement la ligne.
        let occupe = LARGEUR_MARQUE + c.nom + 1 + LARGEUR_TAILLE + 2 + c.barre + 2 + LARGEUR_RISQUE;
        assert_eq!(occupe, 140, "{c:?}");
        assert!(c.barre > LARGEUR_BARRE, "{c:?}");
    }

    #[test]
    fn sur_un_ecran_moyen_la_barre_garde_sa_largeur() {
        // Le nom n'atteint pas sa borne : la barre ne grandit pas à ses dépens.
        let c = colonnes(82, false);
        assert!(c.nom < NOM_MAX, "{c:?}");
        assert_eq!(c.barre, LARGEUR_BARRE, "{c:?}");
    }

    #[test]
    fn la_fiche_grandit_seulement_sur_un_grand_ecran() {
        assert_eq!(largeur_fiche(80), 30);
        assert_eq!(largeur_fiche(120), 36);
        assert_eq!(largeur_fiche(200), 66);
        assert_eq!(largeur_fiche(400), 70);
    }

    #[test]
    fn fin_visible_garde_la_fin_d_un_chemin_trop_long() {
        assert_eq!(fin_visible("/srv/donnees/projets/site", 10), "…jets/site");
        assert_eq!(fin_visible("court", 10), "court");
    }

    #[test]
    fn ajuster_complete_un_texte_court() {
        assert_eq!(ajuster("abc", 6), "abc   ");
    }

    #[test]
    fn ajuster_coupe_un_texte_long_avec_des_points_de_suspension() {
        assert_eq!(ajuster("Downloads", 6), "Downl…");
        assert_eq!(ajuster("Downloads", 6).width(), 6);
    }

    #[test]
    fn ajuster_compte_la_largeur_affichee_et_non_les_octets() {
        // « é » : 2 octets, 1 colonne. « 日 » : 3 octets, 2 colonnes.
        assert_eq!(ajuster("été", 5), "été  ");
        assert_eq!(ajuster("日本語の名前", 7).width(), 7);
    }

    #[test]
    fn ajuster_neutralise_les_caracteres_de_controle() {
        assert!(!ajuster("a\x1b[2Jb", 10).contains('\x1b'));
    }

    #[test]
    fn la_barre_a_toujours_la_largeur_demandee() {
        for p in [0.0, 0.01, 0.33, 0.5, 0.99, 1.0, 7.0, -1.0] {
            assert_eq!(barre(p, 16).chars().count(), 16, "proportion {p}");
        }
    }

    #[test]
    fn la_barre_est_proportionnelle() {
        assert_eq!(barre(1.0, 4), "████");
        assert_eq!(barre(0.5, 4), "██  ");
        assert_eq!(barre(0.0, 4), "    ");
        assert_eq!(barre(1.0 / 32.0, 4), "▏   ", "un huitième de case");
    }
}

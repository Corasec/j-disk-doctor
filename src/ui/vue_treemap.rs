//! Dessin de l'onglet Treemap (maquette 3) : le dossier courant de
//! l'Explorateur, chaque élément en bloc de surface proportionnelle.
//!
//! La navigation est celle de l'Explorateur (même dossier, même sélection) :
//! passer de l'un à l'autre garde sa place.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::App;
use super::explorateur::{Explorateur, Ligne};
use super::theme::Palette;
use super::treemap::{self, Coloration};
use super::vue::ligne_cliquable;
use super::vue_explorateur::{ajuster, dessiner_fil};
use super::zones::{Action, Cible, Zones};
use crate::format;
use crate::regles::Regles;
use crate::risque::Risque;

/// Surface minimale d'un bloc, en cases : en dessous, l'élément rejoint le
/// bloc « autres » (il resterait illisible).
const SURFACE_MIN: u64 = 12;
/// Dans la bande (deux lignes de haut), un bloc de 5 cases de large montre
/// encore un début de nom et une taille courte.
const SURFACE_MIN_BANDE: u64 = 10;
/// Nombre maximal de blocs affichés.
const BLOCS_MAX: usize = 80;

/// Un bloc à dessiner : un élément du dossier, ou le regroupement des petits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bloc {
    /// L'élément de rang `usize` dans les lignes de l'Explorateur.
    Element(usize),
    /// Les éléments trop petits : leur nombre.
    Autres(usize),
}

/// Ce qu'il faut pour dessiner des blocs : de quoi lire les éléments, les
/// règles et les réglages d'affichage. Le regrouper évite des fonctions à
/// rallonge, et permet de dessiner la bande de l'Explorateur sans `App`.
pub(super) struct Contexte<'a> {
    pub ex: &'a Explorateur,
    pub regles: &'a Regles,
    /// Les projets de l'onglet Dev : `node_modules`, `target`… prennent la
    /// couleur de leur risque, comme dans l'Explorateur (D-53).
    pub projets: &'a [crate::dev::projets::Projet],
    pub palette: Palette,
    pub couleur: Coloration,
    pub survol: Option<Cible>,
}

impl<'a> Contexte<'a> {
    fn de(app: &'a App) -> Self {
        Self {
            ex: &app.explorateur,
            regles: &app.regles,
            projets: &app.dev.projets,
            palette: app.palette,
            couleur: app.couleur_treemap,
            survol: app.survol,
        }
    }
}

/// La bande en bas de l'Explorateur : la même répartition, sur une rangée.
pub(super) fn dessiner_bande(frame: &mut Frame, zone: Rect, ctx: &Contexte, zones: &mut Zones) {
    if ctx.ex.lignes.is_empty() || ctx.ex.taille_totale() == 0 {
        return;
    }
    let (blocs, tailles) = choisir_blocs(&ctx.ex.lignes, zone, SURFACE_MIN_BANDE);
    let rects = treemap::bande(&tailles, zone);
    dessiner_blocs(frame, &blocs, &tailles, &rects, ctx, zones);
}

/// Dessine les blocs et enregistre leurs zones cliquables.
fn dessiner_blocs(
    frame: &mut Frame,
    blocs: &[Bloc],
    tailles: &[u64],
    rects: &[Rect],
    ctx: &Contexte,
    zones: &mut Zones,
) {
    let total: u64 = tailles.iter().sum();
    for ((bloc, rect), taille) in blocs.iter().zip(rects).zip(tailles) {
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        dessiner_bloc(frame, *rect, *bloc, *taille, total, ctx);
        if let Bloc::Element(i) = bloc {
            zones.ajouter(*rect, Cible::Bloc(*i));
        }
    }
}

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let cadre = Block::bordered().title(" Treemap ");
    let interieur = cadre.inner(zone);
    frame.render_widget(cadre, zone);
    let [fil, carte, info] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(interieur);

    dessiner_fil(frame, fil, &app.explorateur, app.palette, app.survol, zones);
    let ex = &app.explorateur;
    if ex.lignes.is_empty() || ex.taille_totale() == 0 {
        frame.render_widget(
            Paragraph::new(" Dossier vide.").style(Style::new().dim()),
            carte,
        );
        return;
    }

    let (blocs, tailles) = choisir_blocs(&ex.lignes, carte, SURFACE_MIN);
    let rects = treemap::disposer(&tailles, carte);
    dessiner_blocs(frame, &blocs, &tailles, &rects, &Contexte::de(app), zones);
    dessiner_info(frame, info, app, zones);
}

/// Les blocs affichés, du plus gros au plus petit, et leurs tailles. Les
/// éléments de moins de `surface_min` cases, illisibles, sont regroupés en un bloc.
fn choisir_blocs(lignes: &[Ligne], carte: Rect, surface_min: u64) -> (Vec<Bloc>, Vec<u64>) {
    let ordre = treemap::ordre(lignes);
    let total: u64 = ordre.iter().map(|&i| lignes[i].taille()).sum();
    let surface = u64::from(carte.width) * u64::from(carte.height);
    let mut blocs = Vec::new();
    let mut tailles = Vec::new();
    let mut reste = (0usize, 0u64);
    for &i in &ordre {
        let taille = lignes[i].taille();
        // `u128` : taille × surface peut dépasser les limites d'un `u64`.
        let cases = u128::from(taille) * u128::from(surface) / u128::from(total.max(1));
        if blocs.len() < BLOCS_MAX && cases >= u128::from(surface_min) {
            blocs.push(Bloc::Element(i));
            tailles.push(taille);
        } else {
            reste.0 += 1;
            reste.1 += taille;
        }
    }
    if reste.0 > 0 && reste.1 > 0 {
        blocs.push(Bloc::Autres(reste.0));
        tailles.push(reste.1);
    }
    (blocs, tailles)
}

fn dessiner_bloc(
    frame: &mut Frame,
    rect: Rect,
    bloc: Bloc,
    taille: u64,
    total: u64,
    ctx: &Contexte,
) {
    let ex = ctx.ex;
    let palette = ctx.palette;
    let maintenant = format::maintenant();

    // Un espace à droite et en bas sépare les blocs voisins, s'il y a la place.
    let largeur = if rect.width > 2 {
        rect.width - 1
    } else {
        rect.width
    };
    let hauteur = if rect.height > 2 {
        rect.height - 1
    } else {
        rect.height
    };
    let interieur = Rect::new(rect.x, rect.y, largeur, hauteur);

    let (nom, fond, risque, choisi, survole) = match bloc {
        Bloc::Element(i) => {
            let ligne = &ex.lignes[i];
            let risque = super::vue_explorateur::risque_affiche(ex, ctx.regles, ctx.projets, ligne)
                .map(|r| r.risque);
            let fond = match ctx.couleur {
                Coloration::Risque => risque.map_or_else(
                    || palette.fond_neutre(!ligne.est_ouvrable()),
                    |r| palette.couleur_risque(r),
                ),
                Coloration::Age => {
                    let recent = ligne.recent();
                    palette.couleur_age((recent > 0).then(|| (maintenant - recent) / 86_400))
                }
            };
            let nom = format::nom_affichable(&ligne.nom());
            let nom = if ligne.est_ouvrable() {
                format!("{nom}/")
            } else {
                nom
            };
            (
                nom,
                fond,
                risque,
                i == ex.selection,
                ctx.survol == Some(Cible::Bloc(i)),
            )
        }
        Bloc::Autres(n) => (
            format!("{n} autres"),
            palette.fond_neutre(true),
            None,
            false,
            false,
        ),
    };

    // Texte clair sur fond sombre ; sur une couleur de risque, celui que le
    // thème demande (E9-1).
    let texte = match (ctx.couleur, risque) {
        (Coloration::Risque, Some(_)) => palette.texte_sur_risque(),
        _ => palette.texte_sur_fond(),
    };
    let mut style = Style::new().bg(fond).fg(texte);
    if palette.sans_couleur() {
        // Sans couleur, les blocs sont en vidéo inverse ; le bloc choisi,
        // seul à ne pas l'être, se repère tout de suite.
        style = if choisi {
            Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::new().add_modifier(Modifier::REVERSED)
        };
    } else if choisi {
        style = style.add_modifier(Modifier::REVERSED | Modifier::BOLD);
    }
    let place = usize::from(largeur.saturating_sub(1));
    let symbole = risque
        .map(|r| format!(" {}", r.symbole()))
        .unwrap_or_default();
    let mut nom_style = Style::new().add_modifier(Modifier::BOLD);
    if survole {
        nom_style = nom_style.add_modifier(Modifier::UNDERLINED);
    }
    let mut lignes = vec![Line::from(vec![
        Span::raw(" "),
        Span::styled(
            ajuster(&nom, place.saturating_sub(symbole.chars().count())),
            nom_style,
        ),
        Span::raw(symbole),
    ])];
    // La taille entière si elle tient, sinon sa forme courte (« 1,6G »).
    let complete = format::taille(taille);
    let courte = complete.replace(' ', "").trim_end_matches('o').to_string();
    if let Some(texte) = [complete, courte]
        .into_iter()
        .find(|t| t.chars().count() <= place)
    {
        lignes.push(Line::from(format!(" {texte}")));
    }
    if ex.detaille {
        lignes.push(Line::from(format!(
            " {} %",
            format::pourcentage(taille, total)
        )));
    }
    frame.render_widget(Paragraph::new(lignes).style(style), interieur);
}

/// La ligne du bas : l'élément survolé (ou choisi) en une phrase, et le
/// bouton de couleur.
fn dessiner_info(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let ex = &app.explorateur;
    let bouton = format!("Couleur : [{}] ", app.couleur_treemap.libelle());
    let largeur_bouton = u16::try_from(bouton.chars().count()).unwrap_or(0);
    let [texte, rect_bouton] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(largeur_bouton)]).areas(zone);

    let cible = Cible::Action(Action::CouleurTreemap);
    let style = if app.survol == Some(cible) {
        app.palette.survol()
    } else {
        app.palette.touche()
    };
    ligne_cliquable(
        frame,
        rect_bouton,
        vec![
            (Span::raw("Couleur : "), None),
            (
                Span::styled(format!("[{}]", app.couleur_treemap.libelle()), style),
                Some(cible),
            ),
        ],
        zones,
    );

    let i = match app.survol {
        Some(Cible::Bloc(i)) => i,
        _ => ex.selection,
    };
    let Some(ligne) = ex.lignes.get(i) else {
        return;
    };
    let mut spans = vec![
        Span::styled(
            format!(" {}", format::nom_affichable(&ligne.nom())),
            Style::new().bold(),
        ),
        Span::raw(format!(
            " · {} · {} %",
            format::taille(ligne.taille()),
            format::pourcentage(ligne.taille(), ex.taille_totale())
        )),
    ];
    let chemin = ex.chemin_de(ligne);
    if let Some(c) = chemin.as_deref().and_then(|c| app.regles.pour(c)) {
        spans.push(Span::raw(" · "));
        spans.push(app.palette.span_risque(c.regle.risque));
        if c.regle.risque != Risque::Protege || c.exacte {
            spans.push(Span::styled(
                format!(" · {}", c.regle.nom),
                Style::new().dim(),
            ));
        }
    } else if let Some(reconnu) = chemin
        .as_deref()
        .and_then(|c| crate::dev::projets::reconnaitre(&app.dev.projets, c))
    {
        // Ce que sait l'onglet Dev, comme dans l'Explorateur.
        spans.push(Span::raw(" · "));
        spans.push(app.palette.span_risque(reconnu.risque()));
        spans.push(Span::styled(
            format!(" · {}", reconnu.libelle()),
            Style::new().dim(),
        ));
    }
    frame.render_widget(Line::from(spans), texte);
}

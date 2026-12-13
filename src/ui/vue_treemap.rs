//! Dessin de l'onglet Treemap (maquette 3) : le dossier courant de
//! l'Explorateur, chaque élément en bloc de surface proportionnelle.
//!
//! La navigation est celle de l'Explorateur (même dossier, même sélection) :
//! passer de l'un à l'autre garde sa place.
//!
//! En mode détaillé (`d`), un bloc assez grand montre aussi son propre
//! contenu en petits blocs (E2-2) : un clic sur l'un d'eux entre dans le
//! dossier et le choisit. La couleur (`m`) dit le risque, le contenu
//! principal (avec une légende) ou l'ancienneté.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::App;
use super::explorateur::{Explorateur, Ligne, chemin_enfant};
use super::theme::Palette;
use super::treemap::{self, Coloration, Contenu, Principal};
use super::vue::ligne_cliquable;
use super::vue_explorateur::{ajuster, dessiner_fil, risque_au_chemin};
use super::zones::{Action, Cible, Zones};
use crate::format;
use crate::regles::Regles;
use crate::repartition::Repartitions;
use crate::risque::Risque;
use crate::types::TypeFichier;

/// Surface minimale d'un bloc, en cases : en dessous, l'élément rejoint le
/// bloc « autres » (il resterait illisible).
const SURFACE_MIN: u64 = 12;
/// Dans la bande (deux lignes de haut), un bloc de 5 cases de large montre
/// encore un début de nom et une taille courte.
const SURFACE_MIN_BANDE: u64 = 10;
/// Nombre maximal de blocs affichés.
const BLOCS_MAX: usize = 80;
/// Taille minimale d'un bloc (sans sa marge) pour montrer son contenu en
/// mode détaillé : une ligne de titre et au moins deux de sous-blocs.
const LARGEUR_MIN_CONTENU: u16 = 12;
const HAUTEUR_MIN_CONTENU: u16 = 4;
/// Surface minimale d'un sous-bloc : un nom court sur une ligne.
const SURFACE_MIN_SOUS: u64 = 6;
/// Nombre maximal de sous-blocs dans un bloc.
const SOUS_BLOCS_MAX: usize = 30;

/// Un bloc à dessiner : un élément du dossier, ou le regroupement des petits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bloc {
    /// L'élément de rang `usize` dans la liste dessinée.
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
    /// Zones reconnues et totaux par type : la couleur par contenu.
    pub repartitions: &'a Repartitions,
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
            repartitions: &app.repartitions,
            palette: app.palette,
            couleur: app.couleur_treemap,
            survol: app.survol,
        }
    }
}

/// Ce qu'un élément contient surtout. Un fichier : son type ; un dossier :
/// sa répartition (E2-7) ; le résumé des petits fichiers : inconnu.
pub(super) fn principal_de(
    repartitions: &Repartitions,
    ligne: &Ligne,
    chemin: Option<&Path>,
) -> Principal {
    match ligne {
        Ligne::Fichier(f) => {
            Principal::entier(Contenu::de_type(TypeFichier::de(Path::new(&f.nom))))
        }
        Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => chemin
            .and_then(|c| repartitions.pour(c, dossier.id, ligne.taille()))
            .map_or(Principal::INCONNU, |r| Principal::de(&r)),
        Ligne::PetitsFichiers(_) => Principal::INCONNU,
    }
}

/// Les couleurs d'un élément et ce qu'elles disent.
struct Apparence {
    fond: Color,
    texte: Color,
    risque: Option<Risque>,
    principal: Principal,
}

fn apparence(ctx: &Contexte, ligne: &Ligne, chemin: Option<&Path>) -> Apparence {
    let palette = ctx.palette;
    let petits = matches!(ligne, Ligne::PetitsFichiers(_));
    let risque = chemin
        .and_then(|c| risque_au_chemin(ctx.regles, ctx.projets, c, petits))
        .map(|r| r.risque);
    // La répartition ne se calcule que si la couleur en dépend.
    let principal = if ctx.couleur == Coloration::Contenu {
        principal_de(ctx.repartitions, ligne, chemin)
    } else {
        Principal::INCONNU
    };
    let fond = match ctx.couleur {
        Coloration::Risque => risque.map_or_else(
            || palette.fond_neutre(!ligne.est_ouvrable()),
            |r| palette.couleur_risque(r),
        ),
        Coloration::Contenu => palette.couleur_contenu(principal.contenu),
        Coloration::Age => {
            let recent = ligne.recent();
            palette.couleur_age((recent > 0).then(|| (format::maintenant() - recent) / 86_400))
        }
    };
    // Texte clair sur fond sombre ; sur une couleur de risque, celui que le
    // thème demande (E9-1).
    let texte = match (ctx.couleur, risque) {
        (Coloration::Risque, Some(_)) => palette.texte_sur_risque(),
        _ => palette.texte_sur_fond(),
    };
    Apparence {
        fond,
        texte,
        risque,
        principal,
    }
}

/// La bande en bas de l'Explorateur : la même répartition, sur une rangée.
pub(super) fn dessiner_bande(frame: &mut Frame, zone: Rect, ctx: &Contexte, zones: &mut Zones) {
    if ctx.ex.lignes.is_empty() || ctx.ex.taille_totale() == 0 {
        return;
    }
    let (blocs, tailles) = choisir_blocs(&ctx.ex.lignes, zone, SURFACE_MIN_BANDE, BLOCS_MAX);
    let rects = treemap::bande(&tailles, zone);
    dessiner_blocs(frame, &blocs, &tailles, &rects, ctx, zones, false);
}

/// La partie d'un bloc qui se colore : un espace à droite et en bas
/// sépare les blocs voisins, s'il y a la place.
fn sans_marge(rect: Rect) -> Rect {
    let retirer = |n: u16| if n > 2 { n - 1 } else { n };
    Rect::new(rect.x, rect.y, retirer(rect.width), retirer(rect.height))
}

/// Dessine les blocs du niveau courant et enregistre leurs zones
/// cliquables. `contenus` : montrer le contenu des grands blocs (Treemap
/// en mode détaillé ; jamais dans la bande).
fn dessiner_blocs(
    frame: &mut Frame,
    blocs: &[Bloc],
    tailles: &[u64],
    rects: &[Rect],
    ctx: &Contexte,
    zones: &mut Zones,
    contenus: bool,
) {
    let ex = ctx.ex;
    let total: u64 = tailles.iter().sum();
    for ((bloc, rect), taille) in blocs.iter().zip(rects).zip(tailles) {
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        let interieur = sans_marge(*rect);
        let i = match *bloc {
            Bloc::Element(i) => i,
            Bloc::Autres(n) => {
                dessiner_autres(frame, interieur, n, *taille, ctx.palette, false);
                continue;
            }
        };
        let ligne = &ex.lignes[i];
        let chemin = ex.chemin_de(ligne);
        let app = apparence(ctx, ligne, chemin.as_deref());
        let choisi = i == ex.selection;
        let mut texte = Texte {
            nom: nom_affiche(ligne),
            risque: app.risque,
            taille: *taille,
            part: ex.detaille.then(|| format::pourcentage(*taille, total)),
            etiquette: etiquette(ctx, &app.principal),
            titre: true,
            survole: ctx.survol == Some(Cible::Bloc(i)),
        };
        let style = style_bloc(ctx.palette, &app, choisi);

        let avec_contenu = contenus
            && ex.detaille
            && ligne.est_ouvrable()
            && interieur.width >= LARGEUR_MIN_CONTENU
            && interieur.height >= HAUTEUR_MIN_CONTENU;
        zones.ajouter(*rect, Cible::Bloc(i));
        if avec_contenu
            && let Some(chemin) = chemin.as_deref()
            && ex
                .avec_contenu(ligne, |enfants| !enfants.is_empty())
                .unwrap_or(false)
        {
            // Le titre sur une ligne, puis le contenu, avec une marge de la
            // couleur du bloc à gauche (les sous-blocs ont la leur à droite
            // et en bas).
            frame.render_widget(Block::new().style(style), interieur);
            let titre = Rect::new(interieur.x, interieur.y, interieur.width, 1);
            texte.etiquette = None;
            frame.render_widget(Paragraph::new(texte.titre_seul(titre.width)), titre);
            let zone = Rect::new(
                interieur.x + 1,
                interieur.y + 1,
                interieur.width - 1,
                interieur.height - 1,
            );
            ex.avec_contenu(ligne, |enfants| {
                dessiner_contenu(frame, zone, i, enfants, chemin, ctx, zones);
            });
        } else {
            frame.render_widget(
                Paragraph::new(texte.lignes(interieur)).style(style),
                interieur,
            );
        }
    }
}

/// Le contenu d'un bloc (mode détaillé) : ses éléments en petits blocs,
/// colorés comme les grands, les plus petits regroupés.
fn dessiner_contenu(
    frame: &mut Frame,
    zone: Rect,
    parent: usize,
    enfants: &[Ligne],
    chemin_parent: &Path,
    ctx: &Contexte,
    zones: &mut Zones,
) {
    let (blocs, tailles) = choisir_blocs(enfants, zone, SURFACE_MIN_SOUS, SOUS_BLOCS_MAX);
    let rects = treemap::disposer(&tailles, zone);
    for ((bloc, rect), taille) in blocs.iter().zip(&rects).zip(&tailles) {
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        let interieur = sans_marge(*rect);
        match *bloc {
            Bloc::Element(j) => {
                let enfant = &enfants[j];
                let chemin = chemin_enfant(chemin_parent, enfant);
                let app = apparence(ctx, enfant, chemin.as_deref());
                let cible = Cible::SousBloc(parent, j);
                let texte = Texte {
                    nom: nom_affiche(enfant),
                    risque: app.risque,
                    taille: *taille,
                    part: None,
                    etiquette: None,
                    titre: false,
                    survole: ctx.survol == Some(cible),
                };
                frame.render_widget(
                    Paragraph::new(texte.lignes(interieur)).style(style_bloc(
                        ctx.palette,
                        &app,
                        false,
                    )),
                    interieur,
                );
                zones.ajouter(*rect, cible);
            }
            // Les petits regroupés : un clic entre dans le dossier.
            Bloc::Autres(n) => {
                dessiner_autres(frame, interieur, n, *taille, ctx.palette, true);
                zones.ajouter(*rect, Cible::Bloc(parent));
            }
        }
    }
}

/// Le nom d'un élément ; une barre à la fin pour un dossier.
fn nom_affiche(ligne: &Ligne) -> String {
    let nom = format::nom_affichable(&ligne.nom());
    if ligne.est_ouvrable() {
        format!("{nom}/")
    } else {
        nom
    }
}

/// Sans couleur, la couleur par contenu s'écrit dans le bloc.
fn etiquette(ctx: &Contexte, principal: &Principal) -> Option<String> {
    if ctx.couleur != Coloration::Contenu || !ctx.palette.sans_couleur() {
        return None;
    }
    Some(match (principal.contenu, principal.en_tete) {
        (Contenu::Melange, _) | (_, None) => Contenu::Melange.court().to_string(),
        (c, Some((_, part))) => format!(
            "{} {}",
            c.court(),
            crate::textes::t().pour_cent(&part.to_string())
        ),
    })
}

fn style_bloc(palette: Palette, app: &Apparence, choisi: bool) -> Style {
    if palette.sans_couleur() {
        // Sans couleur, les blocs sont en vidéo inverse ; le bloc choisi,
        // seul à ne pas l'être, se repère tout de suite.
        return if choisi {
            Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::new().add_modifier(Modifier::REVERSED)
        };
    }
    let style = Style::new().bg(app.fond).fg(app.texte);
    if choisi {
        style.add_modifier(Modifier::REVERSED | Modifier::BOLD)
    } else {
        style
    }
}

/// Le bloc des éléments trop petits pour être montrés un par un.
fn dessiner_autres(
    frame: &mut Frame,
    interieur: Rect,
    n: usize,
    taille: u64,
    palette: Palette,
    sous: bool,
) {
    let style = if palette.sans_couleur() {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new()
            .bg(palette.fond_neutre(true))
            .fg(palette.texte_sur_fond())
    };
    let texte = Texte {
        nom: crate::textes::t().n_autres(n),
        risque: None,
        taille,
        part: None,
        etiquette: None,
        titre: !sous,
        survole: false,
    };
    frame.render_widget(
        Paragraph::new(texte.lignes(interieur)).style(style),
        interieur,
    );
}

/// Ce qui s'écrit dans un bloc.
struct Texte {
    nom: String,
    risque: Option<Risque>,
    taille: u64,
    /// Le pourcentage (mode détaillé, grands blocs).
    part: Option<String>,
    /// La catégorie de contenu, écrite quand il n'y a pas de couleur.
    etiquette: Option<String>,
    /// Un grand bloc : nom en gras.
    titre: bool,
    survole: bool,
}

impl Texte {
    fn style_nom(&self) -> Style {
        let mut style = Style::new();
        if self.titre {
            style = style.add_modifier(Modifier::BOLD);
        }
        if self.survole {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        style
    }

    fn symbole(&self) -> String {
        self.risque
            .map(|r| format!(" {}", r.symbole()))
            .unwrap_or_default()
    }

    /// La taille entière si elle tient dans `place`, sinon sa forme courte
    /// (« 1,6G »), sinon rien.
    fn taille_en(&self, place: usize) -> Option<String> {
        let complete = format::taille(self.taille);
        let courte = complete.replace(' ', "").trim_end_matches('o').to_string();
        [complete, courte]
            .into_iter()
            .find(|t| t.chars().count() <= place)
    }

    /// Le nom (coupé à `place`) et le symbole du risque.
    fn spans_nom(&self, place: usize) -> Vec<Span<'static>> {
        let symbole = self.symbole();
        vec![
            Span::raw(" "),
            Span::styled(
                ajuster(&self.nom, place.saturating_sub(symbole.chars().count())),
                self.style_nom(),
            ),
            Span::raw(symbole),
        ]
    }

    /// Une seule ligne : le nom, puis la taille et le pourcentage s'ils
    /// tiennent (titre d'un bloc qui montre son contenu).
    fn titre_seul(&self, largeur: u16) -> Line<'static> {
        let place = usize::from(largeur.saturating_sub(1));
        let symbole = self.symbole();
        let complete = format::taille(self.taille);
        let courte = complete.replace(' ', "").trim_end_matches('o').to_string();
        // Ce qui suit le nom, du plus complet au plus court : le premier qui
        // tient avec le nom entier.
        let mut fins = Vec::new();
        if let Some(p) = &self.part {
            fins.push(format!(
                "  {complete} · {}",
                crate::textes::t().pour_cent(p)
            ));
        }
        fins.extend([
            format!("  {complete}"),
            format!("  {courte}"),
            String::new(),
        ]);
        let nom_et_symbole = self.nom.chars().count() + symbole.chars().count();
        let fin = fins
            .into_iter()
            .find(|f| nom_et_symbole + f.chars().count() <= place)
            .unwrap_or_default();
        // `ajuster` complète par des espaces : le nom ne reçoit que la place
        // laissée par la fin, qui le suit ainsi directement.
        let largeur_nom = place
            .saturating_sub(fin.chars().count())
            .min(nom_et_symbole);
        let mut spans = self.spans_nom(largeur_nom);
        spans.push(Span::raw(fin));
        Line::from(spans)
    }

    /// Les lignes du bloc, selon sa hauteur : sur une seule ligne, le nom et
    /// la taille côte à côte ; sinon le nom, la taille, puis l'étiquette et
    /// le pourcentage s'il reste de la place.
    fn lignes(&self, interieur: Rect) -> Vec<Line<'static>> {
        if interieur.height == 1 {
            return vec![self.titre_seul(interieur.width)];
        }
        let place = usize::from(interieur.width.saturating_sub(1));
        let mut lignes = vec![Line::from(self.spans_nom(place))];
        if let Some(t) = self.taille_en(place) {
            lignes.push(Line::from(format!(" {t}")));
        }
        if let Some(e) = &self.etiquette {
            lignes.push(Line::from(format!(" {}", ajuster(e, place))));
        }
        if let Some(p) = &self.part {
            lignes.push(Line::from(format!(" {}", crate::textes::t().pour_cent(p))));
        }
        lignes
    }
}

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let cadre = Block::bordered().title(format!(" {} ", super::Onglet::Treemap.titre()));
    let interieur = cadre.inner(zone);
    frame.render_widget(cadre, zone);
    // La légende (couleur par contenu) prend une ou deux lignes en bas, si
    // la carte garde au moins 6 lignes.
    let legende = if app.couleur_treemap == Coloration::Contenu && !app.palette.sans_couleur() {
        lignes_legende(interieur.width, app.palette)
    } else {
        Vec::new()
    };
    let hauteur_legende = u16::try_from(legende.len()).unwrap_or(0);
    let hauteur_legende = if interieur.height >= hauteur_legende + 3 + 6 {
        hauteur_legende
    } else {
        0
    };
    let [fil, carte, info, rect_legende] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(hauteur_legende),
    ])
    .areas(interieur);

    dessiner_fil(frame, fil, &app.explorateur, app.palette, app.survol, zones);
    let ex = &app.explorateur;
    if ex.lignes.is_empty() || ex.taille_totale() == 0 {
        frame.render_widget(
            Paragraph::new(format!(" {}", crate::textes::t().dossier_vide()))
                .style(Style::new().dim()),
            carte,
        );
        return;
    }

    let (blocs, tailles) = choisir_blocs(&ex.lignes, carte, SURFACE_MIN, BLOCS_MAX);
    let rects = treemap::disposer(&tailles, carte);
    dessiner_blocs(
        frame,
        &blocs,
        &tailles,
        &rects,
        &Contexte::de(app),
        zones,
        true,
    );
    dessiner_info(frame, info, app, zones);
    if hauteur_legende > 0 {
        frame.render_widget(Paragraph::new(legende), rect_legende);
    }
}

/// La légende des couleurs par contenu, en une ligne si elle tient, sinon
/// en libellés courts, sinon sur deux lignes.
fn lignes_legende(largeur: u16, palette: Palette) -> Vec<Line<'static>> {
    let largeur = usize::from(largeur);
    let element = |c: Contenu, court: bool| {
        let libelle = if court { c.court() } else { c.libelle() };
        vec![
            Span::styled(" ■", Style::new().fg(palette.couleur_contenu(c))),
            Span::raw(format!(" {libelle} ")),
        ]
    };
    let ligne = |contenus: &[Contenu], court: bool| {
        Line::from(
            contenus
                .iter()
                .flat_map(|&c| element(c, court))
                .collect::<Vec<_>>(),
        )
    };
    let (debut, fin) = Contenu::TOUS.split_at(4);
    let essais = [
        vec![ligne(&Contenu::TOUS, false)],
        vec![ligne(&Contenu::TOUS, true)],
        vec![ligne(debut, false), ligne(fin, false)],
        vec![ligne(debut, true), ligne(fin, true)],
    ];
    let mut dernier = Vec::new();
    for essai in essais {
        if essai.iter().all(|l| l.width() <= largeur) {
            return essai;
        }
        dernier = essai;
    }
    dernier
}

/// Les blocs affichés, du plus gros au plus petit, et leurs tailles : au
/// plus `max`. Les éléments de moins de `surface_min` cases, illisibles,
/// sont regroupés en un bloc.
fn choisir_blocs(
    lignes: &[Ligne],
    carte: Rect,
    surface_min: u64,
    max: usize,
) -> (Vec<Bloc>, Vec<u64>) {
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
        if blocs.len() < max && cases >= u128::from(surface_min) {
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

/// La ligne du bas : l'élément survolé (ou choisi) en une phrase, et le
/// bouton de couleur.
fn dessiner_info(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let ex = &app.explorateur;
    // Un espace devant : la description, coupée au besoin, ne colle jamais
    // au bouton.
    let couleur = crate::textes::t().couleur();
    let bouton = format!(" {couleur} [{}] ", app.couleur_treemap.libelle());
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
            (Span::raw(format!(" {couleur} ")), None),
            (
                Span::styled(format!("[{}]", app.couleur_treemap.libelle()), style),
                Some(cible),
            ),
        ],
        zones,
    );

    // Un sous-bloc survolé : il est décrit dans son dossier (`2024/` de
    // `Vidéos/` s'écrit `Vidéos/2024/`), sa part comptée sur le dossier.
    let spans = match app.survol {
        Some(Cible::SousBloc(i, j)) => ex.lignes.get(i).and_then(|parent| {
            let chemin_parent = ex.chemin_de(parent)?;
            ex.avec_contenu(parent, |enfants| {
                let enfant = enfants.get(j)?;
                let nom = format!("{}{}", nom_affiche(parent), nom_affiche(enfant));
                let chemin = chemin_enfant(&chemin_parent, enfant);
                Some(description(
                    app,
                    enfant,
                    nom,
                    chemin.as_deref(),
                    parent.taille(),
                    texte.width,
                ))
            })
            .flatten()
        }),
        _ => {
            let i = match app.survol {
                Some(Cible::Bloc(i)) => i,
                _ => ex.selection,
            };
            ex.lignes.get(i).map(|ligne| {
                let chemin = ex.chemin_de(ligne);
                description(
                    app,
                    ligne,
                    format::nom_affichable(&ligne.nom()),
                    chemin.as_deref(),
                    ex.taille_totale(),
                    texte.width,
                )
            })
        }
    };
    if let Some(spans) = spans {
        frame.render_widget(Line::from(spans), texte);
    }
}

/// Un élément en une phrase : nom, taille, part de `total`, risque, et en
/// couleur par contenu ce qu'il contient surtout.
fn description(
    app: &App,
    ligne: &Ligne,
    nom: String,
    chemin: Option<&Path>,
    total: u64,
    largeur: u16,
) -> Vec<Span<'static>> {
    let mut spans = vec![
        Span::styled(format!(" {nom}"), Style::new().bold()),
        Span::raw(format!(
            " · {} · {}",
            format::taille(ligne.taille()),
            crate::textes::t().pour_cent(&format::pourcentage(ligne.taille(), total))
        )),
    ];
    if let Some(c) = chemin.and_then(|c| app.regles.pour(c)) {
        spans.push(Span::raw(" · "));
        spans.push(app.palette.span_risque(c.regle.risque));
        if c.regle.risque != Risque::Protege || c.exacte {
            spans.push(Span::styled(
                format!(" · {}", c.regle.nom()),
                Style::new().dim(),
            ));
        }
    } else if let Some(reconnu) =
        chemin.and_then(|c| crate::dev::projets::reconnaitre(&app.dev.projets, c))
    {
        // Ce que sait l'onglet Dev, comme dans l'Explorateur.
        spans.push(Span::raw(" · "));
        spans.push(app.palette.span_risque(reconnu.risque()));
        spans.push(Span::styled(
            format!(" · {}", reconnu.libelle()),
            Style::new().dim(),
        ));
    }
    if app.couleur_treemap == Coloration::Contenu {
        // Le libellé long s'il tient, sinon le court (« Médias : 99 % ») :
        // mieux qu'un pourcentage coupé.
        let principal = principal_de(&app.repartitions, ligne, chemin);
        let deja: usize = spans.iter().map(Span::width).sum();
        let long = texte_principal(ligne, &principal, false);
        let fin = if deja + long.chars().count() <= usize::from(largeur) {
            long
        } else {
            texte_principal(ligne, &principal, true)
        };
        spans.push(Span::raw(fin));
    }
    spans
}

/// Ce qu'un élément contient surtout, pour la ligne du bas.
fn texte_principal(ligne: &Ligne, principal: &Principal, court: bool) -> String {
    let nom = |c: Contenu| if court { c.court() } else { c.libelle() };
    match (ligne, principal.contenu, principal.en_tete) {
        (Ligne::Fichier(_), Contenu::Melange, _) => String::new(),
        (Ligne::Fichier(_), c, _) => format!(" · {}", nom(c)),
        (Ligne::PetitsFichiers(_), ..) => String::new(),
        (_, Contenu::Melange, Some((c, part))) => {
            crate::textes::t().melange_en_tete(nom(c), u64::from(part))
        }
        (_, Contenu::Melange, None) => crate::textes::t().contenu_non_detaille().to_string(),
        (_, c, Some((_, part))) => format!(
            " · {}{}{}",
            nom(c),
            crate::textes::t().deux_points(),
            crate::textes::t().pour_cent(&part.to_string())
        ),
        (_, c, None) => format!(" · {}", nom(c)),
    }
}

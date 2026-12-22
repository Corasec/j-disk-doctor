//! Dessin de l'écran à partir de l'état de l'application.
//!
//! En plus de dessiner, la vue enregistre les zones cliquables (`Zones`) et la
//! limite de défilement dans l'`App` : ce sont des informations qui dépendent
//! de la taille de l'écran, connue seulement au moment du dessin.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Gauge, Paragraph, Wrap};

use super::aide;
use super::app::{App, Fenetre};
use super::onglet::Onglet;
use super::onglet_doublons::LigneDoublons;
use super::vue_applis;
use super::vue_caches;
use super::vue_dev;
use super::vue_docker;
use super::vue_doublons;
use super::vue_explorateur;
use super::vue_gros_fichiers;
use super::vue_journal;
use super::vue_panier;
use super::vue_treemap;
use super::zones::{Action, Cible, Zones};
use crate::textes::{self, Mot, Touche};

/// La touche Tab : la même dans toutes les langues.
const TAB: &str = "Tab";
use crate::format;
use unicode_width::UnicodeWidthStr;

/// Dessine tout l'écran : titre, onglets, contenu, barre du bas.
pub fn dessiner(frame: &mut Frame, app: &mut App) {
    app.preparer_defilement();
    // On découpe l'écran en quatre bandes horizontales.
    let [titre, onglets, contenu, bas] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let mut zones = Zones::default();

    dessiner_titre(frame, titre, app, &mut zones);
    dessiner_onglets(frame, onglets, app, &mut zones);
    zones.ajouter(contenu, Cible::Contenu);
    dessiner_contenu(frame, contenu, app, &mut zones);
    dessiner_bas(frame, bas, app, &mut zones);

    // La fenêtre du panier, par-dessus tout le reste. Ses zones, ajoutées en
    // dernier, passent devant celles de l'écran.
    if app.fenetre.is_some() {
        vue_panier::dessiner_fenetre(frame, frame.area(), app, &mut zones);
    }

    app.zones = zones;
    app.terminer_defilement();
}

/// Dessine une ligne faite de morceaux, dont certains sont cliquables.
///
/// Chaque morceau est un `Span` (texte + style) accompagné d'une cible
/// facultative. On avance de gauche à droite en mesurant la largeur de chaque
/// morceau, ce qui donne le rectangle exact de chaque élément cliquable.
pub(super) fn ligne_cliquable(
    frame: &mut Frame,
    zone: Rect,
    morceaux: Vec<(Span<'static>, Option<Cible>)>,
    zones: &mut Zones,
) {
    let mut x = zone.x;
    let mut spans = Vec::with_capacity(morceaux.len());

    for (span, cible) in morceaux {
        // `u16::try_from` : conversion qui peut échouer (texte gigantesque) ;
        // on se rabat alors sur la largeur maximale.
        let largeur = u16::try_from(span.width()).unwrap_or(u16::MAX);
        if let Some(cible) = cible {
            // On ne garde que la partie visible à l'écran.
            let visible = largeur.min(zone.right().saturating_sub(x));
            zones.ajouter(Rect::new(x, zone.y, visible, 1), cible);
        }
        x = x.saturating_add(largeur);
        spans.push(span);
    }

    frame.render_widget(Line::from(spans), zone);
}

fn dessiner_titre(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let t = textes::t();
    let etat = if let Some(scan) = &app.scan {
        match scan.avancement() {
            Some(a) => t.scan_en_cours_pourcent(a * 100.0),
            None => t.scan_en_cours().to_string(),
        }
    } else if let Some(resume) = &app.resume {
        t.dernier_scan(
            &format::depuis(format::secondes_depuis(resume.date_scan)),
            &format::taille(resume.total.taille_disque),
        )
    } else {
        t.aucun_scan_titre().to_string()
    };
    // À droite, le panier, toujours visible (cliquable pour l'ouvrir).
    let libelle_panier = if app.panier.is_empty() {
        t.panier_vide().to_string()
    } else {
        t.panier_resume(&format::taille(app.panier.total()), app.panier.len())
    };
    let cible = Cible::Action(Action::OuvrirPanier);
    let style_panier = if app.survol == Some(cible) {
        app.palette.survol()
    } else if app.panier.is_empty() {
        Style::new().dim()
    } else {
        app.palette.touche()
    };
    let largeur_panier = u16::try_from(Span::raw(libelle_panier.as_str()).width()).unwrap_or(0);
    let [gauche, droite] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(largeur_panier)]).areas(zone);

    let titre = Line::from(vec![
        Span::styled(" J Disk Doctor ", Style::new().bold()),
        Span::styled(etat, Style::new().dim()),
    ]);
    frame.render_widget(titre, gauche);
    ligne_cliquable(
        frame,
        droite,
        vec![(Span::styled(libelle_panier, style_panier), Some(cible))],
        zones,
    );
}

/// Une ligne d'un panneau (accueil, scan en cours).
enum LignePanneau {
    Texte(Line<'static>),
    /// Un texte qui passe à la ligne : autant de lignes d'écran qu'il en
    /// faut (un message long, AUDIT L3-3).
    Paragraphe(Line<'static>),
    /// Des morceaux dont certains sont cliquables (boutons).
    Boutons(Vec<(Span<'static>, Option<Cible>)>),
    /// Une jauge d'avancement : proportion (0 à 1) et libellé.
    Jauge(f64, String),
}

/// Dessine un panneau encadré, une ligne d'écran par élément.
fn dessiner_panneau(
    frame: &mut Frame,
    zone: Rect,
    titre: &str,
    lignes: Vec<LignePanneau>,
    accent: ratatui::style::Color,
    zones: &mut Zones,
) {
    let cadre = Block::bordered().title(format!(" {titre} "));
    let interieur = cadre.inner(zone);
    frame.render_widget(cadre, zone);

    // Une marge de 2 colonnes à gauche, pour aérer.
    let x = interieur.x.saturating_add(2);
    let largeur = interieur.width.saturating_sub(4);
    let mut y = interieur.y;
    for ligne in lignes {
        if y >= interieur.bottom() {
            break;
        }
        let rect = Rect::new(x, y, largeur, 1);
        y = y.saturating_add(1);
        match ligne {
            LignePanneau::Texte(texte) => frame.render_widget(texte, rect),
            LignePanneau::Paragraphe(texte) => {
                let paragraphe = Paragraph::new(texte).wrap(Wrap { trim: true });
                // `line_count` : le nombre de lignes une fois replié.
                let hauteur = u16::try_from(paragraphe.line_count(largeur).max(1))
                    .unwrap_or(u16::MAX)
                    .min(interieur.bottom() - rect.y);
                frame.render_widget(
                    paragraphe,
                    Rect {
                        height: hauteur,
                        ..rect
                    },
                );
                y = rect.y.saturating_add(hauteur);
            }
            LignePanneau::Boutons(morceaux) => ligne_cliquable(frame, rect, morceaux, zones),
            LignePanneau::Jauge(proportion, libelle) => {
                let jauge = Gauge::default()
                    .ratio(proportion.clamp(0.0, 1.0))
                    .label(libelle)
                    .gauge_style(Style::new().fg(accent));
                frame.render_widget(jauge, rect);
            }
        }
    }
}

/// Un bouton : `[Libellé]` suivi de son raccourci.
fn bouton(
    app: &App,
    libelle: &str,
    touche: &str,
    action: Action,
) -> Vec<(Span<'static>, Option<Cible>)> {
    let cible = Cible::Action(action);
    let style = if app.survol == Some(cible) {
        app.palette.survol()
    } else {
        app.palette.touche()
    };
    vec![
        (Span::styled(format!("[{libelle}]"), style), Some(cible)),
        (
            Span::styled(format!("  {touche}"), Style::new().dim()),
            None,
        ),
    ]
}

/// Le scan en cours : jauge, compteurs, dossier courant, bouton d'annulation.
fn panneau_scan(app: &App) -> Vec<LignePanneau> {
    let Some(scan) = &app.scan else {
        return Vec::new();
    };
    let etat = scan.progression.etat();
    let racines: Vec<String> = scan
        .racines
        .iter()
        .map(|r| r.display().to_string())
        .collect();
    let courant = scan
        .progression
        .dossier_courant
        .lock()
        .map(|c| c.display().to_string())
        .unwrap_or_default();
    let (proportion, libelle) = match scan.avancement() {
        Some(a) => (
            a,
            format!(
                "≈ {}",
                crate::textes::t().pour_cent(&format!("{:.0}", a * 100.0))
            ),
        ),
        None => (0.0, "…".to_string()),
    };
    let annule = scan.progression.est_annule();

    let t = textes::t();
    vec![
        LignePanneau::Texte(Line::from(if annule {
            t.arret_du_scan().to_string()
        } else {
            t.scan_en_cours_dans(&racines.join(", "))
        })),
        LignePanneau::Texte(Line::default()),
        LignePanneau::Jauge(proportion, libelle),
        LignePanneau::Texte(Line::default()),
        LignePanneau::Texte(Line::from(t.avancement_scan(
            etat.fichiers,
            etat.dossiers,
            &format::taille(etat.taille_disque),
            &format::duree(scan.debut.elapsed()),
        ))),
        LignePanneau::Texte(Line::from(Span::styled(courant, Style::new().dim()))),
        LignePanneau::Texte(Line::default()),
        LignePanneau::Boutons(bouton(
            app,
            t.annuler_le_scan_bouton(),
            t.touche(Touche::Echap),
            Action::AnnulerScan,
        )),
    ]
}

/// L'accueil de l'Explorateur quand il n'y a pas encore d'index : invitation à scanner.
fn panneau_accueil(app: &App, actif: Onglet) -> Vec<LignePanneau> {
    let mut lignes = Vec::new();
    if let Some(message) = &app.message {
        lignes.push(LignePanneau::Paragraphe(Line::from(Span::styled(
            message.clone(),
            Style::new().bold(),
        ))));
        lignes.push(LignePanneau::Texte(Line::default()));
    }

    let t = textes::t();
    lignes.push(LignePanneau::Texte(Line::from(t.aucun_scan())));
    // Ce que l'onglet montrera, une fois le scan fait (AUDIT A-1).
    let apres = match actif {
        Onglet::Treemap => Some(t.apres_scan_treemap()),
        Onglet::GrosFichiers => Some(t.apres_scan_gros()),
        Onglet::Caches => Some(t.apres_scan_caches()),
        Onglet::Dev => Some(t.apres_scan_dev()),
        Onglet::Doublons => Some(t.apres_scan_doublons()),
        _ => None,
    };
    if let Some(apres) = apres {
        lignes.push(LignePanneau::Texte(Line::from(apres)));
    }
    lignes.extend([
        LignePanneau::Texte(Line::from(t.le_scan_parcourt())),
        LignePanneau::Texte(Line::default()),
        LignePanneau::Boutons(bouton(app, t.lancer_un_scan(), "r", Action::LancerScan)),
    ]);
    lignes
}

fn dessiner_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    // `map` transforme chaque onglet en un morceau de ligne cliquable ;
    // `collect` rassemble le tout dans un `Vec`.
    // Les 10 onglets demandent 108 colonnes. Plus étroit (D-26) : les noms
    // raccourcis (« Gros »), 99 colonnes ; puis les noms de 5 lettres
    // (« Explo »), collés d'une seule espace, l'actif gardant son nom
    // raccourci : 77 colonnes au plus, un terminal de 80 colonnes. Plus
    // étroit encore, les onglets non actifs se réduisent à leur touche.
    type Titre = fn(Onglet) -> &'static str;
    let niveaux: [(Titre, bool); 3] = [
        (Onglet::titre, true),
        (Onglet::titre_court, true),
        (Onglet::titre_mini, false),
    ];
    let libelle = |onglet: Onglet, titre: Titre, large: bool| -> String {
        if large {
            format!(" {} {} ", onglet.touche(), titre(onglet))
        } else if onglet == app.onglet_actif {
            format!(" {} {} ", onglet.touche(), onglet.titre_court())
        } else {
            format!("{} {} ", onglet.touche(), titre(onglet))
        }
    };
    let largeur = |titre: Titre, large: bool| -> usize {
        Onglet::TOUS
            .iter()
            .map(|&o| libelle(o, titre, large).width())
            .sum()
    };
    let place = usize::from(zone.width);
    let choix = niveaux
        .iter()
        .find(|(titre, large)| largeur(*titre, *large) <= place)
        .copied();
    let morceaux = Onglet::TOUS
        .iter()
        .map(|&onglet| {
            let cible = Cible::Onglet(onglet);
            let style = if onglet == app.onglet_actif {
                app.palette.onglet_actif()
            } else if app.survol == Some(cible) {
                app.palette.survol()
            } else {
                Style::new()
            };
            let texte = match choix {
                Some((titre, large)) => libelle(onglet, titre, large),
                None if onglet == app.onglet_actif => {
                    format!(" {} {} ", onglet.touche(), onglet.titre_court())
                }
                None => format!(" {} ", onglet.touche()),
            };
            (Span::styled(texte, style), Some(cible))
        })
        .collect();

    ligne_cliquable(frame, zone, morceaux, zones);
}

fn dessiner_contenu(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let actif = app.onglet_actif;

    // Pendant un scan, son panneau remplace le contenu (sauf dans l'aide).
    if app.scan.is_some() && actif != Onglet::Aide {
        app.defilement_max = 0;
        let lignes = panneau_scan(app);
        dessiner_panneau(
            frame,
            zone,
            textes::t().titre_scan(),
            lignes,
            app.palette.accent(),
            zones,
        );
        return;
    }
    if actif == Onglet::Explorer && app.explorateur.est_charge() {
        app.defilement_max = 0;
        vue_explorateur::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::Doublons && app.explorateur.est_charge() {
        app.defilement_max = 0;
        vue_doublons::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::Treemap && app.explorateur.est_charge() {
        app.defilement_max = 0;
        vue_treemap::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::GrosFichiers && app.explorateur.est_charge() {
        app.defilement_max = 0;
        vue_gros_fichiers::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::Caches && app.explorateur.est_charge() {
        app.defilement_max = 0;
        vue_caches::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::Applis {
        app.defilement_max = 0;
        vue_applis::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::Docker {
        app.defilement_max = 0;
        vue_docker::dessiner(frame, zone, app, zones);
        return;
    }
    if actif == Onglet::Dev && app.explorateur.est_charge() {
        app.defilement_max = 0;
        vue_dev::dessiner(frame, zone, app, zones);
        return;
    }
    // Sans index (aucun scan, ou index illisible) : l'accueil, dans chaque
    // onglet qui en dépend (AUDIT A-1).
    if matches!(
        actif,
        Onglet::Explorer
            | Onglet::Treemap
            | Onglet::GrosFichiers
            | Onglet::Caches
            | Onglet::Dev
            | Onglet::Doublons
    ) {
        app.defilement_max = 0;
        let lignes = panneau_accueil(app, actif);
        dessiner_panneau(
            frame,
            zone,
            actif.titre(),
            lignes,
            app.palette.accent(),
            zones,
        );
        return;
    }

    if actif == Onglet::Journal && app.config.is_some() {
        vue_journal::dessiner(frame, zone, app, zones);
        return;
    }

    // Une colonne de marge à gauche : les titres de l'aide ne touchent plus
    // le cadre (AUDIT C-6).
    let cadre = Block::bordered()
        .title(format!(" {} ", actif.titre()))
        .padding(ratatui::widgets::Padding::left(1));

    let lignes = match actif {
        Onglet::Aide => aide::lignes(app.palette, usize::from(zone.width.saturating_sub(3))),
        _ => vec![Line::from(textes::t().aucun_scan_r()).centered()],
    };

    // Limite de défilement : nombre de lignes moins la hauteur visible
    // (la hauteur du cadre moins ses deux bordures).
    let hauteur_visible = zone.height.saturating_sub(2);
    let nb_lignes = u16::try_from(lignes.len()).unwrap_or(u16::MAX);
    app.defilement_max = nb_lignes.saturating_sub(hauteur_visible);
    app.defilement = app.defilement.min(app.defilement_max);

    let cadre = if app.defilement_max > 0 {
        cadre.title_bottom(
            // AUDIT C-9 : les lignes visibles, comme dans la liste des
            // Doublons, plutôt que « 0/102 ».
            Line::from(textes::t().lignes_sur(
                app.defilement + 1,
                (app.defilement + hauteur_visible).min(nb_lignes),
                nb_lignes,
            ))
            .alignment(Alignment::Right),
        )
    } else {
        cadre
    };

    let texte = Paragraph::new(lignes)
        .block(cadre)
        .scroll((app.defilement, 0));
    frame.render_widget(texte, zone);
}

fn dessiner_bas(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let palette = app.palette;
    let mut morceaux: Vec<(Span<'static>, Option<Cible>)> = vec![(Span::raw(" "), None)];

    // Une fenêtre ouverte capte le clavier : on n'affiche que ses touches.
    let t = textes::t();
    if let Some(fenetre) = &app.fenetre {
        let (entree, echap) = (t.touche(Touche::Entree), t.touche(Touche::Echap));
        let fermer = (entree, t.mot(Mot::Fermer));
        let bouton = (TAB, t.mot(Mot::ChangerDeBouton));
        let valider = (entree, t.mot(Mot::Valider));
        let touches: Vec<(&str, &str)> = match fenetre {
            Fenetre::Message { .. } => vec![fermer],
            Fenetre::Panier => vec![
                ("↑↓", t.mot(Mot::Choisir)),
                (t.touche(Touche::Espace), t.mot(Mot::Retirer)),
                ("s", t.mot(Mot::Simuler)),
                (entree, t.mot(Mot::Executer)),
                (echap, t.mot(Mot::Fermer)),
            ],
            Fenetre::Confirmation { .. } => {
                vec![bouton, valider, (echap, t.mot(Mot::RevenirAuPanier))]
            }
            Fenetre::Simulation(_) => vec![
                (entree, t.mot(Mot::ExecuterSuite)),
                (echap, t.mot(Mot::RevenirAuPanier)),
            ],
            // « l » seulement si quelque chose est parti (AUDIT L3-6).
            Fenetre::CompteRendu(c) if c.reussis().count() > 0 => {
                vec![("l", t.mot(Mot::LibererMaintenant)), fermer]
            }
            Fenetre::CompteRendu(_) => vec![fermer],
            Fenetre::ConfirmerLiberation { .. } => {
                vec![bouton, valider, (echap, t.mot(Mot::RevenirAuCompteRendu))]
            }
            Fenetre::Liberation(_) => vec![fermer],
            Fenetre::Perdus { .. } | Fenetre::Repartition { .. } => vec![
                (t.touche(Touche::Pages), t.mot(Mot::Defiler)),
                (echap, t.mot(Mot::Fermer)),
            ],
            Fenetre::Reglages { .. } => vec![
                ("↑↓", t.mot(Mot::Choisir)),
                (entree, t.mot(Mot::ValeurSuivante)),
                (echap, t.mot(Mot::Fermer)),
            ],
            Fenetre::Corbeille(_) => vec![
                ("↑↓", t.mot(Mot::Choisir)),
                ("r", t.mot(Mot::Restaurer)),
                (t.touche(Touche::Suppr), t.mot(Mot::SupprimerSuite)),
                ("v", t.mot(Mot::ViderSuite)),
                (echap, t.mot(Mot::Fermer)),
            ],
            Fenetre::ConfirmerCorbeille { .. } => {
                vec![bouton, valider, (echap, t.mot(Mot::RevenirALaCorbeille))]
            }
            Fenetre::LancerPetits { .. } | Fenetre::RemplacerPrivilegie { .. } => {
                vec![bouton, valider, (echap, t.mot(Mot::Annuler))]
            }
            Fenetre::ConfirmerCommande { .. } | Fenetre::ConfirmerDocker { .. } => vec![
                bouton,
                valider,
                ("C", t.mot(Mot::Copier)),
                (echap, t.mot(Mot::Annuler)),
            ],
            Fenetre::BilanCommande(_) => vec![("r", t.mot(Mot::Rescanner)), fermer],
            Fenetre::BilanDocker(_) => vec![fermer],
        };
        for (touche, description, action) in actions_defilement(app) {
            let cible = Cible::Action(action);
            morceaux.push((Span::styled(touche, palette.touche()), Some(cible)));
            morceaux.push((Span::raw(format!(" {description}")), Some(cible)));
            morceaux.push((Span::styled(" · ", Style::new().dim()), None));
        }
        // Un message à montrer (AUDIT L3-1) : s'il manque de la place, les
        // premières touches (les plus évidentes : ↑↓, Tab…) s'effacent, les
        // deux dernières (valider, fermer) restent.
        let mut touches = touches.as_slice();
        if app.message.is_some() && !matches!(fenetre, Fenetre::Message { .. }) {
            let deja: usize = morceaux.iter().map(|(s, _)| s.width()).sum();
            let largeur = |t: &[(&str, &str)]| {
                t.iter()
                    .map(|(a, b)| a.width() + 1 + b.width())
                    .sum::<usize>()
                    + 3 * t.len().saturating_sub(1)
            };
            let place = usize::from(zone.width).saturating_sub(1);
            let m_message = format!(" · M {}", t.mot(Mot::Message));
            while touches.len() > 2 && deja + largeur(touches) + m_message.width() > place {
                touches = &touches[1..];
            }
        }
        for (i, (touche, description)) in touches.iter().enumerate() {
            if i > 0 {
                morceaux.push((Span::styled(" · ", Style::new().dim()), None));
            }
            morceaux.push((Span::styled(touche.to_string(), palette.touche()), None));
            morceaux.push((Span::raw(format!(" {description}")), None));
        }
        // Une commande à copier (recréer après une suppression, E5-12) que
        // la fenêtre ne mentionne pas déjà.
        if !touches.iter().any(|(t, _)| *t == "C") && app.commande_a_copier().is_some() {
            morceaux.push((Span::styled(" · ", Style::new().dim()), None));
            morceaux.push((Span::styled("C".to_string(), palette.touche()), None));
            morceaux.push((Span::raw(format!(" {}", t.mot(Mot::Copier))), None));
        }
        // Le dernier message, à droite des touches (AUDIT L3-1 : sans quoi
        // un refus posé pendant que la fenêtre est ouverte restait
        // invisible). S'il n'y a pas la place, au moins « M message ».
        let message = app
            .message
            .as_deref()
            .filter(|_| !matches!(fenetre, Fenetre::Message { .. }));
        let place = usize::from(zone.width).saturating_sub(1);
        let occupe: usize = morceaux.iter().map(|(s, _)| s.width()).sum();
        let reste = place.saturating_sub(occupe);
        let mut a_droite = None;
        if let Some(message) = message {
            if reste >= 3 + LARGEUR_MESSAGE_MINIMUM {
                a_droite = Some((message, reste));
            } else if reste >= format!(" · M {}", t.mot(Mot::Message)).width() {
                let cible = Cible::Action(Action::LireMessage);
                morceaux.push((Span::styled(" · ", Style::new().dim()), None));
                morceaux.push((Span::styled("M", palette.touche()), Some(cible)));
                morceaux.push((Span::raw(format!(" {}", t.mot(Mot::Message))), Some(cible)));
            }
        }
        ligne_cliquable(frame, zone, morceaux, zones);
        if let Some((message, largeur)) = a_droite {
            dessiner_message(frame, zone, message, largeur, app, zones);
        }
        return;
    }

    // Chaque action : (touche, description, action déclenchée par un clic).
    let explorateur = app.explorateur_actif();
    // Le défilement en tête : c'est sur un petit écran, où la barre est
    // coupée, qu'il sert.
    let mut actions: Vec<(&str, String, Action)> = actions_defilement(app);
    if explorateur {
        let mode = if app.explorateur.detaille {
            t.mot(Mot::Epure)
        } else {
            t.mot(Mot::Details)
        };
        actions.extend([
            (
                t.touche(Touche::Entree),
                t.mot(Mot::Ouvrir).to_string(),
                Action::Ouvrir,
            ),
            (
                t.touche(Touche::Retour),
                t.mot(Mot::Remonter).to_string(),
                Action::Remonter,
            ),
            (
                t.touche(Touche::Espace),
                t.mot(Mot::Panier).to_string(),
                Action::BasculerPanier,
            ),
            ("s", t.mot(Mot::Tri).to_string(), Action::TriSuivant),
            ("d", mode.to_string(), Action::Details),
            ("R", t.mot(Mot::Rescanner).to_string(), Action::Rescanner),
            (
                "g",
                t.mot(Mot::Repartition).to_string(),
                Action::Repartition,
            ),
        ]);
    }
    if app.treemap_actif() {
        let mode = if app.explorateur.detaille {
            t.mot(Mot::Epure)
        } else {
            t.mot(Mot::Details)
        };
        actions.extend([
            (
                t.touche(Touche::Entree),
                t.mot(Mot::Ouvrir).to_string(),
                Action::Ouvrir,
            ),
            (
                t.touche(Touche::Retour),
                t.mot(Mot::Remonter).to_string(),
                Action::Remonter,
            ),
            (
                t.touche(Touche::Espace),
                t.mot(Mot::Panier).to_string(),
                Action::BasculerPanier,
            ),
            ("m", t.mot(Mot::Couleur).to_string(), Action::CouleurTreemap),
            ("d", mode.to_string(), Action::Details),
            ("R", t.mot(Mot::Rescanner).to_string(), Action::Rescanner),
            (
                "g",
                t.mot(Mot::Repartition).to_string(),
                Action::Repartition,
            ),
        ]);
    }
    if app.doublons_actif() && app.doublons.resultats() && !app.doublons.cherche() {
        let mode = if app.explorateur.detaille {
            t.mot(Mot::Epure)
        } else {
            t.mot(Mot::Details)
        };
        // Sur un groupe, `o` ouvre toutes ses copies ; sur une paire de
        // dossiers presque identiques, les deux. Là, `d` donne la liste de ce
        // que perdrait le dossier.
        let ouvrir = match app.doublons.selection() {
            Some(
                LigneDoublons::Groupe(_) | LigneDoublons::Paire(_) | LigneDoublons::GroupeImages(_),
            ) => t.mot(Mot::ToutOuvrir),
            _ => t.mot(Mot::Ouvrir),
        };
        let mode = if app.doublons.paire_choisie().is_some() {
            t.mot(Mot::ListeDesPertes)
        } else {
            mode
        };
        actions.extend([
            (
                t.touche(Touche::Espace),
                t.mot(Mot::Panier).to_string(),
                Action::BasculerPanier,
            ),
            (
                t.touche(Touche::Entree),
                t.mot(Mot::DeplierGarder).to_string(),
                Action::GarderCopie,
            ),
            ("o", ouvrir.to_string(), Action::OuvrirAppli),
            ("O", t.mot(Mot::Dossier).to_string(), Action::OuvrirDossier),
            ("d", mode.to_string(), Action::Details),
            (
                "i",
                t.mot(Mot::ImagesSimilaires).to_string(),
                Action::ChercherImages,
            ),
            (
                "f",
                t.mot(Mot::PetitsFichiers).to_string(),
                Action::DemanderPetits,
            ),
        ]);
    }
    if app.gros_actif() {
        actions.extend([
            (
                t.touche(Touche::Espace),
                t.mot(Mot::Panier).to_string(),
                Action::BasculerPanier,
            ),
            ("t", t.mot(Mot::Type).to_string(), Action::FiltreType),
            ("f", t.mot(Mot::Taille).to_string(), Action::FiltreTaille),
            ("a", t.mot(Mot::Age).to_string(), Action::FiltreAge),
            ("s", t.mot(Mot::Tri).to_string(), Action::TriGros),
            ("o", t.mot(Mot::Ouvrir).to_string(), Action::OuvrirAppli),
            ("O", t.mot(Mot::Dossier).to_string(), Action::OuvrirDossier),
        ]);
    }
    if app.caches_actif() {
        actions.push((
            t.touche(Touche::Espace),
            t.mot(Mot::Panier).to_string(),
            Action::BasculerPanier,
        ));
    }
    if app.docker_actif() {
        actions.push((
            TAB,
            t.mot(Mot::SousOnglet).to_string(),
            Action::OngletSuivant,
        ));
        if let Some(autre) = app.docker.autre_moteur() {
            actions.push(("m", t.voir_moteur(&autre.nom), Action::MoteurSuivant));
        }
        actions.push((
            t.touche(Touche::Espace),
            t.mot(Mot::Selection).to_string(),
            Action::BasculerPanier,
        ));
        actions.push((
            "x",
            t.nettoyer_n(app.docker.choisis.len()),
            Action::LancerCommande,
        ));
        actions.push((
            "a",
            t.mot(Mot::Actualiser).to_string(),
            Action::ActualiserDocker,
        ));
        if app.docker.sous_onglet == super::onglet_docker::SousOngletDocker::Images {
            actions.push(("g", t.garder_tags(app.docker.garder), Action::TagsGardes));
        }
        if app.docker.sous_onglet == super::onglet_docker::SousOngletDocker::Cache {
            actions.push((
                "j",
                t.garder_jours(app.docker.jours_cache),
                Action::RetentionCache,
            ));
        }
    }
    if app.applis_actif() {
        actions.push((
            TAB,
            t.mot(Mot::SousOnglet).to_string(),
            Action::OngletSuivant,
        ));
        let restes = app.applis.sous_onglet == super::onglet_applis::SousOngletApplis::Restes;
        actions.push((
            "→",
            if restes {
                t.mot(Mot::Dossiers)
            } else {
                t.mot(Mot::Traces)
            }
            .to_string(),
            Action::Ouvrir,
        ));
        actions.push((
            t.touche(Touche::Espace),
            t.mot(Mot::Panier).to_string(),
            Action::BasculerPanier,
        ));
        // Un reste n'a rien à désinstaller : ses dossiers vont au panier.
        if !restes {
            actions.push((
                "x",
                t.mot(Mot::Desinstaller).to_string(),
                Action::LancerCommande,
            ));
        }
        if app.applis.sous_onglet == super::onglet_applis::SousOngletApplis::Paquets {
            actions.push((
                "t",
                if app.applis.tous_les_paquets {
                    t.mot(Mot::CeuxDuMenu)
                } else {
                    t.mot(Mot::Tous)
                }
                .to_string(),
                Action::TousPaquets,
            ));
        }
        actions.push(("O", t.mot(Mot::Dossier).to_string(), Action::OuvrirDossier));
        actions.push((
            "a",
            t.mot(Mot::Actualiser).to_string(),
            Action::ActualiserApplis,
        ));
    }
    if app.onglet_actif == Onglet::Journal
        && app.config.is_some()
        && app.fenetre.is_none()
        && app.scan.is_none()
    {
        actions.push((
            TAB,
            t.mot(Mot::SousOnglet).to_string(),
            Action::OngletSuivant,
        ));
        if app.evolution_actif() && app.evolution.points().len() > 1 {
            actions.push((
                "→",
                t.mot(Mot::Partition).to_string(),
                Action::PartitionSuivante,
            ));
        }
    }
    if app.dev_actif() {
        let projets = app.dev.sous_onglet == super::onglet_dev::SousOnglet::Projets;
        actions.push((
            TAB,
            t.mot(Mot::SousOnglet).to_string(),
            Action::OngletSuivant,
        ));
        if projets {
            actions.push((
                t.touche(Touche::Espace),
                t.mot(Mot::Panier).to_string(),
                Action::BasculerPanier,
            ));
        }
        let inutilises = app.dev.sous_onglet == super::onglet_dev::SousOnglet::Inutilises;
        if inutilises {
            actions.push((
                t.touche(Touche::Espace),
                t.mot(Mot::Panier).to_string(),
                Action::BasculerPanier,
            ));
            actions.push((
                "x",
                t.mot(Mot::CommandeOfficielle).to_string(),
                Action::LancerCommande,
            ));
        } else {
            actions.push(("→", t.mot(Mot::Deplier).to_string(), Action::Ouvrir));
        }
        if projets {
            actions.push(("s", t.tri_valeur(app.dev.tri.libelle()), Action::TriDev));
        }
        actions.extend([
            ("o", t.mot(Mot::Ouvrir).to_string(), Action::OuvrirAppli),
            ("O", t.mot(Mot::Dossier).to_string(), Action::OuvrirDossier),
        ]);
    }
    if (explorateur || app.caches_actif() || app.treemap_actif()) && app.a_une_commande() {
        actions.push((
            "x",
            t.mot(Mot::LancerLaCommande).to_string(),
            Action::LancerCommande,
        ));
    }
    if let Some(lignes) = app.commande_a_copier() {
        let quoi = if lignes.len() > 1 {
            t.mot(Mot::CopierLesCommandes)
        } else {
            t.mot(Mot::CopierLaCommande)
        };
        // Juste après `x` (lancer), sinon après Espace : la barre coupe d'abord à
        // droite, et copier compte plus qu'actualiser ou trier.
        let place = actions
            .iter()
            .rposition(|(_, _, a)| *a == Action::LancerCommande)
            .or_else(|| {
                actions
                    .iter()
                    .rposition(|(_, _, a)| *a == Action::BasculerPanier)
            })
            .map_or(actions.len(), |i| i + 1);
        actions.insert(place, ("C", quoi.to_string(), Action::CopierCommande));
    }
    let explorateur = explorateur
        || app.gros_actif()
        || app.caches_actif()
        || app.treemap_actif()
        || app.doublons_actif()
        || app.dev_actif()
        || app.docker_actif()
        || app.applis_actif();
    if app.scan.is_some() {
        actions.push((
            t.touche(Touche::Echap),
            t.mot(Mot::AnnulerLeScan).to_string(),
            Action::AnnulerScan,
        ));
    } else if explorateur {
        actions.push(("r", t.mot(Mot::Scan).to_string(), Action::LancerScan));
    } else {
        actions.push(("r", t.mot(Mot::Scanner).to_string(), Action::LancerScan));
    }
    // Une vue à sous-onglets a déjà son « Tab sous-onglet » : pas de doublon.
    if !explorateur && !actions.iter().any(|(touche, ..)| *touche == TAB) {
        actions.push((
            TAB,
            t.mot(Mot::OngletSuivant).to_string(),
            Action::OngletSuivant,
        ));
    }
    // Le panier se remplit avec Espace : dès qu'il contient quelque chose,
    // on rappelle comment l'ouvrir.
    if !app.panier.is_empty() {
        actions.push((
            "p",
            t.mot(Mot::VoirLePanier).to_string(),
            Action::OuvrirPanier,
        ));
    }
    actions.push((
        "c",
        t.mot(Mot::Corbeille).to_string(),
        Action::OuvrirCorbeille,
    ));
    actions.push((
        ",",
        t.mot(Mot::Reglages).to_string(),
        Action::OuvrirReglages,
    ));
    actions.push(("?", t.mot(Mot::Aide).to_string(), Action::Aide));
    actions.push(("q", t.mot(Mot::Quitter).to_string(), Action::Quitter));

    // Le dernier message (fin de scan…), hors de l'Explorateur qui l'affiche
    // déjà. Les touches passent d'abord ; le message prend la place qui
    // reste à droite, mais garde au moins le tiers de la barre.
    let message = app
        .message
        .as_deref()
        .filter(|_| app.onglet_actif != Onglet::Explorer);
    let place = usize::from(zone.width).saturating_sub(1);
    let voulu = message.map_or(0, |m| m.width() + 3);
    let suffixe = if explorateur { "" } else { t.suffixe_onglets() };
    let actions = actions_qui_tiennent(actions, place - voulu.min(place / 3));
    let largeur_actions = 1 + largeur_actions(&actions);
    let largeur_message = voulu.min(place.saturating_sub(largeur_actions));

    for (i, (touche, description, action)) in actions.into_iter().enumerate() {
        if i > 0 {
            morceaux.push((Span::styled(" · ", Style::new().dim()), None));
        }
        let cible = Cible::Action(action);
        let style_texte = if app.survol == Some(cible) {
            palette.survol()
        } else {
            Style::new()
        };
        morceaux.push((Span::styled(touche, palette.touche()), Some(cible)));
        morceaux.push((
            Span::styled(format!(" {description}"), style_texte),
            Some(cible),
        ));
    }
    let occupe: usize = morceaux.iter().map(|(s, _)| s.width()).sum();
    if !suffixe.is_empty() && occupe + suffixe.width() + largeur_message <= place + 1 {
        morceaux.push((Span::styled(suffixe, Style::new().dim()), None));
    }
    ligne_cliquable(frame, zone, morceaux, zones);
    if let Some(message) = message {
        dessiner_message(frame, zone, message, largeur_message, app, zones);
    }
}

/// La place en dessous de laquelle un message n'est plus lisible.
const LARGEUR_MESSAGE_MINIMUM: usize = 12;

/// Ce qui termine un message coupé : la touche qui l'ouvre en entier
/// (« M lire en entier »).
pub(super) fn lire_en_entier() -> String {
    format!(" M {}", textes::t().mot(Mot::LireEnEntier))
}

/// Le texte qu'un message coupé garde au moins avant « lire en entier » ;
/// en dessous, seule la touche « M » suit le texte.
pub(super) const TEXTE_AVANT_DESCRIPTION: usize = 30;

/// Le dernier message, aligné à droite de la ligne `zone`, sur `largeur`
/// colonnes au plus (marges comprises). Coupé, il finit par « … M lire en
/// entier », et un clic dessus l'ouvre en entier (AUDIT L3-3).
fn dessiner_message(
    frame: &mut Frame,
    zone: Rect,
    message: &str,
    largeur: usize,
    app: &App,
    zones: &mut Zones,
) {
    let dispo = largeur.saturating_sub(3);
    let cible = Cible::Action(Action::LireMessage);
    let style = if app.survol == Some(cible) {
        app.palette.survol()
    } else {
        Style::new().dim()
    };
    let spans: Vec<Span<'static>> = if message.width() <= dispo {
        vec![Span::styled(message.to_string(), style)]
    } else {
        // Le plus de texte possible, puis la touche ; sa description
        // seulement s'il reste assez de texte à lire à côté.
        let description = format!(" {}", textes::t().mot(Mot::LireEnEntier));
        let (touche, description) = if dispo >= lire_en_entier().width() + TEXTE_AVANT_DESCRIPTION {
            (" M", description)
        } else {
            (" M", String::new())
        };
        let texte_max = dispo.saturating_sub(touche.width() + description.width());
        let texte = vue_explorateur::ajuster(message, texte_max);
        vec![
            Span::styled(texte.trim_end().to_string(), style),
            Span::styled(touche, app.palette.touche()),
            Span::styled(description, style),
        ]
    };
    let ligne = Line::from(spans);
    let largeur = u16::try_from(ligne.width()).unwrap_or(0).min(zone.width);
    let x = zone.right().saturating_sub(largeur + 1);
    let rect = Rect::new(x.max(zone.x), zone.y, largeur, 1);
    frame.render_widget(ligne, rect);
    zones.ajouter(rect, cible);
}

/// La largeur des actions de la barre du bas, séparateurs compris.
fn largeur_actions(a: &[(&str, String, Action)]) -> usize {
    a.iter()
        .map(|(t, d, _)| t.width() + 1 + d.width())
        .sum::<usize>()
        + 3 * a.len().saturating_sub(1)
}

/// Les actions de la barre du bas qui tiennent dans `place` colonnes. Les
/// moins utiles s'effacent d'abord : `c` corbeille, `,` réglages, `r`, puis les touches
/// propres à l'onglet, en partant de la fin ; le défilement (en tête), `?`
/// (l'aide dit tout le reste) et `q` restent.
fn actions_qui_tiennent(
    mut actions: Vec<(&'static str, String, Action)>,
    place: usize,
) -> Vec<(&'static str, String, Action)> {
    let largeur = largeur_actions;
    let gardee = |action: &Action| {
        matches!(
            action,
            Action::Aide | Action::Quitter | Action::DefilerGauche | Action::DefilerDroite
        )
    };
    let ordre = [
        Action::OuvrirCorbeille,
        Action::OuvrirReglages,
        Action::LancerScan,
    ];
    for cible in ordre {
        if largeur(&actions) <= place {
            return actions;
        }
        actions.retain(|(_, _, a)| *a != cible);
    }
    while largeur(&actions) > place {
        match actions.iter().rposition(|(_, _, a)| !gardee(a)) {
            Some(i) => {
                actions.remove(i);
            }
            None => break,
        }
    }
    actions
}

/// Le défilement horizontal (E9-4), seulement quand il sert : `▸` s'il
/// reste des noms coupés à droite, `◂` si l'on a déjà décalé.
fn actions_defilement(app: &App) -> Vec<(&'static str, String, Action)> {
    if !app.defilement_horizontal {
        return Vec::new();
    }
    // La liste de l'écran est déjà dessinée : sa mesure est celle de cette
    // image. Une fenêtre se dessine après la barre : on reprend aussi la
    // mesure de l'image précédente, qui la comprend.
    let depassement = if app.fenetre.is_some() {
        super::colonne::depassement().max(app.depassement)
    } else {
        super::colonne::depassement()
    };
    let t = textes::t();
    let mut actions = Vec::new();
    if app.decalage > 0 {
        actions.push((t.maj_gauche(), "◂".to_string(), Action::DefilerGauche));
    }
    if depassement > 0 && app.decalage <= depassement {
        actions.push((
            t.maj_droite(),
            format!("▸ {}", t.mot(Mot::NomsCoupes)),
            Action::DefilerDroite,
        ));
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

    /// Dessine l'application dans un faux terminal et renvoie le texte affiché.
    fn rendu_texte(app: &mut App, largeur: u16, hauteur: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(largeur, hauteur)).unwrap();
        terminal.draw(|frame| dessiner(frame, app)).unwrap();

        let buffer = terminal.backend().buffer();
        // On reconstruit les lignes du faux écran, cellule par cellule.
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn clic_sur(app: &mut App, rect: Rect) {
        app.gerer_souris(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + rect.width / 2,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        });
    }

    #[test]
    fn l_ecran_affiche_le_nom_de_l_application() {
        let texte = rendu_texte(&mut App::default(), 100, 20);

        assert!(texte.contains("J Disk Doctor"), "écran obtenu :\n{texte}");
    }

    #[test]
    fn la_barre_affiche_tous_les_onglets_en_100_colonnes() {
        let texte = rendu_texte(&mut App::default(), 100, 20);

        for onglet in Onglet::TOUS {
            assert!(
                texte.contains(onglet.titre_court()),
                "l'onglet {:?} manque dans :\n{texte}",
                onglet.titre()
            );
        }
    }

    #[test]
    fn a_80_colonnes_les_onglets_gardent_un_nom_court() {
        // Préparer
        let mut app = App {
            onglet_actif: Onglet::Applis,
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&mut app, 80, 20);

        // Vérifier : tous les onglets gardent un nom de 5 lettres au plus,
        // l'actif son nom raccourci.
        let barre = texte.lines().nth(1).unwrap();
        assert!(barre.contains(" 9 Applis "), "{barre}");
        assert!(barre.contains("1 Explo 2 Tree 3 Gros "), "{barre}");
        assert!(!barre.contains("Explorer"), "{barre}");
    }

    #[test]
    fn une_barre_tres_etroite_ne_garde_que_le_nom_de_l_onglet_actif() {
        let mut app = App {
            onglet_actif: Onglet::Applis,
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 60, 20);

        let barre = texte.lines().nth(1).unwrap();
        assert!(barre.contains(" 9 Applis "), "{barre}");
        assert!(barre.contains(" 1  2  3 "), "{barre}");
    }

    #[test]
    fn le_contenu_suit_l_onglet_actif() {
        // Préparer
        let mut app = App {
            onglet_actif: Onglet::Docker,
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&mut app, 100, 20);

        // Vérifier
        assert!(texte.contains("┌ Docker"), "écran obtenu :\n{texte}");
        assert!(
            texte.contains("Interrogation de Docker"),
            "écran obtenu :\n{texte}"
        );
    }

    #[test]
    fn chaque_onglet_dessine_est_cliquable() {
        let mut app = App::default();
        rendu_texte(&mut app, 100, 20);

        for onglet in Onglet::TOUS {
            assert!(
                app.zones.rect_de(Cible::Onglet(onglet)).is_some(),
                "pas de zone cliquable pour {onglet:?}"
            );
        }
    }

    #[test]
    fn cliquer_sur_un_onglet_dessine_l_ouvre_reellement() {
        // Préparer : dessiner, puis retrouver où est l'onglet Doublons
        let mut app = App::default();
        rendu_texte(&mut app, 100, 20);
        let rect = app
            .zones
            .rect_de(Cible::Onglet(Onglet::Doublons))
            .expect("onglet Doublons à l'écran");

        // Agir
        clic_sur(&mut app, rect);
        let texte = rendu_texte(&mut app, 100, 20);

        // Vérifier
        assert_eq!(app.onglet_actif, Onglet::Doublons);
        assert!(texte.contains("┌ Doublons "), "{texte}");
    }

    #[test]
    fn avant_le_premier_scan_chaque_onglet_invite_a_scanner() {
        // AUDIT A-1 : plus de « à venir », qui faisait croire la fonction
        // absente ; chaque onglet dit ce qu'il montrera et propose le scan.
        for (onglet, phrase) in [
            (Onglet::Treemap, "La carte de l'espace"),
            (Onglet::GrosFichiers, "Les plus gros fichiers"),
            (Onglet::Caches, "Les caches reconnus"),
            (Onglet::Dev, "Les projets et outils"),
            (Onglet::Doublons, "La recherche de doublons"),
        ] {
            let mut app = App {
                onglet_actif: onglet,
                ..Default::default()
            };

            let texte = rendu_texte(&mut app, 100, 20);

            assert!(!texte.contains("à venir"), "{onglet:?} :\n{texte}");
            assert!(
                texte.contains("Aucun scan pour l'instant."),
                "{onglet:?} :\n{texte}"
            );
            assert!(texte.contains(phrase), "{onglet:?} :\n{texte}");
            assert!(
                app.zones
                    .rect_de(Cible::Action(Action::LancerScan))
                    .is_some(),
                "{onglet:?} : pas de bouton « Lancer un scan »"
            );
        }
    }

    #[test]
    fn la_zone_cliquable_d_un_onglet_couvre_exactement_son_libelle() {
        let mut app = App::default();
        let texte = rendu_texte(&mut app, 100, 20);
        let rect = app.zones.rect_de(Cible::Onglet(Onglet::Caches)).unwrap();

        // Le texte affiché à l'emplacement de la zone est bien « 4 Caches ».
        let ligne: Vec<char> = texte
            .lines()
            .nth(usize::from(rect.y))
            .unwrap()
            .chars()
            .collect();
        let debut = usize::from(rect.x);
        let fin = debut + usize::from(rect.width);
        let sous_la_zone: String = ligne[debut..fin].iter().collect();
        assert_eq!(sous_la_zone, " 4 Caches ");
    }

    #[test]
    fn a_80_colonnes_la_barre_du_bas_garde_aide_quitter_et_le_message() {
        // Préparer : l'onglet Journal (sans index) et un long message.
        let mut app = App {
            onglet_actif: Onglet::Journal,
            message: Some("Scan terminé en 2 s : 123 456 fichiers, 12,3 Go sur disque.".into()),
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&mut app, 80, 20);

        // Vérifier : ? et q restent, le message est coupé avec « … » et
        // tient dans la ligne, sans chevaucher les touches.
        let bas = texte.lines().last().unwrap();
        assert!(bas.contains("? aide") && bas.contains("q quitter"), "{bas}");
        assert!(bas.contains("Scan terminé") && bas.contains('…'), "{bas}");
        assert!(!bas.contains("1…8"), "{bas}");
    }

    /// Un message assez long pour être coupé partout, avec une fin
    /// reconnaissable.
    const LONG: &str = "Journal inaccessible, rien n'a été fait : droits insuffisants ; \
        le dossier des données n'est pas modifiable, vérifiez son propriétaire et ses droits, \
        puis réessayez : FIN-DU-MESSAGE";

    fn touche(app: &mut App, code: ratatui::crossterm::event::KeyCode) {
        app.gerer_touche(ratatui::crossterm::event::KeyEvent::new(
            code,
            KeyModifiers::NONE,
        ));
    }

    #[test]
    fn un_message_pose_sous_une_fenetre_reste_visible_dans_la_barre_du_bas() {
        // Préparer : le panier ouvert, et un refus posé pendant ce temps
        // (AUDIT L3-1 : il était caché par les touches de la fenêtre).
        let mut app = App {
            fenetre: Some(Fenetre::Panier),
            message: Some("Journal inaccessible, rien n'a été fait".into()),
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 140, 30);

        let bas = texte.lines().last().unwrap();
        assert!(bas.contains("Échap fermer"), "{bas}");
        assert!(
            bas.contains("Journal inaccessible, rien n'a été fait"),
            "{bas}"
        );
    }

    #[test]
    fn a_80_colonnes_une_fenetre_laisse_au_moins_m_message() {
        let mut app = App {
            fenetre: Some(Fenetre::Panier),
            message: Some(LONG.into()),
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 80, 24);

        let bas = texte.lines().last().unwrap();
        assert!(bas.contains("Échap fermer"), "{bas}");
        assert!(bas.contains("M message") || bas.contains(" M"), "{bas}");
        assert!(bas.contains("Entrée exécuter"), "{bas}");
    }

    #[test]
    fn un_message_coupe_s_ouvre_en_entier_avec_m_puis_rend_la_fenetre() {
        // Préparer : le panier ouvert, un message trop long pour la barre.
        let mut app = App {
            onglet_actif: Onglet::Journal,
            fenetre: Some(Fenetre::Panier),
            message: Some(LONG.into()),
            ..App::default()
        };
        let avant = rendu_texte(&mut app, 160, 30);
        assert!(
            avant.lines().last().unwrap().contains("M lire en entier"),
            "{avant}"
        );
        assert!(!avant.contains("FIN-DU-MESSAGE"), "{avant}");

        // Agir : M ouvre le message en entier.
        touche(&mut app, ratatui::crossterm::event::KeyCode::Char('M'));
        let ouvert = rendu_texte(&mut app, 100, 30);

        // Vérifier : tout le texte se lit, puis Échap rend le panier.
        assert!(matches!(app.fenetre, Some(Fenetre::Message { .. })));
        assert!(ouvert.contains("FIN-DU-MESSAGE"), "{ouvert}");
        touche(&mut app, ratatui::crossterm::event::KeyCode::Esc);
        assert_eq!(app.fenetre, Some(Fenetre::Panier));
    }

    #[test]
    fn cliquer_sur_un_message_coupe_l_ouvre_en_entier() {
        let mut app = App {
            onglet_actif: Onglet::Journal,
            message: Some(LONG.into()),
            ..App::default()
        };
        rendu_texte(&mut app, 100, 30);
        let rect = app
            .zones
            .rect_de(Cible::Action(Action::LireMessage))
            .expect("message cliquable dans la barre du bas");

        clic_sur(&mut app, rect);

        assert!(
            matches!(&app.fenetre, Some(Fenetre::Message { texte, retour: None }) if texte == LONG)
        );
    }

    #[test]
    fn sans_message_m_ne_fait_rien() {
        let mut app = App::default();
        touche(&mut app, ratatui::crossterm::event::KeyCode::Char('M'));
        assert_eq!(app.fenetre, None);
    }

    #[test]
    fn a_l_accueil_un_long_message_passe_a_la_ligne() {
        // Sans index, l'Explorateur montre le message au-dessus de
        // l'invitation à scanner : il doit se lire jusqu'au bout.
        let mut app = App {
            message: Some(LONG.into()),
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 80, 24);

        assert!(texte.contains("FIN-DU-MESSAGE"), "{texte}");
        assert!(texte.contains("Aucun scan pour l'instant."), "{texte}");
    }

    #[test]
    fn la_barre_du_bas_dit_comment_ouvrir_un_panier_rempli() {
        let mut app = App::default();
        assert!(!rendu_texte(&mut app, 200, 20).contains("p voir le panier"));

        app.panier.ajouter(crate::panier::Element {
            chemin: "/home/ana/Videos/film.mkv".into(),
            identite: Default::default(),
            taille: 1,
            est_dossier: false,
            risque: None,
            regle: None,
            fermer_avant: Vec::new(),
            depots: Vec::new(),
            ignore_dans: None,
            avertissement: None,
            doublon: None,
            reinstaller: None,
        });

        let texte = rendu_texte(&mut app, 200, 20);
        assert!(texte.contains("p voir le panier"), "{texte}");
        assert!(texte.contains("1…9 onglets"), "{texte}");
    }

    #[test]
    fn cliquer_sur_quitter_dans_la_barre_du_bas_ferme_l_application() {
        let mut app = App::default();
        rendu_texte(&mut app, 100, 20);
        let rect = app
            .zones
            .rect_de(Cible::Action(Action::Quitter))
            .expect("action quitter à l'écran");

        clic_sur(&mut app, rect);

        assert!(app.doit_quitter);
    }

    #[test]
    fn l_aide_affiche_les_symboles_de_risque() {
        let mut app = App {
            onglet_actif: Onglet::Aide,
            ..App::default()
        };

        // L'aide défile : la légende est atteinte en allant tout en bas (Fin).
        rendu_texte(&mut app, 100, 40);
        app.defilement = app.defilement_max;
        let texte = rendu_texte(&mut app, 100, 40);

        assert!(texte.contains("● régén."), "écran obtenu :\n{texte}");
        assert!(texte.contains("▲ vérif."));
        assert!(texte.contains("■ protégé"));
    }

    #[test]
    fn l_aide_devient_defilable_quand_l_ecran_est_trop_petit() {
        // Préparer : un écran de 12 lignes, trop petit pour toute l'aide
        let mut app = App {
            onglet_actif: Onglet::Aide,
            ..App::default()
        };

        // Agir
        let texte = rendu_texte(&mut app, 100, 12);

        // Vérifier
        assert!(app.defilement_max > 0, "l'aide devrait dépasser l'écran");
        assert!(texte.contains("molette"), "indicateur de défilement absent");
        // AUDIT C-9 : les lignes visibles, à partir de 1 (7 sous les bandeaux et le cadre)
        assert!(texte.contains(" lignes 1–7 sur "), "{texte}");
    }

    #[test]
    fn un_defilement_trop_grand_est_ramene_a_la_limite_au_dessin() {
        // Cas d'une fenêtre agrandie : la limite diminue, la position doit suivre.
        let mut app = App {
            onglet_actif: Onglet::Aide,
            defilement: 500,
            ..App::default()
        };

        rendu_texte(&mut app, 100, 12);

        assert_eq!(app.defilement, app.defilement_max);
    }

    // --- Molette dans les fenêtres -------------------------------------------------

    /// Un élément de panier inventé, `n` dans son nom.
    fn element(n: usize) -> crate::panier::Element {
        crate::panier::Element {
            chemin: format!("/home/ana/Documents/projet-a/fichier-{n:02}.bin").into(),
            identite: Default::default(),
            taille: 1000 + n as u64,
            est_dossier: false,
            risque: None,
            regle: None,
            fermer_avant: Vec::new(),
            depots: Vec::new(),
            ignore_dans: None,
            avertissement: None,
            doublon: None,
            reinstaller: None,
        }
    }

    /// Un cran de molette au milieu de l'écran, avec ou sans Maj.
    fn molette(app: &mut App, vers_le_bas: bool, modificateurs: KeyModifiers) {
        app.gerer_souris(MouseEvent {
            kind: if vers_le_bas {
                MouseEventKind::ScrollDown
            } else {
                MouseEventKind::ScrollUp
            },
            column: 40,
            row: 12,
            modifiers: modificateurs,
        });
    }

    /// Un compte rendu de `n` éléments, tous mis à la corbeille.
    fn compte_rendu(n: usize) -> crate::corbeille::execution::CompteRendu {
        crate::corbeille::execution::CompteRendu {
            issues: (1..=n)
                .map(|i| crate::corbeille::execution::Issue {
                    element: element(i),
                    resultat: Ok(
                        format!("/home/ana/.local/share/Trash/files/fichier-{i:02}.bin").into(),
                    ),
                })
                .collect(),
            erreur_journal: None,
        }
    }

    #[test]
    fn un_compte_rendu_sans_reussite_ne_propose_ni_liberer_ni_rescan() {
        // Préparer : un seul élément, laissé en place (AUDIT L3-6).
        let compte_rendu = crate::corbeille::execution::CompteRendu {
            issues: vec![crate::corbeille::execution::Issue {
                element: element(1),
                resultat: Err(crate::corbeille::Blocage::Erreur("occupé".into())),
            }],
            erreur_journal: None,
        };
        let mut app = App {
            fenetre: Some(Fenetre::CompteRendu(compte_rendu)),
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 120, 30);

        assert!(texte.contains("0 mis à la corbeille"), "{texte}");
        assert!(!texte.contains("libérer"), "{texte}");
        assert!(!texte.contains("Libérer"), "{texte}");
        assert!(!texte.contains("rescannés"), "{texte}");
    }

    #[test]
    fn un_compte_rendu_avec_reussite_propose_de_liberer() {
        let mut app = App {
            fenetre: Some(Fenetre::CompteRendu(compte_rendu(1))),
            ..App::default()
        };

        let texte = rendu_texte(&mut app, 120, 30);

        assert!(texte.contains("l libérer l'espace maintenant"), "{texte}");
        assert!(texte.contains("rescannés"), "{texte}");
    }

    #[test]
    fn la_molette_deplace_la_ligne_choisie_du_panier() {
        // Préparer : 30 éléments, le panier ouvert sur un petit écran
        let mut app = App::default();
        for n in 1..=30 {
            app.panier.ajouter(element(n));
        }
        app.ouvrir_panier();
        rendu_texte(&mut app, 80, 24);

        // Agir et vérifier : un cran descend de 3 lignes, un autre remonte
        molette(&mut app, true, KeyModifiers::NONE);
        assert_eq!(app.selection_panier, 3);
        molette(&mut app, false, KeyModifiers::NONE);
        assert_eq!(app.selection_panier, 0);

        // Assez de crans pour atteindre le bas : la dernière ligne est choisie
        // et visible.
        for _ in 0..20 {
            molette(&mut app, true, KeyModifiers::NONE);
        }
        assert_eq!(app.selection_panier, 29);
        assert!(rendu_texte(&mut app, 80, 24).contains("fichier-30.bin"));
    }

    #[test]
    fn maj_et_la_molette_restent_le_defilement_horizontal_dans_une_fenetre() {
        let mut app = App::default();
        for n in 1..=30 {
            app.panier.ajouter(element(n));
        }
        app.ouvrir_panier();
        rendu_texte(&mut app, 60, 24); // chemins coupés : on peut décaler

        molette(&mut app, true, KeyModifiers::SHIFT);

        assert!(app.decalage > 0, "Maj+molette devrait décaler les noms");
        assert_eq!(app.selection_panier, 0, "la ligne choisie ne bouge pas");
    }

    #[test]
    fn la_molette_deplace_la_ligne_choisie_de_la_corbeille_et_des_reglages() {
        let entrees = (1..=10)
            .map(|i| crate::corbeille::contenu::EntreeCorbeille {
                corbeille: "/home/ana/.local/share/Trash".into(),
                nom: format!("fichier-{i:02}.bin").into(),
                origine: None,
                date: None,
                taille: 10,
                est_dossier: false,
                identite: crate::panier::Identite {
                    peripherique: 1,
                    inode: i,
                    naissance: None,
                },
            })
            .collect();
        let mut app = App {
            fenetre: Some(Fenetre::Corbeille(super::super::app::VueCorbeille {
                entrees,
                selection: 0,
                message: None,
            })),
            ..App::default()
        };
        rendu_texte(&mut app, 80, 24);
        molette(&mut app, true, KeyModifiers::NONE);
        assert!(
            matches!(&app.fenetre, Some(Fenetre::Corbeille(v)) if v.selection == 3),
            "{:?}",
            app.fenetre
        );

        app.ouvrir_reglages();
        rendu_texte(&mut app, 80, 24);
        molette(&mut app, true, KeyModifiers::NONE);
        assert!(
            matches!(app.fenetre, Some(Fenetre::Reglages { selection }) if selection > 0),
            "{:?}",
            app.fenetre
        );
    }

    #[test]
    fn un_long_compte_rendu_defile_et_s_arrete_a_la_fin() {
        // Préparer : 50 éléments, bien plus que la hauteur d'un écran 80×24
        let mut app = App {
            fenetre: Some(Fenetre::CompteRendu(compte_rendu(50))),
            ..App::default()
        };
        let texte = rendu_texte(&mut app, 80, 24);
        assert!(texte.contains("fichier-01.bin"), "{texte}");
        assert!(
            texte.contains("lignes de plus"),
            "indication absente :\n{texte}"
        );
        assert!(!texte.contains("fichier-50.bin"));

        // Un cran de molette : trois lignes plus bas
        molette(&mut app, true, KeyModifiers::NONE);
        assert_eq!(app.defilement_fenetre, 3);

        // Fin : la dernière ligne apparaît, plus rien en dessous
        app.gerer_touche(ratatui::crossterm::event::KeyEvent::from(
            ratatui::crossterm::event::KeyCode::End,
        ));
        let texte = rendu_texte(&mut app, 80, 24);
        assert!(texte.contains("fichier-50.bin"), "{texte}");
        assert!(
            texte.contains("au-dessus") && !texte.contains("de plus"),
            "{texte}"
        );

        // Encore la molette : on ne va pas au-delà de la fin
        let fin = app.defilement_fenetre;
        molette(&mut app, true, KeyModifiers::NONE);
        assert_eq!(app.defilement_fenetre, fin);
    }

    #[test]
    fn un_texte_court_ne_defile_pas_et_n_affiche_pas_d_indication() {
        let mut app = App {
            fenetre: Some(Fenetre::CompteRendu(compte_rendu(2))),
            ..App::default()
        };
        let texte = rendu_texte(&mut app, 200, 50);

        molette(&mut app, true, KeyModifiers::NONE);

        assert_eq!(app.defilement_fenetre, 0);
        assert!(!texte.contains("↑↓ ou molette"), "{texte}");
    }

    #[test]
    fn une_autre_fenetre_repart_du_haut() {
        let mut app = App {
            fenetre: Some(Fenetre::CompteRendu(compte_rendu(50))),
            ..App::default()
        };
        rendu_texte(&mut app, 80, 24);
        molette(&mut app, true, KeyModifiers::NONE);
        assert!(app.defilement_fenetre > 0);

        // Fermer (Entrée), puis ouvrir une autre fenêtre de texte
        app.gerer_touche(ratatui::crossterm::event::KeyEvent::from(
            ratatui::crossterm::event::KeyCode::Enter,
        ));
        rendu_texte(&mut app, 80, 24);
        app.fenetre = Some(Fenetre::CompteRendu(compte_rendu(50)));
        rendu_texte(&mut app, 80, 24);

        assert_eq!(app.defilement_fenetre, 0);
    }
}

//! Les fenêtres du panier, dessinées par-dessus l'écran : le panier
//! (maquette 9a), la confirmation, puis le compte rendu de l'exécution.

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use super::app::{App, Fenetre};
use super::colonne;
use super::vue::ligne_cliquable;
use super::vue_commande;
use super::vue_corbeille;
use super::vue_doublons;
use super::vue_explorateur::ajuster;
use super::zones::{Action, Cible, Zones};
use crate::corbeille::execution::{CompteRendu, Liberation};
use crate::format;
use crate::panier::Element;
use crate::regles::Environnement;
use crate::textes::{self, Bouton, BoutonCorbeille as B, Titre};

const LARGEUR_TAILLE: usize = 10;
const LARGEUR_RISQUE: usize = 10;
const LARGEUR_ACTION: usize = 10;

/// Dessine la fenêtre ouverte, centrée dans `ecran`.
pub fn dessiner_fenetre(frame: &mut Frame, ecran: Rect, app: &App, zones: &mut Zones) {
    // Tout l'écran derrière la fenêtre absorbe les clics (fenêtre « modale »).
    zones.ajouter(ecran, Cible::Fond);
    match &app.fenetre {
        Some(Fenetre::Message { texte, .. }) => {
            if let Some(interieur) =
                cadre(frame, centrer_fixe(ecran, 80, 12), &titre(Titre::Message))
            {
                dessiner_message(frame, interieur, app, texte, zones);
            }
        }
        Some(Fenetre::Panier) => {
            // Vide, la fenêtre reste petite : rien à lister (AUDIT C-10).
            let fenetre = if app.panier.is_empty() {
                centrer_fixe(ecran, 80, 12)
            } else {
                centrer(ecran, 96, 80)
            };
            if let Some(interieur) = cadre(frame, fenetre, &titre(Titre::Panier)) {
                dessiner_panier(frame, interieur, app, zones);
            }
        }
        Some(Fenetre::Confirmation { confirmer_choisi }) => {
            // Trois lignes de plus par dossier presque identique (au plus 3) :
            // ce qu'il perdrait.
            let presque = app
                .panier
                .elements()
                .iter()
                .filter(|e| e.doublon.as_ref().is_some_and(|g| g.presque.is_some()))
                .count()
                .min(3);
            let hauteur = 11
                + if presque > 0 {
                    2 + 3 * presque as u16
                } else {
                    0
                }
                // Lignes renvoyées à la ligne comprises (70 colonnes utiles).
                + lignes_partage(app)
                    .iter()
                    .map(|l| l.width().max(1).div_ceil(70) as u16)
                    .sum::<u16>();
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 72, hauteur),
                &titre(Titre::Confirmer),
            ) {
                dessiner_confirmation(frame, interieur, app, *confirmer_choisi, zones);
            }
        }
        Some(Fenetre::Simulation(simulation)) => {
            if let Some(interieur) = cadre(frame, centrer(ecran, 96, 80), &titre(Titre::Simulation))
            {
                dessiner_simulation(frame, interieur, app, simulation, zones);
            }
        }
        Some(Fenetre::CompteRendu(compte_rendu)) => {
            if let Some(interieur) =
                cadre(frame, centrer(ecran, 96, 80), &titre(Titre::CompteRendu))
            {
                dessiner_compte_rendu(frame, interieur, app, compte_rendu, zones);
            }
        }
        Some(Fenetre::ConfirmerLiberation {
            compte_rendu,
            confirmer_choisi,
        }) => {
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 72, 11),
                &titre(Titre::LibererEspace),
            ) {
                dessiner_confirmer_liberation(
                    frame,
                    interieur,
                    app,
                    compte_rendu,
                    *confirmer_choisi,
                    zones,
                );
            }
        }
        Some(Fenetre::Corbeille(vue)) => {
            if let Some(interieur) = cadre(frame, centrer(ecran, 96, 80), &titre(Titre::Corbeille))
            {
                vue_corbeille::dessiner(frame, interieur, app, vue, zones);
            }
        }
        Some(Fenetre::ConfirmerCorbeille {
            vue,
            tout,
            confirmer_choisi,
        }) => {
            if let Some(interieur) =
                cadre(frame, centrer_fixe(ecran, 72, 10), &titre(Titre::Confirmer))
            {
                vue_corbeille::dessiner_confirmation(
                    frame,
                    interieur,
                    app,
                    vue,
                    *tout,
                    *confirmer_choisi,
                    zones,
                );
            }
        }
        Some(Fenetre::Liberation(liberation)) => {
            if let Some(interieur) =
                cadre(frame, centrer(ecran, 96, 80), &titre(Titre::EspaceLibere))
            {
                dessiner_liberation(frame, interieur, app, liberation, zones);
            }
        }
        Some(Fenetre::LancerPetits { lancer_choisi }) => {
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 76, 15),
                &titre(Titre::PetitsDoublons),
            ) {
                super::vue_doublons::dessiner_lancer_petits(
                    frame,
                    interieur,
                    app,
                    *lancer_choisi,
                    zones,
                );
            }
        }
        Some(Fenetre::RemplacerPrivilegie { lancer_choisi }) => {
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 76, 12),
                &titre(Titre::ScanPrivilegie),
            ) {
                dessiner_remplacer_privilegie(frame, interieur, app, *lancer_choisi, zones);
            }
        }
        Some(Fenetre::ConfirmerCommande {
            demande,
            confirmer_choisi,
        }) => {
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 80, 15),
                &titre(Titre::CommandeOfficielle),
            ) {
                vue_commande::dessiner_confirmation(
                    frame,
                    interieur,
                    app,
                    demande,
                    *confirmer_choisi,
                    zones,
                );
            }
        }
        Some(Fenetre::Reglages { selection }) => {
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 80, super::reglages::hauteur(app) + 2),
                &titre(Titre::Reglages),
            ) {
                super::reglages::dessiner(frame, interieur, app, *selection, zones);
            }
        }
        Some(Fenetre::Repartition {
            chemin,
            repartition,
        }) => {
            if let Some(interieur) =
                cadre(frame, centrer(ecran, 96, 80), &titre(Titre::Repartition))
            {
                super::vue_repartition::dessiner_fenetre(
                    frame,
                    interieur,
                    app,
                    chemin,
                    repartition,
                    zones,
                );
            }
        }
        Some(Fenetre::Perdus { paire, part_a }) => {
            if let Some(r) = app.doublons.presque.get(*paire)
                && let Some(interieur) = cadre(frame, centrer(ecran, 96, 80), &titre(Titre::Perdus))
            {
                vue_doublons::dessiner_perdus(frame, interieur, app, r, *part_a, zones);
            }
        }
        Some(Fenetre::ConfirmerDocker {
            lot,
            volumes,
            etape_volumes,
            confirmer_choisi,
        }) => {
            // Deux lignes de plus pour un moteur distant (AUDIT P-20).
            let distant = app.docker.inventaire().is_some_and(|i| i.distant.is_some());
            let hauteur =
                u16::try_from(11 + lot.len() * 2 + volumes.len() + if distant { 3 } else { 0 })
                    .unwrap_or(u16::MAX);
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 90, hauteur),
                &titre(Titre::NettoyageDocker),
            ) {
                vue_commande::dessiner_confirmation_docker(
                    frame,
                    interieur,
                    app,
                    lot,
                    volumes,
                    *etape_volumes,
                    *confirmer_choisi,
                    zones,
                );
            }
        }
        Some(Fenetre::BilanDocker(bilans)) => {
            let hauteur = u16::try_from(9 + bilans.len() * 2).unwrap_or(u16::MAX);
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 90, hauteur),
                &titre(Titre::CompteRenduDocker),
            ) {
                vue_commande::dessiner_bilan_docker(frame, interieur, app, bilans, zones);
            }
        }
        Some(Fenetre::BilanCommande(bilan)) => {
            // Trois lignes de plus pour la commande qui réinstalle (E5-12).
            let hauteur = if bilan.demande.reinstaller.is_some() {
                16
            } else {
                13
            };
            if let Some(interieur) = cadre(
                frame,
                centrer_fixe(ecran, 80, hauteur),
                &titre(Titre::CompteRendu),
            ) {
                vue_commande::dessiner_bilan(frame, interieur, app, bilan, zones);
            }
        }
        None => {}
    }
}

/// Le titre d'une fenêtre, encadré d'espaces, dans la langue de l'interface.
fn titre(titre: Titre) -> String {
    format!(" {} ", textes::t().titre_fenetre(titre))
}

/// Efface la zone, dessine le cadre et renvoie l'intérieur (s'il est assez grand).
fn cadre(frame: &mut Frame, fenetre: Rect, titre: &str) -> Option<Rect> {
    // Ce qui reste visible autour est atténué, et une colonne vide borde la
    // fenêtre de chaque côté : plus de lettres isolées de la fiche collées à
    // son bord (AUDIT C-7).
    let ecran = frame.area();
    frame
        .buffer_mut()
        .set_style(ecran, Style::new().add_modifier(Modifier::DIM));
    let gauche = fenetre.x.saturating_sub(1).max(ecran.x);
    let bordee = Rect {
        x: gauche,
        width: (fenetre.right() + 1).min(ecran.right()) - gauche,
        ..fenetre
    };
    // `Clear` efface ce qui était dessiné dessous.
    frame.render_widget(Clear, bordee);
    let bloc = Block::bordered().title(titre.to_string());
    let interieur = bloc.inner(fenetre);
    frame.render_widget(bloc, fenetre);
    (interieur.height >= 6).then_some(interieur)
}

pub(super) fn bouton(
    app: &App,
    libelle: &str,
    action: Action,
    choisi: bool,
) -> (Span<'static>, Option<Cible>) {
    let cible = Cible::Action(action);
    let style = if choisi {
        app.palette.bouton_choisi()
    } else if app.survol == Some(cible) {
        app.palette.survol()
    } else {
        app.palette.touche()
    };
    (Span::styled(format!("[{libelle}]"), style), Some(cible))
}

fn dessiner_panier(frame: &mut Frame, interieur: Rect, app: &App, zones: &mut Zones) {
    // L'avertissement de l'élément sélectionné (dépôt git au travail non
    // poussé, AUDIT D-1), puis la règle S-7 : l'espace n'est libéré qu'une
    // fois la corbeille vidée.
    let mut avertissements: Vec<Line> = app
        .panier
        .elements()
        .get(app.selection_panier)
        .and_then(|e| e.avertissement.as_deref())
        .map(|a| {
            Line::from(
                textes::t().avertissement_element(&format::nom_affichable(&nom_court(app)), a),
            )
        })
        .into_iter()
        .collect();
    avertissements.push(Line::from(textes::t().corbeille_meme_disque()));
    let avertissement_texte = Paragraph::new(avertissements)
        .wrap(Wrap { trim: true })
        .style(Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)));
    // Panier vide : rien ne partirait, pas d'avertissement.
    let hauteur = if app.panier.is_empty() {
        0
    } else {
        avertissement_texte.line_count(avec_marge(interieur).width)
    };
    let [resume, entete, liste, avertissement, boutons] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(u16::try_from(hauteur).unwrap_or(2)),
        Constraint::Length(1),
    ])
    .areas(interieur);

    let panier = &app.panier;
    let t = textes::t();
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                " {}",
                t.elements_taille(panier.len(), &format::taille(panier.total()))
            ),
            Style::new().bold(),
        )),
        resume,
    );

    let largeur = usize::from(liste.width);
    let largeur_nom = largeur
        .saturating_sub(3 + LARGEUR_TAILLE + 2 + LARGEUR_RISQUE + 2 + LARGEUR_ACTION)
        .max(10);
    let [element, taille, risque, action] = t.colonnes_panier();
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "   {}{taille:>LARGEUR_TAILLE$}  {risque:<LARGEUR_RISQUE$}  {action:<LARGEUR_ACTION$}",
                ajuster(element, largeur_nom),
            ),
            Style::new().dim(),
        )),
        entete,
    );

    if panier.is_empty() {
        // Tous les onglets à cases savent remplir le panier (AUDIT C-10).
        frame.render_widget(
            Paragraph::new(t.panier_vide_explication())
                .wrap(Wrap { trim: true })
                .style(Style::new().dim()),
            avec_marge(liste),
        );
    } else {
        let home = Environnement::actuel().map(|e| e.home);
        // Défilement simple : la sélection reste visible.
        let hauteur = usize::from(liste.height).max(1);
        let debut = app.selection_panier.saturating_sub(hauteur - 1);
        for (i, element) in panier
            .elements()
            .iter()
            .enumerate()
            .skip(debut)
            .take(hauteur)
        {
            let y = liste.y + u16::try_from(i - debut).unwrap_or(u16::MAX);
            let rect = Rect::new(liste.x, y, liste.width, 1);
            let mut spans = ligne_element(element, largeur_nom, home.as_deref(), app);
            let cible = Cible::LignePanier(i);
            let style = if i == app.selection_panier {
                app.palette.selection()
            } else if app.survol == Some(cible) {
                Style::new().fg(app.palette.accent())
            } else {
                Style::new()
            };
            // « ⚠ » : son avertissement s'affiche sous la liste quand il est
            // sélectionné.
            spans.insert(
                0,
                Span::raw(if element.avertissement.is_some() {
                    " ⚠ "
                } else {
                    "   "
                }),
            );
            frame.render_widget(Line::from(spans).style(style), rect);
            zones.ajouter(rect, cible);
        }
    }

    frame.render_widget(avertissement_texte, avec_marge(avertissement));

    let bouton = |libelle: &str, action: Action| bouton(app, libelle, action, false);
    let espace = || (Span::raw("  "), None);
    let aide = |texte: &str| (Span::styled(texte.to_string(), Style::new().dim()), None);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(t.bouton_corbeille(B::Retirer), Action::RetirerDuPanier),
            espace(),
            bouton(t.bouton_corbeille(B::ViderLePanier), Action::ViderPanier),
            espace(),
            bouton(t.bouton_corbeille(B::Simuler), Action::Simuler),
            espace(),
            bouton(t.bouton_corbeille(B::Executer), Action::Executer),
            espace(),
            bouton(t.bouton(Bouton::Fermer), Action::FermerPanier),
            // Redite de la barre du bas : seulement si elle tient (63
            // colonnes de boutons, 49 d'aide).
            aide(if boutons.width >= 63 + 49 {
                t.aide_panier()
            } else {
                ""
            }),
        ],
        zones,
    );
}

/// Ce que donnerait l'exécution (E4-8), élément par élément : la corbeille
/// qui le recevrait, ou pourquoi il resterait en place.
fn dessiner_simulation(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    simulation: &crate::corbeille::execution::Simulation,
    zones: &mut Zones,
) {
    let home = Environnement::actuel().map(|e| e.home);
    let partiraient = simulation.partiraient().count();
    let bloques = simulation.nombre_bloques();
    let ok = Style::new().fg(app
        .palette
        .couleur_risque(crate::risque::Risque::Regenerable));
    let refus = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let t = textes::t();
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                t.simulation_resume(partiraient, &format::taille(simulation.taille()), bloques)
            ),
            Style::new().bold(),
        )),
        Line::from(Span::styled(
            format!(" {}", t.simulation_rien_touche()),
            Style::new().dim(),
        )),
    ];
    lignes.extend(lignes_partage(app));
    lignes.push(Line::default());
    for (element, resultat) in &simulation.issues {
        let chemin = format::nom_affichable(&abreger(&element.chemin, home.as_deref()));
        match resultat {
            Ok(prevue) => {
                let corbeille = format::nom_affichable(&abreger(&prevue.dossier, home.as_deref()));
                lignes.push(Line::from(vec![
                    Span::styled(" ✓ ", ok),
                    Span::raw(format!(
                        "{chemin} ({}) → {corbeille}{}",
                        format::taille(element.taille),
                        if prevue.a_creer { t.serait_creee() } else { "" }
                    )),
                ]));
                if let Some(commande) = &element.reinstaller {
                    lignes.push(ligne_recette(commande));
                }
            }
            Err(blocage) => lignes.push(Line::from(vec![
                Span::styled(" ✗ ", refus),
                Span::raw(format!(
                    "{chemin}{}{}",
                    t.deux_points(),
                    blocage.explication()
                )),
            ])),
        }
    }
    lignes.push(Line::default());
    lignes.push(Line::from(Span::styled(
        format!(" {}", t.simulation_fin()),
        Style::new().dim(),
    )));
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(
                app,
                t.bouton_corbeille(B::Executer),
                Action::Executer,
                false,
            ),
            (Span::raw("  "), None),
            bouton(
                app,
                t.bouton_corbeille(B::RetourAuPanier),
                Action::AnnulerConfirmation,
                true,
            ),
        ],
        zones,
    );
}

/// `   ↻ cd … && npm ci` : la commande qui recrée un dossier (E5-12).
pub(super) fn ligne_recette(commande: &str) -> Line<'static> {
    Line::from(Span::styled(format!("   ↻ {commande}"), Style::new().dim()))
}

/// « Mettre N éléments à la corbeille ? », avec Annuler choisi au départ.
fn dessiner_confirmation(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    confirmer_choisi: bool,
    zones: &mut Zones,
) {
    let panier = &app.panier;
    let t = textes::t();
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                t.confirmer_mise_a_la_corbeille(panier.len(), &format::taille(panier.total()))
            ),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(" {}", t.recuperables_depuis_la_corbeille())),
        Line::from(format!(" {}", t.libere_une_fois_videe())),
    ];
    lignes.extend(lignes_partage(app));
    lignes.extend(avertissements_presque(app));
    let a_verifier = panier.a_verifier();
    if a_verifier > 0 {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.dont_a_verifier(a_verifier)),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
        )));
    }
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(
                app,
                t.bouton(Bouton::Annuler),
                Action::AnnulerConfirmation,
                !confirmer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(
                app,
                t.bouton_corbeille(B::MettreALaCorbeille),
                Action::Confirmer,
                confirmer_choisi,
            ),
            (
                Span::styled(t.aide_confirmation(), Style::new().dim()),
                None,
            ),
        ],
        zones,
    );
}

/// AUDIT P-1 : ce que les instantanés ou d'autres copies pourraient garder,
/// précédé d'une ligne vide ; rien quand tout sera libéré (ext4…).
fn lignes_partage(app: &App) -> Vec<Line<'static>> {
    let t = textes::t();
    let attention = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let mut lignes = Vec::new();
    if app.partage_en_cours() {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.partage_en_cours()),
            Style::new().dim(),
        )));
    } else if let Some(bilan) = app.bilan_partage_panier() {
        if bilan.partages > 0 {
            lignes.push(Line::from(Span::styled(
                format!(
                    " {}",
                    t.partages_peut_etre_gardes(&format::taille(bilan.partages))
                ),
                attention,
            )));
        }
        if bilan.non_verifies > 0 {
            lignes.push(Line::from(Span::styled(
                format!(" {}", t.partage_non_verifie(bilan.non_verifies)),
                Style::new().dim(),
            )));
        }
    }
    if !lignes.is_empty() {
        lignes.insert(0, Line::default());
    }
    lignes
}

/// E7-9 : pour chaque dossier presque identique du panier (3 au plus), ce
/// qui n'existe pas dans l'autre version et serait donc perdu.
fn avertissements_presque(app: &App) -> Vec<Line<'static>> {
    let home = Environnement::actuel().map(|e| e.home);
    let attention = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let t = textes::t();
    let mut lignes = Vec::new();
    let presque: Vec<_> = app
        .panier
        .elements()
        .iter()
        .filter_map(|e| {
            let garde = e.doublon.as_ref()?;
            Some((e, garde, garde.presque.as_ref()?))
        })
        .collect();
    for (rang, (element, garde, verification)) in presque.iter().enumerate() {
        if rang == 0 {
            lignes.push(Line::default());
        }
        if rang == 3 {
            break;
        }
        let (n, octets) = verification.perdus();
        // Trois lignes courtes plutôt qu'une phrase coupée par le renvoi à
        // la ligne au milieu d'un chemin.
        for texte in [
            format!(
                " {}",
                t.perdus_en_retirant(&format::nombre(n as u64), n, &format::taille(octets))
            ),
            format!(
                "   {}",
                format::nom_affichable(&abreger(&element.chemin, home.as_deref()))
            ),
            format!(
                "   {}",
                t.absents_de_l_autre(&format::nom_affichable(&abreger(
                    &garde.chemin,
                    home.as_deref()
                )))
            ),
        ] {
            lignes.push(Line::from(Span::styled(texte, attention)));
        }
    }
    if presque.len() > 3 {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.autres_presque_identiques(presque.len() - 3)),
            attention,
        )));
    }
    lignes
}

/// Chaque élément : parti (✓) ou resté, avec la raison (✗).
fn dessiner_compte_rendu(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    compte_rendu: &CompteRendu,
    zones: &mut Zones,
) {
    let home = Environnement::actuel().map(|e| e.home);
    let reussis = compte_rendu.reussis().count();
    let bloques = compte_rendu.nombre_bloques();
    let t = textes::t();
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                t.compte_rendu_resume(
                    reussis,
                    &format::taille(compte_rendu.taille_deplacee()),
                    bloques
                )
            ),
            Style::new().bold(),
        )),
        Line::default(),
    ];
    let ok = Style::new().fg(app
        .palette
        .couleur_risque(crate::risque::Risque::Regenerable));
    let refus = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let mut recreables = 0;
    for issue in &compte_rendu.issues {
        let chemin = format::nom_affichable(&abreger(&issue.element.chemin, home.as_deref()));
        lignes.push(match &issue.resultat {
            Ok(_) => Line::from(vec![
                Span::styled(" ✓ ", ok),
                Span::raw(format!(
                    "{chemin} ({})",
                    format::taille(issue.element.taille)
                )),
            ]),
            Err(blocage) => Line::from(vec![
                Span::styled(" ✗ ", refus),
                Span::raw(format!(
                    "{chemin}{}{}",
                    t.deux_points(),
                    blocage.explication()
                )),
            ]),
        });
        if issue.resultat.is_ok()
            && let Some(commande) = &issue.element.reinstaller
        {
            recreables += 1;
            lignes.push(ligne_recette(commande));
        }
    }
    if let Some(erreur) = &compte_rendu.erreur_journal {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.journal_incomplet(erreur)),
            refus,
        )));
    }
    lignes.push(Line::default());
    if recreables > 0 {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.recette_note()),
            Style::new().dim(),
        )));
    }
    // Rien n'est parti : rien à rescanner (AUDIT L3-6).
    if reussis > 0 {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.rescannes_note()),
            Style::new().dim(),
        )));
    }

    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    let mut morceaux = vec![(Span::raw(" "), None)];
    if reussis > 0 {
        morceaux.push(bouton(
            app,
            t.bouton_corbeille(B::LibererMaintenant),
            Action::Liberer,
            false,
        ));
        morceaux.push((Span::raw("  "), None));
    }
    morceaux.push(bouton(
        app,
        t.bouton(Bouton::Fermer),
        Action::FermerCompteRendu,
        reussis == 0,
    ));
    ligne_cliquable(frame, boutons, morceaux, zones);
}

/// « Supprimer définitivement ce qu'on vient de mettre à la corbeille ? »
fn dessiner_confirmer_liberation(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    compte_rendu: &CompteRendu,
    confirmer_choisi: bool,
    zones: &mut Zones,
) {
    let nombre = compte_rendu.reussis().count();
    let t = textes::t();
    let lignes = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                t.confirmer_liberation(nombre, &format::taille(compte_rendu.taille_deplacee()))
            ),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(" {}", t.seulement_ce_que_vous_venez())),
        Line::from(Span::styled(
            format!(" {}", t.ils_ne_seront_plus_recuperables()),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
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
            bouton(
                app,
                t.bouton(Bouton::Annuler),
                Action::AnnulerLiberation,
                !confirmer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(
                app,
                t.bouton_corbeille(B::SupprimerDefinitivement),
                Action::ConfirmerLiberation,
                confirmer_choisi,
            ),
        ],
        zones,
    );
}

/// L'espace rendu, dit honnêtement (S-7).
fn dessiner_liberation(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    liberation: &Liberation,
    zones: &mut Zones,
) {
    let total = liberation.total();
    let attention = Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier));
    let t = textes::t();
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(" {}", t.espace_rendu(&format::taille(total.liberes))),
            Style::new().bold(),
        )),
        Line::default(),
    ];
    if total.partages > 0 {
        lignes.push(Line::from(format!(
            " {}",
            t.non_liberes_liens(&format::taille(total.partages))
        )));
    }
    if total.instantanes_possibles {
        lignes.push(Line::from(format!(" {}", t.instantanes_note())));
    }
    let home = Environnement::actuel().map(|e| e.home);
    let recettes: Vec<&String> = liberation
        .issues
        .iter()
        .filter(|(_, r)| r.is_ok())
        .filter_map(|(e, _)| e.reinstaller.as_ref())
        .collect();
    if !recettes.is_empty() {
        lignes.push(Line::from(format!(" {}", t.pour_recreer())));
        lignes.extend(recettes.into_iter().map(|c| ligne_recette(c)));
        lignes.push(Line::default());
    }
    for (element, resultat) in &liberation.issues {
        if let Err(raison) = resultat {
            let chemin = format::nom_affichable(&abreger(&element.chemin, home.as_deref()));
            lignes.push(Line::from(vec![
                Span::styled(" ✗ ", attention),
                Span::raw(t.reste_dans_la_corbeille(&chemin, raison)),
            ]));
        }
    }
    if let Some(erreur) = &liberation.erreur_journal {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.journal_incomplet(erreur)),
            attention,
        )));
    }
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(
                app,
                t.bouton(Bouton::Fermer),
                Action::FermerCompteRendu,
                true,
            ),
        ],
        zones,
    );
}

/// Le dernier message en entier (AUDIT L3-3), replié à la largeur de la
/// fenêtre ; s'il ne tient pas, il défile.
fn dessiner_message(frame: &mut Frame, interieur: Rect, app: &App, texte: &str, zones: &mut Zones) {
    let [corps, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    let lignes = vec![Line::from(format!(" {texte}"))];
    super::defilement::texte(frame, corps, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(
                app,
                textes::t().bouton(Bouton::Fermer),
                Action::FermerMessage,
                true,
            ),
        ],
        zones,
    );
}

/// Une ligne du panier : chemin, taille, risque, action.
fn ligne_element(
    element: &Element,
    largeur_nom: usize,
    home: Option<&Path>,
    app: &App,
) -> Vec<Span<'static>> {
    let chemin = abreger(&element.chemin, home);
    let risque = match element.risque {
        Some(r) => app.palette.span_risque(r),
        None => Span::raw(""),
    };
    let largeur_risque = risque.width();
    vec![
        Span::raw(colonne::chemin(&chemin, largeur_nom, app.decalage)),
        Span::raw(format!(
            "{:>LARGEUR_TAILLE$}  ",
            format::taille(element.taille)
        )),
        risque,
        Span::raw(" ".repeat(LARGEUR_RISQUE.saturating_sub(largeur_risque) + 2)),
        Span::styled(textes::t().action_corbeille(), Style::new().dim()),
    ]
}

/// Le nom de l'élément sélectionné dans le panier, pour son avertissement.
fn nom_court(app: &App) -> String {
    app.panier
        .elements()
        .get(app.selection_panier)
        .and_then(|e| e.chemin.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// Déplacé dans `format`, utile aussi hors de l'interface ; `pub use`
// le garde accessible ici sous son ancien nom.
pub use crate::format::abreger;

/// Un rectangle centré de taille fixe (réduite si l'écran est trop petit).
/// La zone sans sa première et sa dernière colonne : un texte replié y garde
/// une marge à gauche sur toutes ses lignes (AUDIT C-6).
pub(super) fn avec_marge(zone: Rect) -> Rect {
    Rect {
        x: zone.x + 1,
        width: zone.width.saturating_sub(2),
        ..zone
    }
}

pub(super) fn centrer_fixe(ecran: Rect, largeur: u16, hauteur: u16) -> Rect {
    let largeur = largeur.min(ecran.width);
    let hauteur = hauteur.min(ecran.height);
    Rect::new(
        ecran.x + (ecran.width - largeur) / 2,
        ecran.y + (ecran.height - hauteur) / 2,
        largeur,
        hauteur,
    )
}

/// `pct` % de `valeur`. Le produit est calculé en `u32` : en `u16`, il
/// déborde dès 656 colonnes (grand écran, petite police ; AUDIT L2-2).
pub(super) fn pourcent(valeur: u16, pct: u16) -> u16 {
    let resultat = u32::from(valeur) * u32::from(pct) / 100;
    // Au plus `valeur` tant que `pct` ≤ 100 : la conversion ne perd rien.
    u16::try_from(resultat).unwrap_or(u16::MAX)
}

/// Un rectangle centré, en pourcentage de l'écran.
fn centrer(ecran: Rect, largeur_pct: u16, hauteur_pct: u16) -> Rect {
    let largeur = pourcent(ecran.width, largeur_pct);
    let hauteur = pourcent(ecran.height, hauteur_pct)
        .max(10)
        .min(ecran.height);
    Rect::new(
        ecran.x + (ecran.width - largeur) / 2,
        ecran.y + (ecran.height - hauteur) / 2,
        largeur,
        hauteur,
    )
}

/// « Remplacer le scan privilégié ? » (E1-11) : ce qu'on perdrait, le
/// moyen de le garder, et les deux boutons (« Annuler » choisi au départ).
fn dessiner_remplacer_privilegie(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    lancer_choisi: bool,
    zones: &mut Zones,
) {
    let t = textes::t();
    let quand = app
        .resume
        .as_ref()
        .map(|r| format::depuis(format::secondes_depuis(r.date_scan)))
        .unwrap_or_default();
    let lignes = vec![
        Line::from(Span::styled(
            format!(" {}", t.privilegie_question()),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(format!(" {}", t.privilegie_explication(&quand))),
        Line::default(),
        Line::from(Span::styled(
            format!(" {}", t.privilegie_conseil()),
            Style::new().dim(),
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
            bouton(
                app,
                t.bouton_scanner(),
                Action::RemplacerPrivilegie,
                lancer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(
                app,
                t.bouton(Bouton::Annuler),
                Action::AnnulerRemplacer,
                !lancer_choisi,
            ),
        ],
        zones,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_pourcentage_d_un_tres_grand_ecran_ne_deborde_pas() {
        // 700 × 100 dépasse 65 535, la limite d'un `u16`.
        assert_eq!(pourcent(700, 100), 700);
        assert_eq!(pourcent(1000, 90), 900);
        assert_eq!(pourcent(80, 45), 36);
    }

    #[test]
    fn le_dossier_personnel_est_abrege_en_tilde() {
        let home = Path::new("/home/ana");
        assert_eq!(
            abreger(Path::new("/home/ana/.cache/pip"), Some(home)),
            "~/.cache/pip"
        );
        assert_eq!(abreger(Path::new("/home/ana"), Some(home)), "~");
        assert_eq!(
            abreger(Path::new("/home/anabelle/x"), Some(home)),
            "/home/anabelle/x"
        );
        assert_eq!(abreger(Path::new("/opt/x"), None), "/opt/x");
    }

    #[test]
    fn la_fenetre_centree_tient_dans_l_ecran() {
        let ecran = Rect::new(0, 0, 100, 24);
        let f = centrer(ecran, 96, 80);
        assert!(f.right() <= ecran.right() && f.bottom() <= ecran.bottom());
        assert_eq!(f.width, 96);
    }
}

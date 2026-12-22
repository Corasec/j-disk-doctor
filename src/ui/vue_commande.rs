//! Fenêtres de la commande officielle : confirmation, puis bilan (E3-7).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::app::App;
use super::vue::ligne_cliquable;
use super::vue_panier::bouton;
use super::zones::{Action, Zones};
use crate::commande::{Bilan, Demande, Issue};
use crate::format;
use crate::risque::Risque;
use crate::textes::{self, Bouton};

/// « Lancer la commande officielle ? » : la commande exacte, ce qu'on perd,
/// et ce qui va se passer à l'écran.
pub fn dessiner_confirmation(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    demande: &Demande,
    confirmer_choisi: bool,
    zones: &mut Zones,
) {
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let t = textes::t();
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(" {}", t.lancer_la_commande_officielle(&demande.nom)),
            Style::new().bold(),
        )),
        Line::default(),
        Line::from(vec![
            Span::raw("   $ "),
            Span::styled(demande.texte(), Style::new().bold()),
        ]),
        Line::default(),
    ];
    if demande.taille_estimee > 0 {
        lignes.push(Line::from(format!(
            " {}",
            t.dossier_concerne(&format::taille(demande.taille_estimee))
        )));
    }
    if !demande.on_perd.is_empty() {
        lignes.push(Line::from(format!(" {}", t.on_perd(&demande.on_perd))));
    }
    lignes.push(Line::from(Span::styled(
        format!(" {}", t.definitif_sans_corbeille()),
        attention,
    )));
    lignes.push(Line::default());
    lignes.push(Line::from(format!(
        " {}",
        if demande.avec_sudo() {
            t.pause_sudo()
        } else {
            t.pause()
        }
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
                t.bouton(Bouton::Annuler),
                Action::AnnulerCommande,
                !confirmer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(
                app,
                t.bouton(Bouton::LancerLaCommande),
                Action::ConfirmerCommande,
                confirmer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(app, t.bouton(Bouton::Copier), Action::CopierCommande, false),
        ],
        zones,
    );
}

/// Ce qu'a donné la commande, et l'espace réellement gagné sur la partition.
pub fn dessiner_bilan(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    bilan: &Bilan,
    zones: &mut Zones,
) {
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let t = textes::t();
    let titre = match &bilan.issue {
        Issue::Reussie => Span::styled(format!(" {}", t.commande_terminee()), Style::new().bold()),
        _ => Span::styled(
            format!(" {}.", bilan.raison_echec().unwrap_or_default()),
            attention.bold(),
        ),
    };
    let mut lignes = vec![
        Line::from(titre),
        Line::default(),
        Line::from(vec![Span::raw("   $ "), Span::raw(bilan.demande.texte())]),
        Line::default(),
    ];
    match (bilan.avant, bilan.apres) {
        (Some(avant), Some(apres)) => {
            lignes.push(Line::from(Span::styled(
                format!(
                    " {}",
                    t.espace_gagne_partition(&format::taille(bilan.gagne().unwrap_or(0)))
                ),
                Style::new().bold(),
            )));
            lignes.push(Line::from(Span::styled(
                format!(
                    " {}",
                    t.espace_libre_avant_apres(&format::taille(avant), &format::taille(apres))
                ),
                Style::new().dim(),
            )));
        }
        _ => lignes.push(Line::from(format!(" {}", t.espace_non_mesurable()))),
    }
    lignes.push(Line::default());
    if bilan.issue == Issue::Reussie
        && let Some(commande) = &bilan.demande.reinstaller
    {
        lignes.push(Line::from(format!(" {}", t.pour_la_reinstaller())));
        lignes.push(super::vue_panier::ligne_recette(commande));
        lignes.push(Line::default());
    }
    lignes.push(Line::from(format!(" {}", t.tailles_du_dernier_scan())));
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
            (Span::raw("  "), None),
            bouton(app, t.bouton(Bouton::Rescanner), Action::LancerScan, false),
        ],
        zones,
    );
}

/// « Nettoyer Docker ? » : chaque commande exacte et ce qu'elle fait perdre.
/// Étape des volumes : chacun est nommé, avec l'avertissement (D-33).
#[allow(clippy::too_many_arguments)]
pub fn dessiner_confirmation_docker(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    lot: &[Demande],
    volumes: &[String],
    etape_volumes: bool,
    confirmer_choisi: bool,
    zones: &mut Zones,
) {
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let t = textes::t();
    let mut lignes = Vec::new();
    // Un moteur distant : la place se libère là-bas (AUDIT P-20).
    if let Some(hote) = app.docker.inventaire().and_then(|i| i.distant.as_ref()) {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.nettoyage_distant(hote)),
            attention.bold(),
        )));
        lignes.push(Line::default());
    }
    if etape_volumes {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.supprimer_volumes(volumes.len())),
            attention.bold(),
        )));
        lignes.push(Line::default());
        for v in volumes {
            lignes.push(Line::from(Span::styled(
                format!("   • {v}"),
                Style::new().bold(),
            )));
        }
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.volume_irrecuperable()),
            attention,
        )));
    } else {
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.lancer_ces_commandes()),
            Style::new().bold(),
        )));
        lignes.push(Line::default());
        for demande in lot {
            lignes.push(Line::from(vec![
                Span::raw("   $ "),
                Span::styled(demande.texte(), Style::new().bold()),
            ]));
            lignes.push(Line::from(Span::styled(
                format!("     {}", t.nom_on_perd(&demande.nom, &demande.on_perd)),
                Style::new().dim(),
            )));
        }
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            format!(
                " {}",
                t.liberes_estimation(&format::taille(
                    app.docker.gain_selection(format::maintenant())
                ))
            ),
            Style::new().bold(),
        )));
        lignes.push(Line::from(Span::styled(
            format!(" {}", t.definitif_sans_corbeille()),
            attention,
        )));
        lignes.push(Line::from(format!(" {}", t.moteur_refuse())));
        if !volumes.is_empty() {
            lignes.push(Line::from(format!(" {}", t.volumes_un_par_un())));
        }
    }
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    let libelle = if !etape_volumes && !volumes.is_empty() {
        t.bouton_continuer()
    } else {
        t.bouton_lancer_nettoyage()
    };
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(
                app,
                t.bouton(Bouton::Annuler),
                Action::AnnulerCommande,
                !confirmer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(app, libelle, Action::ConfirmerCommande, confirmer_choisi),
            (Span::raw("  "), None),
            bouton(app, t.bouton(Bouton::Copier), Action::CopierCommande, false),
        ],
        zones,
    );
}

/// Ce qu'a donné chaque commande du nettoyage, et l'espace gagné en tout.
pub fn dessiner_bilan_docker(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    bilans: &[Bilan],
    zones: &mut Zones,
) {
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let t = textes::t();
    let reussies = bilans.iter().filter(|b| b.issue == Issue::Reussie).count();
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(" {}", t.nettoyage_termine(reussies, bilans.len())),
            Style::new().bold(),
        )),
        Line::default(),
    ];
    for b in bilans {
        let (marque, style) = match b.issue {
            Issue::Reussie => ("✓", Style::new()),
            _ => ("✗", attention),
        };
        lignes.push(Line::from(Span::styled(
            format!("   {marque} $ {}", b.demande.texte()),
            style,
        )));
        if let Some(raison) = b.raison_echec() {
            lignes.push(Line::from(Span::styled(
                format!("     {raison}"),
                attention,
            )));
        } else {
            lignes.push(Line::default());
        }
    }
    let avant = bilans.first().and_then(|b| b.avant);
    let apres = bilans.last().and_then(|b| b.apres);
    lignes.push(Line::from(Span::styled(
        match (avant, apres) {
            (Some(a), Some(p)) => format!(
                " {}",
                t.espace_gagne_partition(&format::taille(p.saturating_sub(a)))
            ),
            _ => format!(" {}", t.espace_non_mesurable()),
        },
        Style::new().bold(),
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
                t.bouton(Bouton::Fermer),
                Action::FermerCompteRendu,
                true,
            ),
        ],
        zones,
    );
}

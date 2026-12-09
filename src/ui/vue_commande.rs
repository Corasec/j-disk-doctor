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
    let mut lignes = vec![
        Line::from(Span::styled(
            format!(" Lancer la commande officielle ? · {}", demande.nom),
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
            " Dossier concerné : {} au dernier scan.",
            format::taille(demande.taille_estimee)
        )));
    }
    if !demande.on_perd.is_empty() {
        lignes.push(Line::from(format!(" On perd : {}", demande.on_perd)));
    }
    lignes.push(Line::from(Span::styled(
        " C'est définitif : rien ne passe par la corbeille.",
        attention,
    )));
    lignes.push(Line::default());
    lignes.push(Line::from(if demande.avec_sudo() {
        " L'interface se met en pause pendant la commande. sudo vous demandera \
         votre mot de passe dans le terminal ; J Disk Doctor ne le voit pas."
    } else {
        " L'interface se met en pause pendant la commande, puis revient."
    }));
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Annuler", Action::AnnulerCommande, !confirmer_choisi),
            (Span::raw("  "), None),
            bouton(
                app,
                "Lancer la commande",
                Action::ConfirmerCommande,
                confirmer_choisi,
            ),
            (Span::raw("  "), None),
            bouton(app, "Copier", Action::CopierCommande, false),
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
    let titre = match &bilan.issue {
        Issue::Reussie => Span::styled(" Commande terminée.", Style::new().bold()),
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
                    " Espace gagné sur la partition : {}",
                    format::taille(bilan.gagne().unwrap_or(0))
                ),
                Style::new().bold(),
            )));
            lignes.push(Line::from(Span::styled(
                format!(
                    " Espace libre : {} avant, {} après. D'autres programmes peuvent \
                     aussi avoir écrit pendant ce temps.",
                    format::taille(avant),
                    format::taille(apres)
                ),
                Style::new().dim(),
            )));
        }
        _ => lignes.push(Line::from(
            " Espace gagné : non mesurable sur cette partition.",
        )),
    }
    lignes.push(Line::default());
    if bilan.issue == Issue::Reussie
        && let Some(commande) = &bilan.demande.reinstaller
    {
        lignes.push(Line::from(
            " Pour la réinstaller plus tard (C la copie ; gardée dans le Journal) :",
        ));
        lignes.push(super::vue_panier::ligne_recette(commande));
        lignes.push(Line::default());
    }
    lignes.push(Line::from(
        " Les tailles affichées datent du dernier scan : rescannez pour les mettre à jour.",
    ));
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Fermer", Action::FermerCompteRendu, true),
            (Span::raw("  "), None),
            bouton(app, "Rescanner", Action::LancerScan, false),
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
    let mut lignes = Vec::new();
    if etape_volumes {
        lignes.push(Line::from(Span::styled(
            format!(
                " Supprimer définitivement {} volume{} ?",
                volumes.len(),
                format::pluriel(volumes.len())
            ),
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
            " Un volume peut contenir les données d'une base. Rien ne permet de le récupérer.",
            attention,
        )));
    } else {
        lignes.push(Line::from(Span::styled(
            " Lancer ces commandes de nettoyage ?",
            Style::new().bold(),
        )));
        lignes.push(Line::default());
        for demande in lot {
            lignes.push(Line::from(vec![
                Span::raw("   $ "),
                Span::styled(demande.texte(), Style::new().bold()),
            ]));
            lignes.push(Line::from(Span::styled(
                format!("     {} · on perd : {}", demande.nom, demande.on_perd),
                Style::new().dim(),
            )));
        }
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            format!(
                " ≈ {} libérés (estimation).",
                format::taille(app.docker.gain_selection(format::maintenant()))
            ),
            Style::new().bold(),
        )));
        lignes.push(Line::from(Span::styled(
            " C'est définitif : rien ne passe par la corbeille.",
            attention,
        )));
        lignes.push(Line::from(
            " Le moteur refuse de lui-même de retirer ce qui sert encore.",
        ));
        if !volumes.is_empty() {
            lignes.push(Line::from(
                " Les volumes seront confirmés un par un à l'étape suivante.",
            ));
        }
    }
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    super::defilement::texte(frame, texte, lignes, app.defilement_fenetre);
    let libelle = if !etape_volumes && !volumes.is_empty() {
        "Continuer"
    } else {
        "Lancer le nettoyage"
    };
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Annuler", Action::AnnulerCommande, !confirmer_choisi),
            (Span::raw("  "), None),
            bouton(app, libelle, Action::ConfirmerCommande, confirmer_choisi),
            (Span::raw("  "), None),
            bouton(app, "Copier", Action::CopierCommande, false),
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
    let reussies = bilans.iter().filter(|b| b.issue == Issue::Reussie).count();
    let mut lignes = vec![
        Line::from(Span::styled(
            {
                let s = format::pluriel(reussies);
                format!(
                    " Nettoyage terminé : {reussies} commande{s} réussie{s} sur {}.",
                    bilans.len()
                )
            },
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
                " Espace gagné sur la partition : {}",
                format::taille(p.saturating_sub(a))
            ),
            _ => " Espace gagné : non mesurable sur cette partition.".to_string(),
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
            bouton(app, "Fermer", Action::FermerCompteRendu, true),
        ],
        zones,
    );
}

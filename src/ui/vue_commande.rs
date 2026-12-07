//! Fenêtres de la commande officielle : confirmation, puis bilan (E3-7).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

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
    frame.render_widget(Paragraph::new(lignes).wrap(Wrap { trim: false }), texte);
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
    lignes.push(Line::from(
        " Les tailles affichées datent du dernier scan : rescannez pour les mettre à jour.",
    ));
    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    frame.render_widget(Paragraph::new(lignes).wrap(Wrap { trim: false }), texte);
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

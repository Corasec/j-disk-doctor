//! La vue corbeille (E4-7) et sa confirmation, dessinées par-dessus l'écran.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use super::app::{App, VueCorbeille};
use super::colonne;
use super::vue::ligne_cliquable;
use super::vue_explorateur::ajuster;
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::format;
use crate::regles::Environnement;
use crate::risque::Risque;

const LARGEUR_DATE: usize = 16;
const LARGEUR_TAILLE: usize = 10;

/// Le contenu des corbeilles : élément, origine, date, taille.
pub fn dessiner(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    vue: &VueCorbeille,
    zones: &mut Zones,
) {
    let [resume, entete, liste, boutons] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(interieur);

    frame.render_widget(
        Line::from(Span::styled(
            format!(
                " {} élément{} · {}",
                vue.entrees.len(),
                if vue.entrees.len() > 1 { "s" } else { "" },
                format::taille(vue.taille())
            ),
            Style::new().bold(),
        )),
        resume,
    );
    let largeur = usize::from(liste.width);
    let largeur_nom = largeur
        .saturating_sub(2 + LARGEUR_DATE + 2 + LARGEUR_TAILLE)
        .max(10);
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "  {}{:<LARGEUR_DATE$}  {:>LARGEUR_TAILLE$}",
                ajuster("Élément (origine)", largeur_nom),
                "Date",
                "Taille"
            ),
            Style::new().dim(),
        )),
        entete,
    );

    if vue.entrees.is_empty() {
        frame.render_widget(
            Paragraph::new("  La corbeille est vide.").style(Style::new().dim()),
            liste,
        );
    } else {
        let home = Environnement::actuel().map(|e| e.home);
        let hauteur = usize::from(liste.height).max(1);
        let debut = vue.selection.saturating_sub(hauteur - 1);
        for (i, entree) in vue.entrees.iter().enumerate().skip(debut).take(hauteur) {
            let y = liste.y + u16::try_from(i - debut).unwrap_or(u16::MAX);
            let rect = Rect::new(liste.x, y, liste.width, 1);
            let cible = Cible::LigneCorbeille(i);
            // L'origine si on la connaît, sinon le nom dans la corbeille.
            let nom = match &entree.origine {
                Some(origine) => abreger(origine, home.as_deref()),
                None => format!("{} (origine inconnue)", entree.nom.to_string_lossy()),
            };
            let date = entree
                .date
                .as_deref()
                .map(|d| {
                    // Date ISO des .trashinfo (`2026-12-08T22:00:00`), écrite
                    // comme dans le Journal ; telle quelle si elle est inattendue.
                    chrono::NaiveDateTime::parse_from_str(d, "%Y-%m-%dT%H:%M:%S")
                        .map(|t| t.format(format::FORMAT_DATE_HEURE).to_string())
                        .unwrap_or_else(|_| d.chars().take(LARGEUR_DATE).collect())
                })
                .unwrap_or_default();
            let style = if i == vue.selection {
                app.palette.selection()
            } else if app.survol == Some(cible) {
                Style::new().fg(app.palette.accent())
            } else {
                Style::new()
            };
            let texte = format!(
                "  {}{date:<LARGEUR_DATE$}  {:>LARGEUR_TAILLE$}",
                colonne::chemin(&nom, largeur_nom, app.decalage),
                format::taille(entree.taille)
            );
            frame.render_widget(Line::from(texte).style(style), rect);
            zones.ajouter(rect, cible);
        }
    }

    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Restaurer", Action::RestaurerCorbeille, false),
            (Span::raw("  "), None),
            bouton(app, "Supprimer…", Action::SupprimerCorbeille, false),
            (Span::raw("  "), None),
            bouton(app, "Vider la corbeille…", Action::ViderCorbeille, false),
            (Span::raw("  "), None),
            bouton(app, "Fermer", Action::FermerCorbeille, false),
        ],
        zones,
    );
}

/// « Supprimer définitivement ? » : l'élément choisi, ou tout.
pub fn dessiner_confirmation(
    frame: &mut Frame,
    interieur: Rect,
    app: &App,
    vue: &VueCorbeille,
    tout: bool,
    confirmer_choisi: bool,
    zones: &mut Zones,
) {
    let attention = Style::new().fg(app.palette.couleur_risque(Risque::AVerifier));
    let mut lignes = Vec::new();
    if tout {
        lignes.push(Line::from(Span::styled(
            format!(
                " Vider la corbeille : {} élément{} ({}) ?",
                vue.entrees.len(),
                if vue.entrees.len() > 1 { "s" } else { "" },
                format::taille(vue.taille())
            ),
            Style::new().bold(),
        )));
        lignes.push(Line::default());
        lignes.push(Line::from(
            " Tout son contenu, y compris ce que d'autres programmes y ont mis.",
        ));
    } else if let Some(entree) = vue.entrees.get(vue.selection) {
        let home = Environnement::actuel().map(|e| e.home);
        let nom = match &entree.origine {
            Some(origine) => abreger(origine, home.as_deref()),
            None => entree.nom.to_string_lossy().into_owned(),
        };
        lignes.push(Line::from(Span::styled(
            format!(
                " Supprimer définitivement « {} » ({}) ?",
                format::nom_affichable(&nom),
                format::taille(entree.taille)
            ),
            Style::new().bold(),
        )));
        lignes.push(Line::default());
    }
    lignes.push(Line::from(Span::styled(
        " Ce ne sera plus récupérable.",
        attention,
    )));

    let [texte, boutons] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(interieur);
    frame.render_widget(Paragraph::new(lignes).wrap(Wrap { trim: false }), texte);
    let libelle = if tout {
        "Vider la corbeille"
    } else {
        "Supprimer définitivement"
    };
    ligne_cliquable(
        frame,
        boutons,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Annuler", Action::AnnulerCorbeille, !confirmer_choisi),
            (Span::raw("  "), None),
            bouton(app, libelle, Action::ConfirmerCorbeille, confirmer_choisi),
        ],
        zones,
    );
}

//! Dessin de l'onglet Gros fichiers (maquette 4) : filtres, liste, fiche.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};

use super::app::App;
use super::colonne;
use super::gros_fichiers::{GrosFichier, SEUILS_AGE, SEUILS_TAILLE};
use super::vue::ligne_cliquable;
use super::vue_explorateur::{
    NOM_MAX, ajuster, case_pour, date, etat_panier_pour, largeur_fiche, lignes_regle, span_case,
};
use super::vue_panier::abreger;
use super::zones::{Action, Cible, Zones};
use crate::format;
use crate::regles::Environnement;

const LARGEUR_TAILLE: usize = 10;
const LARGEUR_AGE: usize = 8;
const LARGEUR_TYPE: usize = 14;
/// Marge et case `[ ]`.
const LARGEUR_CASE: usize = 5;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    dessiner_liste(frame, liste, app, zones);
    if fiche.width > 0 {
        dessiner_fiche(frame, fiche, app);
    }
}

/// Largeurs des colonnes Fichier, Type et Dossier (0 : colonne masquée).
/// Sur un petit écran, le nom garde au moins `NOM_MIN` colonnes : Type
/// (redit dans la fiche) puis Dossier s'effacent d'abord. Sur un grand, le
/// nom s'arrête à `NOM_MAX`, pour garder la taille près de lui.
fn colonnes(largeur: usize) -> (usize, usize, usize) {
    const NOM_MIN: usize = 20;
    const DOSSIER_MIN: usize = 10;
    let mut reste = largeur.saturating_sub(LARGEUR_CASE + LARGEUR_TAILLE + 2 + LARGEUR_AGE);
    let largeur_type = if reste >= NOM_MIN + LARGEUR_TYPE + DOSSIER_MIN {
        reste -= LARGEUR_TYPE;
        LARGEUR_TYPE
    } else {
        0
    };
    let nom = (reste * 55 / 100).max(NOM_MIN.min(reste)).min(NOM_MAX);
    let dossier = reste - nom;
    if dossier < DOSSIER_MIN {
        return (reste.min(NOM_MAX), largeur_type, 0);
    }
    (nom, largeur_type, dossier)
}

fn dessiner_liste(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let g = &app.gros;
    // Seuls les plus gros fichiers de l'index sont lus : on le dit.
    let titre = if g.nombre_lus() >= super::gros_fichiers::LIMITE {
        format!(
            " Gros fichiers · {} parmi les {} plus gros · {} ",
            format::nombre(g.visibles.len() as u64),
            format::nombre(super::gros_fichiers::LIMITE as u64),
            format::taille(g.total_visible())
        )
    } else {
        format!(
            " Gros fichiers · {} · {} ",
            format::nombre(g.visibles.len() as u64),
            format::taille(g.total_visible())
        )
    };
    let cadre = Block::bordered().title(titre);
    let interieur = cadre.inner(zone);
    frame.render_widget(cadre, zone);
    let [filtres, entete, corps] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(interieur);

    dessiner_filtres(frame, filtres, app, zones);

    let (largeur_nom, largeur_type, largeur_dossier) = colonnes(usize::from(corps.width));
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                "{:LARGEUR_CASE$}{}{:>LARGEUR_TAILLE$}  {:<LARGEUR_AGE$}{}{}",
                "",
                ajuster("Fichier", largeur_nom),
                "Taille",
                "Âge",
                ajuster("Type", largeur_type),
                ajuster("Dossier", largeur_dossier)
            ),
            Style::new().dim(),
        )),
        entete,
    );

    let g = &mut app.gros;
    if let Some(erreur) = &g.erreur {
        frame.render_widget(Paragraph::new(erreur.clone()), corps);
        return;
    }
    if g.visibles.is_empty() {
        frame.render_widget(
            Paragraph::new(" Aucun fichier ne passe ces filtres.").style(Style::new().dim()),
            corps,
        );
        return;
    }
    g.curseur.hauteur = usize::from(corps.height);
    g.curseur.assurer_visible(g.visibles.len());

    let home = Environnement::actuel().map(|e| e.home);
    let maintenant = format::maintenant();
    let g = &app.gros;
    for (rang, i) in (g.curseur.defilement..g.visibles.len())
        .take(usize::from(corps.height))
        .enumerate()
    {
        let Some(gros) = g.ligne(i) else { break };
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let case = case_pour(&gros.candidat(), &app.regles, &app.panier);
        let dossier = gros
            .chemin
            .parent()
            .map(|p| abreger(p, home.as_deref()))
            .unwrap_or_default();
        let spans = vec![
            Span::raw(" "),
            span_case(case, app.palette),
            Span::raw(" "),
            Span::raw(colonne::nom(
                &gros.fichier.nom.to_string_lossy(),
                largeur_nom,
                app.decalage,
            )),
            Span::raw(format!(
                "{:>LARGEUR_TAILLE$}  {:<LARGEUR_AGE$}",
                format::taille(gros.fichier.taille_disque),
                format::age_court(gros.fichier.modifie, maintenant)
            )),
            Span::styled(
                ajuster(gros.type_fichier.libelle(), largeur_type),
                Style::new().dim(),
            ),
            Span::styled(
                colonne::chemin(&dossier, largeur_dossier, app.decalage),
                Style::new().dim(),
            ),
        ];
        let cible = Cible::Ligne(i);
        let style = if i == g.curseur.selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(spans).style(style), rect);
        zones.ajouter(rect, cible);
        zones.ajouter(Rect::new(rect.x + 1, y, 3, 1), Cible::Case(i));
    }
}

/// Les filtres : chaque valeur entre crochets est un bouton (un clic passe à la suivante).
fn dessiner_filtres(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let g = &app.gros;
    let filtre = |libelle: &str, valeur: &str, action: Action| {
        let cible = Cible::Action(action);
        let style = if app.survol == Some(cible) {
            app.palette.survol()
        } else {
            app.palette.touche()
        };
        vec![
            (Span::raw(format!(" {libelle} ")), None),
            (Span::styled(format!("[{valeur}]"), style), Some(cible)),
        ]
    };
    let type_choisi = g.type_choisi.map_or("Tous", |t| t.libelle());
    let valeurs = [
        (type_choisi, Action::FiltreType),
        (SEUILS_TAILLE[g.seuil_taille].1, Action::FiltreTaille),
        (SEUILS_AGE[g.seuil_age].1, Action::FiltreAge),
        (g.tri.libelle(), Action::TriGros),
    ];
    // Les libellés, du plus clair au plus court : sur un petit écran, la
    // ligne tient quand même (les valeurs restent cliquables).
    let libelles: [[&str; 4]; 3] = [
        ["Type", "Taille ≥", "Âge ≥", "Tri"],
        ["Type", "≥", "Âge", "Tri"],
        ["", "", "", ""],
    ];
    let construire = |noms: &[&str; 4]| {
        let mut morceaux = Vec::new();
        for (nom, (valeur, action)) in noms.iter().zip(valeurs) {
            let mut m = filtre(nom, valeur, action);
            if nom.is_empty() {
                m[0].0 = Span::raw(" ");
            }
            morceaux.extend(m);
        }
        morceaux
    };
    let place = usize::from(zone.width);
    let morceaux = libelles
        .iter()
        .map(construire)
        .find(|m| m.iter().map(|(s, _)| s.width()).sum::<usize>() <= place)
        .unwrap_or_else(|| construire(&libelles[2]));
    ligne_cliquable(frame, zone, morceaux, zones);
}

fn dessiner_fiche(frame: &mut Frame, zone: Rect, app: &App) {
    let cadre = Block::bordered()
        .title(" Fiche ")
        .padding(Padding::horizontal(1));
    let lignes = match app.gros.selection() {
        Some(gros) => lignes_fiche(gros, app),
        None => Vec::new(),
    };
    frame.render_widget(
        Paragraph::new(lignes)
            .block(cadre)
            .wrap(Wrap { trim: false }),
        zone,
    );
}

fn lignes_fiche(gros: &GrosFichier, app: &App) -> Vec<Line<'static>> {
    let f = &gros.fichier;
    let home = Environnement::actuel().map(|e| e.home);
    let mut lignes = vec![
        Line::from(Span::styled(
            format::nom_affichable(&f.nom.to_string_lossy()),
            Style::new().bold(),
        )),
        Line::from(format!(
            "{} · {}",
            format::taille(f.taille_disque),
            gros.type_fichier.libelle()
        )),
        Line::default(),
        Line::from(gros.type_fichier.explication()),
        Line::default(),
        Line::from(format!(
            "Dans {}",
            format::nom_affichable(
                &gros
                    .chemin
                    .parent()
                    .map(|p| abreger(p, home.as_deref()))
                    .unwrap_or_default()
            )
        )),
        Line::from(format!("Modifié {}", date(f.modifie))),
        // E1-10 : ce que vaut la date d'ouverture sur cette partition.
        Line::from(format!(
            "Ouvert {}",
            app.atime.pour(&gros.chemin).texte(&date(f.accede))
        )),
    ];
    if f.liens > 1 {
        lignes.push(Line::default());
        lignes.push(Line::from(Span::styled(
            format!(
                "⚠ Ce fichier a {} noms sur le disque : le supprimer ici ne libère rien tant que les autres existent.",
                f.liens
            ),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
        )));
    }
    if let Some(c) = app.regles.pour(&gros.chemin) {
        lignes.push(Line::default());
        lignes.extend(lignes_regle(c, app.explorateur.detaille, app.palette));
    }
    lignes.push(Line::default());
    lignes.push(etat_panier_pour(
        &gros.candidat(),
        &app.regles,
        &app.panier,
        app.palette,
    ));
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_80_colonnes_le_nom_passe_avant_le_type_et_le_dossier() {
        // Une liste de 48 colonnes (terminal de 80, fiche comprise).
        let (nom, type_, dossier) = colonnes(48);
        assert!(nom >= 20, "{nom}");
        assert_eq!((type_, dossier), (0, 0));
    }

    #[test]
    fn sur_un_grand_ecran_le_nom_est_borne() {
        let (nom, type_, dossier) = colonnes(300);
        assert_eq!(nom, NOM_MAX);
        assert_eq!(type_, LARGEUR_TYPE);
        assert!(dossier > 30, "{dossier}");
    }
}

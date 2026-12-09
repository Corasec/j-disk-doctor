//! Affichage de la répartition de l'espace par catégorie (E2-7, D-50) :
//! quelques lignes dans la fiche de l'Explorateur, et la liste complète dans
//! une fenêtre par-dessus l'écran (touche `g`, depuis l'Explorateur ou la
//! Treemap).

use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::app::App;
use super::theme::Palette;
use super::vue::ligne_cliquable;
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Zones};
use crate::format;
use crate::regles::Environnement;
use crate::repartition::{Categorie, Repartition, Usage};
use crate::risque::Risque;

/// Largeur réservée à la taille (`1 023,9 Go`).
const LARGEUR_TAILLE: usize = 10;

/// La couleur d'une catégorie : celle du risque pour un usage (un cache se
/// regénère, des données d'applis sont à vérifier), l'accent pour un type.
fn couleur(categorie: Categorie, palette: Palette) -> Color {
    match categorie {
        Categorie::Usage(Usage::Caches | Usage::DevRegenerable | Usage::Corbeille) => {
            palette.couleur_risque(Risque::Regenerable)
        }
        Categorie::Usage(Usage::OutilsDev | Usage::DonneesApplis) => {
            palette.couleur_risque(Risque::AVerifier)
        }
        Categorie::Type(_) => palette.accent(),
    }
}

/// Une barre de `largeur` colonnes au plus, proportionnelle à la part de
/// `taille` dans `total`, au huitième de colonne près.
pub fn barre(taille: u64, total: u64, largeur: usize) -> String {
    const HUITIEMES: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    if total == 0 || largeur == 0 {
        return String::new();
    }
    let huitiemes = (u128::from(taille) * (largeur as u128) * 8 / u128::from(total)) as usize;
    let huitiemes = huitiemes.min(largeur * 8);
    let mut texte = "█".repeat(huitiemes / 8);
    texte.push_str(HUITIEMES[huitiemes % 8]);
    // Une part non nulle se voit toujours.
    if texte.is_empty() && taille > 0 {
        texte.push('▏');
    }
    texte
}

/// Complète `texte` par des espaces jusqu'à `largeur` colonnes.
fn caler(texte: &str, largeur: usize) -> String {
    let manque = largeur.saturating_sub(texte.width());
    format!("{texte}{}", " ".repeat(manque))
}

/// Les lignes de la fiche : les `nombre` plus grosses parts, puis le reste
/// en une ligne. `largeur` : colonnes disponibles.
pub fn lignes_fiche(
    r: &Repartition,
    largeur: usize,
    nombre: usize,
    palette: Palette,
) -> Vec<Line<'static>> {
    if nombre == 0 {
        // Pas la place : le titre seul rappelle la touche.
        return vec![Line::from(vec![
            Span::styled("Répartition", Style::new().bold()),
            Span::styled(" : touche g", Style::new().dim()),
        ])];
    }
    let mut lignes = vec![Line::from(vec![
        Span::styled("Répartition", Style::new().bold()),
        Span::styled(" (g) :", Style::new().dim()),
    ])];
    if let Some(usage) = r.dans {
        lignes.push(Line::from(Span::styled(
            format!("{} ; par type :", usage.libelle()),
            Style::new().dim(),
        )));
    }
    // Les libellés longs dès qu'il y a la place.
    let longs = largeur >= 36;
    let libelle = |c: Categorie| if longs { c.libelle() } else { c.court() };
    let colonne = r
        .parts
        .iter()
        .take(nombre)
        .map(|p| libelle(p.categorie).width())
        .max()
        .unwrap_or(0);
    let place_barre = largeur.saturating_sub(colonne + 2 + LARGEUR_TAILLE);
    let place_barre = if place_barre >= 3 { place_barre } else { 0 };
    for part in r.parts.iter().take(nombre) {
        let mut spans = vec![Span::raw(caler(libelle(part.categorie), colonne + 1))];
        if place_barre > 0 {
            let b = barre(part.taille, r.total, place_barre);
            spans.push(Span::styled(
                caler(&b, place_barre),
                Style::new().fg(couleur(part.categorie, palette)),
            ));
        }
        spans.push(Span::raw(format!(
            " {:>w$}",
            format::taille(part.taille),
            w = LARGEUR_TAILLE
        )));
        lignes.push(Line::from(spans));
    }
    let reste = &r.parts[nombre.min(r.parts.len())..];
    if !reste.is_empty() {
        lignes.push(Line::from(Span::styled(
            format!(
                "+ {} autre{} : {}",
                reste.len(),
                format::pluriel(reste.len()),
                format::taille(reste.iter().map(|p| p.taille).sum())
            ),
            Style::new().dim(),
        )));
    }
    lignes
}

/// Toutes les lignes de la fenêtre, avant découpe selon le défilement.
pub fn lignes_fenetre(r: &Repartition, largeur: usize, palette: Palette) -> Vec<Line<'static>> {
    let colonne = r
        .parts
        .iter()
        .map(|p| p.categorie.libelle().width())
        .max()
        .unwrap_or(0);
    // Libellé, barre, taille, pourcentage (« 100 % »), précision.
    let place_barre = largeur
        .saturating_sub(colonne + 2 + LARGEUR_TAILLE + 7 + 2)
        .min(40);
    let mut lignes: Vec<Line<'static>> = Vec::new();
    for part in &r.parts {
        let pourcent = if r.total > 0 {
            format!(
                "{} %",
                format::nombre((part.taille as f64 * 100.0 / r.total as f64).round() as u64)
            )
        } else {
            "—".to_string()
        };
        let mut spans = vec![Span::raw(format!(
            " {}",
            caler(part.categorie.libelle(), colonne + 1)
        ))];
        if place_barre >= 3 {
            spans.push(Span::styled(
                caler(&barre(part.taille, r.total, place_barre), place_barre),
                Style::new().fg(couleur(part.categorie, palette)),
            ));
        }
        spans.push(Span::raw(format!(
            " {:>w$} {:>6}",
            format::taille(part.taille),
            pourcent,
            w = LARGEUR_TAILLE
        )));
        if let Categorie::Usage(usage) = part.categorie {
            spans.push(Span::styled(
                format!(
                    "  {} dossier{} · {}",
                    format::nombre(part.dossiers as u64),
                    format::pluriel(part.dossiers),
                    usage.onglet()
                ),
                Style::new().dim(),
            ));
        }
        lignes.push(Line::from(spans));
    }
    lignes.push(Line::default());
    let explication = if r.dans.is_some() {
        "Ce dossier est reconnu en entier : son contenu est réparti par type de fichier (d'après l'extension)."
    } else {
        "Ce que jdd reconnaît par son usage (caches, Dev, corbeille, données d'applis) d'abord ; le reste par type de fichier (d'après l'extension). La place des dossiers eux-mêmes compte dans « Autres »."
    };
    lignes.extend(
        couper(explication, largeur.saturating_sub(2))
            .into_iter()
            .map(|l| Line::from(Span::styled(format!(" {l}"), Style::new().dim()))),
    );
    lignes
}

/// Coupe un texte entre les mots, en lignes de `largeur` colonnes au plus.
fn couper(texte: &str, largeur: usize) -> Vec<String> {
    let largeur = largeur.max(10);
    let mut lignes = Vec::new();
    let mut ligne = String::new();
    for mot in texte.split_whitespace() {
        if !ligne.is_empty() && ligne.width() + 1 + mot.width() > largeur {
            lignes.push(std::mem::take(&mut ligne));
        }
        if !ligne.is_empty() {
            ligne.push(' ');
        }
        ligne.push_str(mot);
    }
    if !ligne.is_empty() {
        lignes.push(ligne);
    }
    lignes
}

/// Le contenu de la fenêtre : le dossier, ses parts, défilables.
pub fn dessiner_fenetre(
    frame: &mut Frame,
    zone: Rect,
    app: &App,
    chemin: &Path,
    r: &Repartition,
    zones: &mut Zones,
) {
    let home = Environnement::actuel().map(|e| e.home);
    let [entete, corps, bas] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(zone);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(
                    " {}",
                    format::nom_affichable(&abreger(chemin, home.as_deref()))
                ),
                Style::new().bold(),
            ),
            Span::raw(format!(" · {}", format::taille(r.total))),
        ])),
        entete,
    );
    let lignes = lignes_fenetre(r, usize::from(corps.width), app.palette);
    let hauteur = usize::from(corps.height);
    super::defilement::noter(lignes.len(), hauteur);
    let debut = super::defilement::debut(app.defilement_fenetre, lignes.len(), hauteur);
    let visibles: Vec<Line> = lignes.into_iter().skip(debut).take(hauteur).collect();
    frame.render_widget(Paragraph::new(visibles), corps);
    ligne_cliquable(
        frame,
        bas,
        vec![
            (Span::raw(" "), None),
            bouton(app, "Fermer", Action::FermerRepartition, true),
            (
                Span::styled("  ↑↓ molette · Échap fermer", Style::new().dim()),
                None,
            ),
        ],
        zones,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_barre_est_proportionnelle_au_huitieme_pres() {
        assert_eq!(barre(50, 100, 10), "█████");
        assert_eq!(barre(100, 100, 4), "████");
        assert_eq!(barre(1, 16, 1), "▏", "moins d'un huitième : un trait fin");
        assert_eq!(barre(1, 1_000_000, 10), "▏", "une part non nulle se voit");
        assert_eq!(barre(0, 100, 10), "");
        assert_eq!(barre(3, 16, 2), "▍");
        assert_eq!(barre(10, 0, 10), "");
    }

    #[test]
    fn les_lignes_de_la_fiche_tiennent_dans_la_largeur() {
        use crate::repartition::Part;
        use crate::types::TypeFichier;
        let r = Repartition {
            total: 3_000_000_000,
            parts: vec![
                Part {
                    categorie: Categorie::Type(TypeFichier::Video),
                    taille: 2_000_000_000,
                    dossiers: 0,
                },
                Part {
                    categorie: Categorie::Usage(Usage::DonneesApplis),
                    taille: 900_000_000,
                    dossiers: 2,
                },
                Part {
                    categorie: Categorie::Type(TypeFichier::BaseDeDonnees),
                    taille: 100_000_000,
                    dossiers: 0,
                },
            ],
            dans: None,
        };
        for largeur in [26, 40, 60] {
            let lignes = lignes_fiche(&r, largeur, 2, Palette::COULEURS_256);
            for l in &lignes {
                assert!(l.width() <= largeur, "{largeur} : {l:?}");
            }
            // Titre, deux parts, puis « + 1 autre ».
            assert_eq!(lignes.len(), 4);
            assert!(lignes[3].to_string().starts_with("+ 1 autre :"));
        }
        let etroite = lignes_fiche(&r, 26, 3, Palette::COULEURS_256);
        assert!(etroite[2].to_string().starts_with("Applis"));
        let large = lignes_fiche(&r, 40, 3, Palette::COULEURS_256);
        assert!(large[2].to_string().starts_with("Données d'applis"));
    }
}

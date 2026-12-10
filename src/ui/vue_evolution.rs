//! Le sous-onglet Évolution du Journal (E1-8, D-48) : l'espace occupé dans
//! le temps (graphique), la liste des scans, et une fiche qui compare le
//! scan choisi au précédent.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Block, Chart, Dataset, GraphType, Padding, Paragraph, Wrap};

use super::app::App;
use super::vue_explorateur::ajuster;
use super::vue_panier::abreger;
use super::zones::{Cible, Zones};
use crate::format;
use crate::historique::{Ecart, ScanPasse};
use crate::regles::Environnement;

const LARGEUR_DATE: usize = 16;
const LARGEUR_TAILLE: usize = 10;
const LARGEUR_SCAN: usize = 11;

/// Dessine le sous-onglet. `titres` : la ligne des sous-onglets, dessinée
/// par l'appelant ; `corps` : le reste du cadre du Journal ; `fiche` : la
/// colonne de droite (largeur nulle sur un écran trop étroit).
pub fn dessiner(frame: &mut Frame, corps: Rect, fiche: Rect, app: &mut App, zones: &mut Zones) {
    if let Some(erreur) = &app.evolution.erreur {
        frame.render_widget(
            Paragraph::new(format!("Historique illisible : {erreur}"))
                .block(Block::new().padding(Padding::horizontal(1)))
                .wrap(Wrap { trim: true }),
            corps,
        );
        return;
    }
    let nombre = app.evolution.lignes().len();
    if nombre == 0 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Aucun scan complet noté pour l'instant : lancez un scan (r).",
                Style::new().dim(),
            )),
            corps,
        );
        return;
    }

    // Le graphique prend un peu moins de la moitié, la liste garde au moins
    // trois lignes.
    let hauteur_graphique = (super::vue_panier::pourcent(corps.height, 45))
        .max(5)
        .min(corps.height.saturating_sub(4));
    let [graphique, entete, liste] = Layout::vertical([
        Constraint::Length(hauteur_graphique),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .areas(corps);
    dessiner_graphique(frame, graphique, app);
    dessiner_liste(frame, entete, liste, app, zones);
    if fiche.width > 0 {
        dessiner_fiche(frame, fiche, app);
    }
}

/// La courbe de l'espace occupé, du plus ancien scan au plus récent.
fn dessiner_graphique(frame: &mut Frame, zone: Rect, app: &App) {
    let evolution = &app.evolution;
    let Some(point) = evolution.point() else {
        return;
    };
    let plusieurs = evolution.points().len() > 1;
    let titre = format!(
        " Espace occupé · {}{} ",
        format::nom_affichable(&point.display().to_string()),
        if plusieurs {
            "  (←→ partition)"
        } else {
            ""
        }
    );
    let lignes = evolution.lignes();
    if lignes.len() < 2 {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(titre.bold()),
                Line::default(),
                Line::from(Span::styled(
                    " L'évolution apparaîtra après le prochain scan complet.",
                    Style::new().dim(),
                )),
            ]),
            zone,
        );
        return;
    }
    let valeur = |s: &ScanPasse| s.partition(&point).map_or(0, |p| p.valeur());
    // Du plus ancien au plus récent : l'axe du temps va de gauche à droite.
    let points: Vec<(f64, f64)> = lignes
        .iter()
        .rev()
        .map(|s| (s.date as f64, valeur(s) as f64))
        .collect();
    let choisi: Vec<(f64, f64)> = evolution
        .choisi_et_precedent()
        .0
        .map(|s| vec![(s.date as f64, valeur(s) as f64)])
        .unwrap_or_default();
    let (debut, fin) = (points[0].0, points[points.len() - 1].0);
    let (bas, haut) = points
        .iter()
        .fold((f64::MAX, f64::MIN), |(b, h), &(_, y)| (b.min(y), h.max(y)));
    // Un peu de marge, et jamais une hauteur nulle (valeurs toutes égales).
    let marge = ((haut - bas) * 0.1).max(haut * 0.01).max(1.0);
    let (bas, haut) = ((bas - marge).max(0.0), haut + marge);
    // Des scans tous du même jour ou presque : l'heure départage les bornes.
    let format_axe = if fin - debut < 2.0 * 86_400.0 {
        "%d/%m %H:%M"
    } else {
        "%d/%m/%y"
    };
    let date = |secondes: f64| {
        chrono::DateTime::from_timestamp(secondes as i64, 0)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format(format_axe)
                    .to_string()
            })
            .unwrap_or_default()
    };
    let accent = app.palette.accent();
    let chart = Chart::new(vec![
        Dataset::default()
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .data(&points),
        Dataset::default()
            .marker(Marker::Dot)
            .graph_type(GraphType::Scatter)
            .style(Style::new().fg(accent).bold())
            .data(&choisi),
    ])
    // Une colonne de marge : les tailles de l'axe ne touchent plus le cadre
    // (AUDIT C-6).
    .block(
        Block::new()
            .title(titre.bold())
            .padding(ratatui::widgets::Padding::left(1)),
    )
    .x_axis(
        Axis::default()
            .bounds([debut, fin.max(debut + 1.0)])
            .labels([date(debut), date(fin)]),
    )
    .y_axis(
        Axis::default()
            .bounds([bas, haut])
            .labels([format::taille(bas as u64), format::taille(haut as u64)]),
    );
    frame.render_widget(chart, zone);
}

/// La liste des scans de la partition affichée, avec l'écart au précédent.
fn dessiner_liste(frame: &mut Frame, entete: Rect, corps: Rect, app: &mut App, zones: &mut Zones) {
    let Some(point) = app.evolution.point() else {
        return;
    };
    let largeur = usize::from(corps.width);
    let base = 1 + LARGEUR_DATE + 2 * (2 + LARGEUR_TAILLE);
    let avec_scan = largeur >= base + 2 + LARGEUR_SCAN;
    let avec_indexe = largeur >= base + 2 + LARGEUR_SCAN + 2 + LARGEUR_TAILLE;
    let mut titre = format!(
        " {:<LARGEUR_DATE$}  {:>LARGEUR_TAILLE$}  {:>LARGEUR_TAILLE$}",
        "Date", "Occupé", "Écart"
    );
    if avec_indexe {
        titre.push_str(&format!("  {:>LARGEUR_TAILLE$}", "Compté"));
    }
    if avec_scan {
        titre.push_str(&format!("  {:<LARGEUR_SCAN$}", "Scan"));
    }
    frame.render_widget(Line::from(Span::styled(titre, Style::new().dim())), entete);

    let lignes: Vec<String> = {
        let scans = app.evolution.lignes();
        scans
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let p = s.partition(&point);
                let valeur = p.map_or(0, |p| p.valeur());
                let ecart = scans
                    .get(i + 1)
                    .and_then(|precedent| precedent.partition(&point))
                    .map_or("—".to_string(), |avant| {
                        signe(i128::from(valeur) - i128::from(avant.valeur()))
                    });
                let mut texte = format!(
                    " {:<LARGEUR_DATE$}  {:>LARGEUR_TAILLE$}  {:>LARGEUR_TAILLE$}",
                    date_heure(s.date),
                    format::taille(valeur),
                    ecart
                );
                if avec_indexe {
                    texte.push_str(&format!(
                        "  {:>LARGEUR_TAILLE$}",
                        format::taille(p.map_or(0, |p| p.indexe))
                    ));
                }
                if avec_scan {
                    let genre = if s.privilegie {
                        "sudo ⚠"
                    } else {
                        "utilisateur"
                    };
                    texte.push_str(&format!("  {genre}"));
                } else if s.privilegie {
                    texte.push_str(" ⚠");
                }
                texte
            })
            .collect()
    };

    let n = lignes.len();
    let hauteur = usize::from(corps.height);
    let curseur = &mut app.evolution.curseur;
    curseur.hauteur = hauteur;
    curseur.assurer_visible(n);
    let (debut, selection) = (curseur.defilement, curseur.selection);
    for (rang, (i, texte)) in lignes
        .into_iter()
        .enumerate()
        .skip(debut)
        .take(hauteur)
        .enumerate()
    {
        let y = corps.y + u16::try_from(rang).unwrap_or(u16::MAX);
        let rect = Rect::new(corps.x, y, corps.width, 1);
        let cible = Cible::Ligne(i);
        let style = if i == selection {
            app.palette.selection()
        } else if app.survol == Some(cible) {
            Style::new().fg(app.palette.accent())
        } else {
            Style::new()
        };
        frame.render_widget(Line::from(ajuster(&texte, largeur)).style(style), rect);
        zones.ajouter(rect, cible);
    }
}

/// La fiche du scan choisi : sa mesure, puis ce qui a changé depuis le
/// précédent. Chaque élément tient sur une ligne, et la liste s'arrête à la
/// hauteur disponible.
fn dessiner_fiche(frame: &mut Frame, zone: Rect, app: &App) {
    let cadre = Block::bordered()
        .title(" Fiche ")
        .padding(Padding::horizontal(1));
    let interieur = cadre.inner(zone);
    frame.render_widget(cadre, zone);
    let largeur = usize::from(interieur.width);
    let hauteur = usize::from(interieur.height);
    let evolution = &app.evolution;
    let (Some(point), (Some(choisi), precedent)) =
        (evolution.point(), evolution.choisi_et_precedent())
    else {
        return;
    };
    let ligne = |texte: String| Line::from(ajuster(&texte, largeur));
    let mut lignes: Vec<Line> = vec![Line::from(Span::styled(
        ajuster(
            &format!(
                "{}{}",
                date_heure(choisi.date),
                if choisi.privilegie { " · sudo" } else { "" }
            ),
            largeur,
        ),
        Style::new().bold(),
    ))];
    if let Some(p) = choisi.partition(&point) {
        if p.capacite > 0 {
            lignes.push(ligne(format!(
                "Occupé : {} ({} %)",
                format::taille(p.occupe),
                format::pourcentage(p.occupe, p.capacite)
            )));
            lignes.push(ligne(format!("Capacité : {}", format::taille(p.capacite))));
        }
        lignes.push(ligne(format!("Compté : {}", format::taille(p.indexe))));
    }
    lignes.push(Line::default());

    let Some(precedent) = precedent else {
        lignes.push(ligne("Premier scan noté :".into()));
        lignes.push(ligne("la comparaison viendra".into()));
        lignes.push(ligne("avec le suivant.".into()));
        frame.render_widget(Paragraph::new(lignes), interieur);
        return;
    };
    let valeur = |s: &ScanPasse| s.partition(&point).map_or(0, |p| p.valeur());
    lignes.push(ligne(format!(
        "Depuis le {} :",
        date_courte(precedent.date)
    )));
    lignes.push(Line::from(Span::styled(
        ajuster(
            &format!(
                "  {}",
                signe(i128::from(valeur(choisi)) - i128::from(valeur(precedent)))
            ),
            largeur,
        ),
        Style::new().bold(),
    )));
    if precedent.privilegie != choisi.privilegie {
        lignes.push(Line::from(Span::styled(
            ajuster("⚠ sudo et utilisateur :", largeur),
            Style::new().fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier)),
        )));
        lignes.push(ligne("  peu comparables".into()));
    }
    let libere = evolution.libere.filter(|&l| l > 0);

    // Ce qui reste de place pour les dossiers, partagée entre les deux listes.
    let fixe = lignes.len() + 2 + usize::from(libere.is_some()) * 2;
    let place = hauteur.saturating_sub(fixe);
    let home = Environnement::actuel().map(|e| e.home);
    let entree = |e: &Ecart| {
        let tete = format!("{:>9}  ", signe(e.difference()));
        let reste = largeur.saturating_sub(tete.chars().count());
        Line::from(format!(
            "{tete}{}",
            fin(&abreger(&e.chemin, home.as_deref()), reste)
        ))
    };
    if let Some(comparaison) = &evolution.comparaison {
        let (grossi, diminue) = (&comparaison.grossi, &comparaison.diminue);
        let par_liste = place / 2;
        let n_grossi = grossi
            .len()
            .min(par_liste.max(place.saturating_sub(diminue.len().min(par_liste))));
        let n_diminue = diminue.len().min(place.saturating_sub(n_grossi));
        if n_grossi > 0 {
            lignes.push(ligne("A grossi :".into()));
            lignes.extend(grossi.iter().take(n_grossi).map(entree));
        }
        if n_diminue > 0 {
            lignes.push(ligne("A diminué :".into()));
            lignes.extend(diminue.iter().take(n_diminue).map(entree));
        }
        if grossi.is_empty() && diminue.is_empty() {
            lignes.push(ligne("Aucun dossier n'a changé de plus de 10 Mo.".into()));
        }
    }
    if let Some(libere) = libere {
        lignes.push(Line::default());
        lignes.push(ligne(format!(
            "Libéré avec jdd : {}",
            format::taille(libere)
        )));
    }
    frame.render_widget(Paragraph::new(lignes), interieur);
}

/// La fin d'un chemin trop long, précédée de `…` : c'est le nom du dossier
/// qui compte (`…/Videos/serie`).
fn fin(texte: &str, largeur: usize) -> String {
    let nombre = texte.chars().count();
    if nombre <= largeur {
        return ajuster(texte, largeur);
    }
    if largeur == 0 {
        return String::new();
    }
    let garde: String = texte.chars().skip(nombre - (largeur - 1)).collect();
    ajuster(&format!("…{garde}"), largeur)
}

/// Un écart signé : `+12,0 Go`, `−3,0 Go`, `0 o`.
fn signe(ecart: i128) -> String {
    let taille = format::taille(u64::try_from(ecart.unsigned_abs()).unwrap_or(u64::MAX));
    match ecart {
        0 => taille,
        e if e > 0 => format!("+{taille}"),
        _ => format!("−{taille}"),
    }
}

fn date_heure(secondes: i64) -> String {
    chrono::DateTime::from_timestamp(secondes, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format(format::FORMAT_DATE_HEURE)
                .to_string()
        })
        .unwrap_or_default()
}

fn date_courte(secondes: i64) -> String {
    chrono::DateTime::from_timestamp(secondes, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%d/%m/%Y")
                .to_string()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_chemin_trop_long_garde_sa_fin() {
        assert_eq!(fin("/h/Videos/serie", 20).trim_end(), "/h/Videos/serie");
        assert_eq!(fin("/tmp/xyz/Videos/serie", 14), "…/Videos/serie");
    }

    #[test]
    fn un_ecart_porte_son_signe() {
        assert_eq!(signe(0), "0 o");
        assert!(signe(3 * 1024 * 1024).starts_with('+'));
        assert!(signe(-(3 * 1024 * 1024)).starts_with('−'));
    }
}

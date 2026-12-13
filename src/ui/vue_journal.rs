//! L'onglet Journal (maquette 10) : les dernières actions, et l'accès à la corbeille.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::App;
use super::colonne;
use super::onglet_journal::SousOngletJournal;
use super::vue::ligne_cliquable;
use super::vue_explorateur::{ajuster, largeur_fiche};
use super::vue_panier::{abreger, bouton};
use super::zones::{Action, Cible, Zones};
use crate::journal::{Entree, Resultat};
use crate::regles::Environnement;
use crate::risque::Risque;
use crate::textes;
use crate::{date, format};

const LARGEUR_DATE: usize = 16;
/// La date courte d'un écran étroit : `09/12 22:29`, ou `09/12/25`.
const LARGEUR_DATE_COURTE: usize = 11;
const LARGEUR_ACTION: usize = 12;
const LARGEUR_TAILLE: usize = 10;
/// Liste plus étroite que ceci (terminal de moins de 98 colonnes, cadre
/// compris) : date courte, Résultat au plus court (AUDIT A-8).
const ETROIT: usize = 96;
/// La colonne Résultat : assez pour « fait » sur un écran étroit ; sinon un
/// tiers de la place qu'elle partage avec Élément.
const RESULTAT_MIN: usize = 8;

/// Les largeurs des colonnes du Journal pour une liste de `largeur` colonnes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Colonnes {
    date: usize,
    nom: usize,
    resultat: usize,
}

impl Colonnes {
    fn pour(largeur: usize) -> Self {
        let date = if largeur < ETROIT {
            LARGEUR_DATE_COURTE
        } else {
            LARGEUR_DATE
        };
        // Espace de tête, puis deux espaces entre les colonnes.
        let fixe = 1 + date + 2 + LARGEUR_ACTION + 2 + LARGEUR_TAILLE + 2 + 2;
        let reste = largeur.saturating_sub(fixe).max(10 + RESULTAT_MIN);
        let resultat = if largeur < ETROIT {
            RESULTAT_MIN
        } else {
            (reste / 3).max(RESULTAT_MIN)
        };
        Self {
            date,
            nom: reste - resultat,
            resultat,
        }
    }

    fn etroit(self) -> bool {
        self.date == LARGEUR_DATE_COURTE
    }
}

/// La date d'une entrée, à l'heure locale. Écran étroit : sans l'année pour
/// l'année en cours (`09/12 22:29`), sans l'heure avant (`09/12/25`).
fn date_affichee(date: i64, etroit: bool, maintenant: i64) -> String {
    let Some(d) = date::locale(date) else {
        return String::new();
    };
    if !etroit {
        return d.strftime(format::format_date_heure()).to_string();
    }
    let meme_annee = date::annee(maintenant) == Some(d.year());
    let formats = textes::t().formats_dates();
    d.strftime(if meme_annee {
        formats.jour_heure
    } else {
        formats.jour_annee
    })
    .to_string()
}

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    // Évolution : une fiche à droite, comme dans les autres onglets.
    let evolution = app.sous_onglet_journal == SousOngletJournal::Evolution;
    let largeur_fiche = if evolution {
        largeur_fiche(zone.width)
    } else {
        0
    };
    let [gauche, fiche] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(largeur_fiche)]).areas(zone);
    let t = textes::t();
    let cadre = Block::bordered().title(format!(" {} ", t.onglet(super::Onglet::Journal)));
    let interieur = cadre.inner(gauche);
    frame.render_widget(cadre, gauche);
    let [titres, reste] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(interieur);
    dessiner_sous_onglets(frame, titres, app, zones);
    if evolution {
        super::vue_evolution::dessiner(frame, reste, fiche, app, zones);
        return;
    }
    let [entete, liste, barre] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(reste);

    let largeur = usize::from(liste.width);
    let cols = Colonnes::pour(largeur);
    let (largeur_date, largeur_nom) = (cols.date, cols.nom);
    let [col_date, col_action, col_element, col_taille, col_resultat] = t.colonnes_journal();
    frame.render_widget(
        Line::from(Span::styled(
            format!(
                " {:<largeur_date$}  {:<LARGEUR_ACTION$}  {}  {:>LARGEUR_TAILLE$}  {col_resultat}",
                col_date,
                col_action,
                ajuster(col_element, largeur_nom),
                col_taille
            ),
            Style::new().dim(),
        )),
        entete,
    );

    let lignes: Vec<Line> = if app.journal.is_empty() {
        vec![Line::from(Span::styled(
            format!(" {}", t.aucune_action()),
            Style::new().dim(),
        ))]
    } else {
        let home = Environnement::actuel().map(|e| e.home);
        // Sous une commande, son texte (E3-11) ; sous une action faite, la
        // commande qui la défait (E5-12).
        app.journal
            .iter()
            .flat_map(|e| {
                // Docker note déjà la commande comme élément : pas deux fois.
                let lancee = e
                    .commande
                    .as_ref()
                    .filter(|c| e.chemin.as_os_str() != c.as_str())
                    .map(|commande| {
                        Line::from(Span::styled(
                            format!(
                                " {:largeur_date$}  $ {}",
                                "",
                                format::nom_affichable(commande)
                            ),
                            Style::new().dim(),
                        ))
                    });
                let recette = match (&e.resultat, &e.reinstaller) {
                    (Resultat::Fait { .. }, Some(commande)) => Some(Line::from(Span::styled(
                        format!(
                            " {:largeur_date$}  ↻ {}",
                            "",
                            format::nom_affichable(commande)
                        ),
                        Style::new().dim(),
                    ))),
                    _ => None,
                };
                std::iter::once(ligne(e, cols, home.as_deref(), app))
                    .chain(lancee)
                    .chain(recette)
            })
            .collect()
    };
    // Défilement commun aux onglets (↑↓, molette).
    let nb_lignes = u16::try_from(lignes.len()).unwrap_or(u16::MAX);
    app.defilement_max = nb_lignes.saturating_sub(liste.height);
    app.defilement = app.defilement.min(app.defilement_max);
    frame.render_widget(Paragraph::new(lignes).scroll((app.defilement, 0)), liste);

    ligne_cliquable(
        frame,
        barre,
        vec![
            (Span::raw(" "), None),
            bouton(app, t.voir_la_corbeille(), Action::OuvrirCorbeille, false),
            (Span::raw("  "), None),
            bouton(app, t.vider_la_corbeille(), Action::ViderLaCorbeille, false),
            (
                Span::styled(
                    format!("   {}", t.raccourci_corbeille()),
                    Style::new().dim(),
                ),
                None,
            ),
        ],
        zones,
    );
}

/// « [Actions (n)]  Évolution (n scans) », cliquables.
fn dessiner_sous_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let t = textes::t();
    let titres = [
        (
            SousOngletJournal::Actions,
            t.sous_onglet_actions(app.journal.len()),
        ),
        (
            SousOngletJournal::Evolution,
            t.sous_onglet_evolution(app.evolution.scans.len()),
        ),
    ];
    let mut spans = vec![Span::raw(" ")];
    let mut x = zone.x + 1;
    for (sous_onglet, titre) in titres {
        let choisi = sous_onglet == app.sous_onglet_journal;
        let texte = if choisi {
            format!("[{titre}]")
        } else {
            format!(" {titre} ")
        };
        let largeur = u16::try_from(texte.chars().count()).unwrap_or(0);
        if x + largeur <= zone.right() {
            zones.ajouter(
                Rect::new(x, zone.y, largeur, 1),
                Cible::SousOngletJournal(sous_onglet),
            );
        }
        x += largeur + 1;
        spans.push(if choisi {
            Span::styled(texte, Style::new().bold())
        } else {
            Span::raw(texte)
        });
        spans.push(Span::raw(" "));
    }
    frame.render_widget(Line::from(spans), zone);
}

/// Une ligne : date locale, action, élément, taille, résultat.
fn ligne(
    entree: &Entree,
    cols: Colonnes,
    home: Option<&std::path::Path>,
    app: &App,
) -> Line<'static> {
    let date = date_affichee(entree.date, cols.etroit(), format::maintenant());
    let largeur_date = cols.date;
    let debut = format!(
        " {date:<largeur_date$}  {:<LARGEUR_ACTION$}  {}  {:>LARGEUR_TAILLE$}  ",
        ajuster(
            textes::t()
                .action_journal(&entree.action)
                .unwrap_or(&entree.action),
            LARGEUR_ACTION
        ),
        colonne::chemin(&abreger(&entree.chemin, home), cols.nom, app.decalage),
        format::taille(entree.taille)
    );
    let resultat = match &entree.resultat {
        Resultat::Fait { .. } => Span::styled(
            textes::t().resultat_fait(),
            Style::new().fg(app.palette.couleur_risque(Risque::Regenerable)),
        ),
        // Coupé avec « … » à la largeur de la colonne : le motif complet est
        // dans le compte rendu.
        Resultat::Refuse { raison } => Span::styled(
            ajuster(
                &textes::t().resultat_refuse(&format::nom_affichable(raison)),
                cols.resultat,
            ),
            Style::new().fg(app.palette.couleur_risque(Risque::AVerifier)),
        ),
    };
    Line::from(vec![Span::raw(debut), resultat])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_80_colonnes_l_element_prend_la_place_de_la_date_et_du_resultat() {
        // AUDIT A-8 : 78 colonnes de liste dans un terminal de 80
        let cols = Colonnes::pour(78);

        assert_eq!(cols.date, LARGEUR_DATE_COURTE);
        assert_eq!(cols.resultat, RESULTAT_MIN);
        assert_eq!(cols.nom, 28);
        // Assez pour distinguer deux projets : « ~/Projets/site…/node_modules »
        let coupe = colonne::milieu("~/Projets/site-vitrine/node_modules", cols.nom);
        assert!(coupe.starts_with("~/Projets/site"), "{coupe}");
        assert!(coupe.ends_with("/node_modules"), "{coupe}");
    }

    #[test]
    fn sur_un_ecran_large_date_complete_et_resultat_au_plus_un_tiers() {
        let cols = Colonnes::pour(198);

        assert_eq!(cols.date, LARGEUR_DATE);
        assert!(!cols.etroit());
        let reste = cols.nom + cols.resultat;
        assert_eq!(cols.resultat, reste / 3);
    }

    #[test]
    fn la_date_courte_omet_l_annee_en_cours_et_l_heure_des_annees_passees() {
        // Mi-juin et mi-décembre, loin des changements d'année quel que soit
        // le fuseau horaire.
        let juin_2026 = 1_781_524_800; // 2026-06-15 12:00 UTC
        let decembre_2026 = 1_796_817_600; // 2026-12-09 12:00 UTC
        let juin_2025 = 1_749_988_800; // 2025-06-15 12:00 UTC

        let cette_annee = date_affichee(juin_2026, true, decembre_2026);
        let avant = date_affichee(juin_2025, true, decembre_2026);
        let large = date_affichee(juin_2026, false, decembre_2026);

        assert!(cette_annee.starts_with("15/06 "), "{cette_annee}");
        assert_eq!(cette_annee.chars().count(), LARGEUR_DATE_COURTE);
        assert_eq!(avant, "15/06/25");
        assert!(large.starts_with("15/06/2026 "), "{large}");
    }

    #[test]
    fn en_anglais_la_date_courte_tient_aussi_dans_sa_colonne() {
        let _anglais = textes::pour_ce_test(textes::Langue::Anglais);
        let juin_2026 = 1_781_524_800;
        let decembre_2026 = 1_796_817_600;
        let juin_2025 = 1_749_988_800;

        let cette_annee = date_affichee(juin_2026, true, decembre_2026);
        let avant = date_affichee(juin_2025, true, decembre_2026);

        assert!(cette_annee.starts_with("06-15 "), "{cette_annee}");
        assert_eq!(cette_annee.chars().count(), LARGEUR_DATE_COURTE);
        assert_eq!(avant, "2025-06-15");
        assert!(avant.chars().count() <= LARGEUR_DATE_COURTE);
    }
}

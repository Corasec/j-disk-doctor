//! Dessin de l'onglet Docker (maquette 7) : Images, Conteneurs, Volumes,
//! Cache de construction, avec une fiche qui dit pourquoi chaque élément est
//! gardé ou proposé.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Padding, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use super::app::App;
use super::colonne;
use super::onglet_docker::{Lecture, LigneImage, SousOngletDocker};
use super::vue_explorateur::{NOM_MAX, ajuster, largeur_fiche, texte_liste_vide};
use super::zones::{Cible, Zones};
use crate::docker::{Choix, Garde, Inventaire};
use crate::format;
use crate::risque::Risque;
use crate::textes::{self, Proposee, StatutDocker};

const LARGEUR_TAILLE: usize = 10;
const LARGEUR_AGE: usize = 9;
const LARGEUR_STATUT: usize = 15;

pub fn dessiner(frame: &mut Frame, zone: Rect, app: &mut App, zones: &mut Zones) {
    let [liste, fiche] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(largeur_fiche(zone.width)),
    ])
    .areas(zone);
    // Docker et Podman ensemble : l'autre est rappelé (AUDIT P-19).
    let titre = match (&app.docker.moteur, app.docker.autre_moteur()) {
        (Some(m), Some(autre)) => format!(
            " Docker · {} (m{}{}) ",
            m.nom,
            textes::t().deux_points(),
            autre.nom
        ),
        (Some(m), None) => format!(" Docker · {} ", m.nom),
        _ => " Docker ".to_string(),
    };
    let cadre = Block::bordered().title(titre);
    let interieur = cadre.inner(liste);
    frame.render_widget(cadre, liste);
    // Un moteur distant : une ligne d'avertissement en tête (AUDIT P-20).
    // Sur deux lignes si la largeur manque.
    let distant = app
        .docker
        .inventaire()
        .and_then(|i| i.distant.as_deref())
        .map(|hote| textes::t().moteur_distant(hote));
    // Une colonne de marge, sur chaque ligne.
    let largeur = interieur.width.saturating_sub(1);
    let hauteur_avertissement = match &distant {
        None => 0,
        Some(texte) if texte.width() <= usize::from(largeur) => 1,
        Some(_) => 2,
    };
    let [avertissement, titres, entete, corps] = Layout::vertical([
        Constraint::Length(hauteur_avertissement),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(interieur);
    if let Some(texte) = distant {
        frame.render_widget(
            Paragraph::new(texte).wrap(Wrap { trim: false }).style(
                Style::new()
                    .fg(app.palette.couleur_risque(crate::risque::Risque::AVerifier))
                    .bold(),
            ),
            Rect::new(
                avertissement.x + 1,
                avertissement.y,
                largeur,
                avertissement.height,
            ),
        );
    }

    let t = textes::t();
    let message = match &app.docker.lecture {
        Lecture::AFaire | Lecture::EnCours(_) => Some(
            t.interrogation(
                app.docker
                    .moteur
                    .as_ref()
                    .map_or("Docker", |m| m.nom.as_str()),
            ),
        ),
        Lecture::SansMoteur => Some(t.sans_moteur().to_string()),
        Lecture::Echec(raison) => Some(t.echec_reessayer(raison)),
        Lecture::Prete(_) => None,
    };
    if let Some(message) = message {
        // La marge de chaque ligne, sans le gris : le message se lit en clair.
        frame.render_widget(
            texte_liste_vide(&message).style(Style::new()),
            Rect::new(titres.x, titres.y, titres.width, interieur.height),
        );
        return;
    }
    dessiner_sous_onglets(frame, titres, app, zones);
    match app.docker.sous_onglet {
        SousOngletDocker::Images => dessiner_images(frame, entete, corps, app, zones),
        SousOngletDocker::Conteneurs => dessiner_conteneurs(frame, entete, corps, app, zones),
        SousOngletDocker::Volumes => dessiner_volumes(frame, entete, corps, app, zones),
        SousOngletDocker::Cache => {
            frame.render_widget(
                Paragraph::new(lignes_cache(app)).wrap(Wrap { trim: false }),
                Rect::new(entete.x, entete.y, entete.width, corps.height + 1),
            );
        }
    }
    if fiche.width > 0 {
        let cadre = Block::bordered()
            .title(format!(" {} ", t.titre_fiche()))
            .padding(Padding::horizontal(1));
        frame.render_widget(
            Paragraph::new(lignes_fiche(app))
                .block(cadre)
                .wrap(Wrap { trim: false }),
            fiche,
        );
    }
}

fn dessiner_sous_onglets(frame: &mut Frame, zone: Rect, app: &App, zones: &mut Zones) {
    let Some(inv) = app.docker.inventaire() else {
        return;
    };
    let volumes: u64 = inv.volumes.iter().map(|v| v.taille).sum();
    let titre = |sous_onglet: SousOngletDocker, court: bool| -> String {
        let chiffre = (!court).then(|| match sous_onglet {
            SousOngletDocker::Images => format::taille(inv.taille_images()),
            SousOngletDocker::Conteneurs => inv.conteneurs.len().to_string(),
            SousOngletDocker::Volumes => format::taille(volumes),
            SousOngletDocker::Cache => format::taille(inv.taille_cache()),
        });
        textes::t().sous_onglet_docker(sous_onglet, chiffre.as_deref())
    };
    let ordre = [
        SousOngletDocker::Images,
        SousOngletDocker::Conteneurs,
        SousOngletDocker::Volumes,
        SousOngletDocker::Cache,
    ];
    // Sur un petit écran, les autres sous-onglets perdent leurs chiffres,
    // puis le choisi aussi.
    let titres = |autres: bool, choisi: bool| -> Vec<(SousOngletDocker, String)> {
        ordre
            .iter()
            .map(|&o| {
                let court = if o == app.docker.sous_onglet {
                    choisi
                } else {
                    autres
                };
                (o, titre(o, court))
            })
            .collect()
    };
    let largeur_de = |t: &[(SousOngletDocker, String)]| -> usize {
        1 + t.iter().map(|(_, s)| s.width() + 3).sum::<usize>()
    };
    let titres = [(false, false), (true, false), (true, true)]
        .iter()
        .map(|&(a, c)| titres(a, c))
        .find(|t| largeur_de(t) <= usize::from(zone.width))
        .unwrap_or_else(|| titres(true, true));
    let mut spans = vec![Span::raw(" ")];
    let mut x = zone.x + 1;
    for (sous_onglet, titre) in titres {
        let choisi = sous_onglet == app.docker.sous_onglet;
        let texte = if choisi {
            format!("[{titre}]")
        } else {
            format!(" {titre} ")
        };
        let largeur = u16::try_from(texte.width()).unwrap_or(0);
        if x + largeur <= zone.right() {
            zones.ajouter(
                Rect::new(x, zone.y, largeur, 1),
                Cible::SousOngletDocker(sous_onglet),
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

/// La colonne Statut : gardé (★ pour le dernier tag), proposé, ou à
/// vérifier (conteneurs et volumes, qui peuvent contenir des données).
fn statut(app: &App, gardee: Option<&Garde>, a_verifier: bool) -> Span<'static> {
    let (statut, style) = match gardee {
        Some(g) if g.etoile() => (StatutDocker::Etoile, Style::new().dim()),
        // Une image est « gardée » ; un conteneur ou un volume, « gardé ».
        Some(_) if a_verifier => (StatutDocker::Garde, Style::new().dim()),
        Some(_) => (StatutDocker::GardeeImage, Style::new().dim()),
        None if a_verifier => (
            StatutDocker::AVerifier,
            Style::new().fg(app.palette.couleur_risque(Risque::AVerifier)),
        ),
        None => (
            StatutDocker::Proposee,
            Style::new().fg(app.palette.accent()),
        ),
    };
    Span::styled(
        format!("{:<LARGEUR_STATUT$}", textes::t().statut_docker(statut)),
        style,
    )
}

/// La case d'une ligne : `[x]` / `[ ]` pour ce qui est proposé, rien pour
/// ce qui est gardé (5 colonnes).
fn case(app: &App, proposee: bool, choix: &Choix) -> Span<'static> {
    if !proposee {
        Span::raw("     ")
    } else if app.docker.est_choisi(choix) {
        Span::styled(" [x] ", Style::new().fg(app.palette.accent()).bold())
    } else {
        Span::raw(" [ ] ")
    }
}

/// Dessine des lignes déjà préparées, avec sélection et zones cliquables.
fn dessiner_lignes(
    frame: &mut Frame,
    corps: Rect,
    app: &mut App,
    zones: &mut Zones,
    lignes: Vec<Line<'static>>,
) {
    let n = lignes.len();
    let hauteur = usize::from(corps.height);
    let Some(curseur) = app.docker.curseur() else {
        return;
    };
    curseur.hauteur = hauteur;
    curseur.assurer_visible(n);
    let (debut, selection) = (curseur.defilement, curseur.selection);
    for (rang, (i, ligne)) in lignes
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
        frame.render_widget(ligne.style(style), rect);
        zones.ajouter(rect, cible);
        zones.ajouter(Rect::new(rect.x + 1, y, 3, 1), Cible::Case(i));
    }
}

fn entete(frame: &mut Frame, zone: Rect, texte: String) {
    frame.render_widget(Line::from(Span::styled(texte, Style::new().dim())), zone);
}

fn dessiner_images(
    frame: &mut Frame,
    zone_entete: Rect,
    corps: Rect,
    app: &mut App,
    zones: &mut Zones,
) {
    // Sur un petit écran, la colonne Créée (redite dans la fiche) s'efface
    // pour laisser 16 colonnes au tag ; sur un grand, le tag est borné.
    let largeur = usize::from(corps.width);
    let dispo = largeur.saturating_sub(5 + LARGEUR_TAILLE + LARGEUR_STATUT + 2);
    let age = if dispo >= 16 + LARGEUR_AGE {
        LARGEUR_AGE
    } else {
        0
    };
    let place = (dispo - age).min(NOM_MAX);
    let t = textes::t();
    let [c_image, c_taille, c_creee, c_statut] = t.colonnes_images();
    let rappel = t.rappel_etoile(app.docker.garder);
    let titre = if rappel.width() <= place {
        rappel.as_str()
    } else {
        c_image
    };
    entete(
        frame,
        zone_entete,
        format!(
            "     {}{:>LARGEUR_TAILLE$}  {}{:<LARGEUR_STATUT$}",
            ajuster(titre, place),
            c_taille,
            ajuster(c_creee, age),
            c_statut
        ),
    );
    let maintenant = format::maintenant();
    let Some(inv) = app.docker.inventaire() else {
        return;
    };
    let lignes: Vec<Line<'static>> = app
        .docker
        .lignes_images()
        .into_iter()
        .map(|ligne| match ligne {
            LigneImage::Depot(depot) => Line::from(Span::styled(
                format!(
                    " ▾ {}",
                    colonne::nom(&depot, place + LARGEUR_TAILLE, app.decalage)
                ),
                Style::new().bold(),
            )),
            LigneImage::Image(i) => {
                let image = &inv.images[i];
                let nom = if image.depot == "<none>" {
                    image.id.clone()
                } else {
                    image.tag.clone()
                };
                Line::from(vec![
                    case(
                        app,
                        image.gardee.is_none(),
                        &Choix::Image(image.reference()),
                    ),
                    Span::raw(colonne::nom(&nom, place, app.decalage)),
                    Span::raw(format!(
                        "{:>LARGEUR_TAILLE$}  ",
                        format::taille(image.taille)
                    )),
                    Span::styled(
                        ajuster(&format::age_court(image.creee, maintenant), age),
                        Style::new().dim(),
                    ),
                    statut(app, image.gardee.as_ref(), false),
                ])
            }
        })
        .collect();
    dessiner_lignes(frame, corps, app, zones, lignes);
}

fn dessiner_conteneurs(
    frame: &mut Frame,
    zone_entete: Rect,
    corps: Rect,
    app: &mut App,
    zones: &mut Zones,
) {
    // La colonne Image se réduit sur un petit écran (le nom garde 14
    // colonnes, l'image est redite dans la fiche).
    let largeur = usize::from(corps.width);
    let dispo = largeur.saturating_sub(5 + LARGEUR_TAILLE + LARGEUR_STATUT + 2);
    let largeur_image = dispo.saturating_sub(14).min(22);
    let largeur_image = if largeur_image < 6 { 0 } else { largeur_image };
    let place = (dispo - largeur_image).min(NOM_MAX);
    entete(
        frame,
        zone_entete,
        format!(
            "     {}{}{:>LARGEUR_TAILLE$}  {:<LARGEUR_STATUT$}",
            ajuster(textes::t().colonnes_conteneurs()[0], place),
            ajuster(textes::t().colonnes_conteneurs()[1], largeur_image),
            textes::t().colonne_taille(),
            textes::t().colonne_statut()
        ),
    );
    let Some(inv) = app.docker.inventaire() else {
        return;
    };
    let lignes: Vec<Line<'static>> = inv
        .conteneurs
        .iter()
        .map(|c| {
            Line::from(vec![
                case(app, c.gardee.is_none(), &Choix::Conteneur(c.id.clone())),
                Span::raw(colonne::nom(&c.nom, place, app.decalage)),
                Span::styled(ajuster(&c.image, largeur_image), Style::new().dim()),
                Span::raw(format!("{:>LARGEUR_TAILLE$}  ", format::taille(c.taille))),
                statut(app, c.gardee.as_ref(), true),
            ])
        })
        .collect();
    dessiner_lignes(frame, corps, app, zones, lignes);
}

/// La taille d'un volume, ou « ? » quand le moteur ne l'a pas dite.
fn taille_volume(v: &crate::docker::Volume) -> String {
    if v.taille_connue {
        format::taille(v.taille)
    } else {
        "?".into()
    }
}

/// Le nom affiché d'un volume : un volume anonyme n'a qu'un long
/// identifiant, raccourci.
fn nom_volume(nom: &str, anonyme: bool) -> String {
    if anonyme || (nom.len() >= 48 && nom.chars().all(|c| c.is_ascii_hexdigit())) {
        // 12 caractères, pas 12 octets : un nom non ASCII ne plante pas.
        let debut: String = nom.chars().take(12).collect();
        textes::t().volume_anonyme(&debut)
    } else {
        nom.to_string()
    }
}

fn dessiner_volumes(
    frame: &mut Frame,
    zone_entete: Rect,
    corps: Rect,
    app: &mut App,
    zones: &mut Zones,
) {
    let largeur = usize::from(corps.width);
    let place = largeur
        .saturating_sub(5 + LARGEUR_TAILLE + LARGEUR_STATUT + 2)
        .min(NOM_MAX);
    entete(
        frame,
        zone_entete,
        format!(
            "     {}{:>LARGEUR_TAILLE$}  {:<LARGEUR_STATUT$}",
            ajuster(textes::t().colonne_volume(), place),
            textes::t().colonne_taille(),
            textes::t().colonne_statut()
        ),
    );
    let Some(inv) = app.docker.inventaire() else {
        return;
    };
    let lignes: Vec<Line<'static>> = inv
        .volumes
        .iter()
        .map(|v| {
            Line::from(vec![
                case(app, v.gardee.is_none(), &Choix::Volume(v.nom.clone())),
                Span::raw(colonne::nom(
                    &nom_volume(&v.nom, v.anonyme),
                    place,
                    app.decalage,
                )),
                Span::raw(format!("{:>LARGEUR_TAILLE$}  ", taille_volume(v))),
                statut(app, v.gardee.as_ref(), true),
            ])
        })
        .collect();
    dessiner_lignes(frame, corps, app, zones, lignes);
}

/// Le sous-onglet Build cache : un bilan, et ce que libérerait la
/// rétention choisie.
fn lignes_cache(app: &App) -> Vec<Line<'static>> {
    let Some(inv) = app.docker.inventaire() else {
        return Vec::new();
    };
    let maintenant = format::maintenant();
    let en_usage: u64 = inv
        .cache
        .iter()
        .filter(|e| e.en_usage)
        .map(|e| e.taille)
        .sum();
    let jours = app.docker.jours_cache;
    let t = textes::t();
    let choisi = app
        .docker
        .choisis
        .iter()
        .any(|c| matches!(c, Choix::Cache(_)));
    let mut lignes = vec![
        Line::from(format!(
            " {}",
            t.cache_bilan(
                inv.cache.len() as u64,
                &format::taille(inv.taille_cache()),
                &format::taille(en_usage)
            )
        )),
        Line::default(),
        Line::from(vec![
            Span::raw(format!(" {}", t.cache_garder_avant())),
            Span::styled(t.jours(jours), Style::new().bold()),
            Span::raw(t.cache_garder_apres()),
        ]),
        Line::from(Span::styled(
            format!(
                " {}",
                t.cache_liberes(&format::taille(inv.cache_liberable(jours, maintenant)))
            ),
            Style::new().fg(app.palette.accent()).bold(),
        )),
        Line::from(format!(" {}", t.cache_choisi(choisi))),
        Line::default(),
    ];
    for j in super::onglet_docker::RETENTIONS {
        lignes.push(Line::from(Span::styled(
            format!(
                " {}",
                t.cache_retention(j, &format::taille(inv.cache_liberable(j, maintenant)))
            ),
            Style::new().dim(),
        )));
    }
    lignes
}

fn lignes_fiche(app: &App) -> Vec<Line<'static>> {
    let Some(inv) = app.docker.inventaire() else {
        return Vec::new();
    };
    let selection = app.docker.selection();
    let t = textes::t();
    match app.docker.sous_onglet {
        SousOngletDocker::Images => match app.docker.lignes_images().get(selection) {
            Some(LigneImage::Image(i)) => fiche_image(app, inv, *i),
            Some(LigneImage::Depot(depot)) => {
                let images: Vec<_> = inv.images.iter().filter(|i| i.depot == *depot).collect();
                vec![
                    Line::from(Span::styled(depot.clone(), Style::new().bold())),
                    Line::from(t.n_images(images.len())),
                    Line::default(),
                    Line::from(Span::styled(
                        t.depot_garde(app.docker.garder),
                        Style::new().dim(),
                    )),
                ]
            }
            None => Vec::new(),
        },
        SousOngletDocker::Conteneurs => inv
            .conteneurs
            .get(selection)
            .map(|c| {
                let mut lignes = vec![
                    Line::from(Span::styled(c.nom.clone(), Style::new().bold())),
                    Line::from(t.image_du_conteneur(&c.image)),
                    Line::from(c.statut.clone()),
                    Line::from(t.couche_inscriptible(&format::taille(c.taille))),
                ];
                if !c.volumes.is_empty() {
                    lignes.push(Line::from(
                        t.volumes_du_conteneur(
                            &c.volumes
                                .iter()
                                .map(|v| nom_volume(v, false))
                                .collect::<Vec<_>>()
                                .join(", "),
                        ),
                    ));
                }
                lignes.push(Line::default());
                lignes.push(Line::from(match &c.gardee {
                    Some(r) => t.garde_phrase(&r.texte()),
                    None => t.conteneur_arrete().to_string(),
                }));
                lignes
            })
            .unwrap_or_default(),
        SousOngletDocker::Volumes => inv
            .volumes
            .get(selection)
            .map(|v| {
                let mut lignes = vec![
                    Line::from(Span::styled(
                        nom_volume(&v.nom, v.anonyme),
                        Style::new().bold(),
                    )),
                    Line::from(taille_volume(v)),
                ];
                if let Some(p) = &v.projet_compose {
                    lignes.push(Line::from(t.cree_par_compose(p)));
                }
                lignes.push(Line::default());
                lignes.push(match &v.gardee {
                    Some(r) => Line::from(t.garde_phrase(&r.texte())),
                    None => Line::from(Span::styled(
                        t.volume_orphelin(),
                        Style::new().fg(app.palette.couleur_risque(Risque::AVerifier)),
                    )),
                });
                lignes
            })
            .unwrap_or_default(),
        SousOngletDocker::Cache => vec![
            Line::from(Span::styled(t.cache_titre(), Style::new().bold())),
            Line::from(t.cache_explication()),
            Line::default(),
            Line::from(t.cache_retention_explication()),
            Line::default(),
            Line::from(Span::styled(
                format!(
                    "{} builder prune --all --filter until={}h",
                    app.docker
                        .moteur
                        .as_ref()
                        .map_or("docker", |m| m.nom.as_str()),
                    app.docker.jours_cache * 24
                ),
                Style::new().fg(app.palette.accent()),
            )),
        ],
    }
}

fn fiche_image(app: &App, inv: &Inventaire, i: usize) -> Vec<Line<'static>> {
    let image = &inv.images[i];
    let t = textes::t();
    let mut lignes = vec![
        Line::from(Span::styled(image.nom(), Style::new().bold())),
        Line::from(format!("id {}", image.id)),
        Line::from(
            t.taille_dont_unique(&format::taille(image.taille), &format::taille(image.unique)),
        ),
        Line::from(t.image_creee(&super::vue_explorateur::date(image.creee))),
        Line::default(),
    ];
    match &image.gardee {
        Some(r) => lignes.push(Line::from(t.gardee_phrase(&r.texte()))),
        None => {
            lignes.push(Line::from(t.proposee(if image.depot == "<none>" {
                Proposee::SansNom
            } else {
                Proposee::AncienneVersion
            })));
            let gain = inv.gain_image(i);
            lignes.push(Line::from(Span::styled(
                if gain == 0 {
                    t.meme_image().to_string()
                } else {
                    t.liberes_couches(&format::taille(gain))
                },
                Style::new().fg(app.palette.accent()),
            )));
            lignes.push(Line::from(Span::styled(
                t.se_retelecharge(),
                Style::new().dim(),
            )));
        }
    }
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_volume_anonyme_au_nom_non_ascii_est_raccourci_sans_planter() {
        assert_eq!(nom_volume("ééééééééééééé", true), "éééééééééééé… (anonyme)");
        assert_eq!(nom_volume("donnees", false), "donnees");
    }
}

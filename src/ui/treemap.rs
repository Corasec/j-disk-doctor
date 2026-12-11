//! Disposition d'une treemap : des rectangles dont la surface est
//! proportionnelle à la taille (E2-2, maquette 3).
//!
//! Algorithme « squarified » (Bruls, Huizing, van Wijk, 2000) : on remplit le
//! rectangle par rangées, en ajoutant un élément à la rangée tant que cela
//! rend les blocs plus carrés. Des blocs presque carrés se comparent bien à
//! l'œil et laissent de la place au texte.
//!
//! Un caractère de terminal est environ deux fois plus haut que large : le
//! calcul se fait en « unités visuelles » (hauteur × 2) pour que les blocs
//! paraissent carrés à l'écran, puis revient aux cases du terminal.
//!
//! Ce module ne dessine rien : il calcule seulement les rectangles.

use ratatui::layout::Rect;

use super::explorateur::Ligne;
use crate::repartition::{Categorie, Repartition, Usage};
use crate::types::TypeFichier;

/// Ce que dit la couleur des blocs (`m` pour changer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Coloration {
    /// Vert, orange, rouge selon les règles ; gris si inconnu.
    #[default]
    Risque,
    /// La catégorie principale du contenu (vidéos, archives, caches…) : voir
    /// [`Contenu`].
    Contenu,
    /// Du bleu vif (modifié récemment) au gris sombre (intouché depuis 2 ans).
    Age,
}

impl Coloration {
    pub fn suivante(self) -> Self {
        match self {
            Coloration::Risque => Coloration::Contenu,
            Coloration::Contenu => Coloration::Age,
            Coloration::Age => Coloration::Risque,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            Coloration::Risque => "par risque",
            Coloration::Contenu => "par contenu",
            Coloration::Age => "par ancienneté",
        }
    }
}

/// Les couleurs de la Treemap « par contenu » : les 14 catégories de la
/// répartition (`g`, E2-7) réunies en 8, pour rester lisibles à l'œil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Contenu {
    /// Vidéos, audio, images.
    Medias,
    /// Archives, images de disque, paquets.
    Archives,
    Documents,
    Bases,
    /// Caches et dev régénérable (`node_modules`, `target`…).
    Regenerable,
    /// Outils de dev et données d'applis.
    OutilsApplis,
    Corbeille,
    /// Aucune catégorie n'atteint la moitié, autres fichiers, ou inconnu
    /// (dossier de moins de 1 Mo : l'index n'a pas ses totaux par type).
    Melange,
}

impl Contenu {
    /// Dans l'ordre de la légende.
    pub const TOUS: [Contenu; 8] = [
        Contenu::Medias,
        Contenu::Archives,
        Contenu::Documents,
        Contenu::Bases,
        Contenu::Regenerable,
        Contenu::OutilsApplis,
        Contenu::Corbeille,
        Contenu::Melange,
    ];

    /// Le libellé de la légende.
    pub fn libelle(self) -> &'static str {
        match self {
            Contenu::Medias => "Vidéos, audio, images",
            Contenu::Archives => "Archives, ISO, paquets",
            Contenu::Documents => "Documents",
            Contenu::Bases => "Bases",
            Contenu::Regenerable => "Caches et dev régénérable",
            Contenu::OutilsApplis => "Outils et applis",
            Contenu::Corbeille => "Corbeille",
            Contenu::Melange => "Mélangé",
        }
    }

    /// Le libellé court : petit écran, et dans les blocs sans couleur.
    pub fn court(self) -> &'static str {
        match self {
            Contenu::Medias => "Médias",
            Contenu::Archives => "Archives",
            Contenu::Documents => "Docs",
            Contenu::Bases => "Bases",
            Contenu::Regenerable => "Régénérable",
            Contenu::OutilsApplis => "Applis",
            Contenu::Corbeille => "Corbeille",
            Contenu::Melange => "Mélangé",
        }
    }

    pub fn de_type(t: TypeFichier) -> Self {
        match t {
            TypeFichier::Video | TypeFichier::Audio | TypeFichier::Image => Contenu::Medias,
            TypeFichier::Archive | TypeFichier::ImageDisque | TypeFichier::Paquet => {
                Contenu::Archives
            }
            TypeFichier::Document => Contenu::Documents,
            TypeFichier::BaseDeDonnees => Contenu::Bases,
            TypeFichier::Autre => Contenu::Melange,
        }
    }

    pub fn de_usage(u: Usage) -> Self {
        match u {
            Usage::Caches | Usage::DevRegenerable => Contenu::Regenerable,
            Usage::OutilsDev | Usage::DonneesApplis => Contenu::OutilsApplis,
            Usage::Corbeille => Contenu::Corbeille,
        }
    }

    pub fn de_categorie(c: Categorie) -> Self {
        match c {
            Categorie::Usage(u) => Contenu::de_usage(u),
            Categorie::Type(t) => Contenu::de_type(t),
        }
    }
}

/// Ce qu'un dossier contient surtout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Principal {
    /// La couleur du bloc : la catégorie en tête si elle fait au moins la
    /// moitié de la taille, sinon [`Contenu::Melange`].
    pub contenu: Contenu,
    /// La catégorie en tête (hors « autres fichiers ») et sa part, en %.
    /// `None` : rien de reconnu.
    pub en_tete: Option<(Contenu, u8)>,
}

/// La part minimale de la catégorie en tête pour colorer le bloc (validé
/// par l'utilisateur, 2026-12-11) : en dessous, il est « Mélangé ».
pub const SEUIL_PRINCIPAL: u64 = 50;

impl Principal {
    /// Un contenu tout entier d'une seule catégorie (un fichier, une zone).
    pub fn entier(contenu: Contenu) -> Self {
        Self {
            contenu,
            en_tete: (contenu != Contenu::Melange).then_some((contenu, 100)),
        }
    }

    /// Rien de connu (dossier sans totaux par type, petits fichiers).
    pub const INCONNU: Principal = Principal {
        contenu: Contenu::Melange,
        en_tete: None,
    };

    /// D'après la répartition d'un dossier : ses parts réunies par couleur.
    pub fn de(repartition: &Repartition) -> Self {
        if let Some(usage) = repartition.dans {
            return Self::entier(Contenu::de_usage(usage));
        }
        let mut totaux: Vec<(Contenu, u64)> = Vec::new();
        for part in &repartition.parts {
            let contenu = Contenu::de_categorie(part.categorie);
            match totaux.iter_mut().find(|(c, _)| *c == contenu) {
                Some((_, t)) => *t += part.taille,
                None => totaux.push((contenu, part.taille)),
            }
        }
        // Les « autres fichiers » ne sont jamais en tête : ils ne disent rien.
        let en_tete = totaux
            .iter()
            .filter(|(c, _)| *c != Contenu::Melange)
            .max_by_key(|(_, t)| *t)
            .copied();
        let total = repartition.total.max(1);
        let part = |t: u64| u8::try_from(u128::from(t) * 100 / u128::from(total)).unwrap_or(100);
        match en_tete {
            Some((contenu, t)) if t > 0 => Self {
                contenu: if u128::from(t) * 100 >= u128::from(SEUIL_PRINCIPAL) * u128::from(total) {
                    contenu
                } else {
                    Contenu::Melange
                },
                en_tete: Some((contenu, part(t))),
            },
            _ => Self::INCONNU,
        }
    }
}

/// Les rangs des lignes non vides, de la plus grosse à la plus petite
/// (l'ordre de la treemap, quel que soit le tri de l'Explorateur).
pub fn ordre(lignes: &[Ligne]) -> Vec<usize> {
    let mut ordre: Vec<usize> = (0..lignes.len())
        .filter(|&i| lignes[i].taille() > 0)
        .collect();
    // `sort_by_key` garde l'ordre d'origine à égalité (tri « stable »).
    ordre.sort_by_key(|&i| std::cmp::Reverse(lignes[i].taille()));
    ordre
}

/// Rapport hauteur / largeur d'une case du terminal (approximatif).
const RAPPORT_CASE: f64 = 2.0;

/// Un rectangle en nombres à virgule, en unités visuelles.
#[derive(Debug, Clone, Copy)]
struct Zone {
    x: f64,
    y: f64,
    largeur: f64,
    hauteur: f64,
}

/// Dispose des éléments de tailles `tailles` (du plus gros au plus petit) dans
/// `zone`. Renvoie un rectangle par élément, dans le même ordre. Un élément
/// trop petit pour occuper une case reçoit un rectangle vide (largeur ou
/// hauteur 0) : il n'est pas affiché.
///
/// Les rectangles ne se chevauchent jamais et, mis ensemble, couvrent toute
/// la zone (si au moins une taille est non nulle).
pub fn disposer(tailles: &[u64], zone: Rect) -> Vec<Rect> {
    let total: u64 = tailles.iter().sum();
    let mut resultat = vec![Rect::new(zone.x, zone.y, 0, 0); tailles.len()];
    if total == 0 || zone.width == 0 || zone.height == 0 {
        return resultat;
    }
    let visuelle = Zone {
        x: 0.0,
        y: 0.0,
        largeur: f64::from(zone.width),
        hauteur: f64::from(zone.height) * RAPPORT_CASE,
    };
    // Chaque taille devient une surface, en unités visuelles.
    let echelle = visuelle.largeur * visuelle.hauteur / total as f64;
    let surfaces: Vec<f64> = tailles.iter().map(|&t| t as f64 * echelle).collect();

    let mut zones = vec![None; tailles.len()];
    remplir(&surfaces, 0, visuelle, &mut zones);

    for (i, z) in zones.into_iter().enumerate() {
        if let Some(z) = z {
            resultat[i] = vers_cases(z, zone);
        }
    }
    resultat
}

/// Remplit `zone` avec les surfaces à partir de l'indice `debut`, rangée par
/// rangée. Les surfaces nulles reçoivent `None`.
fn remplir(surfaces: &[f64], mut debut: usize, mut zone: Zone, sortie: &mut [Option<Zone>]) {
    while debut < surfaces.len() && surfaces[debut] > 0.0 {
        // Une rangée s'étend le long du petit côté de la zone.
        let cote = zone.largeur.min(zone.hauteur);
        let mut fin = debut + 1;
        while fin < surfaces.len()
            && surfaces[fin] > 0.0
            && pire_rapport(&surfaces[debut..=fin], cote)
                <= pire_rapport(&surfaces[debut..fin], cote)
        {
            fin += 1;
        }
        zone = poser_rangee(&surfaces[debut..fin], debut, zone, sortie);
        debut = fin;
    }
}

/// Le plus mauvais rapport largeur/hauteur des blocs d'une rangée posée le
/// long d'un côté de longueur `cote` (1 = carré parfait ; plus c'est grand,
/// plus le bloc le plus allongé l'est).
fn pire_rapport(rangee: &[f64], cote: f64) -> f64 {
    let somme: f64 = rangee.iter().sum();
    let (min, max) = rangee.iter().fold((f64::MAX, 0.0_f64), |(min, max), &s| {
        (min.min(s), max.max(s))
    });
    let cote2 = cote * cote;
    let somme2 = somme * somme;
    (cote2 * max / somme2).max(somme2 / (cote2 * min))
}

/// Pose une rangée le long du petit côté et renvoie la zone qui reste.
fn poser_rangee(rangee: &[f64], debut: usize, zone: Zone, sortie: &mut [Option<Zone>]) -> Zone {
    let somme: f64 = rangee.iter().sum();
    if zone.largeur >= zone.hauteur {
        // Zone plus large que haute : une colonne à gauche, blocs empilés.
        let epaisseur = somme / zone.hauteur;
        let mut y = zone.y;
        for (k, &s) in rangee.iter().enumerate() {
            let hauteur = s / epaisseur;
            sortie[debut + k] = Some(Zone {
                x: zone.x,
                y,
                largeur: epaisseur,
                hauteur,
            });
            y += hauteur;
        }
        Zone {
            x: zone.x + epaisseur,
            largeur: zone.largeur - epaisseur,
            ..zone
        }
    } else {
        // Zone plus haute que large : une ligne en haut, blocs côte à côte.
        let epaisseur = somme / zone.largeur;
        let mut x = zone.x;
        for (k, &s) in rangee.iter().enumerate() {
            let largeur = s / epaisseur;
            sortie[debut + k] = Some(Zone {
                x,
                y: zone.y,
                largeur,
                hauteur: epaisseur,
            });
            x += largeur;
        }
        Zone {
            y: zone.y + epaisseur,
            hauteur: zone.hauteur - epaisseur,
            ..zone
        }
    }
}

/// Convertit une zone visuelle en cases du terminal. On arrondit les
/// **bords** (et non la largeur) : deux blocs voisins partagent alors
/// exactement le même bord, sans trou ni chevauchement.
fn vers_cases(z: Zone, ecran: Rect) -> Rect {
    let bord_x = |v: f64| (v.round() as u16).min(ecran.width);
    let bord_y = |v: f64| ((v / RAPPORT_CASE).round() as u16).min(ecran.height);
    let (x0, x1) = (bord_x(z.x), bord_x(z.x + z.largeur));
    let (y0, y1) = (bord_y(z.y), bord_y(z.y + z.hauteur));
    Rect::new(
        ecran.x + x0,
        ecran.y + y0,
        x1.saturating_sub(x0),
        y1.saturating_sub(y0),
    )
}

/// Une bande d'une seule rangée (en bas de l'Explorateur) : largeurs
/// proportionnelles aux tailles, qui couvrent toute la largeur.
pub fn bande(tailles: &[u64], zone: Rect) -> Vec<Rect> {
    let total: u64 = tailles.iter().sum();
    let mut cumul = 0u64;
    tailles
        .iter()
        .map(|&t| {
            // Bords arrondis, comme pour la treemap : pas de trou entre blocs.
            let bord = |c: u64| {
                if total == 0 {
                    0
                } else {
                    (u128::from(c) * u128::from(zone.width) / u128::from(total)) as u16
                }
            };
            let x0 = bord(cumul);
            cumul += t;
            let x1 = bord(cumul);
            Rect::new(zone.x + x0, zone.y, x1 - x0, zone.height)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repartition::Part;

    fn repartition(total: u64, parts: &[(Categorie, u64)]) -> Repartition {
        Repartition {
            total,
            parts: parts
                .iter()
                .map(|&(categorie, taille)| Part {
                    categorie,
                    taille,
                    dossiers: 0,
                })
                .collect(),
            dans: None,
        }
    }

    #[test]
    fn un_dossier_prend_la_couleur_de_sa_categorie_si_elle_fait_au_moins_la_moitie() {
        let video = Categorie::Type(TypeFichier::Video);
        let image = Categorie::Type(TypeFichier::Image);
        let doc = Categorie::Type(TypeFichier::Document);

        // Vidéos 30 + images 25 : les médias font 55 %, la couleur est la leur.
        let r = repartition(100, &[(video, 30), (image, 25), (doc, 45)]);
        assert_eq!(
            Principal::de(&r),
            Principal {
                contenu: Contenu::Medias,
                en_tete: Some((Contenu::Medias, 55)),
            }
        );
        // Tout juste la moitié : encore la sienne.
        let r = repartition(100, &[(doc, 50), (video, 50)]);
        assert_ne!(Principal::de(&r).contenu, Contenu::Melange);
        // 49 % au plus : mélangé, mais la catégorie en tête est dite.
        let archive = Categorie::Type(TypeFichier::Archive);
        let r = repartition(100, &[(doc, 49), (video, 30), (archive, 21)]);
        assert_eq!(
            Principal::de(&r),
            Principal {
                contenu: Contenu::Melange,
                en_tete: Some((Contenu::Documents, 49)),
            }
        );
    }

    #[test]
    fn les_autres_fichiers_ne_sont_jamais_en_tete() {
        let autre = Categorie::Type(TypeFichier::Autre);
        let doc = Categorie::Type(TypeFichier::Document);

        let r = repartition(100, &[(autre, 80), (doc, 20)]);

        assert_eq!(
            Principal::de(&r),
            Principal {
                contenu: Contenu::Melange,
                en_tete: Some((Contenu::Documents, 20)),
            }
        );
        assert_eq!(
            Principal::de(&repartition(100, &[(autre, 100)])),
            Principal::INCONNU
        );
    }

    #[test]
    fn un_dossier_dans_une_zone_reconnue_prend_la_couleur_de_son_usage() {
        let mut r = repartition(100, &[(Categorie::Type(TypeFichier::Video), 100)]);
        r.dans = Some(Usage::Caches);

        assert_eq!(Principal::de(&r), Principal::entier(Contenu::Regenerable));
    }

    #[test]
    fn les_quatorze_categories_tombent_dans_les_huit_couleurs() {
        assert_eq!(Contenu::de_type(TypeFichier::Paquet), Contenu::Archives);
        assert_eq!(
            Contenu::de_type(TypeFichier::ImageDisque),
            Contenu::Archives
        );
        assert_eq!(Contenu::de_type(TypeFichier::Audio), Contenu::Medias);
        assert_eq!(Contenu::de_type(TypeFichier::BaseDeDonnees), Contenu::Bases);
        assert_eq!(
            Contenu::de_usage(Usage::DevRegenerable),
            Contenu::Regenerable
        );
        assert_eq!(
            Contenu::de_usage(Usage::DonneesApplis),
            Contenu::OutilsApplis
        );
        assert_eq!(Contenu::de_usage(Usage::Corbeille), Contenu::Corbeille);
        // Chaque couleur a son libellé court, assez court pour un petit bloc.
        for c in Contenu::TOUS {
            assert!(c.court().chars().count() <= 11, "{c:?}");
        }
    }

    #[test]
    fn m_fait_le_tour_des_trois_couleurs() {
        let mut c = Coloration::default();
        let mut vues = Vec::new();
        for _ in 0..3 {
            vues.push(c);
            c = c.suivante();
        }
        assert_eq!(c, Coloration::Risque);
        assert_eq!(
            vues,
            [Coloration::Risque, Coloration::Contenu, Coloration::Age]
        );
    }

    fn surface(r: &Rect) -> u32 {
        u32::from(r.width) * u32::from(r.height)
    }

    /// Vérifie qu'aucune case n'est couverte deux fois, et que toutes le sont.
    fn verifier_pavage(rects: &[Rect], zone: Rect) {
        let mut couverte = vec![0u8; usize::from(zone.width) * usize::from(zone.height)];
        for r in rects {
            assert!(
                r.x >= zone.x && r.right() <= zone.right(),
                "{r:?} sort de {zone:?}"
            );
            assert!(
                r.y >= zone.y && r.bottom() <= zone.bottom(),
                "{r:?} sort de {zone:?}"
            );
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    let i =
                        usize::from(y - zone.y) * usize::from(zone.width) + usize::from(x - zone.x);
                    couverte[i] += 1;
                }
            }
        }
        assert!(couverte.iter().all(|&n| n == 1), "trou ou chevauchement");
    }

    #[test]
    fn les_blocs_pavent_la_zone_sans_trou_ni_chevauchement() {
        let zone = Rect::new(3, 2, 97, 31);
        for tailles in [
            vec![100],
            vec![50, 50],
            vec![300, 260, 210, 140, 130, 84, 55, 41, 12, 3],
            vec![1_000_000, 7, 3, 1],
        ] {
            let rects = disposer(&tailles, zone);

            assert_eq!(rects.len(), tailles.len());
            verifier_pavage(&rects, zone);
        }
    }

    #[test]
    fn la_surface_est_proportionnelle_a_la_taille() {
        let zone = Rect::new(0, 0, 100, 40);
        let tailles = [400, 300, 200, 100];

        let rects = disposer(&tailles, zone);

        let total = f64::from(surface(&zone));
        for (r, t) in rects.iter().zip(tailles) {
            let attendu = total * t as f64 / 1000.0;
            let ecart = (f64::from(surface(r)) - attendu).abs() / attendu;
            assert!(ecart < 0.1, "{r:?} : {} au lieu de {attendu}", surface(r));
        }
    }

    #[test]
    fn des_tailles_egales_donnent_des_blocs_qui_paraissent_carres() {
        // 4 tailles égales dans 80 × 20 cases (80 × 40 en unités visuelles) :
        // quatre blocs de 20 × 20 cases chacun… ou 40 × 10 ; on veut le plus
        // carré à l'œil, soit 20 cases de large pour 10 de haut.
        let rects = disposer(&[1, 1, 1, 1], Rect::new(0, 0, 80, 20));

        for r in &rects {
            let rapport = f64::from(r.width) / (f64::from(r.height) * RAPPORT_CASE);
            assert!((0.5..=2.0).contains(&rapport), "{r:?} trop allongé");
        }
    }

    #[test]
    fn un_element_minuscule_n_est_pas_affiche_et_les_tailles_nulles_non_plus() {
        let rects = disposer(&[1_000_000_000, 1, 0], Rect::new(0, 0, 40, 10));

        assert_eq!(surface(&rects[0]), 400);
        assert_eq!(surface(&rects[1]), 0);
        assert_eq!(surface(&rects[2]), 0);
    }

    #[test]
    fn rien_a_disposer_ou_zone_vide() {
        assert!(
            disposer(&[0, 0], Rect::new(0, 0, 10, 10))
                .iter()
                .all(|r| surface(r) == 0)
        );
        assert!(
            disposer(&[5], Rect::new(0, 0, 0, 10))
                .iter()
                .all(|r| surface(r) == 0)
        );
    }

    #[test]
    fn la_bande_couvre_toute_la_largeur_proportionnellement() {
        let zone = Rect::new(2, 5, 100, 1);

        let rects = bande(&[50, 30, 20], zone);

        assert_eq!(
            rects.iter().map(|r| r.width).collect::<Vec<_>>(),
            [50, 30, 20]
        );
        verifier_pavage(&rects, zone);
    }
}

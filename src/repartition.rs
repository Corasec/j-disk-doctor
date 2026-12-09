//! Répartition de l'espace d'un dossier par catégorie (E2-7, D-50).
//!
//! Deux sortes de catégories :
//!
//! - les **usages** que jdd reconnaît déjà : caches (règles), dossiers
//!   régénérables des projets (`node_modules`, `target`…), outils de
//!   développement (SDK, versions de Node…), corbeilles, données d'applis ;
//! - pour tout le reste, le **type de fichier** (vidéos, images, archives…),
//!   d'après les totaux par type que le scan enregistre dans l'index.
//!
//! Un usage dans un autre (un cache dans des données d'applis) garde sa
//! part : chaque zone ne compte que ce qui n'est pas dans une zone plus
//! précise. Les types comptent ce qui n'est dans aucune zone.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::types::{TaillesParType, TypeFichier};

/// Ce que jdd reconnaît par son usage. L'ordre départage deux zones au même
/// chemin : la première l'emporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Usage {
    Caches,
    DevRegenerable,
    Corbeille,
    OutilsDev,
    DonneesApplis,
}

impl Usage {
    pub const TOUS: [Usage; 5] = [
        Usage::Caches,
        Usage::DevRegenerable,
        Usage::Corbeille,
        Usage::OutilsDev,
        Usage::DonneesApplis,
    ];

    pub fn libelle(self) -> &'static str {
        match self {
            Usage::Caches => "Caches",
            Usage::DevRegenerable => "Dev régénérable",
            Usage::Corbeille => "Corbeille",
            Usage::OutilsDev => "Outils de dev",
            Usage::DonneesApplis => "Données d'applis",
        }
    }

    /// Le libellé pour une fiche étroite (10 colonnes au plus).
    pub fn court(self) -> &'static str {
        match self {
            Usage::Caches => "Caches",
            Usage::DevRegenerable => "Dev régén.",
            Usage::Corbeille => "Corbeille",
            Usage::OutilsDev => "Outils dev",
            Usage::DonneesApplis => "Applis",
        }
    }

    /// Où en savoir plus.
    pub fn onglet(self) -> &'static str {
        match self {
            Usage::Caches => "onglet 4 Caches",
            Usage::DevRegenerable | Usage::OutilsDev => "onglet 5 Dev",
            Usage::Corbeille => "touche c",
            Usage::DonneesApplis => "onglet 9 Applis",
        }
    }
}

/// Une catégorie de la répartition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Categorie {
    Usage(Usage),
    Type(TypeFichier),
}

impl Categorie {
    pub fn libelle(self) -> &'static str {
        match self {
            Categorie::Usage(u) => u.libelle(),
            Categorie::Type(t) => t.libelle_pluriel(),
        }
    }

    /// Le libellé pour une fiche étroite (10 colonnes au plus).
    pub fn court(self) -> &'static str {
        match self {
            Categorie::Usage(u) => u.court(),
            Categorie::Type(TypeFichier::ImageDisque) => "Img disque",
            Categorie::Type(TypeFichier::BaseDeDonnees) => "Bases",
            Categorie::Type(t) => t.libelle_pluriel(),
        }
    }
}

/// Un dossier reconnu par son usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub chemin: PathBuf,
    /// Son identifiant dans l'index, pour retrouver ses totaux par type.
    pub id: Option<i64>,
    pub usage: Usage,
    pub taille: u64,
}

/// Une ligne de la répartition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub categorie: Categorie,
    pub taille: u64,
    /// Pour un usage : le nombre de dossiers reconnus.
    pub dossiers: usize,
}

/// La répartition d'un dossier, de la plus grosse part à la plus petite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repartition {
    pub total: u64,
    pub parts: Vec<Part>,
    /// Le dossier est lui-même dans une zone reconnue (ou en est une) :
    /// la répartition ne montre alors que les types de fichiers.
    pub dans: Option<Usage>,
}

/// Tout ce qu'il faut pour répartir n'importe quel dossier de l'index sans
/// le relire : les zones reconnues et les totaux par type.
#[derive(Debug, Clone, Default)]
pub struct Repartitions {
    /// Triées par chemin : le contenu d'un dossier suit le dossier.
    zones: Vec<Zone>,
    /// La zone qui contient chaque zone, s'il y en a une.
    parent: Vec<Option<usize>>,
    /// Ce que chaque zone compte vraiment : sa taille, moins les zones
    /// qu'elle contient directement.
    propre: Vec<u64>,
    types: HashMap<i64, TaillesParType>,
}

impl Repartitions {
    pub fn nouvelles(mut zones: Vec<Zone>, types: HashMap<i64, TaillesParType>) -> Self {
        // `PathBuf` se compare élément par élément : `/a/b` vient juste
        // après `/a`, avant `/a-b`. Deux zones au même chemin : l'usage le
        // plus précis (le premier de `Usage`) est gardé.
        zones.sort_by(|a, b| a.chemin.cmp(&b.chemin).then(a.usage.cmp(&b.usage)));
        zones.dedup_by(|suivante, gardee| suivante.chemin == gardee.chemin);

        let mut parent = vec![None; zones.len()];
        let mut propre: Vec<u64> = zones.iter().map(|z| z.taille).collect();
        // Une pile des zones ouvertes : celle du haut contient la suivante,
        // ou alors on la referme.
        let mut pile: Vec<usize> = Vec::new();
        for i in 0..zones.len() {
            while let Some(&haut) = pile.last() {
                if zones[i].chemin.starts_with(&zones[haut].chemin) {
                    break;
                }
                pile.pop();
            }
            if let Some(&haut) = pile.last() {
                parent[i] = Some(haut);
                propre[haut] = propre[haut].saturating_sub(zones[i].taille);
            }
            pile.push(i);
        }
        Self {
            zones,
            parent,
            propre,
            types,
        }
    }

    /// L'index a-t-il des totaux par type (version 7 et plus, non vide) ?
    pub fn a_des_types(&self) -> bool {
        !self.types.is_empty()
    }

    /// Le nombre de zones reconnues (pour les tests et les messages).
    pub fn nombre_de_zones(&self) -> usize {
        self.zones.len()
    }

    /// La répartition du dossier `chemin` (identifiant `id`, `total` octets
    /// sur le disque). `None` s'il n'a pas de totaux par type : moins de
    /// 1 Mo, ou index d'avant la version 7.
    pub fn pour(&self, chemin: &Path, id: i64, total: u64) -> Option<Repartition> {
        let mut types = *self.types.get(&id)?;

        // Dans une zone reconnue (ou une zone lui-même) : les types seuls.
        if let Some(zone) = self.zone_qui_contient(chemin) {
            return Some(assembler(total, Vec::new(), types, Some(zone.usage)));
        }

        // Les zones du dossier se suivent dans la liste triée.
        let debut = self.zones.partition_point(|z| z.chemin.as_path() < chemin);
        let mut usages: Vec<Part> = Vec::new();
        for i in debut..self.zones.len() {
            let zone = &self.zones[i];
            if !zone.chemin.starts_with(chemin) {
                break;
            }
            let categorie = Categorie::Usage(zone.usage);
            match usages.iter_mut().find(|p| p.categorie == categorie) {
                Some(part) => {
                    part.taille += self.propre[i];
                    part.dossiers += 1;
                }
                None => usages.push(Part {
                    categorie,
                    taille: self.propre[i],
                    dossiers: 1,
                }),
            }
            // Une zone la plus haute dans ce dossier : son contenu sort des
            // types. Sans totaux par type (moins de 1 Mo), on la retire des
            // « autres ».
            let la_plus_haute = self.parent[i].is_none_or(|p| p < debut);
            if la_plus_haute {
                match zone.id.and_then(|id| self.types.get(&id)) {
                    Some(siens) => types.retirer(siens),
                    None => {
                        let mut seul = TaillesParType::default();
                        seul.ajouter(TypeFichier::Autre, zone.taille);
                        types.retirer(&seul);
                    }
                }
            }
        }
        Some(assembler(total, usages, types, None))
    }

    fn zone_qui_contient(&self, chemin: &Path) -> Option<&Zone> {
        chemin.ancestors().find_map(|ancetre| {
            self.zones
                .binary_search_by(|z| z.chemin.as_path().cmp(ancetre))
                .ok()
                .map(|i| &self.zones[i])
        })
    }
}

/// Les parts, triées ; ce qui n'est compté nulle part (la place des
/// dossiers eux-mêmes) rejoint « Autres ».
fn assembler(
    total: u64,
    mut parts: Vec<Part>,
    types: TaillesParType,
    dans: Option<Usage>,
) -> Repartition {
    parts.retain(|p| p.taille > 0);
    let compte: u64 = parts.iter().map(|p| p.taille).sum::<u64>() + types.total();
    let mut types = types;
    types.ajouter(TypeFichier::Autre, total.saturating_sub(compte));
    parts.extend(types.non_nuls().map(|(t, taille)| Part {
        categorie: Categorie::Type(t),
        taille,
        dossiers: 0,
    }));
    // Du plus gros au plus petit ; à égalité, l'ordre des catégories.
    parts.sort_by_key(|p| std::cmp::Reverse(p.taille));
    Repartition { total, parts, dans }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MO: u64 = 1024 * 1024;

    fn types(liste: &[(TypeFichier, u64)]) -> TaillesParType {
        let mut t = TaillesParType::default();
        for &(type_fichier, taille) in liste {
            t.ajouter(type_fichier, taille);
        }
        t
    }

    fn zone(chemin: &str, id: i64, usage: Usage, taille: u64) -> Zone {
        Zone {
            chemin: chemin.into(),
            id: Some(id),
            usage,
            taille,
        }
    }

    fn taille_de(r: &Repartition, categorie: Categorie) -> u64 {
        r.parts
            .iter()
            .find(|p| p.categorie == categorie)
            .map_or(0, |p| p.taille)
    }

    /// `/home/ana` : 100 Mo de vidéos, 30 Mo d'images, 20 Mo d'autres ; dont
    /// un cache de 25 Mo (20 Mo d'images, 5 Mo d'autres) et un `node_modules`
    /// de 15 Mo (d'autres).
    fn exemple() -> Repartitions {
        let mut tous = HashMap::new();
        tous.insert(
            1,
            types(&[
                (TypeFichier::Video, 100 * MO),
                (TypeFichier::Image, 30 * MO),
                (TypeFichier::Autre, 20 * MO),
            ]),
        );
        tous.insert(
            2,
            types(&[(TypeFichier::Image, 20 * MO), (TypeFichier::Autre, 5 * MO)]),
        );
        tous.insert(3, types(&[(TypeFichier::Autre, 15 * MO)]));
        Repartitions::nouvelles(
            vec![
                zone(
                    "/home/ana/projet-a/node_modules",
                    3,
                    Usage::DevRegenerable,
                    15 * MO,
                ),
                zone("/home/ana/.cache", 2, Usage::Caches, 25 * MO),
            ],
            tous,
        )
    }

    #[test]
    fn les_usages_sortent_des_types() {
        let r = exemple().pour(Path::new("/home/ana"), 1, 150 * MO).unwrap();

        assert_eq!(taille_de(&r, Categorie::Type(TypeFichier::Video)), 100 * MO);
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::Caches)), 25 * MO);
        assert_eq!(
            taille_de(&r, Categorie::Usage(Usage::DevRegenerable)),
            15 * MO
        );
        // Les images du cache n'en sont plus, ni les autres du node_modules.
        assert_eq!(taille_de(&r, Categorie::Type(TypeFichier::Image)), 10 * MO);
        assert_eq!(taille_de(&r, Categorie::Type(TypeFichier::Autre)), 0);
        // De la plus grosse part à la plus petite, et rien de perdu.
        assert_eq!(r.parts[0].categorie, Categorie::Type(TypeFichier::Video));
        assert!(r.parts.windows(2).all(|p| p[0].taille >= p[1].taille));
        assert_eq!(r.parts.iter().map(|p| p.taille).sum::<u64>(), 150 * MO);
    }

    #[test]
    fn la_place_des_dossiers_eux_memes_rejoint_les_autres() {
        let r = exemple()
            .pour(Path::new("/home/ana"), 1, 150 * MO + 8192)
            .unwrap();
        assert_eq!(taille_de(&r, Categorie::Type(TypeFichier::Autre)), 8192);
    }

    #[test]
    fn dans_une_zone_seuls_les_types_comptent() {
        let r = exemple()
            .pour(Path::new("/home/ana/.cache"), 2, 25 * MO)
            .unwrap();
        assert_eq!(r.dans, Some(Usage::Caches));
        assert_eq!(taille_de(&r, Categorie::Type(TypeFichier::Image)), 20 * MO);
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::Caches)), 0);
    }

    #[test]
    fn un_usage_dans_un_autre_garde_sa_part() {
        // Données d'applis de 40 Mo, dont un cache de 10 Mo.
        let mut tous = HashMap::new();
        tous.insert(1, types(&[(TypeFichier::Autre, 50 * MO)]));
        tous.insert(2, types(&[(TypeFichier::Autre, 40 * MO)]));
        tous.insert(3, types(&[(TypeFichier::Autre, 10 * MO)]));
        let r = Repartitions::nouvelles(
            vec![
                zone(
                    "/home/ana/.local/share/appli",
                    2,
                    Usage::DonneesApplis,
                    40 * MO,
                ),
                zone(
                    "/home/ana/.local/share/appli/cache",
                    3,
                    Usage::Caches,
                    10 * MO,
                ),
            ],
            tous,
        )
        .pour(Path::new("/home/ana"), 1, 50 * MO)
        .unwrap();

        assert_eq!(
            taille_de(&r, Categorie::Usage(Usage::DonneesApplis)),
            30 * MO
        );
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::Caches)), 10 * MO);
        assert_eq!(taille_de(&r, Categorie::Type(TypeFichier::Autre)), 10 * MO);
    }

    #[test]
    fn deux_zones_au_meme_chemin_ne_comptent_qu_une_fois() {
        let mut tous = HashMap::new();
        tous.insert(1, types(&[(TypeFichier::Autre, 20 * MO)]));
        tous.insert(2, types(&[(TypeFichier::Autre, 8 * MO)]));
        let reps = Repartitions::nouvelles(
            vec![
                zone("/home/ana/.gradle", 2, Usage::DonneesApplis, 8 * MO),
                zone("/home/ana/.gradle", 2, Usage::Caches, 8 * MO),
            ],
            tous,
        );
        assert_eq!(reps.nombre_de_zones(), 1);
        let r = reps.pour(Path::new("/home/ana"), 1, 20 * MO).unwrap();
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::Caches)), 8 * MO);
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::DonneesApplis)), 0);
    }

    #[test]
    fn un_voisin_au_nom_proche_n_est_pas_dedans() {
        // `/home/ana-b` n'est pas dans `/home/ana`.
        let mut tous = HashMap::new();
        tous.insert(1, types(&[(TypeFichier::Autre, 10 * MO)]));
        let r = Repartitions::nouvelles(
            vec![zone("/home/ana-b/.cache", 9, Usage::Caches, 5 * MO)],
            tous,
        )
        .pour(Path::new("/home/ana"), 1, 10 * MO)
        .unwrap();
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::Caches)), 0);
        assert_eq!(r.dans, None);
    }

    #[test]
    fn une_petite_zone_sans_types_sort_des_autres() {
        let mut tous = HashMap::new();
        tous.insert(
            1,
            types(&[(TypeFichier::Video, 5 * MO), (TypeFichier::Autre, MO)]),
        );
        let petite = Zone {
            chemin: "/home/ana/.cache/vignettes".into(),
            id: None,
            usage: Usage::Caches,
            taille: 300_000,
        };
        let r = Repartitions::nouvelles(vec![petite], tous)
            .pour(Path::new("/home/ana"), 1, 6 * MO)
            .unwrap();
        assert_eq!(taille_de(&r, Categorie::Usage(Usage::Caches)), 300_000);
        assert_eq!(
            taille_de(&r, Categorie::Type(TypeFichier::Autre)),
            MO - 300_000
        );
    }

    #[test]
    fn sans_totaux_par_type_pas_de_repartition() {
        assert_eq!(exemple().pour(Path::new("/home/ana/petit"), 42, 4096), None);
    }

    #[test]
    fn les_libelles_courts_tiennent_en_dix_colonnes() {
        use unicode_width::UnicodeWidthStr;
        let toutes = Usage::TOUS
            .into_iter()
            .map(Categorie::Usage)
            .chain(TypeFichier::TOUS.into_iter().map(Categorie::Type));
        for c in toutes {
            assert!(c.court().width() <= 10, "{}", c.court());
        }
    }
}

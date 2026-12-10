//! L'onglet Gros fichiers (E2-4) : les plus gros fichiers de l'index, filtrés
//! par type, taille et âge.

use std::collections::HashMap;
use std::path::PathBuf;

use super::curseur::Curseur;
use crate::index::Index;
use crate::panier::Identite;
use crate::panier::admissibilite::Candidat;
use crate::scan::arbre::Fichier;
use crate::types::TypeFichier;

/// Nombre de fichiers lus dans l'index (les plus gros).
pub const LIMITE: usize = 5_000;

const MO: u64 = 1024 * 1024;
const JOUR: i64 = 24 * 3600;

/// Seuils de taille proposés par le filtre (un clic passe au suivant).
pub const SEUILS_TAILLE: [(u64, &str); 5] = [
    (0, "tous"),
    (100 * MO, "100 Mo"),
    (500 * MO, "500 Mo"),
    (1024 * MO, "1 Go"),
    (5 * 1024 * MO, "5 Go"),
];

/// Seuils d'âge (depuis la dernière modification).
pub const SEUILS_AGE: [(i64, &str); 5] = [
    (0, "tous"),
    (30 * JOUR, "1 mois"),
    (182 * JOUR, "6 mois"),
    (365 * JOUR, "1 an"),
    (730 * JOUR, "2 ans"),
];

/// Ordre de la liste.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TriGros {
    #[default]
    Taille,
    /// Les plus anciens d'abord.
    Age,
    Nom,
}

impl TriGros {
    pub fn suivant(self) -> Self {
        match self {
            TriGros::Taille => TriGros::Age,
            TriGros::Age => TriGros::Nom,
            TriGros::Nom => TriGros::Taille,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            TriGros::Taille => "taille",
            TriGros::Age => "âge",
            TriGros::Nom => "nom",
        }
    }
}

/// Un gros fichier, avec son chemin complet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrosFichier {
    pub chemin: PathBuf,
    pub fichier: Fichier,
    pub type_fichier: TypeFichier,
}

impl GrosFichier {
    pub fn candidat(&self) -> Candidat {
        Candidat {
            chemin: self.chemin.clone(),
            identite: Some(Identite {
                peripherique: self.fichier.peripherique,
                inode: self.fichier.inode,
            }),
            taille: self.fichier.taille_disque,
            est_dossier: false,
            id_dossier: None,
            est_partition: false,
            est_petits_fichiers: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct GrosFichiers {
    tous: Vec<GrosFichier>,
    /// Indices dans `tous` des fichiers qui passent les filtres, dans l'ordre du tri.
    pub visibles: Vec<usize>,
    pub curseur: Curseur,
    /// `None` : tous les types.
    pub type_choisi: Option<TypeFichier>,
    /// Indice dans `SEUILS_TAILLE`.
    pub seuil_taille: usize,
    /// Indice dans `SEUILS_AGE`.
    pub seuil_age: usize,
    pub tri: TriGros,
    pub erreur: Option<String>,
    /// Fichiers partis à la corbeille depuis le scan.
    masques: Vec<PathBuf>,
    /// Les dossiers des corbeilles : leur contenu n'est jamais listé, il se
    /// gère dans la vue corbeille (AUDIT A-11).
    corbeilles: Vec<PathBuf>,
}

impl GrosFichiers {
    /// Lit les plus gros fichiers de l'index. Les filtres choisis sont gardés.
    pub fn charger(&mut self, index: &Index) {
        self.masques.clear();
        match lire(index) {
            Ok(tous) => {
                self.tous = tous;
                self.erreur = None;
            }
            Err(erreur) => {
                self.tous.clear();
                self.erreur = Some(format!(
                    "Lecture de l'index impossible : {}",
                    crate::erreur::chaine(&erreur)
                ));
            }
        }
        self.filtrer();
    }

    /// Recalcule la liste visible selon les filtres et le tri.
    /// Ne plus lister ce qui est dans ces corbeilles.
    pub fn ignorer_corbeilles(&mut self, dossiers: Vec<PathBuf>) {
        self.corbeilles = dossiers;
        self.filtrer();
    }

    pub fn filtrer(&mut self) {
        let maintenant = crate::format::maintenant();
        let taille_min = SEUILS_TAILLE[self.seuil_taille].0;
        let age_min = SEUILS_AGE[self.seuil_age].0;
        let mut visibles: Vec<usize> = (0..self.tous.len())
            .filter(|&i| {
                let g = &self.tous[i];
                self.type_choisi.is_none_or(|t| t == g.type_fichier)
                    && g.fichier.taille_disque >= taille_min
                    && maintenant.saturating_sub(g.fichier.modifie) >= age_min
                    && !self.masques.iter().any(|m| g.chemin.starts_with(m))
                    && !self.corbeilles.iter().any(|c| g.chemin.starts_with(c))
            })
            .collect();
        let tous = &self.tous;
        match self.tri {
            TriGros::Taille => {
                visibles.sort_by_key(|&i| std::cmp::Reverse(tous[i].fichier.taille_disque));
            }
            TriGros::Age => visibles.sort_by_key(|&i| tous[i].fichier.modifie),
            TriGros::Nom => visibles
                .sort_by_cached_key(|&i| tous[i].fichier.nom.to_string_lossy().to_lowercase()),
        }
        self.visibles = visibles;
        self.curseur.assurer_visible(self.visibles.len());
    }

    /// Le `i`-ème fichier visible.
    pub fn ligne(&self, i: usize) -> Option<&GrosFichier> {
        self.visibles.get(i).map(|&j| &self.tous[j])
    }

    pub fn selection(&self) -> Option<&GrosFichier> {
        self.ligne(self.curseur.selection)
    }

    pub fn deplacer(&mut self, delta: isize) {
        self.curseur.deplacer(delta, self.visibles.len());
    }

    pub fn aller(&mut self, ligne: usize) {
        self.curseur.aller(ligne, self.visibles.len());
    }

    /// Nombre de fichiers lus dans l'index (au plus `LIMITE`).
    pub fn nombre_lus(&self) -> usize {
        self.tous.len()
    }

    /// Taille totale des fichiers visibles.
    pub fn total_visible(&self) -> u64 {
        self.visibles
            .iter()
            .map(|&i| self.tous[i].fichier.taille_disque)
            .sum()
    }

    pub fn type_suivant(&mut self) {
        let types = &TypeFichier::TOUS;
        self.type_choisi = match self.type_choisi {
            None => Some(types[0]),
            Some(t) => types
                .iter()
                .position(|&x| x == t)
                .and_then(|i| types.get(i + 1))
                .copied(),
        };
        self.filtrer();
    }

    pub fn taille_suivante(&mut self) {
        self.seuil_taille = (self.seuil_taille + 1) % SEUILS_TAILLE.len();
        self.filtrer();
    }

    pub fn age_suivant(&mut self) {
        self.seuil_age = (self.seuil_age + 1) % SEUILS_AGE.len();
        self.filtrer();
    }

    pub fn tri_suivant(&mut self) {
        self.tri = self.tri.suivant();
        self.filtrer();
    }

    /// Ne plus montrer ces éléments (partis à la corbeille).
    pub fn masquer(&mut self, chemins: &[PathBuf]) {
        self.masques.extend_from_slice(chemins);
        self.filtrer();
    }
}

fn lire(index: &Index) -> anyhow::Result<Vec<GrosFichier>> {
    // Plusieurs fichiers d'un même dossier : son chemin n'est calculé qu'une fois.
    let mut chemins: HashMap<i64, PathBuf> = HashMap::new();
    let mut tous = Vec::new();
    for (id, fichier) in index.plus_gros_fichiers(LIMITE)? {
        let dossier = match chemins.get(&id) {
            Some(chemin) => chemin.clone(),
            None => {
                let chemin = index.chemin(id)?;
                chemins.insert(id, chemin.clone());
                chemin
            }
        };
        let chemin = dossier.join(&fichier.nom);
        tous.push(GrosFichier {
            type_fichier: TypeFichier::de(std::path::Path::new(&fichier.nom)),
            chemin,
            fichier,
        });
    }
    Ok(tous)
}

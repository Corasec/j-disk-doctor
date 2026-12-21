//! Résultat d'un scan en mémoire : un arbre de dossiers avec leurs totaux.
//!
//! Conforme à D-21 : chaque dossier garde ses gros fichiers un par un, et
//! seulement un résumé (nombre, tailles) de ses petits fichiers.

use std::ffi::OsString;

/// Des tailles et des nombres qui s'additionnent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totaux {
    /// Nombre de fichiers (tout ce qui n'est pas un dossier : fichiers,
    /// liens symboliques, sockets…).
    pub fichiers: u64,
    /// Nombre de sous-dossiers.
    pub dossiers: u64,
    /// Somme des tailles « apparentes » des fichiers (ce que dit `ls -l`).
    /// Les dossiers eux-mêmes comptent pour 0, comme avec `du --apparent-size`.
    pub taille_apparente: u64,
    /// Somme des tailles réellement occupées sur le disque (ce que dit `du`).
    /// C'est celle qui compte pour libérer de l'espace.
    pub taille_disque: u64,
}

// Implémenter le trait `AddAssign` permet d'écrire `a += b` avec nos propres types.
impl std::ops::AddAssign for Totaux {
    fn add_assign(&mut self, autre: Totaux) {
        self.fichiers += autre.fichiers;
        self.dossiers += autre.dossiers;
        self.taille_apparente += autre.taille_apparente;
        self.taille_disque += autre.taille_disque;
    }
}

/// Un fichier enregistré individuellement (assez gros pour compter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fichier {
    /// Nom en octets bruts : sous Linux, il n'est pas forcément en UTF-8.
    pub nom: OsString,
    pub taille_apparente: u64,
    pub taille_disque: u64,
    /// Date de modification, en secondes depuis le 1er janvier 1970.
    pub modifie: i64,
    /// Date du dernier accès (peu fiable : voir E1-10).
    pub accede: i64,
    /// Identifiant du propriétaire.
    pub proprietaire: u32,
    pub inode: u64,
    /// Numéro du système de fichiers (avec l'inode : l'identité du fichier).
    pub peripherique: u64,
    /// Date de naissance en nanosecondes, si le système de fichiers la
    /// donne (E4-17, `panier::naissance`).
    pub naissance: Option<i64>,
    /// Nombre de noms (liens physiques) de ce fichier sur le disque.
    pub liens: u64,
}

/// Un dossier et tout ce qu'il contient.
#[derive(Debug, Clone, Default)]
pub struct Dossier {
    pub nom: OsString,
    /// Numéro du système de fichiers et inode : l'identité du dossier, revérifiée
    /// juste avant toute action (règle S-4).
    pub peripherique: u64,
    pub inode: u64,
    /// Date de naissance en nanosecondes, si connue (E4-17).
    pub naissance: Option<i64>,
    /// Totaux de tout le contenu, sous-dossiers compris, plus le dossier lui-même.
    pub totaux: Totaux,
    /// Résumé des petits fichiers situés directement dans ce dossier.
    pub petits_fichiers: Totaux,
    /// Gros fichiers situés directement dans ce dossier.
    pub gros_fichiers: Vec<Fichier>,
    /// Sous-dossiers, du plus lourd au plus léger.
    pub sous_dossiers: Vec<Dossier>,
    /// Date la plus récente trouvée dans ce dossier et dessous
    /// (« est-ce encore vivant ? »).
    pub plus_recent: i64,
    /// Le contenu n'a pas pu être lu (droits insuffisants).
    pub illisible: bool,
    /// Exclu des scans par l'utilisateur (E1-9) : son contenu n'a pas été
    /// parcouru ; seul le dossier lui-même est compté.
    pub exclu: bool,
    /// Instantané non monté (btrfs, ZFS, AUDIT P-3) : comme un dossier
    /// exclu, non parcouru ; `exclu` est vrai aussi.
    pub instantane: bool,
    /// Les fichiers repères situés directement dans ce dossier
    /// (`package.json`, `Cargo.toml`…, voir `dev::reperes`).
    pub reperes: crate::dev::reperes::Reperes,
    /// L'espace de chaque type de fichier, sous-dossiers compris (E2-7).
    /// Gardé seulement pour les dossiers d'au moins `SEUIL_TYPES` et la
    /// racine : une `Box` vide (`None`) ne coûte que 8 octets aux autres.
    pub types: Option<Box<crate::types::TaillesParType>>,
}

/// En dessous de cette taille, un dossier ne garde pas ses totaux par type
/// (ils comptent quand même dans ceux de ses parents) : leur répartition
/// n'intéresse personne, et il y en a des centaines de milliers.
pub const SEUIL_TYPES: u64 = 1024 * 1024;

impl Dossier {
    /// Parcourt l'arbre en profondeur et appelle `visiteur` sur chaque dossier,
    /// avec sa profondeur (0 pour la racine).
    ///
    /// `impl FnMut(&Dossier, usize)` : n'importe quelle fonction ou closure qui
    /// accepte ces paramètres et qui peut modifier ce qu'elle capture.
    pub fn visiter(&self, visiteur: &mut impl FnMut(&Dossier, usize)) {
        self.visiter_depuis(0, visiteur);
    }

    fn visiter_depuis(&self, profondeur: usize, visiteur: &mut impl FnMut(&Dossier, usize)) {
        visiteur(self, profondeur);
        for sous in &self.sous_dossiers {
            sous.visiter_depuis(profondeur + 1, visiteur);
        }
    }

    /// Le sous-dossier direct portant ce nom, s'il existe.
    pub fn sous_dossier(&self, nom: &str) -> Option<&Dossier> {
        self.sous_dossiers.iter().find(|d| d.nom == nom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn additionner_des_totaux_additionne_chaque_champ() {
        let mut a = Totaux {
            fichiers: 1,
            dossiers: 2,
            taille_apparente: 10,
            taille_disque: 4096,
        };

        a += Totaux {
            fichiers: 3,
            dossiers: 1,
            taille_apparente: 5,
            taille_disque: 4096,
        };

        assert_eq!(
            a,
            Totaux {
                fichiers: 4,
                dossiers: 3,
                taille_apparente: 15,
                taille_disque: 8192,
            }
        );
    }

    #[test]
    fn visiter_parcourt_tous_les_dossiers_avec_leur_profondeur() {
        // Préparer : racine → a → b, racine → c
        let arbre = Dossier {
            nom: "racine".into(),
            sous_dossiers: vec![
                Dossier {
                    nom: "a".into(),
                    sous_dossiers: vec![Dossier {
                        nom: "b".into(),
                        ..Dossier::default()
                    }],
                    ..Dossier::default()
                },
                Dossier {
                    nom: "c".into(),
                    ..Dossier::default()
                },
            ],
            ..Dossier::default()
        };

        // Agir
        let mut vus = Vec::new();
        arbre.visiter(&mut |d, p| vus.push((d.nom.to_string_lossy().into_owned(), p)));

        // Vérifier
        let attendu = [("racine", 0), ("a", 1), ("b", 2), ("c", 1)];
        assert_eq!(vus, attendu.map(|(n, p)| (n.to_string(), p)));
    }
}

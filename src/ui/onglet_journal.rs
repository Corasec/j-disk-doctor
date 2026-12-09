//! L'onglet Journal : deux sous-onglets, « Actions » (le journal) et
//! « Évolution » (l'historique des scans, E1-8).

use std::path::PathBuf;

use super::curseur::Curseur;
use crate::historique::{Comparaison, ScanPasse};

/// Les sous-onglets du Journal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SousOngletJournal {
    #[default]
    Actions,
    Evolution,
}

/// L'état du sous-onglet Évolution.
#[derive(Debug, Default)]
pub struct Evolution {
    /// Tous les scans notés, du plus récent au plus ancien.
    pub scans: Vec<ScanPasse>,
    /// Sélection dans la liste des scans de la partition affichée.
    pub curseur: Curseur,
    /// La partition affichée, parmi `points()`.
    pub partition: usize,
    /// Le scan choisi comparé au précédent : ce qui a changé.
    pub comparaison: Option<Comparaison>,
    /// L'espace libéré avec jdd entre ces deux scans (le journal).
    pub libere: Option<u64>,
    pub erreur: Option<String>,
}

impl Evolution {
    /// Les partitions connues de l'historique, celles du scan le plus
    /// récent d'abord.
    pub fn points(&self) -> Vec<PathBuf> {
        let mut points: Vec<PathBuf> = Vec::new();
        for scan in &self.scans {
            for p in &scan.partitions {
                if !points.contains(&p.point) {
                    points.push(p.point.clone());
                }
            }
        }
        points
    }

    /// La partition affichée.
    pub fn point(&self) -> Option<PathBuf> {
        self.points().get(self.partition).cloned()
    }

    /// Les scans qui ont mesuré la partition affichée, du plus récent au
    /// plus ancien : les lignes de la liste.
    pub fn lignes(&self) -> Vec<&ScanPasse> {
        let Some(point) = self.point() else {
            return Vec::new();
        };
        self.scans
            .iter()
            .filter(|s| s.partition(&point).is_some())
            .collect()
    }

    /// Le scan choisi, et celui d'avant (même partition).
    pub fn choisi_et_precedent(&self) -> (Option<&ScanPasse>, Option<&ScanPasse>) {
        let lignes = self.lignes();
        let i = self.curseur.selection;
        (lignes.get(i).copied(), lignes.get(i + 1).copied())
    }

    pub fn deplacer(&mut self, delta: isize) {
        let n = self.lignes().len();
        self.curseur.deplacer(delta, n);
    }

    pub fn aller(&mut self, ligne: usize) {
        let n = self.lignes().len();
        self.curseur.aller(ligne, n);
    }

    /// Passe à la partition suivante (`1`) ou précédente (`-1`), en boucle.
    /// Renvoie `false` s'il n'y en a qu'une.
    pub fn changer_partition(&mut self, delta: isize) -> bool {
        let n = self.points().len();
        if n < 2 {
            return false;
        }
        self.partition = (self.partition as isize + delta).rem_euclid(n as isize) as usize;
        self.curseur = Curseur {
            hauteur: self.curseur.hauteur,
            ..Curseur::default()
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::historique::Partition;

    fn scan(id: i64, points: &[&str]) -> ScanPasse {
        ScanPasse {
            id,
            date: id * 100,
            privilegie: false,
            partitions: points
                .iter()
                .map(|p| Partition {
                    point: PathBuf::from(p),
                    type_fs: "ext4".into(),
                    occupe: 1,
                    capacite: 2,
                    indexe: 1,
                })
                .collect(),
        }
    }

    #[test]
    fn la_liste_ne_montre_que_les_scans_de_la_partition_affichee() {
        let mut e = Evolution {
            scans: vec![
                scan(3, &["/", "/home"]),
                scan(2, &["/"]),
                scan(1, &["/", "/home"]),
            ],
            ..Evolution::default()
        };

        assert_eq!(e.points(), vec![PathBuf::from("/"), PathBuf::from("/home")]);
        assert_eq!(e.lignes().len(), 3);
        e.deplacer(1);
        assert!(e.changer_partition(1));
        assert_eq!(e.curseur.selection, 0, "la sélection repart du plus récent");
        let ids: Vec<i64> = e.lignes().iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![3, 1]);
        let (choisi, precedent) = e.choisi_et_precedent();
        assert_eq!((choisi.unwrap().id, precedent.unwrap().id), (3, 1));
        assert!(e.changer_partition(1), "en boucle");
        assert_eq!(e.partition, 0);
    }

    #[test]
    fn une_seule_partition_ne_change_pas() {
        let mut e = Evolution {
            scans: vec![scan(1, &["/"])],
            ..Evolution::default()
        };
        assert!(!e.changer_partition(1));
        assert_eq!(e.choisi_et_precedent().1, None);
    }
}

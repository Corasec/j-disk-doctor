//! Progression d'un scan, partagée entre les fils de travail et l'affichage.
//!
//! Les compteurs sont des « atomiques » : plusieurs fils peuvent les augmenter
//! en même temps sans verrou et sans se marcher dessus.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Debug, Default)]
pub struct Progression {
    pub fichiers: AtomicU64,
    pub dossiers: AtomicU64,
    pub taille_disque: AtomicU64,
    /// Dossier en cours de lecture, pour l'affichage. `Mutex` : un seul fil à
    /// la fois peut le modifier ou le lire.
    pub dossier_courant: Mutex<PathBuf>,
    /// Mis à `true` pour demander l'arrêt du scan.
    pub annule: AtomicBool,
}

/// Un instantané des compteurs, facile à afficher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Etat {
    pub fichiers: u64,
    pub dossiers: u64,
    pub taille_disque: u64,
}

impl Progression {
    /// Ajoute ce qui a été trouvé dans un dossier.
    pub fn ajouter(&self, fichiers: u64, dossiers: u64, taille_disque: u64) {
        // `Relaxed` : on veut seulement des additions justes, pas d'ordre
        // particulier entre les fils. C'est le mode le plus rapide.
        self.fichiers.fetch_add(fichiers, Ordering::Relaxed);
        self.dossiers.fetch_add(dossiers, Ordering::Relaxed);
        self.taille_disque
            .fetch_add(taille_disque, Ordering::Relaxed);
    }

    /// Note le dossier en cours, sans jamais attendre : si un autre fil écrit
    /// déjà, on passe notre tour (ce n'est qu'un affichage).
    pub fn noter_dossier(&self, chemin: &std::path::Path) {
        if let Ok(mut courant) = self.dossier_courant.try_lock() {
            courant.clear();
            courant.push(chemin);
        }
    }

    pub fn etat(&self) -> Etat {
        Etat {
            fichiers: self.fichiers.load(Ordering::Relaxed),
            dossiers: self.dossiers.load(Ordering::Relaxed),
            taille_disque: self.taille_disque.load(Ordering::Relaxed),
        }
    }

    pub fn annuler(&self) {
        self.annule.store(true, Ordering::Relaxed);
    }

    pub fn est_annule(&self) -> bool {
        self.annule.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn des_ajouts_depuis_plusieurs_fils_ne_se_perdent_pas() {
        // Préparer : `Arc` permet de partager la même progression entre fils.
        let progression = Arc::new(Progression::default());

        // Agir : 8 fils ajoutent chacun 1 000 fois un fichier
        let fils: Vec<_> = (0..8)
            .map(|_| {
                let p = Arc::clone(&progression);
                thread::spawn(move || {
                    for _ in 0..1_000 {
                        p.ajouter(1, 0, 10);
                    }
                })
            })
            .collect();
        for f in fils {
            f.join().unwrap();
        }

        // Vérifier
        let etat = progression.etat();
        assert_eq!(etat.fichiers, 8_000);
        assert_eq!(etat.taille_disque, 80_000);
    }

    #[test]
    fn annuler_est_visible_par_les_autres() {
        let progression = Progression::default();
        assert!(!progression.est_annule());

        progression.annuler();

        assert!(progression.est_annule());
    }
}

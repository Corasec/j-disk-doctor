//! L'onglet Caches : les caches régénérables présents, groupés par famille.

use std::path::PathBuf;

use super::curseur::Curseur;
use crate::caches::{self, Cache, Emplacement};
use crate::index::Index;
use crate::panier::Identite;
use crate::panier::admissibilite::Candidat;
use crate::regles::Regles;

/// Une ligne affichée : un titre de famille, ou un cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LigneCaches {
    Famille {
        nom: String,
        taille: u64,
    },
    /// Indice dans `OngletCaches::caches`.
    Cache(usize),
}

#[derive(Debug, Default)]
pub struct OngletCaches {
    pub caches: Vec<Cache>,
    /// Les données d'applis trouvées au même passage : pas affichées dans
    /// l'onglet, elles servent à la fiche de l'Explorateur (E3-6).
    pub donnees: Vec<Cache>,
    /// La sélection porte sur les caches (les titres de famille ne se
    /// sélectionnent pas) ; le défilement, sur les lignes affichées.
    pub curseur: Curseur,
    /// Première ligne affichée (titres compris), tenue par la vue.
    pub defilement_lignes: usize,
    pub erreur: Option<String>,
}

impl OngletCaches {
    pub fn charger(&mut self, index: &Index, regles: &Regles) {
        match caches::detecter_tout(index, regles) {
            Ok((trouves, donnees)) => {
                self.caches = trouves;
                self.donnees = donnees;
                self.erreur = None;
            }
            Err(erreur) => {
                self.caches.clear();
                self.donnees.clear();
                self.erreur = Some(
                    crate::textes::t().lecture_index_impossible(&crate::erreur::chaine(&erreur)),
                );
            }
        }
        self.curseur.assurer_visible(self.caches.len());
    }

    /// Les lignes à afficher : chaque famille suivie de ses caches.
    pub fn lignes(&self) -> Vec<LigneCaches> {
        let mut lignes = Vec::new();
        for (i, cache) in self.caches.iter().enumerate() {
            let famille = &cache.regle.famille;
            let nouvelle = i == 0 || self.caches[i - 1].regle.famille != *famille;
            if nouvelle {
                let taille = self
                    .caches
                    .iter()
                    .filter(|c| c.regle.famille == *famille)
                    .map(|c| c.taille_propre(&self.caches))
                    .sum();
                lignes.push(LigneCaches::Famille {
                    nom: cache.regle.famille_affichee().to_string(),
                    taille,
                });
            }
            lignes.push(LigneCaches::Cache(i));
        }
        lignes
    }

    pub fn selection(&self) -> Option<&Cache> {
        self.caches.get(self.curseur.selection)
    }

    pub fn deplacer(&mut self, delta: isize) {
        self.curseur.deplacer(delta, self.caches.len());
    }

    pub fn aller(&mut self, cache: usize) {
        self.curseur.aller(cache, self.caches.len());
    }

    /// Total récupérable, sans compter deux fois un cache dans un autre.
    pub fn total(&self) -> u64 {
        caches::total(&self.caches)
    }

    /// Retire les dossiers partis à la corbeille (et ce qu'ils contenaient).
    pub fn masquer(&mut self, chemins: &[PathBuf]) {
        for cache in &mut self.caches {
            cache
                .emplacements
                .retain(|e| !chemins.iter().any(|m| e.chemin.starts_with(m)));
        }
        self.caches.retain(|c| !c.emplacements.is_empty());
        self.curseur.assurer_visible(self.caches.len());
    }
}

/// Ce qu'un dossier de cache proposerait au panier.
pub fn candidat(emplacement: &Emplacement) -> Candidat {
    Candidat {
        chemin: emplacement.chemin.clone(),
        identite: Some(Identite {
            peripherique: emplacement.dossier.peripherique,
            inode: emplacement.dossier.inode,
            naissance: emplacement.dossier.naissance,
        }),
        taille: emplacement.dossier.totaux.taille_disque,
        est_dossier: true,
        id_dossier: Some(emplacement.dossier.id),
        est_partition: false,
        est_petits_fichiers: false,
    }
}

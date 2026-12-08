//! État de l'onglet Docker (maquette 7) : le moteur est interrogé dans un
//! autre fil à la première ouverture de l'onglet (ou sur `a`, actualiser) ;
//! quatre sous-onglets : Images, Conteneurs, Volumes, Cache de construction.

use std::ffi::OsStr;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::curseur::Curseur;
use crate::dev::projets::Projet;
use crate::docker::{self, Inventaire, Moteur, Reference};

/// Les sous-onglets, dans l'ordre de `Tab`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SousOngletDocker {
    #[default]
    Images,
    Conteneurs,
    Volumes,
    Cache,
}

impl SousOngletDocker {
    pub const TOUS: [SousOngletDocker; 4] = [
        SousOngletDocker::Images,
        SousOngletDocker::Conteneurs,
        SousOngletDocker::Volumes,
        SousOngletDocker::Cache,
    ];

    fn rang(self) -> usize {
        Self::TOUS.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// Où en est la lecture du moteur.
#[derive(Debug, Default)]
pub enum Lecture {
    /// Pas encore demandée.
    #[default]
    AFaire,
    /// Ni docker ni podman dans le `PATH`.
    SansMoteur,
    EnCours(Receiver<Result<Inventaire, String>>),
    Prete(Inventaire),
    Echec(String),
}

/// Une ligne du sous-onglet Images : un dépôt, ou une de ses images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LigneImage {
    Depot(String),
    Image(usize),
}

/// Les durées de rétention proposées pour le cache (`j` pour changer).
pub const RETENTIONS: [i64; 4] = [1, 7, 30, 90];

#[derive(Debug)]
pub struct OngletDocker {
    pub moteur: Option<Moteur>,
    pub lecture: Lecture,
    pub sous_onglet: SousOngletDocker,
    /// Un curseur par sous-onglet (le cache n'a pas de liste).
    pub curseurs: [Curseur; 3],
    /// Tags les plus récents gardés par dépôt (E6-2).
    pub garder: usize,
    /// Rétention du cache de construction, en jours.
    pub jours_cache: i64,
    pub references: Vec<Reference>,
    pub noms_projets: Vec<String>,
}

impl Default for OngletDocker {
    fn default() -> Self {
        Self {
            moteur: None,
            lecture: Lecture::AFaire,
            sous_onglet: SousOngletDocker::Images,
            curseurs: Default::default(),
            garder: 1,
            jours_cache: 7,
            references: Vec::new(),
            noms_projets: Vec::new(),
        }
    }
}

impl OngletDocker {
    /// Lance la lecture du moteur en arrière-plan. `projets` : leurs images
    /// citées sont gardées.
    pub fn charger(&mut self, path: &OsStr, projets: &[Projet]) {
        self.references = docker::references(projets);
        self.noms_projets = projets.iter().map(Projet::nom).collect();
        self.moteur = docker::moteur(path);
        let Some(moteur) = self.moteur.clone() else {
            self.lecture = Lecture::SansMoteur;
            return;
        };
        let (envoi, reception) = channel();
        std::thread::spawn(move || {
            let _ = envoi.send(docker::lire(&moteur));
        });
        self.lecture = Lecture::EnCours(reception);
    }

    /// Relève la réponse du moteur si elle est arrivée.
    pub fn relever(&mut self) {
        let Lecture::EnCours(reception) = &self.lecture else {
            return;
        };
        let resultat = match reception.try_recv() {
            Ok(resultat) => resultat,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("la lecture du moteur s'est arrêtée".into()),
        };
        self.lecture = match resultat {
            Ok(mut inventaire) => {
                docker::evaluer(
                    &mut inventaire,
                    &self.references,
                    &self.noms_projets,
                    self.garder,
                );
                Lecture::Prete(inventaire)
            }
            Err(raison) => Lecture::Echec(raison),
        };
        self.curseurs = Default::default();
    }

    pub fn en_cours(&self) -> bool {
        matches!(self.lecture, Lecture::EnCours(_))
    }

    pub fn inventaire(&self) -> Option<&Inventaire> {
        match &self.lecture {
            Lecture::Prete(inventaire) => Some(inventaire),
            _ => None,
        }
    }

    /// Les lignes des images : les dépôts du plus lourd au plus léger,
    /// chacun suivi de ses images, de la plus récente à la plus ancienne ;
    /// les images sans nom à la fin.
    pub fn lignes_images(&self) -> Vec<LigneImage> {
        let Some(inv) = self.inventaire() else {
            return Vec::new();
        };
        let mut depots: Vec<(String, u64)> = Vec::new();
        for image in &inv.images {
            match depots.iter_mut().find(|(d, _)| *d == image.depot) {
                Some((_, t)) => *t += image.taille,
                None => depots.push((image.depot.clone(), image.taille)),
            }
        }
        depots.sort_by(|a, b| {
            (a.0 == "<none>")
                .cmp(&(b.0 == "<none>"))
                .then(b.1.cmp(&a.1))
                .then(a.0.cmp(&b.0))
        });
        let mut lignes = Vec::new();
        for (depot, _) in depots {
            let mut images: Vec<usize> = (0..inv.images.len())
                .filter(|&i| inv.images[i].depot == depot)
                .collect();
            images.sort_by_key(|&i| std::cmp::Reverse(inv.images[i].creee));
            lignes.push(LigneImage::Depot(depot));
            lignes.extend(images.into_iter().map(LigneImage::Image));
        }
        lignes
    }

    /// Nombre de lignes du sous-onglet affiché.
    pub fn nombre_de_lignes(&self) -> usize {
        let Some(inv) = self.inventaire() else {
            return 0;
        };
        match self.sous_onglet {
            SousOngletDocker::Images => self.lignes_images().len(),
            SousOngletDocker::Conteneurs => inv.conteneurs.len(),
            SousOngletDocker::Volumes => inv.volumes.len(),
            SousOngletDocker::Cache => 0,
        }
    }

    /// Le curseur du sous-onglet affiché (aucun pour le cache).
    pub fn curseur(&mut self) -> Option<&mut Curseur> {
        let rang = self.sous_onglet.rang();
        self.curseurs.get_mut(rang)
    }

    pub fn selection(&self) -> usize {
        self.curseurs
            .get(self.sous_onglet.rang())
            .map_or(0, |c| c.selection)
    }

    pub fn deplacer(&mut self, delta: isize) {
        let n = self.nombre_de_lignes();
        if let Some(c) = self.curseur() {
            c.deplacer(delta, n);
        }
    }

    pub fn aller(&mut self, ligne: usize) {
        let n = self.nombre_de_lignes();
        if let Some(c) = self.curseur() {
            c.aller(ligne, n);
        }
    }

    /// Sous-onglet suivant, ou `false` après le dernier (`Tab` passe alors à
    /// l'onglet suivant).
    pub fn sous_onglet_suivant(&mut self) -> bool {
        match SousOngletDocker::TOUS.get(self.sous_onglet.rang() + 1) {
            Some(s) => {
                self.sous_onglet = *s;
                true
            }
            None => false,
        }
    }

    pub fn sous_onglet_precedent(&mut self) -> bool {
        match self.sous_onglet.rang().checked_sub(1) {
            Some(r) => {
                self.sous_onglet = SousOngletDocker::TOUS[r];
                true
            }
            None => false,
        }
    }

    /// Rétention suivante du cache (1, 7, 30, 90 jours).
    pub fn retention_suivante(&mut self) {
        let i = RETENTIONS
            .iter()
            .position(|j| *j == self.jours_cache)
            .map_or(0, |i| (i + 1) % RETENTIONS.len());
        self.jours_cache = RETENTIONS[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_parcourt_les_quatre_sous_onglets_puis_laisse_la_main() {
        // Préparer
        let mut o = OngletDocker::default();

        // Agir / vérifier
        for attendu in [
            SousOngletDocker::Conteneurs,
            SousOngletDocker::Volumes,
            SousOngletDocker::Cache,
        ] {
            assert!(o.sous_onglet_suivant());
            assert_eq!(o.sous_onglet, attendu);
        }
        assert!(!o.sous_onglet_suivant(), "après le cache : onglet suivant");
        assert!(o.sous_onglet_precedent());
    }

    #[test]
    fn la_retention_du_cache_tourne_sur_les_durees_proposees() {
        let mut o = OngletDocker::default();
        assert_eq!(o.jours_cache, 7, "7 jours par défaut (validé)");
        o.retention_suivante();
        assert_eq!(o.jours_cache, 30);
        o.retention_suivante();
        o.retention_suivante();
        assert_eq!(o.jours_cache, 1);
    }

    #[test]
    fn sans_docker_ni_podman_l_onglet_le_dit() {
        // Préparer : un PATH vide.
        let mut o = OngletDocker::default();

        // Agir
        o.charger(OsStr::new("/dossier-inexistant-jdd"), &[]);

        // Vérifier
        assert!(matches!(o.lecture, Lecture::SansMoteur));
    }
}

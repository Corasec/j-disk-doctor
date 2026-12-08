//! État de l'onglet Doublons (maquette 8) : la recherche en arrière-plan,
//! puis les groupes, dépliables, avec leur exemplaire gardé.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use super::curseur::Curseur;
use crate::doublons::presque::Rapprochement;
use crate::doublons::{self, Avancement, Groupe, Preferences, Resultats};
use crate::index::Index;
use crate::regles::Regles;

/// Une recherche qui tourne dans un autre fil.
#[derive(Debug)]
pub struct Recherche {
    pub avancement: Arc<Avancement>,
    pub debut: Instant,
    fil: JoinHandle<anyhow::Result<Resultats>>,
}

impl Recherche {
    /// Lance la recherche sur l'index `fichier_index`. Le fil ouvre sa propre
    /// connexion à l'index : une connexion SQLite ne se partage pas entre fils.
    pub fn demarrer(fichier_index: PathBuf, regles: Regles, preferences: Preferences) -> Self {
        let avancement = Arc::new(Avancement::default());
        let pour_le_fil = Arc::clone(&avancement);
        let fil = std::thread::spawn(move || {
            let index = Index::ouvrir(&fichier_index)?;
            doublons::tout_rechercher(&index, &regles, &preferences, &pour_le_fil)
        });
        Self {
            avancement,
            debut: Instant::now(),
            fil,
        }
    }

    pub fn est_finie(&self) -> bool {
        self.fil.is_finished()
    }

    pub fn terminer(self) -> anyhow::Result<Resultats> {
        match self.fil.join() {
            Ok(resultat) => resultat,
            Err(_) => anyhow::bail!("la recherche s'est arrêtée brutalement"),
        }
    }
}

/// Une ligne affichée : un groupe, ou une de ses copies (groupe déplié).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LigneDoublons {
    Groupe(usize),
    /// Groupe, rang de la copie dans le groupe.
    Copie(usize, usize),
}

#[derive(Debug, Default)]
pub struct OngletDoublons {
    pub groupes: Vec<Groupe>,
    /// Dossiers presque identiques (E7-9) : affichage à venir.
    pub presque: Vec<Rapprochement>,
    /// Les groupes dépliés (leurs copies sont affichées).
    pub deplies: HashSet<usize>,
    pub curseur: Curseur,
    pub recherche: Option<Recherche>,
    /// Une recherche est allée au bout (les groupes sont à jour).
    pub faite: bool,
    /// La dernière recherche a été annulée : résultats partiels.
    pub interrompue: bool,
    pub erreur: Option<String>,
}

impl OngletDoublons {
    /// Les lignes affichées, dans l'ordre : chaque groupe, puis ses copies
    /// s'il est déplié (l'exemplaire gardé en premier).
    pub fn lignes(&self) -> Vec<LigneDoublons> {
        let mut lignes = Vec::new();
        for (g, groupe) in self.groupes.iter().enumerate() {
            lignes.push(LigneDoublons::Groupe(g));
            if self.deplies.contains(&g) {
                lignes.push(LigneDoublons::Copie(g, groupe.garde));
                lignes.extend(
                    (0..groupe.copies.len())
                        .filter(|&c| c != groupe.garde)
                        .map(|c| LigneDoublons::Copie(g, c)),
                );
            }
        }
        lignes
    }

    pub fn selection(&self) -> Option<LigneDoublons> {
        self.lignes().get(self.curseur.selection).copied()
    }

    /// Le groupe de la ligne choisie.
    pub fn groupe_choisi(&self) -> Option<usize> {
        match self.selection()? {
            LigneDoublons::Groupe(g) | LigneDoublons::Copie(g, _) => Some(g),
        }
    }

    pub fn deplacer(&mut self, delta: isize) {
        let n = self.lignes().len();
        self.curseur.deplacer(delta, n);
    }

    pub fn aller(&mut self, ligne: usize) {
        let n = self.lignes().len();
        self.curseur.aller(ligne, n);
    }

    /// Déplie ou replie le groupe de la ligne choisie ; la sélection revient
    /// sur la ligne du groupe.
    pub fn basculer_depli(&mut self) {
        let Some(g) = self.groupe_choisi() else {
            return;
        };
        if !self.deplies.remove(&g) {
            self.deplies.insert(g);
        }
        if let Some(i) = self
            .lignes()
            .iter()
            .position(|l| *l == LigneDoublons::Groupe(g))
        {
            self.aller(i);
        }
    }

    /// Total récupérable (somme des gains).
    pub fn total(&self) -> u64 {
        self.groupes.iter().map(Groupe::gain).sum()
    }

    /// Prend les résultats d'une recherche terminée.
    pub fn recevoir(&mut self, resultats: Resultats, interrompue: bool) {
        self.groupes = resultats.groupes;
        self.presque = resultats.presque;
        self.deplies.clear();
        self.curseur = Curseur::default();
        self.faite = true;
        self.interrompue = interrompue;
        self.erreur = None;
    }

    /// Un nouvel index : les résultats ne correspondent plus.
    pub fn oublier(&mut self) {
        if let Some(recherche) = self.recherche.take() {
            recherche.avancement.annuler();
        }
        *self = Self::default();
    }

    /// Retire les copies parties à la corbeille ; un groupe qui n'a plus
    /// rien à proposer disparaît.
    pub fn masquer(&mut self, partis: &[PathBuf]) {
        let parti = |c: &Path| partis.iter().any(|p| c.starts_with(p));
        for groupe in &mut self.groupes {
            let garde = groupe.exemplaire_garde().chemin.clone();
            groupe.copies.retain(|c| !parti(&c.chemin));
            groupe.garde = groupe
                .copies
                .iter()
                .position(|c| c.chemin == garde)
                .unwrap_or(0);
        }
        self.groupes.retain(|g| g.copies.len() >= 2 && g.gain() > 0);
        self.deplies.clear();
        let n = self.lignes().len();
        self.curseur.aller(self.curseur.selection, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doublons::{Copie, Raison};
    use crate::panier::Identite;

    fn copie(chemin: &str) -> Copie {
        Copie {
            chemin: PathBuf::from(chemin),
            identite: Identite::default(),
            taille: 10,
            taille_disque: 10,
            modifie: 0,
            protegee: false,
            dossier: None,
        }
    }

    fn onglet() -> OngletDoublons {
        let mut o = OngletDoublons::default();
        o.recevoir(
            Resultats {
                groupes: vec![
                    Groupe {
                        copies: vec![copie("/a/1"), copie("/b/1"), copie("/c/1")],
                        garde: 1,
                        raison: Raison::Premier,
                    },
                    Groupe {
                        copies: vec![copie("/a/2"), copie("/b/2")],
                        garde: 0,
                        raison: Raison::Premier,
                    },
                ],
                presque: Vec::new(),
            },
            false,
        );
        o
    }

    #[test]
    fn un_groupe_deplie_montre_l_exemplaire_garde_en_premier() {
        let mut o = onglet();

        o.basculer_depli();

        assert_eq!(
            o.lignes(),
            [
                LigneDoublons::Groupe(0),
                LigneDoublons::Copie(0, 1),
                LigneDoublons::Copie(0, 0),
                LigneDoublons::Copie(0, 2),
                LigneDoublons::Groupe(1),
            ]
        );
        o.deplacer(2);
        o.basculer_depli();
        assert_eq!(o.lignes().len(), 2, "replié depuis une de ses copies");
        assert_eq!(o.curseur.selection, 0, "retour sur la ligne du groupe");
    }

    #[test]
    fn les_copies_parties_disparaissent_et_le_groupe_vide_aussi() {
        let mut o = onglet();

        o.masquer(&[PathBuf::from("/b/2"), PathBuf::from("/c/1")]);

        assert_eq!(o.groupes.len(), 1);
        assert_eq!(o.groupes[0].copies.len(), 2);
        assert_eq!(
            o.groupes[0].exemplaire_garde().chemin,
            PathBuf::from("/b/1")
        );
    }
}

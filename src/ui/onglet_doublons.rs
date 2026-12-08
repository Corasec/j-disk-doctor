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
    /// Le titre de la section des dossiers presque identiques (E7-9).
    Section,
    /// Une paire de dossiers presque identiques.
    Paire(usize),
    /// Paire, et lequel des deux dossiers : `a` (`true`) ou `b`.
    Version(usize, bool),
}

#[derive(Debug, Default)]
pub struct OngletDoublons {
    pub groupes: Vec<Groupe>,
    /// Dossiers presque identiques (E7-9), affichés après les groupes.
    pub presque: Vec<Rapprochement>,
    /// Les groupes dépliés (leurs copies sont affichées).
    pub deplies: HashSet<usize>,
    /// Les paires dépliées (leurs deux dossiers sont affichés).
    pub paires_depliees: HashSet<usize>,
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
    /// s'il est déplié (l'exemplaire gardé en premier) ; puis la section des
    /// dossiers presque identiques, chaque paire suivie de ses deux dossiers
    /// si elle est dépliée.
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
        if !self.presque.is_empty() {
            lignes.push(LigneDoublons::Section);
            for p in 0..self.presque.len() {
                lignes.push(LigneDoublons::Paire(p));
                if self.paires_depliees.contains(&p) {
                    lignes.push(LigneDoublons::Version(p, true));
                    lignes.push(LigneDoublons::Version(p, false));
                }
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
            _ => None,
        }
    }

    /// La paire de dossiers presque identiques de la ligne choisie.
    pub fn paire_choisie(&self) -> Option<usize> {
        match self.selection()? {
            LigneDoublons::Paire(p) | LigneDoublons::Version(p, _) => Some(p),
            _ => None,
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
        let tete = if let Some(g) = self.groupe_choisi() {
            if !self.deplies.remove(&g) {
                self.deplies.insert(g);
            }
            LigneDoublons::Groupe(g)
        } else if let Some(p) = self.paire_choisie() {
            if !self.paires_depliees.remove(&p) {
                self.paires_depliees.insert(p);
            }
            LigneDoublons::Paire(p)
        } else {
            return;
        };
        if let Some(i) = self.lignes().iter().position(|l| *l == tete) {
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
        self.paires_depliees.clear();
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
    /// rien à proposer disparaît, de même qu'une paire de dossiers presque
    /// identiques dont l'un est parti.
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
        // Une paire dont un dossier est parti n'a plus lieu d'être.
        self.presque
            .retain(|r| !parti(&r.a.chemin) && !parti(&r.b.chemin));
        self.paires_depliees.clear();
        let n = self.lignes().len();
        self.curseur.aller(self.curseur.selection, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doublons::presque::Cote;
    use crate::doublons::{Copie, Raison};
    use crate::panier::Identite;

    fn paire(a: &str, b: &str) -> Rapprochement {
        let cote = |chemin: &str| Cote {
            chemin: PathBuf::from(chemin),
            identite: Identite::default(),
            fichiers: Vec::new(),
        };
        Rapprochement {
            a: cote(a),
            b: cote(b),
        }
    }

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
                presque: vec![paire("/h/site_old", "/h/site")],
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
                LigneDoublons::Section,
                LigneDoublons::Paire(0),
            ]
        );
        o.deplacer(2);
        o.basculer_depli();
        assert_eq!(o.lignes().len(), 4, "replié depuis une de ses copies");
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
    #[test]
    fn les_dossiers_presque_identiques_suivent_les_groupes_sous_leur_titre() {
        // Préparer
        let mut o = onglet();

        // Agir : la paire est la 4e ligne (après 2 groupes et le titre).
        o.aller(3);
        o.basculer_depli();

        // Vérifier
        assert_eq!(
            o.lignes()[2..],
            [
                LigneDoublons::Section,
                LigneDoublons::Paire(0),
                LigneDoublons::Version(0, true),
                LigneDoublons::Version(0, false),
            ]
        );
        assert_eq!(o.paire_choisie(), Some(0));
        assert_eq!(o.groupe_choisi(), None);
    }

    #[test]
    fn une_paire_disparait_quand_l_un_de_ses_dossiers_est_parti() {
        // Préparer
        let mut o = onglet();

        // Agir
        o.masquer(&[PathBuf::from("/h/site_old")]);

        // Vérifier
        assert!(o.presque.is_empty());
        assert!(!o.lignes().contains(&LigneDoublons::Section));
    }
}

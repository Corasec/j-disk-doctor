//! État de l'onglet Dev (maquette 6) : pour l'instant le sous-onglet
//! **Projets** (6b). Les projets viennent de l'index (immédiat) ; l'état git
//! de chacun est demandé à git dans un autre fil, et arrive au fur et à
//! mesure.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use super::curseur::Curseur;
use crate::dev::projets::{self, EtatGit, Projet};
use crate::index::Index;

/// Une ligne affichée : un projet, ou un de ses dossiers régénérables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LigneDev {
    Projet(usize),
    /// Projet, rang du dossier régénérable.
    Regenerable(usize, usize),
}

/// Un projet sans activité depuis ce temps est dit **inactif** : ses
/// dossiers régénérables sont les premiers candidats (E5-11).
pub const INACTIF_APRES: i64 = 180 * 24 * 60 * 60;

/// L'ordre des projets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tri {
    /// Le plus gros régénérable d'abord.
    #[default]
    Regenerable,
    /// Les plus anciens d'abord (dernière activité).
    Inactifs,
}

impl Tri {
    pub fn suivant(self) -> Self {
        match self {
            Tri::Regenerable => Tri::Inactifs,
            Tri::Inactifs => Tri::Regenerable,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            Tri::Regenerable => "régénérable",
            Tri::Inactifs => "inactifs d'abord",
        }
    }
}

/// Ce que l'on sait de git pour un projet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Git {
    /// Pas un dépôt git.
    Aucun,
    /// Demandé, pas encore répondu.
    EnCours,
    Connu(EtatGit),
}

#[derive(Debug, Default)]
pub struct OngletDev {
    pub projets: Vec<Projet>,
    /// L'état git de chaque projet (même ordre que `projets`).
    pub git: Vec<Git>,
    pub deplies: HashSet<usize>,
    pub tri: Tri,
    pub curseur: Curseur,
    pub erreur: Option<String>,
    /// Les réponses de git, envoyées par le fil d'analyse.
    reponses: Option<Receiver<(usize, EtatGit)>>,
}

impl OngletDev {
    /// Lit les projets de l'index et lance l'analyse git en arrière-plan.
    pub fn charger(&mut self, index: &Index, home: Option<&std::path::Path>) {
        *self = Self::default();
        match projets::lister(index, home) {
            Ok(trouves) => self.projets = trouves,
            Err(erreur) => {
                self.erreur = Some(format!("Lecture de l'index impossible : {erreur:#}"));
                return;
            }
        }
        self.git = self
            .projets
            .iter()
            .map(|p| if p.git { Git::EnCours } else { Git::Aucun })
            .collect();
        let a_analyser: Vec<(usize, PathBuf)> = self
            .projets
            .iter()
            .enumerate()
            .filter(|(_, p)| p.git)
            .map(|(i, p)| (i, p.chemin.clone()))
            .collect();
        if a_analyser.is_empty() {
            return;
        }
        // Un canal : le fil envoie chaque réponse dès qu'il l'a ; l'interface
        // les relève à chaque tour de boucle, sans jamais attendre.
        let (envoi, reception) = channel();
        std::thread::spawn(move || {
            for (i, chemin) in a_analyser {
                // L'interface a été fermée ou l'index rechargé : on arrête.
                if envoi.send((i, projets::etat_git(&chemin))).is_err() {
                    break;
                }
            }
        });
        self.reponses = Some(reception);
    }

    /// Relève les réponses de git arrivées depuis le dernier tour.
    pub fn relever(&mut self) {
        let Some(reponses) = &self.reponses else {
            return;
        };
        // `try_iter` rend ce qui est déjà arrivé, sans attendre la suite.
        for (i, etat) in reponses.try_iter() {
            if let Some(g) = self.git.get_mut(i) {
                *g = Git::Connu(etat);
            }
        }
        if self.git.iter().all(|g| *g != Git::EnCours) {
            self.reponses = None;
        }
    }

    /// L'analyse git est-elle encore en cours ?
    pub fn analyse_en_cours(&self) -> bool {
        self.reponses.is_some()
    }

    /// La dernière activité d'un projet : son dernier commit s'il est connu,
    /// sinon la date la plus récente de ses fichiers.
    pub fn activite(&self, p: usize) -> i64 {
        let projet = &self.projets[p];
        match self.git.get(p) {
            Some(Git::Connu(etat)) => etat.dernier_commit.unwrap_or(projet.plus_recent),
            _ => projet.plus_recent,
        }
    }

    /// Le projet est-il inactif (rien depuis [`INACTIF_APRES`]) ?
    pub fn inactif(&self, p: usize, maintenant: i64) -> bool {
        let activite = self.activite(p);
        activite > 0 && maintenant - activite > INACTIF_APRES
    }

    /// Les projets dans l'ordre du tri choisi.
    fn ordre(&self) -> Vec<usize> {
        let mut ordre: Vec<usize> = (0..self.projets.len()).collect();
        if self.tri == Tri::Inactifs {
            // `sort_by_key` est stable : à activité égale, l'ordre par
            // régénérable (celui de `projets`) est gardé.
            ordre.sort_by_key(|&p| self.activite(p));
        }
        ordre
    }

    /// Change de tri ; la sélection reste sur le même projet.
    pub fn trier(&mut self) {
        let choisi = self.projet_choisi();
        self.tri = self.tri.suivant();
        if let Some(p) = choisi
            && let Some(i) = self.lignes().iter().position(|l| *l == LigneDev::Projet(p))
        {
            self.aller(i);
        }
    }

    pub fn lignes(&self) -> Vec<LigneDev> {
        let mut lignes = Vec::new();
        for p in self.ordre() {
            let projet = &self.projets[p];
            lignes.push(LigneDev::Projet(p));
            if self.deplies.contains(&p) {
                lignes.extend((0..projet.regenerables.len()).map(|r| LigneDev::Regenerable(p, r)));
            }
        }
        lignes
    }

    pub fn selection(&self) -> Option<LigneDev> {
        self.lignes().get(self.curseur.selection).copied()
    }

    pub fn projet_choisi(&self) -> Option<usize> {
        match self.selection()? {
            LigneDev::Projet(p) | LigneDev::Regenerable(p, _) => Some(p),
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

    /// Déplie ou replie le projet choisi ; la sélection revient sur lui.
    pub fn basculer_depli(&mut self) {
        let Some(p) = self.projet_choisi() else {
            return;
        };
        if !self.deplies.remove(&p) {
            self.deplies.insert(p);
        }
        if let Some(i) = self.lignes().iter().position(|l| *l == LigneDev::Projet(p)) {
            self.aller(i);
        }
    }

    /// Pourquoi les dossiers d'un projet ne peuvent pas aller au panier, le
    /// cas échéant (principe 5) : travail git en danger, ou état pas encore
    /// connu.
    pub fn blocage(&self, p: usize) -> Option<String> {
        match self.git.get(p)? {
            Git::Aucun => None,
            Git::EnCours => Some("vérification git en cours, patientez un instant".into()),
            Git::Connu(etat) => etat.probleme.clone(),
        }
    }

    /// Retire les dossiers partis à la corbeille.
    pub fn masquer(&mut self, partis: &[PathBuf]) {
        for projet in &mut self.projets {
            projet
                .regenerables
                .retain(|r| !partis.iter().any(|p| r.chemin.starts_with(p)));
        }
        let n = self.lignes().len();
        self.curseur.aller(self.curseur.selection, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::projets::{Regenerable, Sorte};
    use crate::panier::Identite;

    fn projet(nom: &str, regenerables: &[&str], git: bool) -> Projet {
        Projet {
            chemin: PathBuf::from(format!("/h/{nom}")),
            id: 0,
            taille_disque: 0,
            plus_recent: 0,
            reperes: Default::default(),
            git,
            regenerables: regenerables
                .iter()
                .map(|r| Regenerable {
                    chemin: PathBuf::from(format!("/h/{nom}/{r}")),
                    id: 0,
                    identite: Identite::default(),
                    taille_disque: 10,
                    sorte: Sorte::ModulesNode,
                })
                .collect(),
        }
    }

    fn onglet() -> OngletDev {
        OngletDev {
            projets: vec![
                projet("web", &["node_modules", ".next"], true),
                projet("site", &[], false),
            ],
            git: vec![Git::EnCours, Git::Aucun],
            ..OngletDev::default()
        }
    }

    #[test]
    fn un_projet_deplie_montre_ses_dossiers_regenerables() {
        // Préparer
        let mut o = onglet();

        // Agir
        o.basculer_depli();

        // Vérifier
        assert_eq!(
            o.lignes(),
            [
                LigneDev::Projet(0),
                LigneDev::Regenerable(0, 0),
                LigneDev::Regenerable(0, 1),
                LigneDev::Projet(1),
            ]
        );
    }

    #[test]
    fn les_dossiers_d_un_projet_au_travail_en_danger_sont_bloques() {
        // Préparer
        let mut o = onglet();

        // Agir / vérifier : en cours, puis connu.
        assert!(o.blocage(0).unwrap().contains("en cours"));
        o.git[0] = Git::Connu(EtatGit {
            dernier_commit: None,
            probleme: Some("branche « main » jamais poussée".into()),
        });
        assert!(o.blocage(0).unwrap().contains("jamais poussée"));
        assert_eq!(o.blocage(1), None, "sans git, rien à protéger");
    }

    #[test]
    fn le_tri_inactifs_met_les_plus_anciens_en_tete_et_garde_la_selection() {
        // Préparer : « site » (sans git) n'a rien bougé depuis un an.
        let mut o = onglet();
        let maintenant = 400 * 24 * 3600;
        o.projets[0].plus_recent = maintenant - 3600;
        o.projets[1].plus_recent = maintenant - 365 * 24 * 3600;

        // Agir
        o.trier();

        // Vérifier
        assert_eq!(o.lignes()[0], LigneDev::Projet(1));
        assert_eq!(o.projet_choisi(), Some(0), "la sélection suit le projet");
        assert!(o.inactif(1, maintenant));
        assert!(!o.inactif(0, maintenant));
    }

    #[test]
    fn les_dossiers_partis_disparaissent() {
        // Préparer
        let mut o = onglet();

        // Agir
        o.masquer(&[PathBuf::from("/h/web/node_modules")]);

        // Vérifier
        assert_eq!(o.projets[0].regenerables.len(), 1);
    }
}

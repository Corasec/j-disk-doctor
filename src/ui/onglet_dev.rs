//! État de l'onglet Dev (maquette 6) : les sous-onglets **Outils installés**
//! (6a) et **Projets** (6b). Projets et outils viennent de l'index
//! (immédiat) ; l'état git de chaque projet est demandé à git dans un autre
//! fil, et arrive au fur et à mesure.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use super::curseur::Curseur;
use crate::dev::besoins::{self, Besoin};
use crate::dev::inutilises;
use crate::dev::outils::{self, Groupe};
use crate::dev::projets::{self, EtatGit, Projet};
use crate::index::Index;
use crate::panier::admissibilite::Refus;
use crate::regles::Environnement;

/// Les sous-onglets de l'onglet Dev, dans l'ordre de `Tab`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SousOnglet {
    Outils,
    #[default]
    Projets,
    /// Installé mais utilisé par aucun projet (E5-10).
    Inutilises,
}

/// Une ligne du sous-onglet Outils : un outil vu par un gestionnaire, ou
/// une de ses versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LigneOutil {
    Groupe(usize),
    Version(usize, usize),
}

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
        crate::textes::t().tri_dev(self)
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
    pub sous_onglet: SousOnglet,
    /// Les outils installés (E5-3 à E5-7), croisés avec les besoins.
    pub outils: Vec<Groupe>,
    /// Ce que demande chaque projet (E5-8), même ordre que `projets`.
    pub besoins: Vec<Vec<Besoin>>,
    /// Les groupes d'outils repliés (tous dépliés au départ).
    pub replies: HashSet<usize>,
    pub curseur_outils: Curseur,
    /// Les versions inutilisées (groupe, version), les plus grosses d'abord.
    pub inutilises: Vec<(usize, usize)>,
    pub curseur_inutilises: Curseur,
    pub erreur: Option<String>,
    /// Les réponses de git, envoyées par le fil d'analyse.
    reponses: Option<Receiver<(usize, EtatGit)>>,
}

impl OngletDev {
    /// Lit les projets et les outils de l'index et lance l'analyse git en
    /// arrière-plan. Le sous-onglet choisi est gardé.
    pub fn charger(&mut self, index: &Index, env: Option<&Environnement>) {
        let sous_onglet = self.sous_onglet;
        *self = Self {
            sous_onglet,
            ..Self::default()
        };
        let home = env.map(|e| e.home.as_path());
        match projets::lister(index, home) {
            Ok(trouves) => self.projets = trouves,
            Err(erreur) => {
                self.erreur = Some(
                    crate::textes::t().lecture_index_impossible(&crate::erreur::chaine(&erreur)),
                );
                return;
            }
        }
        // Les besoins : un projet illisible n'en a simplement aucun.
        self.besoins = self
            .projets
            .iter()
            .map(|p| besoins::besoins(index, p).unwrap_or_default())
            .collect();
        if let Some(env) = env {
            let android = outils::racines_android(env, |v| std::env::var(v).ok());
            match outils::inventorier(index, env, &android, &self.projets) {
                Ok(mut groupes) => {
                    besoins::croiser(&mut groupes, &self.besoins);
                    self.outils = groupes;
                    self.inutilises = inutilises::inutilises(&self.outils, &self.besoins);
                }
                Err(erreur) => {
                    self.erreur = Some(
                        crate::textes::t()
                            .lecture_index_impossible(&crate::erreur::chaine(&erreur)),
                    );
                }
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

    /// Déplace la sélection du sous-onglet affiché.
    pub fn deplacer(&mut self, delta: isize) {
        match self.sous_onglet {
            SousOnglet::Projets => {
                let n = self.lignes().len();
                self.curseur.deplacer(delta, n);
            }
            SousOnglet::Outils => {
                let n = self.lignes_outils().len();
                self.curseur_outils.deplacer(delta, n);
            }
            SousOnglet::Inutilises => {
                let n = self.inutilises.len();
                self.curseur_inutilises.deplacer(delta, n);
            }
        }
    }

    pub fn aller(&mut self, ligne: usize) {
        match self.sous_onglet {
            SousOnglet::Projets => {
                let n = self.lignes().len();
                self.curseur.aller(ligne, n);
            }
            SousOnglet::Outils => {
                let n = self.lignes_outils().len();
                self.curseur_outils.aller(ligne, n);
            }
            SousOnglet::Inutilises => {
                let n = self.inutilises.len();
                self.curseur_inutilises.aller(ligne, n);
            }
        }
    }

    /// La version inutilisée choisie (groupe, version).
    pub fn selection_inutilise(&self) -> Option<(usize, usize)> {
        self.inutilises
            .get(self.curseur_inutilises.selection)
            .copied()
    }

    /// Le sous-onglet suivant (`Tab`), ou `false` après le dernier : `Tab`
    /// passe alors à l'onglet suivant.
    pub fn sous_onglet_suivant(&mut self) -> bool {
        match self.sous_onglet {
            SousOnglet::Outils => {
                self.sous_onglet = SousOnglet::Projets;
                true
            }
            SousOnglet::Projets => {
                self.sous_onglet = SousOnglet::Inutilises;
                true
            }
            SousOnglet::Inutilises => false,
        }
    }

    /// Le sous-onglet précédent (`Maj+Tab`), ou `false` avant le premier.
    pub fn sous_onglet_precedent(&mut self) -> bool {
        match self.sous_onglet {
            SousOnglet::Inutilises => {
                self.sous_onglet = SousOnglet::Projets;
                true
            }
            SousOnglet::Projets => {
                self.sous_onglet = SousOnglet::Outils;
                true
            }
            SousOnglet::Outils => false,
        }
    }

    /// Les lignes du sous-onglet Outils : chaque groupe, suivi de ses
    /// versions s'il est déplié.
    pub fn lignes_outils(&self) -> Vec<LigneOutil> {
        let mut lignes = Vec::new();
        for (g, groupe) in self.outils.iter().enumerate() {
            lignes.push(LigneOutil::Groupe(g));
            if !self.replies.contains(&g) {
                lignes.extend((0..groupe.versions.len()).map(|v| LigneOutil::Version(g, v)));
            }
        }
        lignes
    }

    pub fn selection_outil(&self) -> Option<LigneOutil> {
        self.lignes_outils()
            .get(self.curseur_outils.selection)
            .copied()
    }

    /// Le chemin de la ligne choisie (pour `o` / `O`).
    pub fn chemin_choisi(&self) -> Option<PathBuf> {
        match self.sous_onglet {
            SousOnglet::Projets => match self.selection()? {
                LigneDev::Projet(p) => Some(self.projets[p].chemin.clone()),
                LigneDev::Regenerable(p, r) => Some(self.projets[p].regenerables[r].chemin.clone()),
            },
            SousOnglet::Outils => match self.selection_outil()? {
                LigneOutil::Groupe(_) => None,
                LigneOutil::Version(g, v) => Some(self.outils[g].versions[v].chemin.clone()),
            },
            SousOnglet::Inutilises => {
                let (g, v) = self.selection_inutilise()?;
                Some(self.outils[g].versions[v].chemin.clone())
            }
        }
    }

    /// Déplie ou replie le groupe ou le projet choisi ; la sélection revient
    /// sur lui.
    pub fn basculer_depli(&mut self) {
        if self.sous_onglet == SousOnglet::Inutilises {
            return;
        }
        if self.sous_onglet == SousOnglet::Outils {
            let g = match self.selection_outil() {
                Some(LigneOutil::Groupe(g) | LigneOutil::Version(g, _)) => g,
                None => return,
            };
            if !self.replies.remove(&g) {
                self.replies.insert(g);
            }
            if let Some(i) = self
                .lignes_outils()
                .iter()
                .position(|l| *l == LigneOutil::Groupe(g))
            {
                self.aller(i);
            }
            return;
        }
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

    /// Le travail git en danger d'un projet (principe 5), ou son état pas
    /// encore connu. Il n'interdit rien à lui seul : un dossier ignoré par
    /// git part quand même, les autres attendent un dépôt propre et poussé
    /// (règle commune du panier, AUDIT D-1).
    pub fn probleme_git(&self, p: usize) -> Option<String> {
        match self.git.get(p)? {
            Git::Aucun => None,
            Git::EnCours => Some(crate::textes::t().verification_git_en_cours().into()),
            Git::Connu(etat) => etat.probleme.as_ref().map(Refus::explication),
        }
    }

    /// Retire les dossiers partis à la corbeille.
    pub fn masquer(&mut self, partis: &[PathBuf]) {
        for projet in &mut self.projets {
            projet
                .regenerables
                .retain(|r| !partis.iter().any(|p| r.chemin.starts_with(p)));
        }
        for groupe in &mut self.outils {
            groupe
                .versions
                .retain(|v| !partis.iter().any(|p| v.chemin.starts_with(p)));
        }
        let n = self.lignes().len();
        self.curseur.aller(self.curseur.selection, n);
        let n = self.lignes_outils().len();
        self.curseur_outils.aller(self.curseur_outils.selection, n);
        // Les indices ont bougé : on recalcule la liste.
        self.inutilises = inutilises::inutilises(&self.outils, &self.besoins);
        let n = self.inutilises.len();
        self.curseur_inutilises
            .aller(self.curseur_inutilises.selection, n);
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
        assert!(o.probleme_git(0).unwrap().contains("en cours"));
        o.git[0] = Git::Connu(EtatGit {
            dernier_commit: None,
            probleme: Some(Refus::DepotGit {
                depot: PathBuf::from("/h/web"),
                raison: crate::panier::admissibilite::TravailGit::JamaisPoussee("main".into()),
            }),
        });
        assert!(o.probleme_git(0).unwrap().contains("jamais poussée"));
        assert_eq!(o.probleme_git(1), None, "sans git, rien à protéger");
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
    fn tab_passe_d_un_sous_onglet_a_l_autre_puis_laisse_la_main() {
        // Préparer
        let mut o = OngletDev {
            sous_onglet: SousOnglet::Outils,
            ..OngletDev::default()
        };

        // Agir / vérifier
        assert!(o.sous_onglet_suivant());
        assert_eq!(o.sous_onglet, SousOnglet::Projets);
        assert!(o.sous_onglet_suivant());
        assert_eq!(o.sous_onglet, SousOnglet::Inutilises);
        assert!(
            !o.sous_onglet_suivant(),
            "après le dernier : onglet suivant"
        );
        assert!(o.sous_onglet_precedent());
        assert!(o.sous_onglet_precedent());
        assert!(
            !o.sous_onglet_precedent(),
            "avant le premier : onglet précédent"
        );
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

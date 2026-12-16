//! État de l'onglet Doublons (maquette 8) : la recherche en arrière-plan,
//! puis les groupes, dépliables, avec leur exemplaire gardé.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use super::curseur::Curseur;
use crate::doublons::empreintes::Empreintes;
use crate::doublons::images::{self, AvancementImages, GroupeImages, ResultatsImages};
use crate::doublons::petits::{self, BilanPetits, ResultatsPetits};
use crate::doublons::presque::Rapprochement;
use crate::doublons::{self, Avancement, Groupe, Preferences, Resultats};
use crate::index::Index;
use crate::regles::Regles;
use crate::scan::exclusions::Exclusions;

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
            Err(_) => anyhow::bail!(crate::textes::t().recherche_arretee()),
        }
    }
}

/// Une recherche d'images similaires (E7-5) qui tourne dans un autre fil.
#[derive(Debug)]
pub struct RechercheImages {
    pub avancement: Arc<AvancementImages>,
    pub debut: Instant,
    fil: JoinHandle<anyhow::Result<ResultatsImages>>,
}

impl RechercheImages {
    /// Lance la recherche. `dossier_donnees` : où garder la mémoire des
    /// empreintes (`None` : une mémoire qui ne dure que le temps du
    /// programme).
    pub fn demarrer(
        fichier_index: PathBuf,
        dossier_donnees: Option<PathBuf>,
        regles: Regles,
        preferences: Preferences,
    ) -> Self {
        let avancement = Arc::new(AvancementImages::default());
        let pour_le_fil = Arc::clone(&avancement);
        let fil = std::thread::spawn(move || {
            let index = Index::ouvrir(&fichier_index)?;
            let mut memoire = match dossier_donnees.map(|d| Empreintes::ouvrir(&d)) {
                Some(Ok(memoire)) => memoire,
                _ => Empreintes::en_memoire()?,
            };
            images::rechercher(
                &index,
                &regles,
                &preferences,
                &mut memoire,
                &HashSet::new(),
                &pour_le_fil,
            )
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

    pub fn terminer(self) -> anyhow::Result<ResultatsImages> {
        match self.fil.join() {
            Ok(resultat) => resultat,
            Err(_) => anyhow::bail!(crate::textes::t().recherche_arretee()),
        }
    }
}

/// Une recherche de petits fichiers en double (AUDIT D-2) qui relit le
/// disque dans un autre fil.
#[derive(Debug)]
pub struct RecherchePetits {
    pub avancement: Arc<Avancement>,
    pub debut: Instant,
    fil: JoinHandle<ResultatsPetits>,
}

impl RecherchePetits {
    /// Relit `racine` (le dossier personnel en temps normal), sans index.
    pub fn demarrer(
        racine: PathBuf,
        regles: Regles,
        exclusions: Exclusions,
        preferences: Preferences,
    ) -> Self {
        let avancement = Arc::new(Avancement::default());
        let pour_le_fil = Arc::clone(&avancement);
        let fil = std::thread::spawn(move || {
            petits::rechercher(&racine, &regles, &exclusions, &preferences, &pour_le_fil)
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

    pub fn terminer(self) -> anyhow::Result<ResultatsPetits> {
        self.fil
            .join()
            .map_err(|_| anyhow::anyhow!(crate::textes::t().recherche_arretee()))
    }
}

/// Ce que la recherche d'images a examiné, pour la fiche de la section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BilanImages {
    pub examinees: u64,
    pub non_examinees: std::collections::BTreeMap<&'static str, u64>,
    pub ecartees: std::collections::BTreeMap<crate::doublons::images::Ecart, u64>,
    pub interrompue: bool,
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
    /// Le titre de la section des images similaires (E7-5).
    SectionImages,
    /// Le titre de la section des petits fichiers en double (AUDIT D-2) ;
    /// ses groupes suivent, comme des `Groupe` ordinaires.
    SectionPetits,
    /// Un groupe d'images similaires.
    GroupeImages(usize),
    /// Groupe, rang de l'image dans le groupe.
    Image(usize, usize),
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
    /// Images similaires (E7-5), affichées en dernier.
    pub images: Vec<GroupeImages>,
    pub images_deplies: HashSet<usize>,
    pub recherche_images: Option<RechercheImages>,
    /// La recherche d'images a été faite : `Some`, avec ce qu'elle a examiné.
    pub bilan_images: Option<BilanImages>,
    /// Petits fichiers (AUDIT D-2) : leurs groupes sont dans `groupes`,
    /// marqués `petit`, affichés sous leur propre titre.
    pub recherche_petits: Option<RecherchePetits>,
    /// La recherche de petits fichiers a été faite : ce qu'elle a parcouru.
    pub bilan_petits: Option<BilanPetits>,
}

impl OngletDoublons {
    /// Les lignes affichées, dans l'ordre : chaque groupe, puis ses copies
    /// s'il est déplié (l'exemplaire gardé en premier) ; puis la section des
    /// dossiers presque identiques, chaque paire suivie de ses deux dossiers
    /// si elle est dépliée.
    pub fn lignes(&self) -> Vec<LigneDoublons> {
        let mut lignes = Vec::new();
        self.lignes_groupes(&mut lignes, false);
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
        // La section des images, même vide : sa fiche dit ce qui a été
        // examiné (et ce qui ne l'a pas été : HEIC, RAW…).
        if self.bilan_images.is_some() {
            lignes.push(LigneDoublons::SectionImages);
            for (g, groupe) in self.images.iter().enumerate() {
                lignes.push(LigneDoublons::GroupeImages(g));
                if self.images_deplies.contains(&g) {
                    lignes.push(LigneDoublons::Image(g, groupe.garde));
                    lignes.extend(
                        (0..groupe.images.len())
                            .filter(|&i| i != groupe.garde)
                            .map(|i| LigneDoublons::Image(g, i)),
                    );
                }
            }
        }
        // Les petits fichiers, même sans groupe : la fiche dit ce qui a été
        // relu, et ce qui ne l'a pas été.
        if self.bilan_petits.is_some() {
            lignes.push(LigneDoublons::SectionPetits);
            self.lignes_groupes(&mut lignes, true);
        }
        lignes
    }

    /// Les groupes ordinaires (`petits` faux) ou de petits fichiers, chacun
    /// suivi de ses copies s'il est déplié (l'exemplaire gardé en premier).
    fn lignes_groupes(&self, lignes: &mut Vec<LigneDoublons>, petits: bool) {
        for (g, groupe) in self.groupes.iter().enumerate() {
            if groupe.petit != petits {
                continue;
            }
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
    }

    /// Le groupe d'images de la ligne choisie.
    pub fn groupe_images_choisi(&self) -> Option<usize> {
        match self.selection()? {
            LigneDoublons::GroupeImages(g) | LigneDoublons::Image(g, _) => Some(g),
            _ => None,
        }
    }

    /// Une recherche (doublons, images ou petits fichiers) tourne-t-elle ?
    pub fn cherche(&self) -> bool {
        self.recherche.is_some()
            || self.recherche_images.is_some()
            || self.recherche_petits.is_some()
    }

    /// Une recherche a-t-elle déjà donné des résultats ?
    pub fn resultats(&self) -> bool {
        self.faite || self.bilan_images.is_some() || self.bilan_petits.is_some()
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
        } else if let Some(g) = self.groupe_images_choisi() {
            if !self.images_deplies.remove(&g) {
                self.images_deplies.insert(g);
            }
            LigneDoublons::GroupeImages(g)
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
        // Les petits fichiers déjà trouvés restent (une autre recherche).
        let petits: Vec<Groupe> = self.groupes.drain(..).filter(|g| g.petit).collect();
        self.groupes = resultats.groupes;
        self.groupes.extend(petits);
        self.retirer_petits_des_dossiers_proposes();
        self.presque = resultats.presque;
        self.deplies.clear();
        self.paires_depliees.clear();
        self.curseur = Curseur::default();
        self.faite = true;
        self.interrompue = interrompue;
        self.erreur = None;
        self.retirer_images_deja_proposees();
    }

    /// Prend les résultats d'une recherche d'images terminée.
    pub fn recevoir_images(&mut self, resultats: ResultatsImages, interrompue: bool) {
        self.images = resultats.groupes;
        self.images_deplies.clear();
        self.bilan_images = Some(BilanImages {
            examinees: resultats.examinees,
            non_examinees: resultats.non_examinees,
            ecartees: resultats.ecartees,
            interrompue,
        });
        self.erreur = None;
        self.retirer_images_deja_proposees();
        // La sélection va sur la section des images, qu'on vient de demander.
        if let Some(i) = self
            .lignes()
            .iter()
            .position(|l| *l == LigneDoublons::SectionImages)
        {
            self.aller(i);
        }
    }

    /// Prend les résultats d'une recherche de petits fichiers terminée : ils
    /// remplacent ceux de la précédente.
    pub fn recevoir_petits(&mut self, resultats: ResultatsPetits) {
        self.groupes.retain(|g| !g.petit);
        self.groupes.extend(resultats.groupes);
        self.bilan_petits = Some(resultats.bilan);
        self.deplies.clear();
        self.erreur = None;
        self.retirer_petits_des_dossiers_proposes();
        // La sélection va sur la section, qu'on vient de demander.
        if let Some(i) = self
            .lignes()
            .iter()
            .position(|l| *l == LigneDoublons::SectionPetits)
        {
            self.aller(i);
        }
    }

    /// Un petit fichier situé dans une copie de dossier proposée n'est pas
    /// proposé à part : il part avec son dossier (comme les gros fichiers).
    fn retirer_petits_des_dossiers_proposes(&mut self) {
        let dossiers: Vec<PathBuf> = self
            .groupes
            .iter()
            .filter(|g| g.est_dossier())
            .flat_map(|g| g.copies_supprimables().map(|c| c.chemin.clone()))
            .collect();
        if dossiers.is_empty() {
            return;
        }
        for groupe in self.groupes.iter_mut().filter(|g| g.petit) {
            let garde = groupe.exemplaire_garde().chemin.clone();
            groupe
                .copies
                .retain(|c| !dossiers.iter().any(|d| c.chemin.starts_with(d)));
            match groupe.copies.iter().position(|c| c.chemin == garde) {
                Some(rang) => groupe.garde = rang,
                // L'exemplaire gardé part avec son dossier : le groupe n'a
                // plus de référence sûre, il est retiré.
                None => groupe.copies.clear(),
            }
        }
        self.groupes
            .retain(|g| g.copies.len() >= 2 && g.gain_brut() > 0);
    }

    /// Une image déjà proposée comme copie exacte (doublon) ne l'est pas
    /// une seconde fois comme image similaire.
    fn retirer_images_deja_proposees(&mut self) {
        let exactes: HashSet<PathBuf> = self
            .groupes
            .iter()
            .flat_map(|g| g.copies_supprimables().map(|c| c.chemin.clone()))
            .collect();
        if exactes.is_empty() {
            return;
        }
        self.retirer_images(|chemin| exactes.contains(chemin));
    }

    /// Retire des groupes d'images celles que `retirer` désigne ; un groupe
    /// qui n'a plus rien à proposer disparaît.
    fn retirer_images(&mut self, retirer: impl Fn(&Path) -> bool) {
        for groupe in &mut self.images {
            let garde = groupe.exemplaire_garde().copie.chemin.clone();
            groupe.images.retain(|im| !retirer(&im.copie.chemin));
            match groupe.images.iter().position(|im| im.copie.chemin == garde) {
                Some(rang) => groupe.garde = rang,
                // L'exemplaire gardé est parti : le groupe n'a plus de
                // référence, il est retiré plus bas.
                None => groupe.images.clear(),
            }
        }
        self.images.retain(|g| g.images.len() >= 2 && g.gain() > 0);
        self.images_deplies.clear();
        let n = self.lignes().len();
        self.curseur.aller(self.curseur.selection, n);
    }

    /// Un nouvel index : les résultats ne correspondent plus.
    pub fn oublier(&mut self) {
        if let Some(recherche) = self.recherche.take() {
            recherche.avancement.annuler();
        }
        if let Some(recherche) = self.recherche_images.take() {
            recherche.avancement.annuler();
        }
        if let Some(recherche) = self.recherche_petits.take() {
            recherche.avancement.annuler();
        }
        *self = Self::default();
    }

    /// Échap pendant une recherche : l'annuler.
    pub fn annuler_recherche(&self) {
        if let Some(recherche) = &self.recherche {
            recherche.avancement.annuler();
        }
        if let Some(recherche) = &self.recherche_images {
            recherche.avancement.annuler();
        }
        if let Some(recherche) = &self.recherche_petits {
            recherche.avancement.annuler();
        }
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
        self.groupes
            .retain(|g| g.copies.len() >= 2 && g.gain_brut() > 0);
        self.deplies.clear();
        // Une paire dont un dossier est parti n'a plus lieu d'être.
        self.presque
            .retain(|r| !parti(&r.a.chemin) && !parti(&r.b.chemin));
        self.paires_depliees.clear();
        self.retirer_images(parti);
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
            partage: Default::default(),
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
            blocs: crate::partage::Blocs::Prives,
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
                        petit: false,
                    },
                    Groupe {
                        copies: vec![copie("/a/2"), copie("/b/2")],
                        garde: 0,
                        raison: Raison::Premier,
                        petit: false,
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

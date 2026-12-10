//! Un scan qui tourne en arrière-plan pendant que l'interface reste active.
//!
//! Le scan s'exécute dans un fil séparé. L'interface lit sa progression (des
//! compteurs partagés) à chaque rafraîchissement, et récupère le bilan quand
//! le fil a terminé.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::index::Greffe;
use crate::index::emplacement::Destination;
use crate::scan::arbre::Totaux;
use crate::scan::progression::Progression;
use crate::scan::{self, IndexEnregistre, Plan};

/// Ce qu'un scan terminé laisse derrière lui.
#[derive(Debug)]
pub struct Bilan {
    pub duree: Duration,
    pub total: Totaux,
    pub illisibles: usize,
    /// Dossiers exclus par l'utilisateur, partitions entières comprises.
    pub exclus: usize,
    /// Le scan a été annulé : l'index précédent est conservé.
    pub interrompu: bool,
    /// L'index écrit, si le scan est allé au bout.
    pub index: Option<IndexEnregistre>,
    /// Rescan ciblé : ce que la greffe a changé dans l'index.
    pub greffe: Option<Greffe>,
}

/// Ce que le fil fait du résultat.
#[derive(Debug, Clone)]
pub enum Ecriture {
    /// Rien (essais).
    Aucune,
    /// Scan complet : l'index est remplacé.
    Index(Destination),
    /// Rescan ciblé (E1-7) : les dossiers sont greffés dans l'index existant.
    Greffe(Destination),
}

/// Un scan en cours.
#[derive(Debug)]
pub struct TacheScan {
    /// `Arc` (« compteur de références partagé ») : la progression est
    /// possédée à la fois par l'interface et par le fil de scan.
    pub progression: Arc<Progression>,
    pub debut: Instant,
    /// Espace occupé estimé, pour le pourcentage d'avancement (0 = inconnu).
    pub espace_estime: u64,
    pub racines: Vec<PathBuf>,
    /// Rescan ciblé (l'interface reste utilisable pendant ce temps).
    pub cible: bool,
    fil: JoinHandle<anyhow::Result<Bilan>>,
}

impl TacheScan {
    /// Lance le scan dans un nouveau fil. Si `destination` est donnée,
    /// l'index y est enregistré à la fin.
    pub fn demarrer(plan: Plan, destination: Option<Destination>) -> Self {
        let ecriture = destination.map_or(Ecriture::Aucune, Ecriture::Index);
        Self::lancer(plan, ecriture)
    }

    /// Lance un rescan ciblé (E1-7) : le résultat est greffé dans l'index.
    pub fn demarrer_rescan(plan: Plan, destination: Destination) -> Self {
        Self::lancer(plan, Ecriture::Greffe(destination))
    }

    fn lancer(plan: Plan, ecriture: Ecriture) -> Self {
        let progression = Arc::new(Progression::default());
        let cible = matches!(ecriture, Ecriture::Greffe(_));
        // L'espace occupé de la partition n'a pas de sens pour un dossier.
        let espace_estime = if cible { 0 } else { plan.espace_occupe() };
        let racines = plan.racines.clone();

        let pour_le_fil = Arc::clone(&progression);
        // `move` : la closure prend possession de `plan`, `ecriture` et
        // `pour_le_fil`, qui partent avec le nouveau fil.
        let fil = std::thread::spawn(move || executer(&plan, &ecriture, &pour_le_fil));

        Self {
            progression,
            debut: Instant::now(),
            espace_estime,
            racines,
            cible,
            fil,
        }
    }

    /// Le fil de scan a-t-il terminé ?
    pub fn est_fini(&self) -> bool {
        self.fil.is_finished()
    }

    /// Demande l'arrêt du scan. Il s'arrête au prochain dossier.
    pub fn annuler(&self) {
        self.progression.annuler();
    }

    /// Avancement estimé entre 0 et 1, si l'espace à parcourir est connu.
    pub fn avancement(&self) -> Option<f64> {
        (self.espace_estime > 0).then(|| {
            let fait = self.progression.etat().taille_disque as f64;
            (fait / self.espace_estime as f64).clamp(0.0, 1.0)
        })
    }

    /// Attend la fin du fil et renvoie le bilan. `self` est consommé : la
    /// tâche n'existe plus après.
    pub fn terminer(self) -> anyhow::Result<Bilan> {
        match self.fil.join() {
            Ok(resultat) => resultat,
            Err(_) => anyhow::bail!("le scan s'est arrêté brutalement"),
        }
    }
}

/// Le travail du fil : parcourir, puis enregistrer l'index (ou y greffer
/// les dossiers rescannés) si le parcours est allé au bout.
pub fn executer(
    plan: &Plan,
    ecriture: &Ecriture,
    progression: &Progression,
) -> anyhow::Result<Bilan> {
    // Pour les essais dans un vrai terminal (`scripts/essai-terminal.sh`) :
    // un plantage volontaire du fil du scan (AUDIT L2-1).
    if std::env::var_os("JDD_ESSAI_PLANTAGE").is_some() {
        panic!("plantage d'essai demandé par JDD_ESSAI_PLANTAGE");
    }
    let debut = Instant::now();
    let rapports = scan::executer(plan, progression)?;
    let duree = debut.elapsed();

    let mut total = Totaux::default();
    for r in &rapports {
        total += r.racine.totaux;
    }
    let interrompu = progression.est_annule() || rapports.iter().any(|r| r.interrompu);

    let (index, greffe) = match ecriture {
        _ if interrompu => (None, None),
        Ecriture::Aucune => (None, None),
        Ecriture::Index(destination) => (
            Some(scan::enregistrer_index(
                destination,
                &rapports,
                plan.selection.as_ref(),
                duree,
                false,
            )?),
            None,
        ),
        Ecriture::Greffe(destination) => (None, Some(scan::greffer_index(destination, &rapports)?)),
    };

    Ok(Bilan {
        duree,
        total,
        illisibles: rapports.iter().map(|r| r.illisibles.len()).sum(),
        exclus: rapports.iter().map(|r| r.exclus.len()).sum::<usize>() + plan.racines_exclues.len(),
        interrompu,
        index,
        greffe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn un_scan_annule_n_ecrit_pas_l_index() {
        // Préparer : un dossier à scanner, une destination, une progression déjà annulée
        let a_scanner = TempDir::new().unwrap();
        std::fs::write(a_scanner.path().join("f"), b"x").unwrap();
        let donnees = TempDir::new().unwrap();
        let destination = Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        };
        let plan = scan::planifier(Some(a_scanner.path())).unwrap();
        let progression = Progression::default();
        progression.annuler();

        // Agir
        let bilan = executer(&plan, &Ecriture::Index(destination.clone()), &progression).unwrap();

        // Vérifier
        assert!(bilan.interrompu);
        assert!(bilan.index.is_none());
        assert!(
            !destination.fichier_index().exists(),
            "l'index ne doit pas être écrit"
        );
    }

    #[test]
    fn sans_destination_le_scan_n_ecrit_rien() {
        let a_scanner = TempDir::new().unwrap();
        let plan = scan::planifier(Some(a_scanner.path())).unwrap();

        let bilan = executer(&plan, &Ecriture::Aucune, &Progression::default()).unwrap();

        assert!(!bilan.interrompu);
        assert!(bilan.index.is_none());
    }
}

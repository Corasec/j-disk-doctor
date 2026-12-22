//! Scanner du disque.
//!
//! - `montages` : quelles partitions scanner (D-20) ;
//! - `parcours` : le parcours parallèle d'une arborescence (D-19) ;
//! - `arbre` : le résultat en mémoire ;
//! - `progression` : les compteurs partagés pendant le scan ;
//! - `resume` : le résumé affiché à la fin de `jdd scan`.

pub mod arbre;
pub mod exclusions;
pub mod instantanes;
pub mod montages;
pub mod parcours;
pub mod progression;
mod resume;

use std::collections::HashSet;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};

use crate::format;
use crate::index::{self, emplacement, emplacement::Destination};
use crate::preferences;
use crate::regles::Environnement;
use crate::textes::t;
use exclusions::Exclusions;
use montages::Selection;
use parcours::{Options, Rapport};
use progression::Progression;

/// Ce qu'un scan va parcourir.
#[derive(Debug)]
pub struct Plan {
    /// Les dossiers racines à parcourir, dans l'ordre.
    pub racines: Vec<PathBuf>,
    /// La sélection des montages (scan complet du disque uniquement).
    pub selection: Option<Selection>,
    /// Tous les points de montage, où le parcours s'arrête.
    pub points_de_montage: HashSet<PathBuf>,
    /// Les dossiers à ne pas parcourir (E1-9).
    pub exclusions: Exclusions,
    /// Les partitions entières écartées parce qu'exclues.
    pub racines_exclues: Vec<PathBuf>,
}

impl Plan {
    /// Applique les exclusions de l'utilisateur. Dans un scan complet, une
    /// partition exclue (ou dans un dossier exclu) n'est pas parcourue du
    /// tout ; un dossier demandé explicitement (`jdd scan <dossier>`) l'est,
    /// mais ses sous-dossiers exclus sont sautés.
    pub fn avec_exclusions(mut self, exclusions: Exclusions) -> Self {
        if self.est_complet() {
            let (exclues, gardees): (Vec<PathBuf>, Vec<PathBuf>) =
                self.racines.into_iter().partition(|r| exclusions.couvre(r));
            self.racines = gardees;
            self.racines_exclues = exclues;
        }
        self.exclusions = exclusions;
        self
    }

    /// Un scan complet du disque (par opposition au scan d'un seul dossier).
    pub fn est_complet(&self) -> bool {
        self.selection.is_some()
    }

    /// Estimation de l'espace occupé sur les partitions à scanner, pour
    /// afficher un pourcentage d'avancement. Approximatif : les zones
    /// illisibles ne seront pas parcourues.
    pub fn espace_occupe(&self) -> u64 {
        self.racines
            .iter()
            .filter_map(|r| rustix::fs::statvfs(r.as_path()).ok())
            .map(|s| {
                s.f_blocks
                    .saturating_sub(s.f_bfree)
                    .saturating_mul(s.f_frsize)
            })
            .sum()
    }
}

/// Prépare un scan.
///
/// - `chemin` donné : ce dossier seulement, sans franchir de montage ;
/// - sinon : toutes les partitions locales (D-20).
pub fn planifier(chemin: Option<&Path>) -> anyhow::Result<Plan> {
    let tous_les_montages = montages::lire().unwrap_or_default();
    let points_de_montage: HashSet<PathBuf> =
        tous_les_montages.iter().map(|m| m.point.clone()).collect();

    let plan = match chemin {
        Some(chemin) => {
            let racine = std::fs::canonicalize(chemin)
                .with_context(|| t().acces_impossible(&chemin.display().to_string()))?;
            Plan {
                racines: vec![racine],
                selection: None,
                points_de_montage,
                exclusions: Exclusions::default(),
                racines_exclues: Vec::new(),
            }
        }
        None => {
            // Couture (voir `plateforme`) : sans la table des montages, `/`
            // mènerait aux disques externes et réseau.
            crate::plateforme::disponible(crate::plateforme::Fonction::ScanComplet)
                .map_err(anyhow::Error::msg)?;
            let mut selection = montages::selectionner(&tous_les_montages);
            montages::ecarter_fichiers(&mut selection, montages::est_un_dossier);
            // AUDIT P-6 : le parcours d'un montage s'arrête devant ce qui
            // est scanné ailleurs, à sa place habituelle.
            let points_de_montage: HashSet<PathBuf> = points_de_montage
                .into_iter()
                .chain(selection.scannes_ailleurs.iter().cloned())
                .collect();
            let mut racines: Vec<PathBuf> = selection
                .a_scanner
                .iter()
                .map(|m| m.point.clone())
                .collect();
            if racines.is_empty() {
                // Table des montages indisponible (conteneur minimal…) : on scanne `/`.
                racines.push(PathBuf::from("/"));
            }
            Plan {
                racines,
                selection: Some(selection),
                points_de_montage,
                exclusions: Exclusions::default(),
                racines_exclues: Vec::new(),
            }
        }
    };
    Ok(plan)
}

/// Prépare le rescan ciblé de quelques dossiers (E1-7). Un dossier contenu
/// dans un autre de la liste est inutile : seul le plus haut est gardé. Un
/// dossier disparu entre-temps est ignoré. Comme pour `jdd scan <dossier>`,
/// aucun point de montage n'est franchi.
pub fn planifier_rescan(chemins: &[PathBuf]) -> Plan {
    let points_de_montage: HashSet<PathBuf> = montages::lire()
        .unwrap_or_default()
        .into_iter()
        .map(|m| m.point)
        .collect();
    let mut racines: Vec<PathBuf> = chemins
        .iter()
        .filter_map(|c| std::fs::canonicalize(c).ok())
        // `R` sur un instantané non monté (AUDIT P-3) : jamais parcouru.
        .filter(|c| !est_un_instantane(c))
        .collect();
    // Trié, un dossier vient juste avant ce qu'il contient.
    racines.sort();
    racines.dedup();
    let mut gardees: Vec<PathBuf> = Vec::new();
    for racine in racines {
        if !gardees.iter().any(|g| racine.starts_with(g)) {
            gardees.push(racine);
        }
    }
    Plan {
        racines: gardees,
        selection: None,
        points_de_montage,
        exclusions: Exclusions::default(),
        racines_exclues: Vec::new(),
    }
}

/// Ce dossier est-il un instantané non monté (AUDIT P-3), vu depuis son
/// dossier parent ?
fn est_un_instantane(chemin: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Some(parent), Ok(meta)) = (chemin.parent(), std::fs::symlink_metadata(chemin)) else {
        return false;
    };
    std::fs::symlink_metadata(parent)
        .is_ok_and(|p| instantanes::est_instantane(chemin, &meta, p.dev()))
}

/// Parcourt toutes les racines du plan, l'une après l'autre (chacune en parallèle).
pub fn executer(plan: &Plan, progression: &Progression) -> anyhow::Result<Vec<Rapport>> {
    let mut rapports = Vec::with_capacity(plan.racines.len());
    for racine in &plan.racines {
        let options = Options {
            // On s'arrête à tous les points de montage, sauf la racine elle-même.
            points_de_montage: plan
                .points_de_montage
                .iter()
                .filter(|p| p.as_path() != racine.as_path())
                .cloned()
                .collect(),
            exclusions: plan.exclusions.clone(),
            ..Options::default()
        };
        let rapport = match parcours::scanner(racine, &options, progression) {
            Ok(rapport) => rapport,
            // Scan complet : une partition qu'on ne peut pas parcourir devient
            // une zone illisible, et les autres sont quand même scannées
            // (AUDIT L4-1). Un dossier demandé explicitement, lui, doit
            // l'être : l'erreur arrête tout.
            Err(erreur) if plan.est_complet() => parcours::Rapport::illisible(racine, &erreur),
            Err(erreur) => {
                return Err(erreur)
                    .with_context(|| t().scan_impossible(&racine.display().to_string()));
            }
        };
        rapports.push(rapport);
        if progression.est_annule() {
            break;
        }
    }
    Ok(rapports)
}

/// Un index qui vient d'être écrit.
#[derive(Debug, Clone)]
pub struct IndexEnregistre {
    pub chemin: PathBuf,
    pub taille: u64,
    pub duree_ecriture: Duration,
}

/// Enregistre un scan dans l'index de `destination` (D-22).
pub fn enregistrer_index(
    destination: &Destination,
    rapports: &[Rapport],
    selection: Option<&Selection>,
    duree: Duration,
    privilegie: bool,
) -> anyhow::Result<IndexEnregistre> {
    emplacement::creer_dossier(&destination.dossier, destination.proprietaire)?;

    let chemin = destination.fichier_index();
    let debut = Instant::now();
    let scan = index::Scan {
        rapports,
        selection,
        duree,
        privilegie,
        seuil_gros_fichier: parcours::SEUIL_GROS_FICHIER,
    };
    let taille = index::enregistrer(&chemin, &scan, destination.proprietaire)
        .context(t().enregistrement_index_impossible())?;

    Ok(IndexEnregistre {
        chemin,
        taille,
        duree_ecriture: debut.elapsed(),
    })
}

/// Note le scan de l'index de `destination` dans l'historique (E1-8), s'il
/// n'y est pas déjà.
pub fn noter_historique(destination: &Destination) -> anyhow::Result<bool> {
    let index = index::Index::ouvrir(&destination.fichier_index())?;
    crate::historique::Historique::ouvrir(&destination.dossier)?.importer(&index)
}

/// Greffe un rescan ciblé dans l'index de `destination` (E1-7).
pub fn greffer_index(
    destination: &Destination,
    rapports: &[Rapport],
) -> anyhow::Result<index::Greffe> {
    index::greffer(
        &destination.fichier_index(),
        rapports,
        destination.proprietaire,
    )
    .context(t().mise_a_jour_index_impossible())
}

/// `jdd scan` : scan sans interface, résumé, puis index (scan complet seulement).
pub fn lancer(chemin: Option<PathBuf>, privilegie: bool) -> anyhow::Result<()> {
    verifier_droits(privilegie, rustix::process::geteuid().is_root())?;
    let (exclusions, refus) = exclusions_utilisateur(privilegie);
    for refus in &refus {
        eprintln!("{}", t().prefixe_preferences(refus));
    }
    // Pour les essais (CONTRIBUTING.md), comme l'interface : sans dossier
    // demandé, `JDD_RACINE_SCAN` remplace le disque entier, et l'index est
    // écrit comme pour un scan complet (AUDIT L5-1). Ne peut que réduire ce
    // qui est lu.
    let racine_essai = racine_d_essai(chemin.as_deref(), std::env::var_os("JDD_RACINE_SCAN"));
    if let Some(racine) = &racine_essai {
        println!("{}", t().scan_limite(&racine.display().to_string()));
    }
    let plan =
        planifier(chemin.as_deref().or(racine_essai.as_deref()))?.avec_exclusions(exclusions);
    for racine in &plan.racines_exclues {
        println!("{}", t().partition_exclue(&racine.display().to_string()));
    }

    let progression = Progression::default();
    let debut = Instant::now();
    let fini = AtomicBool::new(false);

    // `thread::scope` : les fils créés ici peuvent emprunter `progression` et
    // `fini`, car Rust garantit qu'ils sont terminés à la fin du bloc.
    let rapports = std::thread::scope(|portee| {
        portee.spawn(|| afficher_progression(&progression, &fini));
        let resultat = executer(&plan, &progression);
        fini.store(true, Ordering::Relaxed);
        resultat
    })?;

    let duree = debut.elapsed();
    resume::afficher(&rapports, plan.selection.as_ref(), duree, privilegie);

    if !plan.est_complet() && racine_essai.is_none() {
        println!("\n{}", t().scan_d_un_dossier());
    } else if rapports.iter().any(|r| r.interrompu) {
        println!("\n{}", t().scan_interrompu_index_garde());
    } else {
        let destination = if privilegie {
            emplacement::destination_privilegiee()?
        } else {
            emplacement::destination_utilisateur()?
        };
        let ecrit = enregistrer_index(
            &destination,
            &rapports,
            plan.selection.as_ref(),
            duree,
            privilegie,
        )?;
        println!(
            "\n{}",
            t().index_enregistre(
                &ecrit.chemin.display().to_string(),
                &format::taille(ecrit.taille),
                &format::duree(ecrit.duree_ecriture),
            )
        );
        // L'historique (E1-8) : root n'y écrit pas, l'interface notera ce
        // scan à sa prochaine ouverture.
        if !privilegie && let Err(erreur) = noter_historique(&destination) {
            eprintln!(
                "{}",
                t().historique_non_mis_a_jour(&crate::erreur::chaine(&erreur))
            );
        }
    }
    Ok(())
}

/// `jdd scan --scheduled` (E9-2) : un scan complet ordinaire, sauf si
/// l'interface est ouverte (elle a peut-être un scan en cours, et son
/// utilisateur la main) ou si l'index vient d'un scan privilégié, qu'un
/// scan ordinaire remplacerait en silence (E1-11). Sauter n'est pas une
/// erreur : la minuterie réessaiera la semaine suivante.
pub fn lancer_planifie() -> anyhow::Result<()> {
    let dossier = emplacement::destination_utilisateur()?.dossier;
    if let Some(raison) = crate::planification::raison_de_sauter(&dossier) {
        println!("{raison}");
        return Ok(());
    }
    lancer(None, false)
}

/// Le dossier imposé par `JDD_RACINE_SCAN` (vide : ignorée), seulement si
/// aucun dossier n'est demandé sur la ligne de commande.
fn racine_d_essai(demande: Option<&Path>, variable: Option<std::ffi::OsString>) -> Option<PathBuf> {
    if demande.is_some() {
        return None;
    }
    variable.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Les exclusions des préférences de l'utilisateur, et ce qui en est
/// refusé. En scan privilégié, celles de l'utilisateur **d'origine** :
/// root n'a pas de préférences à lui. Sa variable `XDG_CONFIG_HOME` n'étant
/// pas connue sous root, on lit `~/.config`.
pub fn exclusions_utilisateur(privilegie: bool) -> (Exclusions, Vec<String>) {
    let env = if privilegie {
        emplacement::dossier_personnel_d_origine()
            .ok()
            .map(|home| Environnement::depuis(&home, |_| None))
    } else {
        Environnement::actuel()
    };
    let Some(env) = env else {
        return (Exclusions::default(), Vec::new());
    };
    let chargement = preferences::charger(&preferences::chemin(&env.config));
    let mut refus = chargement.avertissements;
    if let Some(raison) = chargement.fichier.abime {
        refus.push(t().preferences_illisibles_scan(&raison));
    }
    let exclusions = Exclusions::depuis(&chargement.preferences.exclusions, &env);
    refus.extend(exclusions.refusees.iter().cloned());
    (exclusions, refus)
}

/// Le mode privilégié exige root, et root exige le mode privilégié : l'intention
/// doit toujours être explicite (D-11).
fn verifier_droits(privilegie: bool, est_root: bool) -> anyhow::Result<()> {
    match (privilegie, est_root) {
        (true, false) => bail!(t().privilegie_sans_root()),
        (false, true) => bail!(t().root_sans_privilegie()),
        _ => Ok(()),
    }
}

/// Affiche la progression sur une seule ligne, tant que le scan n'est pas fini.
/// Rien n'est affiché si la sortie n'est pas un terminal (redirection vers un fichier).
fn afficher_progression(progression: &Progression, fini: &AtomicBool) {
    let mut sortie = std::io::stderr();
    if !sortie.is_terminal() {
        return;
    }
    while !fini.load(Ordering::Relaxed) {
        let etat = progression.etat();
        let courant = progression
            .dossier_courant
            .lock()
            .map(|c| raccourcir(&c, 50))
            .unwrap_or_default();
        // `\r` revient en début de ligne, `\x1b[2K` efface la ligne.
        let _ = write!(
            sortie,
            "\r\x1b[2K  {}",
            t().progression_cli(etat.fichiers, &format::taille(etat.taille_disque), &courant),
        );
        let _ = sortie.flush();
        std::thread::sleep(Duration::from_millis(150));
    }
    let _ = write!(sortie, "\r\x1b[2K");
}

/// Raccourcit un chemin par la gauche pour qu'il tienne en `max` caractères.
fn raccourcir(chemin: &Path, max: usize) -> String {
    let texte = chemin.to_string_lossy();
    let nb = texte.chars().count();
    if nb <= max {
        texte.into_owned()
    } else {
        let fin: String = texte.chars().skip(nb - (max - 1)).collect();
        format!("…{fin}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(racines: Vec<PathBuf>, complet: bool) -> Plan {
        Plan {
            racines,
            selection: complet.then(Selection::default),
            points_de_montage: HashSet::new(),
            exclusions: Exclusions::default(),
            racines_exclues: Vec::new(),
        }
    }

    #[test]
    fn scan_complet_une_racine_impossible_devient_illisible_et_les_autres_sont_scannees() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join("hostname");
        std::fs::write(&fichier, "ana-pc").unwrap();
        let disque = dossier.path().join("disque");
        std::fs::create_dir(&disque).unwrap();
        std::fs::write(disque.join("photo.jpg"), [0u8; 5000]).unwrap();

        let rapports = executer(
            &plan(vec![fichier.clone(), disque.clone()], true),
            &progression::Progression::default(),
        )
        .unwrap();

        assert_eq!(rapports.len(), 2);
        assert!(rapports[0].racine.illisible);
        assert_eq!(rapports[0].illisibles[0].chemin, fichier);
        assert!(
            rapports[0].illisibles[0]
                .raison
                .contains("n'est pas un dossier")
        );
        assert_eq!(rapports[1].racine.totaux.fichiers, 1);
    }

    #[test]
    fn un_dossier_demande_qui_ne_peut_pas_etre_parcouru_arrete_le_scan() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join("hostname");
        std::fs::write(&fichier, "ana-pc").unwrap();

        let erreur = executer(
            &plan(vec![fichier], false),
            &progression::Progression::default(),
        )
        .unwrap_err();

        assert!(format!("{erreur:#}").contains("n'est pas un dossier"));
    }

    #[test]
    fn la_racine_d_essai_ne_sert_que_sans_dossier_demande() {
        let variable = || Some(std::ffi::OsString::from("/tmp/essai"));

        assert_eq!(
            racine_d_essai(None, variable()),
            Some(PathBuf::from("/tmp/essai"))
        );
        assert_eq!(racine_d_essai(Some(Path::new("/autre")), variable()), None);
        assert_eq!(racine_d_essai(None, Some("".into())), None);
        assert_eq!(racine_d_essai(None, None), None);
    }

    #[test]
    fn le_mode_privilegie_sans_root_est_refuse() {
        assert!(verifier_droits(true, false).is_err());
    }

    #[test]
    fn root_sans_mode_privilegie_est_refuse() {
        assert!(verifier_droits(false, true).is_err());
    }

    #[test]
    fn utilisateur_normal_et_root_explicite_sont_acceptes() {
        assert!(verifier_droits(false, false).is_ok());
        assert!(verifier_droits(true, true).is_ok());
    }

    #[test]
    fn un_chemin_long_est_raccourci_par_la_gauche() {
        let court = raccourcir(Path::new("/home/a/b"), 50);
        let long = raccourcir(
            Path::new("/home/utilisateur/projets/tres/profond/dossier"),
            20,
        );

        assert_eq!(court, "/home/a/b");
        assert_eq!(long.chars().count(), 20);
        assert!(long.starts_with('…') && long.ends_with("dossier"));
    }
}

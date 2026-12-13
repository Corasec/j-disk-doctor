//! Petits fichiers en double (AUDIT D-2) : de 16 Ko à 1 Mo.
//!
//! L'index ne garde que les fichiers de 1 Mo et plus (D-21) : les plus
//! petits ne sont connus que par leur nombre et leur taille totale. Pour
//! trouver trois copies d'une facture de 300 Ko, il faut donc **relire le
//! disque**. Cette recherche n'est jamais automatique : l'utilisateur la
//! lance (touche `f`), prévenu qu'elle peut durer plusieurs minutes, et
//! peut l'arrêter (Échap). Ses résultats ne valent que pour la session :
//! rien n'est écrit dans l'index.
//!
//! Même principe que la recherche ordinaire (D-14) : **seules les données de
//! l'utilisateur** sont examinées. Ne sont pas parcourus : les dossiers
//! cachés, les dossiers d'outils (`node_modules`, `venv`…), les projets et
//! dépôts git, les zones décrites par une règle non protégée (caches…), les
//! exclusions de l'utilisateur et les autres disques montés dans le dossier
//! relu (disque externe, partage réseau : lents, et hors de ce qu'on a
//! demandé). Ensuite, le même entonnoir que pour les gros fichiers (taille,
//! empreinte partielle, empreinte complète), le même exemplaire gardé, et la
//! même comparaison octet par octet avant la corbeille (S-14).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use super::{Avancement, Copie, DOSSIERS_OUTILS, Groupe, Preferences, REPERES_PROJET};
use crate::panier::Identite;
use crate::regles::{Environnement, Regles};
use crate::risque::Risque;
use crate::scan::exclusions::Exclusions;
use crate::scan::parcours::SEUIL_GROS_FICHIER;

/// En dessous, le gain ne vaut pas la lecture (et les fichiers de quelques
/// octets identiques sont légion : fichiers vides de fait, marqueurs…).
pub const TAILLE_MIN: u64 = 16 * 1024;

/// Pourquoi un dossier n'est pas relu (et compté à part dans le bilan).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Saute {
    Illisibles,
    Projets,
    /// Dossiers cachés (`.cache`, `.config`…).
    Caches,
    /// `node_modules`, `go/pkg/mod`, données des snaps…
    Outils,
    Exclusions,
    AutresDisques,
    /// Caches et dossiers décrits par une règle.
    Regles,
}

impl Saute {
    pub fn libelle(self) -> &'static str {
        crate::textes::t().saute(self)
    }
}

/// Ce que la relecture a parcouru, pour la fiche de la section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BilanPetits {
    /// La racine relue (le dossier personnel, en temps normal).
    pub racine: PathBuf,
    pub dossiers: u64,
    /// Fichiers de 16 Ko à 1 Mo trouvés (examinés).
    pub fichiers: u64,
    /// Dossiers non parcourus, par raison.
    pub sautes: BTreeMap<Saute, u64>,
    pub interrompue: bool,
}

impl BilanPetits {
    fn sauter(&mut self, raison: Saute) {
        *self.sautes.entry(raison).or_default() += 1;
    }
}

/// Ce que trouve la recherche.
#[derive(Debug, Default)]
pub struct ResultatsPetits {
    /// Du plus gros gain au plus petit ; tous marqués `petit`.
    pub groupes: Vec<Groupe>,
    pub bilan: BilanPetits,
}

/// Toute la recherche : relecture de `racine`, puis comparaison des
/// contenus. S'arrête au plus tôt si elle est annulée (résultats partiels).
pub fn rechercher(
    racine: &Path,
    regles: &Regles,
    exclusions: &Exclusions,
    preferences: &Preferences,
    avancement: &Avancement,
) -> ResultatsPetits {
    let (candidats, mut bilan) = candidats(racine, regles, exclusions, avancement);
    let mut groupes = super::rechercher(candidats, preferences, avancement);
    for groupe in &mut groupes {
        groupe.petit = true;
    }
    bilan.interrompue = avancement.est_annule();
    ResultatsPetits { groupes, bilan }
}

/// La relecture : les fichiers de 16 Ko à 1 Mo de `racine`, regroupés par
/// taille, liens physiques fusionnés. Seuls restent les groupes d'au moins
/// deux fichiers dont un au moins pourrait partir.
pub fn candidats(
    racine: &Path,
    regles: &Regles,
    exclusions: &Exclusions,
    avancement: &Avancement,
) -> (Vec<Vec<Copie>>, BilanPetits) {
    let home = Environnement::actuel().map(|e| e.home);
    let mut bilan = BilanPetits {
        racine: racine.to_path_buf(),
        ..BilanPetits::default()
    };
    let Ok(infos) = std::fs::metadata(racine) else {
        return (Vec::new(), bilan);
    };
    let disque = infos.dev();
    let mut par_taille: HashMap<u64, Vec<Copie>> = HashMap::new();
    // Une pile plutôt qu'une fonction récursive : aucune limite de
    // profondeur, et l'annulation se vérifie à chaque dossier.
    let mut pile = vec![racine.to_path_buf()];
    while let Some(dossier) = pile.pop() {
        if avancement.est_annule() {
            break;
        }
        let Ok(lecture) = std::fs::read_dir(&dossier) else {
            bilan.sauter(Saute::Illisibles);
            continue;
        };
        // `flatten` saute les entrées illisibles ; `metadata` d'une entrée ne
        // suit pas les liens symboliques.
        let entrees: Vec<(PathBuf, std::fs::Metadata)> = lecture
            .flatten()
            .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
            .collect();
        // Un projet se reconnaît à un fichier repère ou à `.git` : ses
        // fichiers lui appartiennent. La racine relue n'en est jamais un (un
        // `Makefile` posé dans le dossier personnel n'en fait pas un projet).
        if dossier != racine && est_un_projet(&entrees) {
            bilan.sauter(Saute::Projets);
            continue;
        }
        bilan.dossiers += 1;
        avancement
            .dossiers_parcourus
            .fetch_add(1, Ordering::Relaxed);
        for (chemin, infos) in entrees {
            if infos.is_dir() {
                match raison_de_sauter(&chemin, &infos, disque, regles, exclusions, home.as_deref())
                {
                    Some(raison) => bilan.sauter(raison),
                    None => pile.push(chemin),
                }
                continue;
            }
            // Le seuil de l'index porte sur la place occupée (D-21) : ce qui
            // n'y est pas est exactement ce qui occupe moins de 1 Mo.
            let occupe = infos.blocks() * 512;
            if !infos.is_file() || infos.len() < TAILLE_MIN || occupe >= SEUIL_GROS_FICHIER {
                continue;
            }
            let regle = regles.pour(&chemin);
            if regle.is_some_and(|c| c.regle.risque != Risque::Protege) {
                continue;
            }
            bilan.fichiers += 1;
            avancement.petits_trouves.fetch_add(1, Ordering::Relaxed);
            par_taille.entry(infos.len()).or_default().push(Copie {
                chemin,
                identite: Identite {
                    peripherique: infos.dev(),
                    inode: infos.ino(),
                },
                taille: infos.len(),
                taille_disque: occupe,
                modifie: infos.mtime(),
                protegee: regle.is_some(),
                dossier: None,
            });
        }
    }
    let mut groupes: Vec<Vec<Copie>> = par_taille.into_values().collect();
    for groupe in &mut groupes {
        // E7-2 : un seul nom par fichier réel.
        let mut vus = HashSet::new();
        groupe.retain(|c| vus.insert(c.identite));
    }
    groupes.retain(|g| g.len() >= 2 && g.iter().any(Copie::supprimable));
    (groupes, bilan)
}

/// Le dossier contient-il un fichier repère de projet, ou `.git` ?
fn est_un_projet(entrees: &[(PathBuf, std::fs::Metadata)]) -> bool {
    entrees.iter().any(|(chemin, infos)| {
        let nom = chemin.file_name().unwrap_or_default();
        nom == ".git" || (infos.is_file() && REPERES_PROJET.iter().any(|r| nom == *r))
    })
}

/// Pourquoi ce sous-dossier n'est pas parcouru, le cas échéant.
fn raison_de_sauter(
    chemin: &Path,
    infos: &std::fs::Metadata,
    disque: u64,
    regles: &Regles,
    exclusions: &Exclusions,
    home: Option<&Path>,
) -> Option<Saute> {
    let nom = chemin.file_name().unwrap_or_default();
    if nom.as_encoded_bytes().first() == Some(&b'.') {
        return Some(Saute::Caches);
    }
    let go_mod = nom == "mod" && chemin.parent().is_some_and(|p| p.ends_with("go/pkg"));
    if DOSSIERS_OUTILS.iter().any(|o| nom == *o) || go_mod || super::dans_donnees_snap(chemin, home)
    {
        return Some(Saute::Outils);
    }
    if exclusions.exclut(chemin) {
        return Some(Saute::Exclusions);
    }
    if infos.dev() != disque {
        return Some(Saute::AutresDisques);
    }
    if regles
        .pour(chemin)
        .is_some_and(|c| c.regle.risque != Risque::Protege)
    {
        return Some(Saute::Regles);
    }
    None
}

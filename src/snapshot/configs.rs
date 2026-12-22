//! Les fichiers de configuration du snapshot (E8-2, docs/SNAPSHOT.md) :
//! ce qui partirait dans l'archive, d'après les règles de sauvegarde.
//!
//! - **Règles** : `integrees/sauvegarde.toml`, intégré au binaire, puis
//!   celles de l'utilisateur dans `$XDG_CONFIG_HOME/j-disk-doctor/sauvegarde/`
//!   (même `id` = remplace), lues avec les mêmes garde-fous que les règles
//!   de nettoyage (S-12 : fichiers à soi, non modifiables par les autres).
//! - **Candidats** : ce qui est caché à la racine du dossier personnel
//!   (`~/.*`) et le contenu de `$XDG_CONFIG_HOME`.
//! - Chaque candidat prend la décision de la règle la plus précise qui le
//!   couvre ; une règle plus précise **à l'intérieur** (`~/.config/Code/User/
//!   settings.json` dans `~/.config/Code`) en détache sa partie. Un candidat
//!   qu'aucune règle ne couvre est « à décider » : il ne part pas.
//! - **Jamais**, quoi qu'en disent les règles : le cache (`$XDG_CACHE_HOME`),
//!   ce que les règles de nettoyage disent régénérable, les profils de
//!   navigateur, les sockets, tubes et fichiers spéciaux.
//! - Un fichier de plus de 10 Mo (`plafond` d'une règle) ne part pas : il
//!   est signalé, à copier à part. Les liens symboliques restent des liens,
//!   jamais suivis.
//!
//! Tout est lu sans rien modifier ; `crontab -l` et `dconf dump /` sont
//! seulement lus, avec un délai.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rayon::prelude::*;
use serde::Deserialize;

use super::{Config, Contexte, Manifeste, Raison, Signale, relatif_au_home};
use crate::regles::{Environnement, Motif};
use crate::risque::Risque;
use crate::textes::t;

/// Les règles fournies.
const INTEGREES: &str = include_str!("integrees/sauvegarde.toml");

/// Un fichier plus gros ne part pas, sauf `plafond` plus haut dans la règle.
pub const PLAFOND: u64 = 10 * 1024 * 1024;

/// Les règles de nettoyage dont ce qu'elles couvrent ne part jamais : les
/// profils de navigateur (mots de passe, cookies, historique).
const PROFILS_DE_NAVIGATEUR: &[&str] = &["profils-mozilla", "chromium-profils"];

/// Ce que dit une règle de sauvegarde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    /// Part dans l'archive. (L'ordre compte : à précision égale, la
    /// décision la plus prudente, la plus grande, l'emporte.)
    Garder,
    /// Ne part qu'avec `--secrets`, chiffré.
    Secret,
    /// Ne part pas, et n'est cité nulle part.
    Jamais,
}

/// Une règle telle qu'écrite.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegleEcrite {
    id: String,
    nom: String,
    famille: String,
    #[serde(default)]
    chemins: Vec<String>,
    decision: Decision,
    c_est_quoi: String,
    /// « 50 Mo » : la taille au-delà de laquelle un fichier ne part pas.
    #[serde(default)]
    plafond: Option<String>,
    /// Une commande dont la sortie est gardée en texte à la place des
    /// fichiers (`crontab -l`, `dconf dump /`). Règles fournies seulement.
    #[serde(default)]
    texte: Vec<String>,
    #[serde(default)]
    en: Option<crate::regles::TextesTraduits>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FichierSauvegarde {
    #[serde(default)]
    sauvegarde: Vec<RegleEcrite>,
}

/// Une règle de sauvegarde vérifiée, ses chemins résolus pour cette machine.
#[derive(Debug, Clone)]
pub struct RegleSauvegarde {
    pub id: String,
    nom: String,
    nom_en: Option<String>,
    pub famille: String,
    motifs: Vec<Motif>,
    pub decision: Decision,
    pub plafond: u64,
    pub texte: Vec<String>,
}

impl RegleSauvegarde {
    /// Le nom affiché, dans la langue en cours.
    pub fn nom(&self) -> &str {
        match crate::textes::langue() {
            crate::textes::Langue::Anglais => self.nom_en.as_deref().unwrap_or(&self.nom),
            crate::textes::Langue::Francais => &self.nom,
        }
    }
}

/// Les règles de sauvegarde chargées.
#[derive(Debug, Clone, Default)]
pub struct ReglesSauvegarde {
    regles: Vec<RegleSauvegarde>,
}

impl ReglesSauvegarde {
    /// Les règles fournies.
    pub fn integrees(env: &Environnement) -> Self {
        let mut regles = Self::default();
        // Une règle fournie invalide est un bogue, vu par les tests.
        let lues = analyser(INTEGREES, "sauvegarde.toml", env, true)
            .unwrap_or_else(|e| panic!("règle de sauvegarde intégrée invalide : {e}"));
        regles.ajouter(lues);
        regles
    }

    /// Les règles fournies, puis celles de l'utilisateur ; avec les
    /// erreurs des fichiers ignorés.
    pub fn charger(env: &Environnement) -> (Self, Vec<String>) {
        let mut regles = Self::integrees(env);
        let mut erreurs = Vec::new();
        for (nom, contenu) in crate::regles::lire_dossier_utilisateur(&dossier_utilisateur(env)) {
            match contenu.and_then(|texte| analyser(&texte, &nom, env, false)) {
                Ok(lues) => regles.ajouter(lues),
                Err(erreur) => erreurs.push(erreur),
            }
        }
        (regles, erreurs)
    }

    /// Une règle de même `id` remplace l'existante.
    pub fn ajouter(&mut self, regles: Vec<RegleSauvegarde>) {
        for regle in regles {
            match self.regles.iter_mut().find(|r| r.id == regle.id) {
                Some(existante) => *existante = regle,
                None => self.regles.push(regle),
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &RegleSauvegarde> {
        self.regles.iter()
    }

    /// La règle qui couvre ce chemin (lui-même ou un de ses ancêtres) : la
    /// plus précise, puis la plus prudente.
    pub fn pour(&self, chemin: &Path) -> Option<&RegleSauvegarde> {
        self.regles
            .iter()
            .flat_map(|r| {
                r.motifs
                    .iter()
                    .filter_map(move |m| m.couverture(chemin).map(|(_, p)| (p, r.decision, r)))
            })
            .max_by_key(|(p, d, _)| (*p, *d))
            .map(|(_, _, r)| r)
    }
}

/// Le dossier des règles de sauvegarde de l'utilisateur.
pub fn dossier_utilisateur(env: &Environnement) -> PathBuf {
    env.config.join("j-disk-doctor").join("sauvegarde")
}

/// Lit et vérifie un fichier de règles de sauvegarde.
pub fn analyser(
    texte: &str,
    source: &str,
    env: &Environnement,
    integree: bool,
) -> Result<Vec<RegleSauvegarde>, String> {
    let fichier: FichierSauvegarde = toml::from_str(texte).map_err(|erreur| {
        t().erreur_fichier_regles(source, &crate::erreur::toml(&erreur, texte))
    })?;
    let mut regles: Vec<RegleSauvegarde> = Vec::new();
    for ecrite in fichier.sauvegarde {
        let erreur = |message: String| t().erreur_regle(source, &ecrite.id, &message);
        if ecrite.id.is_empty()
            || !ecrite
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(erreur(t().id_invalide().into()));
        }
        if regles.iter().any(|r| r.id == ecrite.id) {
            return Err(erreur(t().id_deja_utilise().into()));
        }
        if ecrite.nom.trim().is_empty() || ecrite.c_est_quoi.trim().is_empty() {
            return Err(erreur(t().nom_et_c_est_quoi_obligatoires().into()));
        }
        // Sans chemin ni texte, une règle ne désigne rien : permis seulement
        // pour « jamais », qui sert à éteindre une règle fournie (même `id`).
        if ecrite.chemins.is_empty()
            && ecrite.texte.is_empty()
            && ecrite.decision != Decision::Jamais
        {
            return Err(erreur(t().chemin_necessaire().into()));
        }
        // Une commande lancée pendant le snapshot : seulement celles fournies
        // avec l'outil (comme les commandes des règles de nettoyage, D-13).
        if !ecrite.texte.is_empty() && !integree {
            return Err(erreur(t().sauvegarde_texte_reserve().into()));
        }
        let plafond = match &ecrite.plafond {
            None => PLAFOND,
            Some(p) => lire_taille(p).ok_or_else(|| erreur(t().sauvegarde_plafond_illisible(p)))?,
        };
        let mut motifs = Vec::new();
        for chemin in &ecrite.chemins {
            // Le dossier personnel, les dossiers XDG et d'outils (`$CARGO_HOME`,
            // AUDIT P-11), et `/etc` (lu à part, `super::etc`).
            if !(chemin == "~"
                || chemin.starts_with("~/")
                || chemin.starts_with('$')
                || chemin.starts_with("/etc/"))
            {
                return Err(erreur(t().sauvegarde_hors_du_dossier_personnel(chemin)));
            }
            let motif = Motif::analyser(chemin, env).map_err(erreur)?;
            if motif.a_joker() {
                return Err(erreur(t().sauvegarde_sans_joker(chemin)));
            }
            motifs.push(motif);
        }
        regles.push(RegleSauvegarde {
            id: ecrite.id,
            nom: ecrite.nom,
            nom_en: ecrite.en.and_then(|en| en.nom),
            famille: ecrite.famille,
            motifs,
            decision: ecrite.decision,
            plafond,
            texte: ecrite.texte,
        });
    }
    Ok(regles)
}

/// « 50 Mo », « 50Mo », « 1,5 Go », « 200 KB » : une taille en octets
/// (puissances de 1024, comme l'affichage de l'outil).
pub fn lire_taille(texte: &str) -> Option<u64> {
    let texte = texte.trim().replace(',', ".");
    let fin = texte
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(texte.len());
    let (nombre, unite) = texte.split_at(fin);
    let nombre: f64 = nombre.parse().ok()?;
    let puissance = match unite.trim().to_lowercase().as_str() {
        "" | "o" | "b" => 0,
        "ko" | "kb" | "kio" | "kib" => 1,
        "mo" | "mb" | "mio" | "mib" => 2,
        "go" | "gb" | "gio" | "gib" => 3,
        _ => return None,
    };
    Some((nombre * 1024f64.powi(puissance)) as u64)
}

/// Un chemin trouvé par une règle, ou un candidat : un élément à décider.
struct Trouve<'a> {
    chemin: PathBuf,
    regle: &'a RegleSauvegarde,
}

/// Les chemins existants que désignent les règles (les `*` dépliés).
fn deplier<'a>(regles: &'a ReglesSauvegarde) -> Vec<Trouve<'a>> {
    let mut trouves: Vec<Trouve> = Vec::new();
    for regle in regles.iter() {
        // Les règles de `/etc` ne désignent rien ici : `/etc` est lu à part.
        for motif in regle.motifs.iter().filter(|m| !m.sous_etc()) {
            let mut courants = vec![PathBuf::from("/")];
            for composant in motif.composants() {
                let mut suivants = Vec::new();
                for dossier in &courants {
                    if composant.as_encoded_bytes().contains(&b'*') {
                        let Ok(entrees) = fs::read_dir(dossier) else {
                            continue;
                        };
                        let mut noms: Vec<OsString> = entrees
                            .flatten()
                            .map(|e| e.file_name())
                            .filter(|n| crate::regles::motif::nom_correspond(composant, n))
                            .collect();
                        noms.sort();
                        suivants.extend(noms.into_iter().map(|n| dossier.join(n)));
                    } else {
                        let suivant = dossier.join(composant);
                        if suivant.symlink_metadata().is_ok() {
                            suivants.push(suivant);
                        }
                    }
                }
                courants = suivants;
            }
            trouves.extend(courants.into_iter().map(|chemin| Trouve { chemin, regle }));
        }
    }
    trouves
}

/// Les candidats : `~/.*` et le contenu de `$XDG_CONFIG_HOME` (pas
/// `~/.config` lui-même, dont chaque élément est candidat).
fn candidats(env: &Environnement) -> Vec<PathBuf> {
    let mut candidats = Vec::new();
    let lire = |dossier: &Path| -> Vec<PathBuf> {
        let mut liste: Vec<PathBuf> = fs::read_dir(dossier)
            .map(|e| e.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        liste.sort();
        liste
    };
    for chemin in lire(&env.home) {
        let cache = chemin
            .file_name()
            .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."));
        if cache && chemin != env.config {
            candidats.push(chemin);
        }
    }
    candidats.extend(lire(&env.config));
    candidats
}

/// Ce que lisent les fils du parcours (le [`Contexte`] entier ne se partage
/// pas entre fils : l'index n'est pas fait pour).
#[derive(Clone, Copy)]
struct Lecture<'a> {
    sources: &'a crate::applis::Sources,
    regles: &'a crate::regles::Regles,
}

/// Jamais, quoi qu'en disent les règles de sauvegarde.
fn jamais(chemin: &Path, contexte: Lecture) -> bool {
    let env = &contexte.sources.env;
    if chemin.starts_with(&env.cache) || chemin.starts_with(env.donnees.join("Trash")) {
        return true;
    }
    if let Some(c) = contexte.regles.pour(chemin)
        && (c.regle.risque == Risque::Regenerable
            || PROFILS_DE_NAVIGATEUR.contains(&c.regle.id.as_str()))
    {
        return true;
    }
    match chemin.symlink_metadata() {
        Ok(m) => {
            let genre = m.file_type();
            genre.is_socket()
                || genre.is_fifo()
                || genre.is_block_device()
                || genre.is_char_device()
        }
        Err(_) => true,
    }
}

/// Ce qu'a donné le parcours d'un élément gardé.
#[derive(Default)]
struct Mesure {
    taille: u64,
    /// Ce qui part : dossiers, fichiers et liens, la racine comprise.
    entrees: Vec<PathBuf>,
    sauf: Vec<PathBuf>,
    trop_gros: Vec<(PathBuf, u64)>,
}

/// Mesure ce qui partirait de `racine` : les fichiers et les liens, sans
/// suivre ces derniers, sans entrer dans `detaches` (autres éléments) ni
/// dans ce qui ne part jamais ; un fichier au-dessus du plafond est mis de
/// côté. Sans récursion (profondeur quelconque, AUDIT L2-3).
fn mesurer(racine: &Path, detaches: &[&Path], plafond: u64, contexte: Lecture) -> Mesure {
    let mut mesure = Mesure::default();
    let mut a_voir = vec![racine.to_path_buf()];
    while let Some(chemin) = a_voir.pop() {
        if chemin != racine && (detaches.contains(&chemin.as_path()) || jamais(&chemin, contexte)) {
            if !detaches.contains(&chemin.as_path()) {
                mesure.sauf.push(chemin);
            }
            continue;
        }
        let Ok(infos) = chemin.symlink_metadata() else {
            continue;
        };
        if infos.is_dir() {
            if let Ok(entrees) = fs::read_dir(&chemin) {
                a_voir.extend(entrees.flatten().map(|e| e.path()));
            }
            mesure.entrees.push(chemin);
        } else if infos.is_file() && infos.len() > plafond {
            mesure.trop_gros.push((chemin, infos.len()));
        } else {
            mesure.taille += infos.len();
            mesure.entrees.push(chemin);
        }
    }
    // Dans l'ordre des chemins : un dossier avant son contenu.
    mesure.entrees.sort();
    mesure
}

/// Taille d'un candidat à décider (sans suivre les liens).
fn taille(chemin: &Path) -> u64 {
    let mut total = 0;
    let mut a_voir = vec![chemin.to_path_buf()];
    while let Some(c) = a_voir.pop() {
        let Ok(infos) = c.symlink_metadata() else {
            continue;
        };
        if infos.is_dir() {
            if let Ok(entrees) = fs::read_dir(&c) {
                a_voir.extend(entrees.flatten().map(|e| e.path()));
            }
        } else {
            total += infos.len();
        }
    }
    total
}

/// Ce que donne une commande `texte` (`crontab -l`) : `None` si le
/// programme manque ou échoue (pas de crontab, par exemple).
fn sortie_texte(commande: &[String], contexte: Lecture) -> Option<String> {
    let (programme, arguments) = commande.split_first()?;
    let programme = crate::commande::trouver(programme, &contexte.sources.path)?;
    let mut c = std::process::Command::new(programme);
    c.args(arguments);
    let s = crate::externe::interroger(&mut c, Duration::from_secs(30)).ok()?;
    s.statut
        .success()
        .then(|| String::from_utf8_lossy(&s.sortie).into_owned())
        .filter(|texte| !texte.trim().is_empty())
}

/// Ce qui part d'une configuration, pour l'archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contenu {
    /// Dossiers, fichiers et liens, chemins absolus, un dossier avant son
    /// contenu.
    Entrees(Vec<PathBuf>),
    /// La sortie d'une commande (`dconf dump /`).
    Texte(String),
    /// Des fichiers du système (`/etc`) : (chemin réel, chemin logique
    /// `/etc/…`). Le chemin logique dit où il va dans l'archive
    /// (`configs/etc/…`) ; il diffère du réel sous une autre racine (tests).
    Systeme(Vec<(PathBuf, String)>),
}

/// Une configuration et ce qui en part, dans l'ordre de `manifeste.configs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct APrendre {
    pub config: Config,
    pub contenu: Contenu,
}

/// Ajoute au manifeste les configurations, les secrets et ce qui est à
/// décider ; renvoie ce qui en part.
pub fn lire(contexte: &Contexte, manifeste: &mut Manifeste) -> Vec<APrendre> {
    let contexte = Lecture {
        sources: contexte.sources,
        regles: contexte.regles,
    };
    let env = &contexte.sources.env;
    let (regles, erreurs) = ReglesSauvegarde::charger(env);
    for erreur in erreurs {
        manifeste.signales.push(Signale {
            quoi: relatif_au_home(&dossier_utilisateur(env), &env.home),
            raison: Raison::Illisible(erreur),
        });
    }
    let home = &env.home;
    let trouves = deplier(&regles);
    let candidats = candidats(env);

    // Les éléments : chaque chemin désigné par une règle, avec la décision
    // de la règle la plus précise qui le couvre ; chaque candidat couvert
    // par une règle, de même.
    let mut elements: HashMap<PathBuf, &RegleSauvegarde> = HashMap::new();
    for trouve in &trouves {
        if let Some(regle) = regles.pour(&trouve.chemin) {
            elements.insert(trouve.chemin.clone(), regle);
        } else {
            elements.insert(trouve.chemin.clone(), trouve.regle);
        }
    }
    let mut a_decider = Vec::new();
    for candidat in &candidats {
        match regles.pour(candidat) {
            Some(regle) => {
                elements.insert(candidat.clone(), regle);
            }
            None if !trouves.iter().any(|t| {
                t.chemin.starts_with(candidat)
                    && regles
                        .pour(&t.chemin)
                        .is_some_and(|r| r.decision != Decision::Jamais)
            }) =>
            {
                a_decider.push(candidat.clone());
            }
            // En partie : seuls les chemins désignés à l'intérieur comptent.
            None => {}
        }
    }

    // Un élément dans un autre de même décision en fait partie ; un
    // élément « jamais », ou dans un élément « jamais » sans règle à lui,
    // ne part pas. Chaque élément gardé exclut ceux qu'il contient.
    let mut chemins: Vec<PathBuf> = elements.keys().cloned().collect();
    chemins.sort();
    let gardes: Vec<(PathBuf, &RegleSauvegarde)> = chemins
        .iter()
        .filter(|c| !jamais(c, contexte))
        .filter_map(|c| {
            let regle = elements[c];
            if regle.decision == Decision::Jamais {
                return None;
            }
            // Le plus proche ancêtre qui est un élément : s'il a la même
            // règle, celui-ci en fait déjà partie.
            let parent = c
                .ancestors()
                .skip(1)
                .find(|a| elements.contains_key(*a))
                .map(|a| elements[a]);
            match parent {
                Some(p) if p.id == regle.id => None,
                _ => Some((c.clone(), regle)),
            }
        })
        .collect();
    let tous: Vec<&Path> = chemins.iter().map(PathBuf::as_path).collect();

    // Les noms se lisent ici : la langue choisie vaut pour ce fil, pas
    // forcément pour ceux de rayon.
    let gardes: Vec<(PathBuf, &RegleSauvegarde, String)> = gardes
        .into_iter()
        .map(|(c, r)| (c, r, r.nom().to_string()))
        .collect();
    let mesures: Vec<(Option<APrendre>, Vec<Signale>)> = gardes
        .par_iter()
        .map(|(chemin, regle, nom)| {
            let mut signales = Vec::new();
            let quoi = relatif_au_home(chemin, home);
            if !regle.texte.is_empty() {
                // Le dossier est remplacé par la sortie de la commande.
                let texte = sortie_texte(&regle.texte, contexte);
                if texte.is_none()
                    && crate::commande::trouver(&regle.texte[0], &contexte.sources.path).is_none()
                {
                    signales.push(Signale {
                        quoi: quoi.clone(),
                        raison: Raison::SansProgramme(regle.texte[0].clone()),
                    });
                }
                let config = texte.map(|texte| APrendre {
                    config: Config {
                        regle: regle.id.clone(),
                        nom: nom.clone(),
                        chemin: quoi,
                        secret: regle.decision == Decision::Secret,
                        taille: texte.len() as u64,
                        texte: regle.texte.clone(),
                        sauf: Vec::new(),
                    },
                    contenu: Contenu::Texte(texte),
                });
                return (config, signales);
            }
            // Les éléments d'une autre règle à l'intérieur : ils partent
            // (ou non) de leur côté.
            let detaches: Vec<&Path> = tous
                .iter()
                .copied()
                .filter(|c| {
                    c.starts_with(chemin) && *c != chemin.as_path() && elements[*c].id != regle.id
                })
                .collect();
            let mesure = mesurer(chemin, &detaches, regle.plafond, contexte);
            for (fichier, octets) in &mesure.trop_gros {
                signales.push(Signale {
                    quoi: relatif_au_home(fichier, home),
                    raison: Raison::TropGros(*octets),
                });
            }
            let relatif = |p: &PathBuf| {
                p.strip_prefix(chemin)
                    .map(|r| r.display().to_string())
                    .unwrap_or_default()
            };
            let mut sauf: Vec<String> =
                detaches.iter().map(|p| relatif(&p.to_path_buf())).collect();
            sauf.extend(mesure.sauf.iter().map(relatif));
            sauf.extend(mesure.trop_gros.iter().map(|(p, _)| relatif(p)));
            sauf.retain(|s| !s.is_empty());
            sauf.sort();
            sauf.dedup();
            (
                Some(APrendre {
                    config: Config {
                        regle: regle.id.clone(),
                        nom: nom.clone(),
                        chemin: quoi,
                        secret: regle.decision == Decision::Secret,
                        taille: mesure.taille,
                        texte: Vec::new(),
                        sauf,
                    },
                    contenu: Contenu::Entrees(mesure.entrees),
                }),
                signales,
            )
        })
        .collect();
    let mut a_prendre: Vec<APrendre> = Vec::new();
    for (prendre, signales) in mesures {
        a_prendre.extend(prendre);
        manifeste.signales.extend(signales);
    }

    // Les règles `texte` sans chemin (crontab) : la commande seule.
    for regle in regles
        .iter()
        .filter(|r| r.motifs.is_empty() && !r.texte.is_empty())
    {
        if regle.decision == Decision::Jamais {
            continue;
        }
        if let Some(texte) = sortie_texte(&regle.texte, contexte) {
            a_prendre.push(APrendre {
                config: Config {
                    regle: regle.id.clone(),
                    nom: regle.nom().to_string(),
                    chemin: regle.id.clone(),
                    secret: regle.decision == Decision::Secret,
                    taille: texte.len() as u64,
                    texte: regle.texte.clone(),
                    sauf: Vec::new(),
                },
                contenu: Contenu::Texte(texte),
            });
        }
    }
    // Les fichiers de `/etc` modifiés ou ajoutés.
    a_prendre.extend(super::etc::lire(contexte.sources, &regles, manifeste));
    a_prendre.sort_by(|a, b| {
        let cle = |p: &APrendre| {
            (
                p.config.secret,
                p.config.regle.clone(),
                p.config.chemin.clone(),
            )
        };
        cle(a).cmp(&cle(b))
    });
    manifeste.configs = a_prendre.iter().map(|p| p.config.clone()).collect();

    let mut a_decider: Vec<super::Candidat> = a_decider
        .par_iter()
        .filter(|c| !jamais(c, contexte))
        .map(|c| super::Candidat {
            chemin: relatif_au_home(c, home),
            taille: taille(c),
        })
        .collect();
    a_decider.sort_by(|a, b| b.taille.cmp(&a.taille).then(a.chemin.cmp(&b.chemin)));
    manifeste.a_decider = a_decider;
    a_prendre
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Environnement {
        Environnement::depuis(Path::new("/home/ana"), |_| None)
    }

    #[test]
    fn les_regles_fournies_sont_valides() {
        let regles = ReglesSauvegarde::integrees(&env());
        assert!(regles.iter().count() > 20);
        assert!(
            regles
                .iter()
                .any(|r| r.id == "ssh" && r.decision == Decision::Secret)
        );
    }

    #[test]
    fn un_cargo_ou_des_cles_deplaces_gardent_leur_decision() {
        // AUDIT P-11 : CARGO_HOME et GNUPGHOME rangés sous ~/.local/share.
        let env = Environnement::depuis(Path::new("/home/ana"), |v| match v {
            "CARGO_HOME" => Some("/home/ana/.local/share/cargo".into()),
            "GNUPGHOME" => Some("/home/ana/.local/share/gnupg".into()),
            _ => None,
        });
        let regles = ReglesSauvegarde::integrees(&env);
        let pour = |c: &str| regles.pour(Path::new(c)).map(|r| r.id.as_str());
        assert_eq!(
            pour("/home/ana/.local/share/cargo"),
            Some("outils-installes")
        );
        assert_eq!(
            pour("/home/ana/.local/share/cargo/config.toml"),
            Some("outils-dev")
        );
        assert_eq!(
            pour("/home/ana/.local/share/cargo/credentials.toml"),
            Some("identifiants")
        );
        assert_eq!(pour("/home/ana/.local/share/gnupg"), Some("gnupg"));
    }

    #[test]
    fn la_regle_la_plus_precise_gagne_puis_la_plus_prudente() {
        let regles = ReglesSauvegarde::integrees(&env());
        let pour = |c: &str| regles.pour(Path::new(c)).map(|r| r.id.as_str());
        assert_eq!(pour("/home/ana/.cargo"), Some("outils-installes"));
        assert_eq!(pour("/home/ana/.cargo/config.toml"), Some("outils-dev"));
        assert_eq!(
            pour("/home/ana/.cargo/credentials.toml"),
            Some("identifiants")
        );
        assert_eq!(
            pour("/home/ana/.local/bin/outil"),
            Some("raccourcis-applis")
        );
        assert_eq!(
            pour("/home/ana/.config/Code/User/settings.json"),
            Some("vscode")
        );
        assert_eq!(
            pour("/home/ana/.config/Code/User/workspaceStorage"),
            Some("donnees-d-applis")
        );
        assert_eq!(pour("/home/ana/.config/kwinrc"), Some("kde"));
        assert_eq!(pour("/home/ana/.config/inconnu"), None);
    }

    #[test]
    fn une_regle_de_l_utilisateur_ne_lance_pas_de_commande_ni_ne_sort_du_dossier_personnel_ou_de_etc()
     {
        let texte = |corps: &str| {
            format!(
                "[[sauvegarde]]\nid = \"a\"\nnom = \"A\"\nfamille = \"Outils\"\nc_est_quoi = \"x\"\n{corps}"
            )
        };
        let e = env();
        assert!(
            analyser(
                &texte("chemins = [\"~/.a\"]\ndecision = \"garder\""),
                "a.toml",
                &e,
                false
            )
            .is_ok()
        );
        assert!(
            analyser(
                &texte("texte = [\"sh\"]\ndecision = \"garder\""),
                "a.toml",
                &e,
                false
            )
            .is_err()
        );
        // `/etc/…` est permis (lu à part, `super::etc`) ; le reste du système
        // non.
        assert!(
            analyser(
                &texte("chemins = [\"/etc/a\"]\ndecision = \"garder\""),
                "a.toml",
                &e,
                false
            )
            .is_ok()
        );
        for ailleurs in ["/usr/a", "/etc", "/var/lib/a"] {
            assert!(
                analyser(
                    &texte(&format!(
                        "chemins = [\"{ailleurs}\"]\ndecision = \"garder\""
                    )),
                    "a.toml",
                    &e,
                    false
                )
                .is_err(),
                "{ailleurs}"
            );
        }
        assert!(
            analyser(
                &texte("chemins = [\"~/**/a\"]\ndecision = \"garder\""),
                "a.toml",
                &e,
                false
            )
            .is_err()
        );
        assert!(analyser(&texte("decision = \"garder\""), "a.toml", &e, false).is_err());
        // Éteindre une règle fournie : « jamais » sans chemin.
        assert!(analyser(&texte("decision = \"jamais\""), "a.toml", &e, false).is_ok());
        assert!(
            analyser(
                &texte("chemins = [\"~/.a\"]\ndecision = \"peut-etre\""),
                "a.toml",
                &e,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn le_plafond_se_lit_en_unites_de_l_outil() {
        assert_eq!(lire_taille("50 Mo"), Some(50 * 1024 * 1024));
        assert_eq!(lire_taille("1,5 Go"), Some(1536 * 1024 * 1024));
        assert_eq!(lire_taille("200KB"), Some(200 * 1024));
        assert_eq!(lire_taille("12"), Some(12));
        assert_eq!(lire_taille("beaucoup"), None);
        assert_eq!(lire_taille("3 To"), None);
    }
}

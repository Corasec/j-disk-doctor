//! Doublons : fichiers au contenu identique (E7, D-14).
//!
//! La recherche est un entonnoir, du moins cher au plus cher :
//!
//! 1. **taille exacte** : deux fichiers de tailles différentes ne peuvent pas
//!    être identiques (gratuit : c'est dans l'index) ;
//! 2. **identité** : deux noms du même fichier (liens physiques, même
//!    périphérique et même inode) ne sont pas des doublons, et en supprimer un
//!    ne libère rien (E7-2) : on n'en garde qu'un ;
//! 3. **empreinte partielle** : 16 Kio au début, au milieu et à la fin ;
//! 4. **empreinte complète** du contenu, seulement pour les derniers candidats.
//!
//! L'empreinte est un xxh3 de 128 bits : très rapide, collisions accidentelles
//! négligeables, mais pas cryptographique. Juste avant de mettre une copie à
//! la corbeille, [`verifier_avant_corbeille`] compare donc **octet par octet**
//! avec l'exemplaire gardé (S-14) : aucune collision, même fabriquée, ne peut
//! faire perdre un fichier.
//!
//! Seuls les fichiers de l'index (au moins 1 Mo, D-21) sont examinés.

use crate::textes::t;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use xxhash_rust::xxh3::{Xxh3, xxh3_128};

pub mod dossiers;
pub mod empreintes;
pub mod images;
pub mod petits;
pub mod presque;

use crate::index::Index;
use crate::panier::{ExemplaireGarde, Identite};
use crate::partage::{self, Blocs, Exemplaire, Mesure};
use crate::regles::{Environnement, Regles};
use crate::risque::Risque;
use crate::scan::arbre::Fichier;

/// Taille de chacun des trois morceaux lus pour l'empreinte partielle.
const MORCEAU: u64 = 16 * 1024;
/// Taille des lectures pour l'empreinte complète et la comparaison.
const TAMPON: usize = 1024 * 1024;

/// Un exemplaire d'un fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copie {
    pub chemin: PathBuf,
    pub identite: Identite,
    /// Taille du contenu (ce que dit `ls -l`), la même pour tout le groupe.
    pub taille: u64,
    /// Place réellement occupée, comme si rien n'était partagé.
    pub taille_disque: u64,
    /// Ses blocs sur le disque : relevés une fois le contenu reconnu
    /// identique, pour savoir ce que sa suppression libère vraiment (copies
    /// « reflink », D-105).
    pub blocs: crate::partage::Blocs,
    pub modifie: i64,
    /// Dans un emplacement protégé : toujours gardée, jamais proposée (elle
    /// peut servir d'exemplaire gardé).
    pub protegee: bool,
    /// `Some` pour un dossier entier (dossiers identiques, E7-4).
    pub dossier: Option<InfosDossier>,
}

/// Ce que l'index sait d'un dossier copié.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfosDossier {
    /// Son identifiant dans l'index (pour le panier : dépôts git dedans).
    pub id: i64,
    /// Contenu cumulé : fichiers et sous-dossiers à toutes profondeurs.
    pub fichiers: u64,
    pub sous_dossiers: u64,
}

impl Copie {
    /// Peut-elle être proposée à la suppression ?
    pub fn supprimable(&self) -> bool {
        !self.protegee
    }
}

/// Pourquoi tel exemplaire est gardé plutôt qu'un autre (E7-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    /// Il est dans un emplacement protégé.
    Protegee,
    /// Il est dans un dossier de référence (Images, Documents…).
    Reference,
    /// Les autres sont dans des dossiers de passage (Téléchargements, /tmp…).
    AutresDePassage,
    /// Son chemin est le plus court.
    CheminCourt,
    /// C'est le plus ancien, souvent l'original.
    PlusAncien,
    /// Rien ne les distingue : le premier trouvé.
    Premier,
    /// Choisi par l'utilisateur.
    Choisi,
    /// Images similaires (E7-5) : le plus de pixels.
    MeilleureResolution,
    /// Images similaires, même résolution : le fichier le plus lourd, donc
    /// le moins compressé.
    MoinsCompressee,
}

impl Raison {
    pub fn explication(self) -> &'static str {
        crate::textes::t().raison_garde(self)
    }
}

/// Des fichiers au contenu identique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groupe {
    pub copies: Vec<Copie>,
    /// L'exemplaire gardé (★), rang dans `copies`.
    pub garde: usize,
    pub raison: Raison,
    /// Petits fichiers (moins de 1 Mo, AUDIT D-2) : trouvés par une relecture
    /// du disque, pour la session seulement.
    pub petit: bool,
}

impl Groupe {
    /// Un groupe de dossiers identiques (sinon : de fichiers).
    pub fn est_dossier(&self) -> bool {
        self.copies.first().is_some_and(|c| c.dossier.is_some())
    }

    pub fn taille(&self) -> u64 {
        self.copies.first().map_or(0, |c| c.taille)
    }

    /// L'exemplaire gardé.
    pub fn exemplaire_garde(&self) -> &Copie {
        &self.copies[self.garde]
    }

    /// Les copies qui peuvent partir : toutes sauf l'exemplaire gardé et les protégées.
    pub fn copies_supprimables(&self) -> impl Iterator<Item = &Copie> {
        self.copies
            .iter()
            .enumerate()
            .filter(move |(i, c)| *i != self.garde && c.supprimable())
            .map(|(_, c)| c)
    }

    /// La place occupée par les copies supprimables, comme si rien n'était
    /// partagé : un groupe où elle est nulle (liens physiques) n'a rien à
    /// proposer.
    pub fn gain_brut(&self) -> u64 {
        self.copies_supprimables().map(|c| c.taille_disque).sum()
    }

    /// Ce que libère la suppression de toutes les copies supprimables, et ce
    /// qui reste partagé (copies « reflink », D-105).
    pub fn mesure(&self) -> Mesure {
        let partent: Vec<usize> = (0..self.copies.len())
            .filter(|&i| i != self.garde && self.copies[i].supprimable())
            .collect();
        self.mesurer(&partent)
    }

    /// Ce que libère la suppression de toutes les copies supprimables.
    pub fn gain(&self) -> u64 {
        self.mesure().libere()
    }

    /// Ce que libère la suppression de la copie `rang` seule.
    pub fn gain_copie(&self, rang: usize) -> u64 {
        self.mesurer(&[rang]).libere()
    }

    /// La copie `rang` partage tous ses blocs avec ce qui reste : la
    /// supprimer ne libère rien. Elle n'entre pas au panier avec son groupe
    /// ni avec « Tout au panier », seulement si on la choisit elle-même.
    pub fn ne_libere_rien(&self, rang: usize) -> bool {
        self.copies[rang].taille_disque > 0 && self.gain_copie(rang) == 0
    }

    /// Le partage a-t-il été mesuré par APFS (macOS) ? On sait alors
    /// combien chaque copie partage, pas avec quoi.
    pub fn clones_apfs(&self) -> bool {
        self.copies
            .iter()
            .any(|c| matches!(c.blocs, crate::partage::Blocs::Privee(_)))
    }

    fn mesurer(&self, partent: &[usize]) -> Mesure {
        // Une fonction plutôt qu'une fermeture : sa signature dit que le
        // résultat emprunte la copie (même durée de vie `'a`), ce qu'une
        // fermeture ne sait pas exprimer.
        fn exemplaire<'a>(c: &'a Copie) -> Exemplaire<'a> {
            Exemplaire {
                disque: c.taille_disque,
                blocs: &c.blocs,
            }
        }
        let (mut parties, mut restantes) = (Vec::new(), Vec::new());
        for (i, c) in self.copies.iter().enumerate() {
            if partent.contains(&i) {
                parties.push(exemplaire(c));
            } else {
                restantes.push(exemplaire(c));
            }
        }
        partage::mesurer(&parties, &restantes)
    }

    /// Change l'exemplaire gardé (une copie protégée reste toujours gardée
    /// de toute façon : elle n'est jamais proposée).
    pub fn garder(&mut self, rang: usize) {
        if rang < self.copies.len() {
            self.garde = rang;
            self.raison = Raison::Choisi;
        }
    }

    /// Le renseignement que le panier garde pour une copie de ce groupe.
    pub fn pour_le_panier(&self) -> ExemplaireGarde {
        let garde = self.exemplaire_garde();
        ExemplaireGarde {
            chemin: garde.chemin.clone(),
            identite: garde.identite,
            presque: None,
            image: false,
        }
    }
}

/// Où l'utilisateur range ses fichiers, et où ils ne font que passer : sert
/// au choix de l'exemplaire gardé.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    pub reference: Vec<PathBuf>,
    pub passage: Vec<PathBuf>,
}

impl Preferences {
    /// Les dossiers usuels, plus ceux déclarés dans `user-dirs.dirs`
    /// (spécification XDG : noms traduits, emplacements déplacés…).
    pub fn pour(env: &Environnement) -> Self {
        let h = &env.home;
        let mut reference: Vec<PathBuf> = [
            "Images",
            "Pictures",
            "Photos",
            "Documents",
            "Musique",
            "Music",
            "Vidéos",
            "Videos",
        ]
        .iter()
        .map(|n| h.join(n))
        .collect();
        let mut passage: Vec<PathBuf> = vec![
            h.join("Téléchargements"),
            h.join("Downloads"),
            env.cache.clone(),
            PathBuf::from("/tmp"),
            PathBuf::from("/var/tmp"),
        ];
        let fichier = env.config.join("user-dirs.dirs");
        if let Ok(texte) = std::fs::read_to_string(fichier) {
            for (cle, chemin) in lire_user_dirs(&texte, h) {
                match cle.as_str() {
                    "XDG_PICTURES_DIR" | "XDG_DOCUMENTS_DIR" | "XDG_MUSIC_DIR"
                    | "XDG_VIDEOS_DIR" => reference.push(chemin),
                    "XDG_DOWNLOAD_DIR" => passage.push(chemin),
                    _ => {}
                }
            }
        }
        Self { reference, passage }
    }
}

/// Lit les lignes `XDG_PICTURES_DIR="$HOME/Images"` de `user-dirs.dirs`.
/// Un dossier égal au dossier personnel (« désactivé » selon XDG) est ignoré.
fn lire_user_dirs(texte: &str, home: &Path) -> Vec<(String, PathBuf)> {
    texte
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let (cle, valeur) = l.split_once('=')?;
            let valeur = valeur.trim().trim_matches('"');
            let chemin = match valeur.strip_prefix("$HOME") {
                Some(reste) => home.join(reste.trim_start_matches('/')),
                None if valeur.starts_with('/') => PathBuf::from(valeur),
                None => return None,
            };
            (chemin != home).then(|| (cle.trim().to_string(), chemin))
        })
        .collect()
}

/// Les fichiers jamais examinés. On ne cherche les doublons que dans les
/// **données de l'utilisateur** ; tout le reste appartient à un outil, à une
/// application ou au système, dont les copies internes sont voulues : les
/// supprimer les casserait. Sont donc écartés (liste pensée pour toutes les
/// distributions, D-23) :
///
/// - le système et les paquets : hiérarchie standard (`/usr`, `/opt`,
///   `/var/lib`…), mais aussi `/var/db` (Gentoo, Void), `/nix` (NixOS),
///   `/gnu` (Guix), Homebrew (`/home/linuxbrew`), instantanés Timeshift ;
/// - tout ce qui est dans un **dossier caché** (nom commençant par `.`) :
///   configuration et données d'applications (`~/.config`, `~/.local/share`,
///   `~/.var/app` de flatpak), outils (`~/.wine`, `~/.steam`, `~/.m2`,
///   `~/.cargo`…), dépôts (`.git`), environnements (`.venv`), corbeilles
///   (`~/.local/share/Trash`, `.Trash-1000`), instantanés (`/.snapshots`) ;
/// - les dossiers d'outils au nom visible : `node_modules`, `site-packages`,
///   distributions conda, bibliothèques Steam, préfixes Wine (`drive_c`)… ;
/// - les données snap par révision (`~/snap/<appli>/<révision>`) ;
/// - un fichier qu'une règle décrit (SDK, caches…). Seules les règles
///   « protégé » font exception : leurs fichiers restent examinés, mais comme
///   exemplaires à garder, jamais proposés ;
/// - les fichiers d'un dépôt git ou d'un projet repéré par ses fichiers
///   (voir [`candidats`] et [`Projets`]) : ils appartiennent au projet, que
///   le module Dev traite.
fn exclu(chemin: &Path, regles: &Regles, home: Option<&Path>) -> bool {
    // Le nom du fichier lui-même n'est pas regardé : un fichier caché d'un
    // dossier ordinaire reste examiné.
    chemin
        .parent()
        .is_none_or(|dossier| zone_exclue(dossier, home))
        || regles
            .pour(chemin)
            .is_some_and(|c| c.regle.risque != Risque::Protege)
}

/// Dossiers d'outils au nom visible, jamais examinés, n'importe où dans le
/// chemin.
const DOSSIERS_OUTILS: [&str; 14] = [
    "node_modules",
    "bower_components",
    "site-packages",
    "dist-packages",
    "__pycache__",
    "venv",
    "anaconda3",
    "miniconda3",
    "miniforge3",
    "mambaforge",
    "steamapps",
    "drive_c",
    "lost+found",
    "timeshift-btrfs",
];

/// Le dossier est-il (ou est-il dans) une zone jamais examinée : système,
/// dossier caché, dossier d'outil, données snap ? Sert aux fichiers (leur
/// dossier) et aux dossiers identiques (le dossier lui-même).
pub(crate) fn zone_exclue(dossier: &Path, home: Option<&Path>) -> bool {
    const DOSSIERS_SYSTEME: [&str; 29] = [
        "/usr",
        "/opt",
        "/etc",
        "/boot",
        "/efi",
        "/bin",
        "/sbin",
        "/lib",
        "/lib32",
        "/lib64",
        "/libx32",
        "/var/lib",
        "/var/db",
        "/var/cache",
        "/var/log",
        "/var/spool",
        "/var/opt",
        "/var/backups",
        "/var/crash",
        "/var/games",
        "/snap",
        "/nix",
        "/gnu",
        "/home/linuxbrew",
        "/timeshift",
        "/proc",
        "/sys",
        "/run",
        "/dev",
    ];
    if DOSSIERS_SYSTEME.iter().any(|d| dossier.starts_with(d)) {
        return true;
    }
    for composant in dossier.components() {
        let nom = composant.as_os_str();
        if nom.as_encoded_bytes().first() == Some(&b'.') && nom != "." && nom != ".." {
            return true;
        }
        if DOSSIERS_OUTILS.iter().any(|o| nom == *o) {
            return true;
        }
    }
    // `/go/pkg/mod` : le chemin contient `go`, puis `pkg`, puis `mod`.
    let noms: Vec<_> = dossier.components().map(|c| c.as_os_str()).collect();
    if noms.windows(3).any(|w| w == ["go", "pkg", "mod"]) {
        return true;
    }
    dans_donnees_snap(dossier, home)
}

/// Les données d'une appli snap : `<dossier personnel>/snap/<appli>/<révision>/…`,
/// la révision étant un numéro, `common` ou `current`. snapd en garde une
/// copie par révision, pour pouvoir revenir en arrière. Un dossier personnel :
/// `home` (celui de l'utilisateur, où qu'il soit), `/root` ou `/home/<nom>`.
fn dans_donnees_snap(chemin: &Path, home: Option<&Path>) -> bool {
    let est_personnel = |d: &Path| {
        Some(d) == home || d == Path::new("/root") || d.parent() == Some(Path::new("/home"))
    };
    chemin.ancestors().any(|dossier| {
        // `dossier` = …/snap/<appli>/<révision>
        let (Some(appli), Some(nom_revision)) = (dossier.parent(), dossier.file_name()) else {
            return false;
        };
        let Some(snap) = appli.parent() else {
            return false;
        };
        let revision = nom_revision.to_string_lossy();
        snap.file_name().is_some_and(|n| n == "snap")
            && snap.parent().is_some_and(est_personnel)
            && (revision == "common"
                || revision == "current"
                || revision.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Fichiers dont la présence fait d'un dossier un **projet** : site web
/// (WordPress, Laravel, Django…), sources d'un logiciel, application. Ses
/// fichiers se ressemblent d'une copie du projet à l'autre (`react-dom.js`,
/// `style.css`…), mais en supprimer un casserait le projet : c'est au niveau
/// du dossier entier que la question se pose (E7-4, module Dev).
const REPERES_PROJET: [&str; 21] = [
    "package.json",
    "composer.json",
    "Cargo.toml",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "pyproject.toml",
    "setup.py",
    "manage.py",
    "Gemfile",
    "mix.exs",
    "pubspec.yaml",
    "CMakeLists.txt",
    "meson.build",
    "configure.ac",
    "Makefile",
    "artisan",
    "wp-settings.php",
    "wp-load.php",
];

/// Repère les fichiers situés dans un projet (un dossier parent contient un
/// fichier repère). Le résultat de chaque dossier est gardé : les fichiers
/// voisins ne refont pas les vérifications.
#[derive(Debug, Default)]
struct Projets {
    home: Option<PathBuf>,
    connus: HashMap<PathBuf, bool>,
}

impl Projets {
    fn contient(&mut self, chemin: &Path) -> bool {
        // `skip(1)` : le fichier lui-même n'est pas un dossier.
        for dossier in chemin.ancestors().skip(1) {
            // On s'arrête au dossier personnel (un `Makefile` posé là ne fait
            // pas de tout le dossier personnel un projet) et à la racine.
            let personnel = Some(dossier) == self.home.as_deref()
                || dossier.parent() == Some(Path::new("/home"))
                || dossier.parent().is_none();
            if personnel {
                return false;
            }
            let projet = *self
                .connus
                .entry(dossier.to_path_buf())
                .or_insert_with(|| est_un_projet(dossier));
            if projet {
                return true;
            }
        }
        false
    }
}

fn est_un_projet(dossier: &Path) -> bool {
    REPERES_PROJET
        .iter()
        .any(|r| std::fs::symlink_metadata(dossier.join(r)).is_ok_and(|m| m.is_file()))
}

/// Le filtre commun aux doublons et aux images similaires (D-14) : seules
/// les données de l'utilisateur, hors règles, dépôts git et projets.
struct Selection<'a> {
    index: &'a Index,
    regles: &'a Regles,
    home: Option<PathBuf>,
    depots: Vec<PathBuf>,
    projets: Projets,
    /// Chemin de chaque dossier de l'index déjà rencontré.
    chemins_dossiers: HashMap<i64, PathBuf>,
}

impl<'a> Selection<'a> {
    fn nouvelle(index: &'a Index, regles: &'a Regles) -> anyhow::Result<Self> {
        let home = Environnement::actuel().map(|e| e.home);
        Ok(Self {
            index,
            regles,
            depots: index.tous_les_depots_git()?,
            projets: Projets {
                home: home.clone(),
                ..Projets::default()
            },
            home,
            chemins_dossiers: HashMap::new(),
        })
    }

    /// Le fichier `f` du dossier `dossier` de l'index, s'il est examiné.
    fn copie(&mut self, dossier: i64, f: &Fichier) -> anyhow::Result<Option<Copie>> {
        let parent = match self.chemins_dossiers.get(&dossier) {
            Some(p) => p.clone(),
            None => {
                let p = self.index.chemin(dossier)?;
                self.chemins_dossiers.insert(dossier, p.clone());
                p
            }
        };
        let chemin = parent.join(&f.nom);
        if exclu(&chemin, self.regles, self.home.as_deref())
            || self.depots.iter().any(|d| chemin.starts_with(d))
            || self.projets.contient(&chemin)
        {
            return Ok(None);
        }
        Ok(Some(Copie {
            protegee: self
                .regles
                .pour(&chemin)
                .is_some_and(|c| c.regle.risque == Risque::Protege),
            chemin,
            identite: Identite {
                peripherique: f.peripherique,
                inode: f.inode,
                naissance: f.naissance,
            },
            taille: f.taille_apparente,
            taille_disque: f.taille_disque,
            blocs: crate::partage::Blocs::Prives,
            modifie: f.modifie,
            dossier: None,
        }))
    }
}

/// Étapes 1 et 2 : les groupes de fichiers de même taille, liens physiques
/// fusionnés, exclusions faites. Seuls restent les groupes d'au moins deux
/// fichiers dont un au moins pourrait partir.
pub fn candidats(index: &Index, regles: &Regles) -> anyhow::Result<Vec<Vec<Copie>>> {
    let mut selection = Selection::nouvelle(index, regles)?;
    let mut par_taille: Vec<Vec<Copie>> = Vec::new();
    for (dossier, f) in index.fichiers_de_meme_taille()? {
        let Some(copie) = selection.copie(dossier, &f)? else {
            continue;
        };
        // Les fichiers arrivent triés par taille : un nouveau groupe commence
        // quand la taille change.
        match par_taille.last_mut() {
            Some(groupe) if groupe[0].taille == copie.taille => groupe.push(copie),
            _ => par_taille.push(vec![copie]),
        }
    }
    for groupe in &mut par_taille {
        // E7-2 : un seul nom par fichier réel (même identité = même fichier).
        let mut vus = std::collections::HashSet::new();
        groupe.retain(|c| vus.insert(c.identite));
    }
    par_taille.retain(|g| g.len() >= 2 && g.iter().any(Copie::supprimable));
    Ok(par_taille)
}

/// L'avancement de la recherche, lu par l'interface pendant qu'elle tourne.
/// Les compteurs « atomiques » se lisent et s'écrivent sans verrou depuis
/// plusieurs fils à la fois.
#[derive(Debug, Default)]
pub struct Avancement {
    pub fichiers_total: AtomicU64,
    pub fichiers_faits: AtomicU64,
    /// Dossiers candidats (même signature dans l'index) et déjà vérifiés.
    pub dossiers_total: AtomicU64,
    pub dossiers_faits: AtomicU64,
    pub octets_lus: AtomicU64,
    pub groupes: AtomicU64,
    /// Paires de dossiers presque identiques mesurées et retenues (E7-9).
    pub paires_mesurees: AtomicU64,
    pub paires_trouvees: AtomicU64,
    /// Petits fichiers (AUDIT D-2) : dossiers relus sur le disque, et
    /// fichiers de 16 Ko à 1 Mo trouvés.
    pub dossiers_parcourus: AtomicU64,
    pub petits_trouves: AtomicU64,
    annule: AtomicBool,
}

impl Avancement {
    pub fn annuler(&self) {
        self.annule.store(true, Ordering::Relaxed);
    }

    pub fn est_annule(&self) -> bool {
        self.annule.load(Ordering::Relaxed)
    }
}

/// Étapes 3 et 4 : les groupes au contenu identique, du plus gros gain au
/// plus petit. Un fichier modifié ou disparu depuis le scan est écarté.
pub fn rechercher(
    candidats: Vec<Vec<Copie>>,
    preferences: &Preferences,
    avancement: &Avancement,
) -> Vec<Groupe> {
    let total: usize = candidats.iter().map(Vec::len).sum();
    avancement
        .fichiers_total
        .store(total as u64, Ordering::Relaxed);
    let mut groupes = Vec::new();
    for meme_taille in candidats {
        if avancement.est_annule() {
            break;
        }
        let nombre = meme_taille.len() as u64;
        let taille = meme_taille[0].taille;
        for partiel in regrouper(meme_taille, |c| empreinte_partielle(c, avancement)) {
            // Un petit fichier est lu en entier par l'empreinte partielle :
            // elle vaut alors empreinte complète.
            let identiques = if taille <= 3 * MORCEAU {
                vec![partiel]
            } else {
                regrouper(partiel, |c| empreinte_complete(c, avancement))
            };
            for mut copies in identiques {
                if copies.iter().any(Copie::supprimable) {
                    for copie in &mut copies {
                        copie.blocs = relever_blocs(copie);
                    }
                    let (garde, raison) = choisir_garde(&copies, preferences);
                    let groupe = Groupe {
                        copies,
                        garde,
                        raison,
                        petit: false,
                    };
                    if groupe.gain_brut() > 0 {
                        groupes.push(groupe);
                        avancement.groupes.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        avancement
            .fichiers_faits
            .fetch_add(nombre, Ordering::Relaxed);
    }
    trier(&mut groupes);
    groupes
}

/// Du plus gros gain réel au plus petit : les copies qui partagent leurs
/// blocs avec l'exemplaire gardé (rien à libérer) finissent la liste.
pub fn trier(groupes: &mut [Groupe]) {
    // `sort_by_cached_key` : le gain n'est calculé qu'une fois par groupe.
    groupes.sort_by_cached_key(|g| std::cmp::Reverse(g.gain()));
}

/// Les blocs d'une copie, lus sur le disque (D-105). Fichier changé ou
/// illisible : non vérifiables.
fn relever_blocs(copie: &Copie) -> Blocs {
    match ouvrir_verifie(&copie.chemin, copie.identite, copie.taille) {
        Ok(fichier) => partage::relever(&fichier),
        Err(_) => Blocs::NonVerifiables,
    }
}

/// Répartit des copies selon une empreinte ; ne garde que les paquets d'au
/// moins deux. Une copie illisible ou modifiée depuis le scan est écartée.
fn regrouper(
    copies: Vec<Copie>,
    empreinte: impl Fn(&Copie) -> io::Result<u128>,
) -> Vec<Vec<Copie>> {
    let mut paquets: HashMap<u128, Vec<Copie>> = HashMap::new();
    for copie in copies {
        if let Ok(e) = empreinte(&copie) {
            paquets.entry(e).or_default().push(copie);
        }
    }
    paquets.into_values().filter(|p| p.len() >= 2).collect()
}

/// Ouvre un fichier sans suivre de lien et vérifie que c'est bien celui du
/// scan (même identité, même taille).
/// Sans changer sa date d'ouverture quand c'est permis (E1-10).
pub(crate) fn ouvrir_verifie(chemin: &Path, identite: Identite, taille: u64) -> io::Result<File> {
    let fichier = crate::atime::ouvrir_sans_trace(chemin)?;
    let infos = fichier.metadata()?;
    // Sur btrfs, le numéro de périphérique change au remontage : l'inode et
    // la naissance suffisent alors (AUDIT P-4).
    if !identite.designe(
        infos.dev(),
        infos.ino(),
        crate::panier::naissance(&infos),
        || crate::panier::sur_btrfs(&fichier),
    ) {
        return Err(io::Error::other(t().plus_le_meme_fichier()));
    }
    if !infos.is_file() || infos.len() != taille {
        return Err(io::Error::other(t().change_depuis_le_scan()));
    }
    Ok(fichier)
}

/// Empreinte de trois morceaux (début, milieu, fin), ou du fichier entier
/// s'il est petit.
fn empreinte_partielle(copie: &Copie, avancement: &Avancement) -> io::Result<u128> {
    let fichier = ouvrir_verifie(&copie.chemin, copie.identite, copie.taille)?;
    let taille = copie.taille;
    let mut contenu = Vec::new();
    if taille <= 3 * MORCEAU {
        (&fichier).read_to_end(&mut contenu)?;
    } else {
        let mut morceau = vec![0u8; MORCEAU as usize];
        for debut in [0, taille / 2 - MORCEAU / 2, taille - MORCEAU] {
            // `read_exact_at` lit à une position donnée, sans déplacer de curseur.
            fichier.read_exact_at(&mut morceau, debut)?;
            contenu.extend_from_slice(&morceau);
        }
    }
    avancement
        .octets_lus
        .fetch_add(contenu.len() as u64, Ordering::Relaxed);
    Ok(xxh3_128(&contenu))
}

/// Empreinte de tout le contenu, lu par blocs. S'interrompt si la recherche
/// est annulée (l'erreur écarte simplement le fichier).
fn empreinte_complete(copie: &Copie, avancement: &Avancement) -> io::Result<u128> {
    empreinte_fichier(&copie.chemin, copie.identite, copie.taille, avancement)
}

/// Empreinte de tout le contenu d'un fichier, vérifié comme au scan
/// (même identité, même taille).
fn empreinte_fichier(
    chemin: &Path,
    identite: Identite,
    taille: u64,
    avancement: &Avancement,
) -> io::Result<u128> {
    let mut fichier = ouvrir_verifie(chemin, identite, taille)?;
    let mut calcul = Xxh3::new();
    let mut tampon = vec![0u8; TAMPON];
    loop {
        if avancement.est_annule() {
            return Err(io::Error::other(t().lecture_annulee()));
        }
        let lus = fichier.read(&mut tampon)?;
        if lus == 0 {
            break;
        }
        calcul.update(&tampon[..lus]);
        avancement
            .octets_lus
            .fetch_add(lus as u64, Ordering::Relaxed);
    }
    Ok(calcul.digest128())
}

/// Choisit l'exemplaire gardé (E7-3) : protégé d'abord, puis rangé dans un
/// dossier de référence, puis hors des dossiers de passage, puis le chemin
/// le plus court, puis le plus ancien. Renvoie aussi le critère qui a décidé.
pub fn choisir_garde(copies: &[Copie], preferences: &Preferences) -> (usize, Raison) {
    let dans = |c: &Copie, dossiers: &[PathBuf]| dossiers.iter().any(|d| c.chemin.starts_with(d));
    // Une clé par copie : la plus petite gagne. Comparer deux tuples compare
    // le premier élément, puis le deuxième en cas d'égalité, etc.
    let cle = |c: &Copie| {
        (
            c.supprimable(),
            !dans(c, &preferences.reference),
            dans(c, &preferences.passage),
            c.chemin.components().count(),
            c.chemin.as_os_str().len(),
            c.modifie,
        )
    };
    let mut rangs: Vec<usize> = (0..copies.len()).collect();
    rangs.sort_by_key(|&i| cle(&copies[i]));
    let garde = rangs[0];
    let Some(&second) = rangs.get(1) else {
        return (garde, Raison::Premier);
    };
    let (a, b) = (cle(&copies[garde]), cle(&copies[second]));
    let raison = if a.0 != b.0 {
        Raison::Protegee
    } else if a.1 != b.1 {
        Raison::Reference
    } else if a.2 != b.2 {
        Raison::AutresDePassage
    } else if (a.3, a.4) != (b.3, b.4) {
        Raison::CheminCourt
    } else if a.5 != b.5 {
        Raison::PlusAncien
    } else {
        Raison::Premier
    };
    (garde, raison)
}

/// S-14, juste avant de mettre une copie à la corbeille : l'exemplaire gardé
/// existe toujours, c'est le même, et son contenu est **octet par octet**
/// identique à celui de la copie (pour un dossier : toute l'arborescence).
/// Sinon, la copie reste en place.
pub fn verifier_avant_corbeille(
    copie: &Path,
    identite_copie: Identite,
    garde: &ExemplaireGarde,
) -> Result<(), String> {
    if garde.image {
        return images::verifier_avant_corbeille(copie, identite_copie, garde);
    }
    if let Some(verification) = &garde.presque {
        return presque::verifier_avant_corbeille(copie, identite_copie, garde, verification);
    }
    let infos_copie =
        std::fs::symlink_metadata(copie).map_err(|_| crate::textes::t().copie_n_existe_plus())?;
    if infos_copie.is_dir() {
        return dossiers::verifier_avant_corbeille(copie, identite_copie, garde);
    }
    let taille = infos_copie.len();
    let mut a = ouvrir_verifie(copie, identite_copie, taille)
        .map_err(|e| crate::textes::t().copie_relecture(&crate::erreur::io(&e)))?;
    let infos_garde = std::fs::symlink_metadata(&garde.chemin)
        .map_err(|_| crate::textes::t().garde_n_existe_plus().to_string())?;
    if infos_garde.len() != taille {
        return Err(crate::textes::t().garde_autre_taille().into());
    }
    let mut b = ouvrir_verifie(&garde.chemin, garde.identite, taille)
        .map_err(|e| crate::textes::t().garde_a_change(&crate::erreur::io(&e)))?;
    comparer(&mut a, &mut b).map_err(|_| crate::textes::t().contenu_plus_identique().to_string())
}

/// Compare deux fichiers ouverts, octet par octet. `Err` s'ils diffèrent ou
/// si la lecture échoue.
fn comparer(a: &mut File, b: &mut File) -> Result<(), ()> {
    let mut tampon_a = vec![0u8; TAMPON];
    let mut tampon_b = vec![0u8; TAMPON];
    loop {
        let lus = lire_plein(a, &mut tampon_a).map_err(|_| ())?;
        let lus_b = lire_plein(b, &mut tampon_b).map_err(|_| ())?;
        if lus != lus_b || tampon_a[..lus] != tampon_b[..lus] {
            return Err(());
        }
        if lus == 0 {
            return Ok(());
        }
    }
}

/// Ce que trouve la recherche complète.
#[derive(Debug, Default)]
pub struct Resultats {
    /// Fichiers et dossiers identiques, du plus gros gain au plus petit.
    pub groupes: Vec<Groupe>,
    /// Dossiers presque identiques (E7-9), des plus gros aux plus petits.
    pub presque: Vec<presque::Rapprochement>,
}

/// Toute la recherche : fichiers puis dossiers identiques, du plus gros gain
/// au plus petit, puis dossiers presque identiques. Un fichier situé dans une
/// copie de dossier proposée n'est pas proposé à part : il part avec son
/// dossier. Deux dossiers déjà proposés comme identiques ne sont pas
/// proposés en plus comme presque identiques.
pub fn tout_rechercher(
    index: &Index,
    regles: &Regles,
    preferences: &Preferences,
    avancement: &Avancement,
) -> anyhow::Result<Resultats> {
    let candidats_dossiers = dossiers::candidats(index, regles)?;
    avancement.dossiers_total.store(
        candidats_dossiers.iter().map(Vec::len).sum::<usize>() as u64,
        Ordering::Relaxed,
    );
    let mut groupes = rechercher(candidats(index, regles)?, preferences, avancement);
    let groupes_dossiers = dossiers::rechercher(candidats_dossiers, preferences, avancement);
    let partent: Vec<PathBuf> = groupes_dossiers
        .iter()
        .flat_map(|g| g.copies_supprimables().map(|c| c.chemin.clone()))
        .collect();
    for groupe in &mut groupes {
        let garde = groupe.exemplaire_garde().chemin.clone();
        let avant = groupe.copies.len();
        groupe
            .copies
            .retain(|c| !partent.iter().any(|d| c.chemin.starts_with(d)));
        if groupe.copies.len() != avant {
            match groupe.copies.iter().position(|c| c.chemin == garde) {
                Some(rang) => groupe.garde = rang,
                None if !groupe.copies.is_empty() => {
                    (groupe.garde, groupe.raison) = choisir_garde(&groupe.copies, preferences);
                }
                None => {}
            }
        }
    }
    groupes.retain(|g| g.copies.len() >= 2 && g.gain_brut() > 0);

    let home = Environnement::actuel().map(|e| e.home);
    let alignements = presque::candidats(index, regles, home.as_deref())?;
    let mut filtre = presque::Filtre::nouveau(index, regles, home)?;
    let mut presque = presque::rechercher(
        alignements,
        dossiers::SEUIL,
        &mut |d| filtre.accepte(d),
        avancement,
    );
    let dans = |g: &Groupe, d: &Path| g.copies.iter().any(|c| c.chemin == d);
    presque.retain(|r| {
        !groupes_dossiers
            .iter()
            .any(|g| dans(g, &r.a.chemin) && dans(g, &r.b.chemin))
    });

    groupes.extend(groupes_dossiers);
    trier(&mut groupes);
    Ok(Resultats { groupes, presque })
}

/// Remplit le tampon autant que possible (`read` peut rendre moins que demandé).
fn lire_plein(fichier: &mut File, tampon: &mut [u8]) -> io::Result<usize> {
    let mut total = 0;
    while total < tampon.len() {
        match fichier.read(&mut tampon[total..])? {
            0 => break,
            n => total += n,
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;
    use tempfile::TempDir;

    fn copie(chemin: &Path) -> Copie {
        let m = std::fs::metadata(chemin).unwrap();
        Copie {
            chemin: chemin.to_path_buf(),
            identite: Identite::de(&m),
            taille: m.len(),
            taille_disque: m.blocks() * 512,
            blocs: crate::partage::Blocs::Prives,
            modifie: m.mtime(),
            protegee: false,
            dossier: None,
        }
    }

    fn ecrire(chemin: &Path, contenu: &[u8]) -> Copie {
        std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        std::fs::write(chemin, contenu).unwrap();
        copie(chemin)
    }

    /// Un contenu de `taille` octets, varié, dérivé de `graine`.
    fn contenu(taille: usize, graine: u8) -> Vec<u8> {
        (0..taille)
            .map(|i| (i as u8).wrapping_mul(31).wrapping_add(graine))
            .collect()
    }

    #[test]
    fn seuls_les_contenus_identiques_forment_un_groupe() {
        let tmp = TempDir::new().unwrap();
        let t = tmp.path();
        let grand = contenu(200_000, 1);
        // Même taille, une seule différence au milieu : l'empreinte
        // partielle (début, milieu, fin) la voit déjà.
        let mut milieu = grand.clone();
        milieu[100_000] ^= 1;
        // Même taille, différence hors des trois morceaux : seule
        // l'empreinte complète la voit.
        let mut ailleurs = grand.clone();
        ailleurs[40_000] ^= 1;
        let groupe_taille = vec![
            ecrire(&t.join("a/film.mkv"), &grand),
            ecrire(&t.join("b/film.mkv"), &grand),
            ecrire(&t.join("c/film.mkv"), &milieu),
            ecrire(&t.join("d/film.mkv"), &ailleurs),
        ];

        let groupes = rechercher(
            vec![groupe_taille],
            &Preferences::default(),
            &Avancement::default(),
        );

        assert_eq!(groupes.len(), 1);
        let mut chemins: Vec<_> = groupes[0].copies.iter().map(|c| c.chemin.clone()).collect();
        chemins.sort();
        assert_eq!(chemins, [t.join("a/film.mkv"), t.join("b/film.mkv")]);
    }

    #[test]
    fn un_fichier_modifie_depuis_le_scan_est_ecarte() {
        let tmp = TempDir::new().unwrap();
        let donnees = contenu(5_000, 2);
        let a = ecrire(&tmp.path().join("a"), &donnees);
        let b = ecrire(&tmp.path().join("b"), &donnees);
        let c = ecrire(&tmp.path().join("c"), &donnees);
        // `c` est remplacé par un autre fichier après le scan. L'ancien est
        // déplacé plutôt que supprimé : sinon le système pourrait redonner
        // son inode au nouveau (limite connue, E4-17).
        std::fs::rename(&c.chemin, tmp.path().join("ancien-c")).unwrap();
        std::fs::write(&c.chemin, &donnees).unwrap();

        let groupes = rechercher(
            vec![vec![a, b, c]],
            &Preferences::default(),
            &Avancement::default(),
        );

        assert_eq!(groupes[0].copies.len(), 2);
    }

    #[test]
    fn un_groupe_sans_rien_a_supprimer_n_est_pas_propose() {
        let tmp = TempDir::new().unwrap();
        let donnees = contenu(5_000, 3);
        let mut a = ecrire(&tmp.path().join("a"), &donnees);
        let mut b = ecrire(&tmp.path().join("b"), &donnees);
        a.protegee = true;
        b.protegee = true;

        let groupes = rechercher(
            vec![vec![a, b]],
            &Preferences::default(),
            &Avancement::default(),
        );

        assert!(groupes.is_empty());
    }

    #[test]
    fn une_recherche_annulee_s_arrete() {
        let tmp = TempDir::new().unwrap();
        let donnees = contenu(5_000, 4);
        let a = ecrire(&tmp.path().join("a"), &donnees);
        let b = ecrire(&tmp.path().join("b"), &donnees);
        let avancement = Avancement::default();
        avancement.annuler();

        assert!(rechercher(vec![vec![a, b]], &Preferences::default(), &avancement).is_empty());
    }

    fn fausse(chemin: &str, modifie: i64) -> Copie {
        Copie {
            chemin: PathBuf::from(chemin),
            identite: Identite::default(),
            taille: 10,
            taille_disque: 10,
            blocs: crate::partage::Blocs::Prives,
            modifie,
            protegee: false,
            dossier: None,
        }
    }

    #[test]
    fn l_exemplaire_garde_suit_les_criteres_dans_l_ordre() {
        let prefs = Preferences {
            reference: vec![PathBuf::from("/h/Images")],
            passage: vec![PathBuf::from("/h/Téléchargements")],
        };
        let cas: [(Vec<Copie>, usize, Raison); 5] = [
            (
                vec![
                    fausse("/h/a", 1),
                    Copie {
                        protegee: true,
                        ..fausse("/h/x/y/z/b", 9)
                    },
                ],
                1,
                Raison::Protegee,
            ),
            (
                vec![fausse("/h/a.jpg", 1), fausse("/h/Images/vacances/a.jpg", 9)],
                1,
                Raison::Reference,
            ),
            (
                vec![fausse("/h/Téléchargements/a", 1), fausse("/h/x/y/a", 9)],
                1,
                Raison::AutresDePassage,
            ),
            (
                vec![fausse("/h/x/y/a", 1), fausse("/h/x/a", 9)],
                1,
                Raison::CheminCourt,
            ),
            (
                vec![fausse("/h/b/a", 9), fausse("/h/c/a", 1)],
                1,
                Raison::PlusAncien,
            ),
        ];
        for (copies, attendu, raison) in cas {
            assert_eq!(
                choisir_garde(&copies, &prefs),
                (attendu, raison),
                "{copies:?}"
            );
        }
    }

    #[test]
    fn le_gain_ne_compte_ni_l_exemplaire_garde_ni_les_copies_protegees() {
        let mut groupe = Groupe {
            copies: vec![
                fausse("/a", 0),
                fausse("/b", 0),
                Copie {
                    protegee: true,
                    ..fausse("/c", 0)
                },
            ],
            garde: 0,
            raison: Raison::Premier,
            petit: false,
        };
        assert_eq!(groupe.gain(), 10);

        groupe.garder(1);

        assert_eq!(groupe.exemplaire_garde().chemin, PathBuf::from("/b"));
        assert_eq!(groupe.raison, Raison::Choisi);
        assert_eq!(groupe.gain(), 10);
    }

    #[test]
    fn user_dirs_donne_les_dossiers_traduits_ou_deplaces() {
        let texte = "# commentaire\nXDG_PICTURES_DIR=\"$HOME/Images\"\nXDG_DOWNLOAD_DIR=\"/data/dl\"\nXDG_DESKTOP_DIR=\"$HOME/\"\n";

        let lus = lire_user_dirs(texte, Path::new("/home/ana"));

        assert_eq!(
            lus,
            [
                (
                    "XDG_PICTURES_DIR".to_string(),
                    PathBuf::from("/home/ana/Images")
                ),
                ("XDG_DOWNLOAD_DIR".to_string(), PathBuf::from("/data/dl")),
            ]
        );
    }

    #[test]
    fn seules_les_donnees_de_l_utilisateur_sont_examinees() {
        let regles = Regles::default();
        // Un dossier personnel hors de /home (D-23 : tout est possible).
        let home = Some(Path::new("/data/ana"));
        let exclus = [
            // Système, toutes familles de distributions.
            "/usr/local/lib/libMagickCore.a",
            "/opt/google/chrome/icudtl.dat",
            "/var/cache/debconf/templates.dat",
            "/var/db/xbps/pkgdb.plist",
            "/var/db/repos/gentoo/metadata/md5-cache.tar",
            "/nix/store/abc-glibc/lib/libc.so",
            "/gnu/store/abc-guile/lib/libguile.so",
            "/home/linuxbrew/.linuxbrew/Cellar/llvm/lib/libLLVM.so",
            "/timeshift/snapshots/2026-12-01/localhost/home/ana/film.mkv",
            // Dossiers cachés : applications, outils, corbeilles, instantanés.
            "/data/ana/.config/discord/0.0.1/modules/core.node",
            "/data/ana/.var/app/com.spotify.Client/cache/a.bin",
            "/data/ana/.local/share/Trash/files/film.mkv",
            "/media/ana/Disque/.Trash-1000/files/film.mkv",
            "/.snapshots/42/snapshot/home/ana/film.mkv",
            "/data/ana/.wine/drive_c/windows/system32/a.dll",
            "/data/ana/.steam/steam/ubuntu12_32/steam-runtime.tar.xz",
            "/data/ana/projet/.git/objects/pack/pack-1.pack",
            "/data/ana/projet/.venv/lib/libpython.so",
            // Outils au nom visible.
            "/data/ana/projet/node_modules/x/a.bin",
            "/data/ana/anaconda3/pkgs/mkl/lib/libmkl.so",
            "/data/ana/go/pkg/mod/golang.org/x/tools@v1/a.zip",
            "/media/ana/Jeux/SteamLibrary/steamapps/common/Jeu/data.pak",
            "/data/ana/Games/jeu-windows/drive_c/Program Files/Jeu/a.dll",
            // Données snap par révision.
            "/home/ana/snap/postman/362/.config/Postman/blob",
            "/data/ana/snap/firefox/4200/profil/places.sqlite",
            "/home/ana/snap/discord/common/cache",
        ];
        let examines = [
            "/home/ana/Téléchargements/film.mkv",
            "/home/ana/Documents/snap/photos/1/a.jpg",
            "/media/ana/Disque/sauvegarde/film.mkv",
            "/tmp/archive.zip",
            "/data/ana/Images/.photo-cachee.jpg",
        ];
        for chemin in exclus {
            assert!(
                exclu(Path::new(chemin), &regles, home),
                "{chemin} devrait être exclu"
            );
        }
        for chemin in examines {
            assert!(
                !exclu(Path::new(chemin), &regles, home),
                "{chemin} devrait être examiné"
            );
        }
    }

    #[test]
    fn un_fichier_d_un_projet_est_reconnu_par_les_reperes_de_ses_parents() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("ana");
        let site = home.join("Downloads/vieux-site");
        ecrire(&site.join("wp-settings.php"), b"<?php");
        let mut projets = Projets {
            home: Some(home.clone()),
            ..Projets::default()
        };

        assert!(projets.contient(&site.join("wp-includes/js/dist/vendor/react-dom.js")));
        assert!(projets.contient(&site.join("wp-content/themes/t/style.css")));
        assert!(!projets.contient(&home.join("Downloads/rapport.pdf")));

        // Un `Makefile` dans le dossier personnel ne fait pas du dossier
        // personnel entier un projet.
        ecrire(&home.join("Makefile"), b"all:");
        let mut projets = Projets {
            home: Some(home.clone()),
            ..Projets::default()
        };
        assert!(!projets.contient(&home.join("Documents/rapport.pdf")));
    }

    // --- S-14 ------------------------------------------------------------------------

    fn garde(c: &Copie) -> ExemplaireGarde {
        ExemplaireGarde {
            chemin: c.chemin.clone(),
            identite: c.identite,
            presque: None,
            image: false,
        }
    }

    #[test]
    fn une_copie_identique_a_l_exemplaire_garde_peut_partir() {
        let tmp = TempDir::new().unwrap();
        let donnees = contenu(3 * TAMPON + 17, 5);
        let a = ecrire(&tmp.path().join("garde"), &donnees);
        let b = ecrire(&tmp.path().join("copie"), &donnees);

        assert_eq!(
            verifier_avant_corbeille(&b.chemin, b.identite, &garde(&a)),
            Ok(())
        );
    }

    #[test]
    fn rien_ne_part_si_l_exemplaire_garde_a_disparu_ou_change() {
        let tmp = TempDir::new().unwrap();
        let donnees = contenu(50_000, 6);
        let a = ecrire(&tmp.path().join("garde"), &donnees);
        let b = ecrire(&tmp.path().join("copie"), &donnees);

        // Modifié sur place (même inode, même taille, un octet différent).
        let mut modifie = donnees.clone();
        modifie[49_999] ^= 0xFF;
        std::fs::write(&a.chemin, &modifie).unwrap();
        let refus = verifier_avant_corbeille(&b.chemin, b.identite, &garde(&a)).unwrap_err();
        assert!(refus.contains("n'est plus identique"), "{refus}");

        std::fs::remove_file(&a.chemin).unwrap();
        let refus = verifier_avant_corbeille(&b.chemin, b.identite, &garde(&a)).unwrap_err();
        assert!(refus.contains("n'existe plus"), "{refus}");
    }

    #[test]
    fn un_exemplaire_garde_remplace_par_un_lien_est_refuse() {
        let tmp = TempDir::new().unwrap();
        let donnees = contenu(5_000, 7);
        let a = ecrire(&tmp.path().join("garde"), &donnees);
        let b = ecrire(&tmp.path().join("copie"), &donnees);
        // L'exemplaire gardé devient un lien vers… la copie elle-même.
        std::fs::remove_file(&a.chemin).unwrap();
        std::os::unix::fs::symlink(&b.chemin, &a.chemin).unwrap();

        assert!(verifier_avant_corbeille(&b.chemin, b.identite, &garde(&a)).is_err());
    }
}

//! Ce qui diffère entre Linux et macOS (D-105), au plus près des appels
//! système. Rassemblé ici, pour que le reste du code ne connaisse pas le
//! système.
//!
//! `#[cfg(target_os = "linux")]` choisit, **à la compilation**, la version
//! gardée : l'autre n'est pas compilée du tout, rien ne se décide pendant
//! que le programme tourne.
//!
//! Sur macOS, jdd se compile mais n'est **jamais essayé** pour l'instant
//! (pas de Mac) : ce qui ne peut pas être vérifié est refusé
//! ([`CORBEILLE_DISPONIBLE`]).

use rustix::fs::{AtFlags, OFlags, Stat};

/// Le numéro du disque d'un `stat`. `u64` sur Linux, `i32` sur macOS :
/// converti comme le fait la bibliothèque standard (`MetadataExt::dev`),
/// pour se comparer aux identités relevées par elle.
// `as` et non `from` : un `i32` négatif doit donner le même `u64` que la
// bibliothèque standard. La conversion est inutile sur Linux.
#[allow(clippy::unnecessary_cast)]
pub fn peripherique(infos: &Stat) -> u64 {
    infos.st_dev as u64
}

/// Ouvrir un dossier « seulement pour s'y repérer », sans droit de lecture
/// (`O_PATH`, Linux). Ailleurs : une ouverture en lecture ordinaire.
#[cfg(target_os = "linux")]
pub const REPERE_SEUL: OFlags = OFlags::PATH;
#[cfg(not(target_os = "linux"))]
pub const REPERE_SEUL: OFlags = OFlags::RDONLY;

/// Ne pas déclencher le montage automatique d'un dossier en le regardant
/// (`AT_NO_AUTOMOUNT`, Linux). macOS n'a pas cette option.
#[cfg(target_os = "linux")]
pub const SANS_AUTOMONTAGE: AtFlags = AtFlags::NO_AUTOMOUNT;
#[cfg(not(target_os = "linux"))]
pub const SANS_AUTOMONTAGE: AtFlags = AtFlags::empty();

/// Lire un fichier sans changer sa date d'ouverture (`O_NOATIME`, Linux).
/// macOS n'a pas d'équivalent : `None`, la lecture se fait normalement.
#[cfg(target_os = "linux")]
pub const SANS_DATE_D_OUVERTURE: Option<OFlags> = Some(OFlags::NOATIME);
#[cfg(not(target_os = "linux"))]
pub const SANS_DATE_D_OUVERTURE: Option<OFlags> = None;

/// La corbeille (mettre, vider, restaurer) suit la spécification
/// freedesktop.org, celle des bureaux Linux. Sur macOS, elle est refusée
/// tant que la corbeille du Mac n'est pas écrite et essayée
/// (`feat/macos-corbeille`) : rien n'est jamais supprimé par du code qui n'a
/// pas tourné sur le système.
pub const CORBEILLE_DISPONIBLE: bool = cfg!(target_os = "linux");

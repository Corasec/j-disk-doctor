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
//! ([`CORBEILLE_DISPONIBLE`], [`disponible`]) plutôt que fait de travers.
//!
//! # Carte des coutures (D-105)
//!
//! Chaque endroit où jdd parle au système d'une façon propre à Linux, et ce
//! qu'il y faut sur macOS (`feat/macos-socle`, `feat/macos-corbeille`).
//! `tests/coutures.rs` échoue si un appel propre à Linux apparaît ailleurs.
//!
//! | Couture | Linux | macOS aujourd'hui | macOS à faire |
//! |---|---|---|---|
//! | Volumes : `scan::montages::lire` | `/proc/self/mountinfo` | refus ([`Fonction::Volumes`]) | `getmntinfo` |
//! | Scan de tout le disque : `scan::planifier` | partitions de la table | refus ([`Fonction::ScanComplet`]) ; `jdd scan <dossier>` marche | volumes de `getmntinfo`, `/System/Volumes/Data` |
//! | Ouvrir, montrer dans le dossier : `ouvrir::preparer`, `ouvrir::desinstaller_steam` | `xdg-open`, `gio`, `dbus-send` | refus ([`Fonction::Ouvrir`]) | `open`, `open -R` |
//! | Scans planifiés : `planification::lancer` | minuteries systemd, ou `crontab` | refus ([`Fonction::ScansPlanifies`]) | launchd (`~/Library/LaunchAgents`) |
//! | Presse-papiers : `presse_papiers::moyens` | `wl-copy`, `xclip`, `xsel`, OSC 52 | OSC 52 seul (ni Wayland ni X11) | `pbcopy` |
//! | Notification : `surveillance::notifier` | `notify-send` | « impossible » (absent) | `osascript` |
//! | Corbeille : `corbeille` | freedesktop.org, `/proc` (programmes ouverts, droits par `/proc/self/fd`) | refus ([`CORBEILLE_DISPONIBLE`]) | `~/.Trash`, `.Trashes/<uid>`, `lsof` |
//! | Date d'ouverture : `atime::ouvrir_sans_trace` | `O_NOATIME` | lecture normale | — |
//! | Identité, montages : `corbeille` | `statx` (naissance, racine d'un montage) | disque et inode seuls | `getattrlist` |
//! | Blocs partagés : `partage` | `FIEMAP` | aucun partage connu | clones APFS |
//! | Nom de la machine : `snapshot::systeme::machine` | `/proc/sys/kernel/hostname` | « machine » | (snapshot propre à Linux) |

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

/// Ce qui n'est pas encore écrit pour macOS, et que jdd refuse donc d'y
/// faire (voir la carte en tête du module).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fonction {
    /// La liste des volumes (table des montages).
    Volumes,
    /// Le scan de tout le disque (un dossier donné marche).
    ScanComplet,
    /// Ouvrir un fichier, le montrer dans son dossier.
    Ouvrir,
    /// Les scans planifiés (`jdd schedule`).
    ScansPlanifies,
}

/// `Ok` si `fonction` marche sur ce système ; sinon le message à montrer.
pub fn disponible(fonction: Fonction) -> Result<(), String> {
    disponible_sur(fonction, cfg!(target_os = "linux"))
}

fn disponible_sur(fonction: Fonction, linux: bool) -> Result<(), String> {
    if linux {
        Ok(())
    } else {
        Err(crate::textes::t().pas_encore_sur_macos(fonction))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textes::{Langue, pour_ce_test};

    #[test]
    fn hors_de_linux_chaque_fonction_est_refusee_en_la_nommant() {
        let _fr = pour_ce_test(Langue::Francais);
        for (fonction, nom) in [
            (Fonction::Volumes, "liste des volumes"),
            (Fonction::ScanComplet, "jdd scan <dossier>"),
            (Fonction::Ouvrir, "ouverture"),
            (Fonction::ScansPlanifies, "scans planifiés"),
        ] {
            let refus = disponible_sur(fonction, false).unwrap_err();
            assert!(refus.contains(nom), "{refus}");
            assert!(refus.contains("macOS"), "{refus}");
            assert_eq!(disponible_sur(fonction, true), Ok(()));
        }
        let _en = pour_ce_test(Langue::Anglais);
        let refus = disponible_sur(Fonction::Ouvrir, false).unwrap_err();
        assert!(refus.contains("not available on macOS yet"), "{refus}");
    }
}

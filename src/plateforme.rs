//! Ce qui diffère entre Linux et macOS (D-105), au plus près des appels
//! système. Rassemblé ici, pour que le reste du code ne connaisse pas le
//! système.
//!
//! `#[cfg(target_os = "linux")]` choisit, **à la compilation**, la version
//! gardée : l'autre n'est pas compilée du tout, rien ne se décide pendant
//! que le programme tourne.
//!
//! Sur macOS, jdd se compile mais n'est **jamais essayé** pour l'instant
//! (pas de Mac) : chaque version Mac est écrite d'après la documentation
//! d'Apple, à vérifier avec docs/ESSAI-MACOS.md. Ce qui ne peut pas être
//! fait sans risque est refusé ([`corbeille_disponible`]) plutôt que fait de
//! travers ; sur un système ni Linux ni macOS, [`disponible`] refuse aussi.
//!
//! # Carte des coutures (D-105)
//!
//! Chaque endroit où jdd parle au système d'une façon propre à Linux, et sa
//! version macOS (`feat/macos-socle`) ou ce qui y reste à faire.
//! `tests/coutures.rs` échoue si un appel propre à Linux apparaît ailleurs.
//!
//! | Couture | Linux | macOS (écrit, jamais essayé) | macOS à faire |
//! |---|---|---|---|
//! | Volumes : `scan::montages::lire` | `/proc/self/mountinfo` | `getfsstat` | — |
//! | Scan de tout le disque : `scan::planifier` | partitions de la table | `/` ; `/System/Volumes/*` écartés (déjà vus sous `/` par les « firmlinks ») | — |
//! | Ouvrir, montrer dans le dossier : `ouvrir::preparer`, `ouvrir::desinstaller_steam` | `xdg-open`, `gio`, `dbus-send` | `open`, `open -R` ; applications (`.app`…) jamais ouvertes | — |
//! | Scans planifiés : `planification::lancer` | minuteries systemd (linger lu dans `/var/lib/systemd/linger`), ou `crontab` | tâches launchd `jdd.check`, `jdd.scan` (`~/Library/LaunchAgents`) | — |
//! | Presse-papiers : `presse_papiers::moyens` | `wl-copy`, `xclip`, `xsel`, OSC 52 | `pbcopy`, OSC 52 | — |
//! | Notification : `surveillance::notifier` | `notify-send` | `osascript` | — |
//! | Corbeille : `corbeille` | freedesktop.org, `/proc` (programmes ouverts, droits par `/proc/self/fd`) | `~/.Trash`, `.Trashes/<uid>` du Finder, descriptions dans les données de jdd, `lsof` et `ps` ; **seulement avec `JDD_ESSAI_MACOS=1`** ([`corbeille_disponible`]) | essai réel, puis retrait du verrou |
//! | Date d'ouverture : `atime::ouvrir_sans_trace` | `O_NOATIME` | lecture normale | — |
//! | Identité, montages : `corbeille` | `statx` (naissance, racine d'un montage) | disque, inode, naissance (`st_birthtime`) ; racine d'un montage par la table seule | — |
//! | Blocs partagés : `partage` | `FIEMAP` | place privée d'APFS (`ATTR_CMNEXT_PRIVATESIZE`) | — |
//! | Instantanés non montés : `scan::instantanes` | sous-volume btrfs (`BTRFS_IOC_GET_SUBVOL_INFO`), `.zfs` de ZFS | aucun (les instantanés APFS ne sont pas dans l'arborescence) | — |
//! | Règles : `regles::Regles::integrees` | règles communes | `chemins_macos` des règles communes, `integrees/macos.toml` (D-111) | vérifier les chemins sur un Mac |
//! | Applications : `applis::paquets::lire_tous` | bases des gestionnaires (dpkg, rpm, pacman…), Homebrew | applis `.app` par leur `Info.plist` (`applis::macos`), Homebrew, App Store ; `x` montre l'appli dans le Finder (D-112) ; traces et restes dans `~/Library` (`applis::bibliotheque`, D-113) | vérifier sur un Mac (`docs/ESSAI-MACOS.md` § 8 et 9) |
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

/// La corbeille (mettre, vider, restaurer) marche-t-elle ici ? Sous Linux,
/// oui. Sur macOS, elle est écrite (`feat/macos-corbeille`, D-110) mais
/// **jamais essayée** : rien n'est supprimé par du code qui n'a pas tourné
/// sur le système, sauf pour l'essai, demandé par `JDD_ESSAI_MACOS=1`
/// (docs/ESSAI-MACOS.md).
pub fn corbeille_disponible() -> bool {
    corbeille_disponible_sur(ICI, std::env::var_os("JDD_ESSAI_MACOS").as_deref())
}

fn corbeille_disponible_sur(systeme: Systeme, essai: Option<&std::ffi::OsStr>) -> bool {
    match systeme {
        Systeme::Linux => cfg!(target_os = "linux"),
        Systeme::Mac => essai.is_some_and(|v| v == "1"),
    }
}

/// Le système, pour choisir les programmes externes (`open` ou
/// `xdg-open`…). Les fonctions qui en dépendent le prennent en paramètre :
/// leurs tests couvrent ainsi macOS aussi, sous Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Systeme {
    Linux,
    Mac,
}

/// Le système pour lequel jdd est compilé.
pub const ICI: Systeme = if cfg!(target_os = "macos") {
    Systeme::Mac
} else {
    Systeme::Linux
};

/// Les fonctions qui demandent une version par système ; sur un système
/// pour lequel elle n'est pas écrite, jdd refuse de les faire.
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
    disponible_sur(fonction, std::env::consts::OS)
}

/// `systeme` : `std::env::consts::OS` (« linux », « macos »…), en
/// paramètre pour que les tests couvrent chaque système.
fn disponible_sur(fonction: Fonction, systeme: &str) -> Result<(), String> {
    let ecrite = match systeme {
        "linux" => true,
        // `feat/macos-socle` (D-105) : écrites, jamais essayées sur un Mac.
        "macos" => matches!(
            fonction,
            Fonction::Volumes | Fonction::ScanComplet | Fonction::Ouvrir | Fonction::ScansPlanifies
        ),
        _ => false,
    };
    if ecrite {
        Ok(())
    } else {
        Err(crate::textes::t().pas_encore_ici(fonction))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textes::{Langue, pour_ce_test};

    #[test]
    fn une_fonction_non_ecrite_est_refusee_en_la_nommant() {
        let _fr = pour_ce_test(Langue::Francais);
        for (fonction, nom) in [
            (Fonction::Volumes, "liste des volumes"),
            (Fonction::ScanComplet, "jdd scan <dossier>"),
            (Fonction::Ouvrir, "ouverture"),
            (Fonction::ScansPlanifies, "scans planifiés"),
        ] {
            let refus = disponible_sur(fonction, "freebsd").unwrap_err();
            assert!(refus.contains(nom), "{refus}");
            assert_eq!(disponible_sur(fonction, "linux"), Ok(()));
        }
        let _en = pour_ce_test(Langue::Anglais);
        let refus = disponible_sur(Fonction::Ouvrir, "freebsd").unwrap_err();
        assert!(refus.contains("not available"), "{refus}");
    }

    #[test]
    fn sur_macos_les_volumes_et_le_scan_complet_sont_ecrits() {
        assert_eq!(disponible_sur(Fonction::Volumes, "macos"), Ok(()));
        assert_eq!(disponible_sur(Fonction::ScanComplet, "macos"), Ok(()));
    }

    #[test]
    fn sur_macos_la_corbeille_ne_marche_qu_a_l_essai_demande() {
        use std::ffi::OsStr;
        assert!(!corbeille_disponible_sur(Systeme::Mac, None));
        assert!(!corbeille_disponible_sur(
            Systeme::Mac,
            Some(OsStr::new("oui"))
        ));
        assert!(corbeille_disponible_sur(
            Systeme::Mac,
            Some(OsStr::new("1"))
        ));
        assert!(corbeille_disponible_sur(Systeme::Linux, None));
    }
}

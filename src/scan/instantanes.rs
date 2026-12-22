//! Instantanés rencontrés **sans être montés** (AUDIT P-3, P-5).
//!
//! Les instantanés montés à part (snapper sur openSUSE, Timeshift) sont
//! écartés par la table des montages (`montages::Categorie::Instantane`).
//! Mais un instantané peut aussi vivre **dans** l'arborescence, sans montage
//! à lui :
//!
//! - btrfs : `snapper create-config` range `/.snapshots` en sous-volume
//!   imbriqué (Arch, Manjaro, Fedora…) ; le stockage btrfs de Docker et
//!   `/var/lib/machines` aussi font des instantanés. Chacun est un
//!   **sous-volume** : son propre numéro de périphérique, inode 256 à sa
//!   racine ;
//! - ZFS : avec `snapdir=visible`, le dossier `.zfs` à la racine de chaque
//!   jeu de données mène à tous ses instantanés, montés à la demande.
//!
//! Le parcours n'y entre pas : leurs blocs sont ceux des fichiers déjà
//! comptés (copie sur écriture), les compter gonflerait les totaux d'autant
//! d'instantanés qu'il y en a. Ils sont notés et annoncés.

use std::fs::Metadata;
use std::path::Path;

/// Ce dossier est-il un instantané à ne pas parcourir ? `parent` : le
/// numéro de périphérique du dossier qui le contient.
pub fn est_instantane(chemin: &Path, meta: &Metadata, parent: u64) -> bool {
    use std::os::unix::fs::MetadataExt;
    if chemin.file_name().is_some_and(|n| n == ".zfs") && sur_zfs(chemin) {
        return true;
    }
    // Racine d'un sous-volume btrfs : un autre numéro de périphérique que
    // son parent, et l'inode 256 (`BTRFS_FIRST_FREE_OBJECTID`). Un simple
    // test d'entiers : l'appel système n'est fait que pour ceux-là.
    meta.dev() != parent && meta.ino() == 256 && sous_volume_instantane(chemin)
}

/// Le dossier est-il sur ZFS ?
#[cfg(target_os = "linux")]
#[allow(clippy::useless_conversion)]
fn sur_zfs(chemin: &Path) -> bool {
    const ZFS: u32 = 0x2fc1_2fc1;
    // `i64::from` : le type de `f_type` dépend de l'architecture (D-23).
    rustix::fs::statfs(chemin).is_ok_and(|s| i64::from(s.f_type) as u32 == ZFS)
}

/// macOS : pas de ZFS (OpenZFS pour Mac est rare ; non traité).
#[cfg(not(target_os = "linux"))]
fn sur_zfs(_chemin: &Path) -> bool {
    false
}

/// La réponse de `BTRFS_IOC_GET_SUBVOL_INFO` (`linux/btrfs.h`), à l'octet
/// près : 504 octets.
#[cfg(target_os = "linux")]
#[repr(C)]
struct InfosSousVolume {
    treeid: u64,
    nom: [u8; 256],
    parent_id: u64,
    dirid: u64,
    generation: u64,
    drapeaux: u64,
    uuid: [u8; 16],
    parent_uuid: [u8; 16],
    received_uuid: [u8; 16],
    ctransid: u64,
    otransid: u64,
    stransid: u64,
    rtransid: u64,
    /// Quatre dates `{ u64 secondes; u32 nanosecondes }`, 16 octets chacune
    /// avec le remplissage.
    dates: [[u64; 2]; 4],
    reserve: [u64; 8],
}

#[cfg(target_os = "linux")]
const _: () = assert!(std::mem::size_of::<InfosSousVolume>() == 504);

/// `_IOR(BTRFS_IOCTL_MAGIC, 60, struct btrfs_ioctl_get_subvol_info_args)`.
/// Permis sans être root depuis Linux 4.18.
#[cfg(target_os = "linux")]
const BTRFS_IOC_GET_SUBVOL_INFO: rustix::ioctl::Opcode =
    rustix::ioctl::opcode::read::<InfosSousVolume>(0x94, 60);

/// Sous-volume en lecture seule (`BTRFS_SUBVOL_RDONLY`).
const LECTURE_SEULE: u64 = 1 << 1;

/// Ce sous-volume btrfs est-il un instantané : fait d'un autre
/// sous-volume (`parent_uuid` renseigné) ou en lecture seule ? Dans le
/// doute (appel refusé, autre système de fichiers), non : il est parcouru
/// comme avant.
#[cfg(target_os = "linux")]
fn sous_volume_instantane(chemin: &Path) -> bool {
    use rustix::fs::{Mode, OFlags};
    rustix::fs::open(
        chemin,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .is_ok_and(|dossier| infos_sous_volume(&dossier) == Some(true))
}

#[cfg(not(target_os = "linux"))]
fn sous_volume_instantane(_chemin: &Path) -> bool {
    false
}

/// Ce qu'est un dossier ouvert pour btrfs (AUDIT P-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SousVolume {
    /// La racine d'un sous-volume ordinaire.
    Ordinaire,
    /// La racine d'un instantané.
    Instantane,
    /// Pas la racine d'un sous-volume btrfs, ou le noyau ne le dit pas.
    Non,
}

/// Le dossier ouvert `dossier`, d'inode `inode`, est-il la racine d'un
/// sous-volume btrfs, et lequel ? L'appel répond pour tout dossier d'un
/// btrfs (il décrit le sous-volume qui le contient) : seule la racine a
/// l'inode 256.
pub fn sous_volume(dossier: &impl std::os::fd::AsFd, inode: u64) -> SousVolume {
    if inode != 256 {
        return SousVolume::Non;
    }
    match infos_sous_volume(dossier) {
        Some(true) => SousVolume::Instantane,
        Some(false) => SousVolume::Ordinaire,
        None => SousVolume::Non,
    }
}

/// `BTRFS_IOC_GET_SUBVOL_INFO` sur un dossier ouvert : est-ce un
/// instantané ? `None` hors de btrfs ou si l'appel est refusé.
#[cfg(target_os = "linux")]
fn infos_sous_volume(dossier: &impl std::os::fd::AsFd) -> Option<bool> {
    // `unsafe` : le noyau remplit la structure ; elle a la forme et la
    // taille attendues par cet appel (vérifiées plus haut à la compilation).
    let infos = unsafe {
        rustix::ioctl::ioctl(
            dossier,
            rustix::ioctl::Getter::<BTRFS_IOC_GET_SUBVOL_INFO, InfosSousVolume>::new(),
        )
    }
    .ok()?;
    Some(est_un_instantane(&infos.parent_uuid, infos.drapeaux))
}

#[cfg(not(target_os = "linux"))]
fn infos_sous_volume(_dossier: &impl std::os::fd::AsFd) -> Option<bool> {
    None
}

/// Décision, séparée de l'appel pour être testée sans btrfs.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn est_un_instantane(parent_uuid: &[u8; 16], drapeaux: u64) -> bool {
    parent_uuid.iter().any(|&o| o != 0) || drapeaux & LECTURE_SEULE != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_sous_volume_fait_d_un_autre_est_un_instantane() {
        let mut parent = [0u8; 16];
        parent[3] = 7;
        assert!(est_un_instantane(&parent, 0));
    }

    #[test]
    fn un_sous_volume_en_lecture_seule_est_un_instantane() {
        assert!(est_un_instantane(&[0; 16], 1 << 1));
    }

    #[test]
    fn un_sous_volume_ordinaire_est_parcouru() {
        // Comme `/home` en sous-volume (`@home`) : créé, pas copié.
        assert!(!est_un_instantane(&[0; 16], 0));
    }

    #[test]
    fn un_dossier_ordinaire_n_est_pas_un_instantane() {
        let dossier = tempfile::tempdir().unwrap();
        let sous = dossier.path().join("donnees");
        std::fs::create_dir(&sous).unwrap();
        let meta = std::fs::symlink_metadata(&sous).unwrap();
        let parent = {
            use std::os::unix::fs::MetadataExt;
            std::fs::symlink_metadata(dossier.path()).unwrap().dev()
        };
        assert!(!est_instantane(&sous, &meta, parent));
    }
}

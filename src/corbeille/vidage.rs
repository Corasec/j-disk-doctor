//! Suppression définitive d'éléments **de la corbeille** (D-12).
//!
//! C'est la seule suppression de l'outil, et elle ne vise que la corbeille :
//! un élément y passe toujours d'abord. On supprime l'élément de `files/`,
//! puis son `.trashinfo`.
//!
//! - Tout se fait par rapport à des dossiers ouverts, sans jamais suivre de
//!   lien : un lien dans la corbeille est supprimé, pas sa cible.
//! - On ne traverse pas de point de montage (S-5) : un disque monté dans la
//!   corbeille arrête la suppression.
//! - L'espace libéré est compté honnêtement (S-7) : un fichier qui a d'autres
//!   noms (liens physiques) ne libère rien ; sur btrfs ou ZFS, un instantané
//!   peut encore garder les données.

use std::ffi::{CString, OsStr};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, Stat};
use rustix::io::Errno;

use super::emplacement::Corbeille;
use crate::panier::Identite;

/// Systèmes de fichiers à instantanés (numéros donnés par `statfs`).
const BTRFS: u32 = 0x9123_683E;
const ZFS: u32 = 0x2FC1_2FC1;

/// L'espace rendu par une suppression.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bilan {
    /// Octets réellement rendus au disque.
    pub liberes: u64,
    /// Octets de fichiers qui ont d'autres noms ailleurs : rien n'est rendu.
    pub partages: u64,
    /// Sur btrfs ou ZFS : un instantané peut encore garder ces données.
    pub instantanes_possibles: bool,
}

impl std::ops::AddAssign for Bilan {
    fn add_assign(&mut self, autre: Self) {
        self.liberes += autre.liberes;
        self.partages += autre.partages;
        self.instantanes_possibles |= autre.instantanes_possibles;
    }
}

/// Supprime définitivement l'élément `nom` de la corbeille.
///
/// `identite` : si elle est donnée, l'élément doit l'avoir encore (un
/// renommage garde l'inode : c'est celle notée au scan). Sinon rien n'est fait.
///
/// En cas d'erreur en cours de route, le `.trashinfo` est gardé : ce qui reste
/// est toujours visible (et supprimable) dans la corbeille.
pub fn supprimer(
    corbeille: &Corbeille,
    nom: &OsStr,
    identite: Option<Identite>,
) -> Result<Bilan, String> {
    let infos = match rustix::fs::statat(&corbeille.fichiers, nom, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(infos) => infos,
        Err(Errno::NOENT) => return Err("il n'est plus dans la corbeille".into()),
        Err(e) => return Err(format!("lecture impossible : {e}")),
    };
    if let Some(identite) = identite
        && (infos.st_dev, infos.st_ino) != (identite.peripherique, identite.inode)
    {
        return Err("ce n'est plus le même élément : rien n'a été supprimé".into());
    }

    let mut bilan = Bilan {
        instantanes_possibles: a_instantanes(&corbeille.fichiers),
        ..Bilan::default()
    };
    supprimer_entree(&corbeille.fichiers, nom, &infos, infos.st_dev, &mut bilan)?;

    let mut nom_info = nom.to_os_string();
    nom_info.push(".trashinfo");
    match rustix::fs::unlinkat(&corbeille.infos, &nom_info, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(bilan),
        Err(e) => Err(format!("supprimé, mais pas son .trashinfo : {e}")),
    }
}

/// Supprime une entrée de `parent` (et tout son contenu si c'est un dossier).
fn supprimer_entree(
    parent: &OwnedFd,
    nom: &OsStr,
    infos: &Stat,
    peripherique: u64,
    bilan: &mut Bilan,
) -> Result<(), String> {
    if FileType::from_raw_mode(infos.st_mode) != FileType::Directory {
        compter(infos, bilan);
        return rustix::fs::unlinkat(parent, nom, AtFlags::empty()).map_err(|e| erreur(nom, e));
    }
    if infos.st_dev != peripherique {
        return Err(format!(
            "un disque est monté dans « {} » : suppression arrêtée",
            nom.to_string_lossy()
        ));
    }
    let dossier = ouvrir_pour_vider(parent, nom, infos)?;
    vider(&dossier, peripherique, bilan)?;
    compter(infos, bilan);
    rustix::fs::unlinkat(parent, nom, AtFlags::REMOVEDIR).map_err(|e| erreur(nom, e))
}

/// Supprime tout le contenu d'un dossier ouvert.
fn vider(dossier: &OwnedFd, peripherique: u64, bilan: &mut Bilan) -> Result<(), String> {
    // On lit d'abord tous les noms, puis on supprime : modifier un dossier
    // pendant qu'on le parcourt peut faire sauter des entrées.
    let mut noms: Vec<CString> = Vec::new();
    for entree in Dir::read_from(dossier).map_err(|e| format!("lecture impossible : {e}"))? {
        let entree = entree.map_err(|e| format!("lecture impossible : {e}"))?;
        let nom = entree.file_name();
        if nom != c"." && nom != c".." {
            noms.push(nom.to_owned());
        }
    }
    for nom in noms {
        let nom = OsStr::from_bytes(nom.as_bytes());
        let infos = rustix::fs::statat(dossier, nom, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|e| erreur(nom, e))?;
        supprimer_entree(dossier, nom, &infos, peripherique, bilan)?;
    }
    Ok(())
}

/// Ouvre un sous-dossier pour le vider. Un dossier à nous en lecture seule
/// (fréquent dans les caches : modules Go, paquets…) est d'abord rendu
/// modifiable par nous seuls, sinon son contenu ne pourrait pas être supprimé.
fn ouvrir_pour_vider(parent: &OwnedFd, nom: &OsStr, infos: &Stat) -> Result<OwnedFd, String> {
    let moi = rustix::process::geteuid().as_raw();
    if infos.st_uid == moi && infos.st_mode & 0o700 != 0o700 {
        // `chmodat` suit les liens, mais on vient de voir (sans les suivre)
        // que c'est un vrai dossier, et la corbeille n'est qu'à nous.
        let mode = Mode::from_raw_mode((infos.st_mode & 0o7777) | 0o700);
        rustix::fs::chmodat(parent, nom, mode, AtFlags::empty()).map_err(|e| erreur(nom, e))?;
    }
    rustix::fs::openat(
        parent,
        nom,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| erreur(nom, e))
}

/// Le système de fichiers sait-il faire des instantanés (btrfs, ZFS) ?
// Le type de `f_type` dépend de l'architecture (`i64` ici, `i32` ou `u32`
// ailleurs) : la conversion est inutile sur x86_64 mais pas partout (D-23).
#[allow(clippy::useless_conversion)]
fn a_instantanes(dossier: &OwnedFd) -> bool {
    // Les numéros tiennent sur 32 bits ; sur une machine 32 bits, celui de btrfs
    // arrive négatif dans un `i32` : on compare donc les 32 bits bas.
    rustix::fs::fstatfs(dossier).is_ok_and(|s| matches!(i64::from(s.f_type) as u32, BTRFS | ZFS))
}

/// Ajoute au bilan la place qu'occupe une entrée sur le disque.
fn compter(infos: &Stat, bilan: &mut Bilan) {
    // `st_blocks` compte des blocs de 512 octets, quelle que soit la taille
    // des blocs du système de fichiers.
    let octets = u64::try_from(infos.st_blocks).unwrap_or(0) * 512;
    let est_dossier = FileType::from_raw_mode(infos.st_mode) == FileType::Directory;
    if !est_dossier && infos.st_nlink > 1 {
        bilan.partages += octets;
    } else {
        bilan.liberes += octets;
    }
}

fn erreur(nom: &OsStr, e: Errno) -> String {
    format!(
        "suppression de « {} » impossible : {e}",
        crate::format::nom_affichable(&nom.to_string_lossy())
    )
}

#[cfg(test)]
mod tests {
    use super::super::emplacement;
    use super::*;
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::Path;
    use tempfile::TempDir;

    /// Une fausse corbeille avec l'élément `nom` (créé par `remplir`).
    fn corbeille_avec(tmp: &TempDir, nom: &str, remplir: impl FnOnce(&Path)) -> Corbeille {
        let dossier = tmp.path().join("Trash");
        let corbeille = emplacement::ouvrir_personnelle(&dossier).unwrap();
        remplir(&dossier.join("files").join(nom));
        fs::write(
            dossier.join("info").join(format!("{nom}.trashinfo")),
            "[Trash Info]\n",
        )
        .unwrap();
        corbeille
    }

    #[test]
    fn un_dossier_et_son_trashinfo_sont_supprimes() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "cache", |p| {
            fs::create_dir_all(p.join("a/b")).unwrap();
            fs::write(p.join("a/b/f"), vec![1; 10_000]).unwrap();
        });

        let bilan = supprimer(&corbeille, OsStr::new("cache"), None).unwrap();

        assert!(!tmp.path().join("Trash/files/cache").exists());
        assert!(!tmp.path().join("Trash/info/cache.trashinfo").exists());
        assert!(bilan.liberes >= 10_000, "{bilan:?}");
        assert_eq!(bilan.partages, 0);
    }

    #[test]
    fn un_lien_dans_la_corbeille_est_supprime_mais_pas_sa_cible() {
        let tmp = TempDir::new().unwrap();
        let precieux = tmp.path().join("precieux");
        fs::create_dir(&precieux).unwrap();
        fs::write(precieux.join("photo.jpg"), "x").unwrap();
        let corbeille = corbeille_avec(&tmp, "dossier", |p| {
            fs::create_dir(p).unwrap();
            std::os::unix::fs::symlink(&precieux, p.join("lien")).unwrap();
        });

        supprimer(&corbeille, OsStr::new("dossier"), None).unwrap();

        assert!(precieux.join("photo.jpg").exists());
    }

    #[test]
    fn un_fichier_avec_un_autre_nom_ne_libere_rien() {
        // Le même fichier a un second nom hors de la corbeille (lien physique).
        let tmp = TempDir::new().unwrap();
        let autre_nom = tmp.path().join("autre-nom.iso");
        let corbeille = corbeille_avec(&tmp, "image.iso", |p| {
            fs::write(p, vec![7; 50_000]).unwrap();
            fs::hard_link(p, &autre_nom).unwrap();
        });

        let bilan = supprimer(&corbeille, OsStr::new("image.iso"), None).unwrap();

        assert_eq!(bilan.liberes, 0);
        assert!(bilan.partages >= 50_000);
        assert!(autre_nom.exists());
    }

    #[test]
    fn un_dossier_en_lecture_seule_est_quand_meme_vide() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "mod", |p| {
            fs::create_dir_all(p.join("v1")).unwrap();
            fs::write(p.join("v1/go.mod"), "x").unwrap();
            fs::set_permissions(p.join("v1"), fs::Permissions::from_mode(0o555)).unwrap();
        });

        supprimer(&corbeille, OsStr::new("mod"), None).unwrap();

        assert!(!tmp.path().join("Trash/files/mod").exists());
    }

    #[test]
    fn un_element_qui_n_a_plus_la_bonne_identite_est_garde() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "x", |p| fs::write(p, "x").unwrap());
        let meta = fs::metadata(tmp.path().join("Trash/files/x")).unwrap();
        let autre = Identite {
            peripherique: meta.dev(),
            inode: meta.ino() + 1,
        };

        let resultat = supprimer(&corbeille, OsStr::new("x"), Some(autre));

        assert!(resultat.is_err());
        assert!(tmp.path().join("Trash/files/x").exists());
        assert!(tmp.path().join("Trash/info/x.trashinfo").exists());
    }

    #[test]
    fn un_element_absent_est_signale() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "x", |p| fs::write(p, "x").unwrap());

        let erreur = supprimer(&corbeille, OsStr::new("autre"), None).unwrap_err();

        assert!(erreur.contains("plus dans la corbeille"));
    }
}

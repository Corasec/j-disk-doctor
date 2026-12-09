//! Trouver la bonne corbeille pour un élément (règle S-8, norme freedesktop
//! « Trash specification 1.0 »).
//!
//! On met un élément dans une corbeille **du même système de fichiers** : le
//! déplacement est alors un simple renommage, instantané, qui ne copie rien.
//!
//! - Même système de fichiers que la corbeille personnelle
//!   (`$XDG_DATA_HOME/Trash`, souvent `~/.local/share/Trash`) : celle-là.
//! - Sinon, à la racine de ce système de fichiers (`$racine`) :
//!   `$racine/.Trash/$uid` si `.Trash` est un vrai dossier avec le bit collant
//!   (créé par l'administrateur), sinon `$racine/.Trash-$uid`.
//!
//! Chaque dossier de corbeille est ouvert sans suivre les liens et doit nous
//! appartenir : une corbeille piégée par un autre utilisateur est refusée.

use std::ffi::OsStr;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use rustix::fs::{AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;

/// Une corbeille ouverte, prête à recevoir des éléments.
#[derive(Debug)]
pub struct Corbeille {
    /// Le dossier de la corbeille (contient `files/` et `info/`).
    pub dossier: PathBuf,
    /// Racine du système de fichiers pour une corbeille de partition : les
    /// chemins des `.trashinfo` sont alors écrits relativement à elle.
    /// `None` pour la corbeille personnelle (chemins absolus).
    pub racine: Option<PathBuf>,
    pub(super) fichiers: OwnedFd,
    pub(super) infos: OwnedFd,
}

/// La corbeille qui convient pour `chemin`, situé sur le système de fichiers
/// numéro `peripherique`. `personnelle` : `$XDG_DATA_HOME/Trash`.
pub fn pour(chemin: &Path, peripherique: u64, personnelle: &Path) -> anyhow::Result<Corbeille> {
    if peripherique_de(personnelle)? == peripherique {
        return ouvrir_personnelle(personnelle);
    }
    let racine = racine_du_systeme(chemin, peripherique)?;
    ouvrir_de_partition(&racine)
}

/// La corbeille qui recevrait un élément (mode simulation, E4-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prevue {
    pub dossier: PathBuf,
    /// Elle n'existe pas encore : l'exécution la créerait.
    pub a_creer: bool,
}

/// La corbeille que choisirait [`pour`], **sans rien créer** : mêmes
/// règles (même système de fichiers, `.Trash` partagé avec bit collant,
/// sinon `.Trash-<uid>`), mêmes refus (lien, autre propriétaire) ; une
/// corbeille absente doit pouvoir être créée (droit d'écriture).
pub fn prevoir(chemin: &Path, peripherique: u64, personnelle: &Path) -> anyhow::Result<Prevue> {
    if peripherique_de(personnelle)? == peripherique {
        return prevoir_dans(personnelle, true);
    }
    let racine = racine_du_systeme(chemin, peripherique)?;
    let uid = rustix::process::geteuid().as_raw().to_string();
    let fd_racine = ouvrir_dossier(&racine)?;
    if let Ok(infos) = rustix::fs::statat(&fd_racine, ".Trash", AtFlags::SYMLINK_NOFOLLOW)
        && FileType::from_raw_mode(infos.st_mode) == FileType::Directory
        && infos.st_mode & 0o1000 != 0
        && let Ok(prevue) = prevoir_dans(&racine.join(".Trash").join(&uid), false)
    {
        return Ok(prevue);
    }
    prevoir_dans(&racine.join(format!(".Trash-{uid}")), false).with_context(|| {
        format!(
            "pas de corbeille possible sur la partition {} (droits insuffisants ?)",
            racine.display()
        )
    })
}

/// `dossier` existe et nous appartient (vrai dossier), ou peut être créé.
/// `parents` : ses dossiers parents peuvent manquer aussi (corbeille
/// personnelle, `create_dir_all`).
fn prevoir_dans(dossier: &Path, parents: bool) -> anyhow::Result<Prevue> {
    let parent = dossier.parent().context("corbeille sans dossier parent")?;
    let nom = dossier.file_name().context("corbeille sans nom")?;
    match ouvrir_dossier(parent) {
        Ok(fd_parent) => match rustix::fs::statat(&fd_parent, nom, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => {
                ouvrir_a_nous(&fd_parent, nom, dossier)?;
                Ok(Prevue {
                    dossier: dossier.to_path_buf(),
                    a_creer: false,
                })
            }
            Err(Errno::NOENT) => {
                rustix::fs::accessat(
                    &fd_parent,
                    ".",
                    rustix::fs::Access::WRITE_OK,
                    AtFlags::EACCESS,
                )
                .with_context(|| format!("création de {} impossible", dossier.display()))?;
                Ok(Prevue {
                    dossier: dossier.to_path_buf(),
                    a_creer: true,
                })
            }
            Err(e) => Err(e).with_context(|| format!("lecture de {}", dossier.display())),
        },
        // Les parents manquent : on vérifie qu'ils pourraient être créés
        // depuis le plus proche qui existe.
        Err(_) if parents => {
            let existant = parent
                .ancestors()
                .find(|p| p.is_dir())
                .context("aucun dossier parent existant")?;
            rustix::fs::access(existant, rustix::fs::Access::WRITE_OK)
                .with_context(|| format!("création de {} impossible", dossier.display()))?;
            Ok(Prevue {
                dossier: dossier.to_path_buf(),
                a_creer: true,
            })
        }
        Err(e) => Err(e),
    }
}

/// Le numéro de système de fichiers d'un chemin, ou de son plus proche parent
/// existant (la corbeille n'existe peut-être pas encore).
fn peripherique_de(chemin: &Path) -> anyhow::Result<u64> {
    let mut courant = chemin;
    loop {
        match std::fs::metadata(courant) {
            Ok(meta) => return Ok(meta.dev()),
            Err(_) => match courant.parent() {
                Some(parent) => courant = parent,
                None => bail!("aucun parent existant pour {}", chemin.display()),
            },
        }
    }
}

/// Remonte depuis `chemin` tant qu'on reste sur le même système de fichiers :
/// le dernier dossier atteint en est la racine (le point de montage).
///
/// Remonter vaut mieux que lire la table des montages : un sous-volume btrfs
/// non monté à part a son propre numéro et sa propre « racine ».
fn racine_du_systeme(chemin: &Path, peripherique: u64) -> anyhow::Result<PathBuf> {
    let mut racine = chemin;
    while let Some(parent) = racine.parent() {
        let meta = std::fs::symlink_metadata(parent)
            .with_context(|| format!("lecture de {} impossible", parent.display()))?;
        if meta.dev() != peripherique {
            break;
        }
        racine = parent;
    }
    Ok(racine.to_path_buf())
}

pub(super) fn ouvrir_personnelle(dossier: &Path) -> anyhow::Result<Corbeille> {
    let parent = dossier
        .parent()
        .context("chemin de corbeille sans dossier parent")?;
    let nom = dossier
        .file_name()
        .context("chemin de corbeille sans nom")?;
    // `$XDG_DATA_HOME` est un dossier ordinaire de l'utilisateur.
    std::fs::create_dir_all(parent)
        .with_context(|| format!("création de {} impossible", parent.display()))?;
    let fd_parent = ouvrir_dossier(parent)?;
    let fd = ouvrir_ou_creer(&fd_parent, nom, dossier)?;
    finir(fd, dossier.to_path_buf(), None)
}

pub(super) fn ouvrir_de_partition(racine: &Path) -> anyhow::Result<Corbeille> {
    let uid = rustix::process::geteuid().as_raw().to_string();
    let fd_racine = ouvrir_dossier(racine)?;

    // `.Trash` partagé : seulement si c'est un vrai dossier avec le bit collant
    // (sinon un autre utilisateur pourrait renommer nos fichiers).
    let partage = racine.join(".Trash");
    if let Ok(infos) = rustix::fs::statat(&fd_racine, ".Trash", AtFlags::SYMLINK_NOFOLLOW)
        && FileType::from_raw_mode(infos.st_mode) == FileType::Directory
        && infos.st_mode & 0o1000 != 0
        && let Ok(fd_partage) = rustix::fs::openat(
            &fd_racine,
            ".Trash",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
    {
        let dossier = partage.join(&uid);
        if let Ok(fd) = ouvrir_ou_creer(&fd_partage, OsStr::new(&uid), &dossier) {
            return finir(fd, dossier, Some(racine.to_path_buf()));
        }
    }

    let nom = format!(".Trash-{uid}");
    let dossier = racine.join(&nom);
    let fd = ouvrir_ou_creer(&fd_racine, OsStr::new(&nom), &dossier).with_context(|| {
        format!(
            "pas de corbeille possible sur la partition {} (droits insuffisants ?)",
            racine.display()
        )
    })?;
    finir(fd, dossier, Some(racine.to_path_buf()))
}

/// Ouvre une corbeille qui existe déjà, sans rien créer (pour la vider ou la
/// lister). Mêmes garanties : pas de lien, et elle doit nous appartenir.
pub fn ouvrir_existante(dossier: &Path, racine: Option<PathBuf>) -> anyhow::Result<Corbeille> {
    let parent = dossier.parent().context("corbeille sans dossier parent")?;
    let nom = dossier.file_name().context("corbeille sans nom")?;
    let fd = ouvrir_a_nous(&ouvrir_dossier(parent)?, nom, dossier)?;
    Ok(Corbeille {
        fichiers: ouvrir_a_nous(&fd, OsStr::new("files"), &dossier.join("files"))?,
        infos: ouvrir_a_nous(&fd, OsStr::new("info"), &dossier.join("info"))?,
        dossier: dossier.to_path_buf(),
        racine,
    })
}

/// Ouvre (ou crée) `files/` et `info/`.
fn finir(fd: OwnedFd, dossier: PathBuf, racine: Option<PathBuf>) -> anyhow::Result<Corbeille> {
    let fichiers = ouvrir_ou_creer(&fd, OsStr::new("files"), &dossier.join("files"))?;
    let infos = ouvrir_ou_creer(&fd, OsStr::new("info"), &dossier.join("info"))?;
    Ok(Corbeille {
        dossier,
        racine,
        fichiers,
        infos,
    })
}

fn ouvrir_dossier(chemin: &Path) -> anyhow::Result<OwnedFd> {
    rustix::fs::open(
        chemin,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .with_context(|| format!("ouverture de {} impossible", chemin.display()))
}

/// Ouvre le sous-dossier `nom` de `parent`, en le créant en `0700` s'il
/// manque. Refuse un lien symbolique et un dossier qui ne nous appartient pas.
fn ouvrir_ou_creer(parent: &impl AsFd, nom: &OsStr, affiche: &Path) -> anyhow::Result<OwnedFd> {
    match rustix::fs::mkdirat(parent, nom, Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(e) => {
            return Err(e).with_context(|| format!("création de {} impossible", affiche.display()));
        }
    }
    ouvrir_a_nous(parent, nom, affiche)
}

/// Ouvre le sous-dossier `nom` de `parent` sans suivre de lien, et vérifie
/// qu'il nous appartient.
fn ouvrir_a_nous(parent: &impl AsFd, nom: &OsStr, affiche: &Path) -> anyhow::Result<OwnedFd> {
    let fd = rustix::fs::openat(
        parent,
        nom,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .with_context(|| {
        format!(
            "ouverture de {} impossible (ce doit être un vrai dossier, pas un lien)",
            affiche.display()
        )
    })?;
    let infos = rustix::fs::fstat(&fd)?;
    let moi = rustix::process::geteuid().as_raw();
    if infos.st_uid != moi {
        bail!(
            "{} appartient à l'utilisateur {} : corbeille refusée",
            affiche.display(),
            infos.st_uid
        );
    }
    Ok(fd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn la_corbeille_personnelle_est_creee_privee_avec_files_et_info() {
        let tmp = TempDir::new().unwrap();
        let dossier = tmp.path().join("donnees/Trash");

        let corbeille = ouvrir_personnelle(&dossier).unwrap();

        assert_eq!(corbeille.racine, None);
        for sous in ["", "files", "info"] {
            let meta = std::fs::metadata(dossier.join(sous)).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o700, "{sous}");
        }
    }

    #[test]
    fn sans_trash_partage_la_corbeille_de_partition_est_trash_uid() {
        let racine = TempDir::new().unwrap();
        let uid = rustix::process::geteuid().as_raw();

        let corbeille = ouvrir_de_partition(racine.path()).unwrap();

        assert_eq!(
            corbeille.dossier,
            racine.path().join(format!(".Trash-{uid}"))
        );
        assert_eq!(corbeille.racine.as_deref(), Some(racine.path()));
    }

    #[test]
    fn un_trash_partage_avec_bit_collant_est_utilise() {
        let racine = TempDir::new().unwrap();
        let partage = racine.path().join(".Trash");
        std::fs::create_dir(&partage).unwrap();
        std::fs::set_permissions(&partage, std::fs::Permissions::from_mode(0o1777)).unwrap();
        let uid = rustix::process::geteuid().as_raw();

        let corbeille = ouvrir_de_partition(racine.path()).unwrap();

        assert_eq!(corbeille.dossier, partage.join(uid.to_string()));
    }

    #[test]
    fn un_trash_partage_sans_bit_collant_est_ignore() {
        let racine = TempDir::new().unwrap();
        std::fs::create_dir(racine.path().join(".Trash")).unwrap();
        let uid = rustix::process::geteuid().as_raw();

        let corbeille = ouvrir_de_partition(racine.path()).unwrap();

        assert_eq!(
            corbeille.dossier,
            racine.path().join(format!(".Trash-{uid}"))
        );
    }

    #[test]
    fn une_corbeille_remplacee_par_un_lien_est_refusee() {
        // Quelqu'un fait pointer `.Trash-<uid>` ailleurs pour récupérer nos fichiers.
        let racine = TempDir::new().unwrap();
        let ailleurs = TempDir::new().unwrap();
        let uid = rustix::process::geteuid().as_raw();
        std::os::unix::fs::symlink(ailleurs.path(), racine.path().join(format!(".Trash-{uid}")))
            .unwrap();

        let erreur = ouvrir_de_partition(racine.path()).unwrap_err();

        assert!(format!("{erreur:#}").contains("pas un lien"), "{erreur:#}");
        assert!(std::fs::read_dir(ailleurs.path()).unwrap().next().is_none());
    }

    #[test]
    fn la_racine_du_systeme_est_le_plus_haut_parent_sur_le_meme_disque() {
        let tmp = TempDir::new().unwrap();
        let profond = tmp.path().join("a/b");
        std::fs::create_dir_all(&profond).unwrap();
        let dev = std::fs::metadata(&profond).unwrap().dev();

        let racine = racine_du_systeme(&profond, dev).unwrap();

        // Elle contient le chemin et est sur le même disque…
        assert!(profond.starts_with(&racine));
        assert_eq!(std::fs::metadata(&racine).unwrap().dev(), dev);
        // … et son parent, s'il existe, est sur un autre.
        if let Some(parent) = racine.parent() {
            assert_ne!(std::fs::metadata(parent).unwrap().dev(), dev);
        }
    }
}

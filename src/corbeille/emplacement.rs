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
//!
//! **macOS** (D-105, D-110, jamais essayé sur un Mac) : les éléments vont
//! dans la corbeille du Finder, `~/.Trash`, ou `<disque>/.Trashes/<uid>` si
//! le Finder l'a déjà créée sur ce disque (`.Trashes` avec le bit collant) ;
//! jamais ailleurs. Le Finder garde ses origines dans un format fermé : les
//! descriptions `.trashinfo` de jdd sont rangées dans ses propres données
//! (`<données>/jdd/corbeille-macos/`), avec l'identité de l'élément ; seuls
//! les éléments ainsi décrits sont listés, restaurés ou vidés par jdd.

use std::ffi::OsStr;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use rustix::fs::{AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;

use crate::plateforme::{ICI, Systeme};

/// Une corbeille ouverte, prête à recevoir des éléments.
#[derive(Debug)]
pub struct Corbeille {
    /// Le dossier de la corbeille (sous Linux, il contient `files/` et
    /// `info/` ; sur macOS, les éléments eux-mêmes).
    pub dossier: PathBuf,
    /// Le dossier où sont les éléments.
    pub chemin_fichiers: PathBuf,
    /// macOS : seuls les éléments décrits par jdd (avec leur identité) sont
    /// à lui ; le reste appartient au Finder.
    pub seulement_decrits: bool,
    /// Racine du système de fichiers pour une corbeille de partition : les
    /// chemins des `.trashinfo` sont alors écrits relativement à elle.
    /// `None` pour la corbeille personnelle (chemins absolus).
    pub racine: Option<PathBuf>,
    pub(super) fichiers: OwnedFd,
    pub(super) infos: OwnedFd,
}

/// Où sont les éléments d'une corbeille et leurs descriptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disposition {
    pub fichiers: PathBuf,
    pub infos: PathBuf,
    pub seulement_decrits: bool,
}

/// La disposition de la corbeille `dossier`. `descriptions_mac` : le
/// dossier des descriptions de jdd sur macOS (voir en tête). En paramètre,
/// comme `systeme`, pour que les tests couvrent macOS sous Linux.
pub fn disposition(systeme: Systeme, dossier: &Path, descriptions_mac: &Path) -> Disposition {
    match systeme {
        Systeme::Linux => Disposition {
            fichiers: dossier.join("files"),
            infos: dossier.join("info"),
            seulement_decrits: false,
        },
        Systeme::Mac => {
            use std::os::unix::ffi::OsStrExt;
            // Un nom de dossier par corbeille : son chemin encodé, `/`
            // compris (`%2FUsers%2Fana%2F.Trash`).
            let cle = super::encoder(dossier.as_os_str().as_bytes()).replace('/', "%2F");
            Disposition {
                fichiers: dossier.to_path_buf(),
                infos: descriptions_mac.join(cle),
                seulement_decrits: true,
            }
        }
    }
}

/// Le dossier des descriptions de jdd sur macOS.
pub(super) fn descriptions_mac() -> PathBuf {
    crate::regles::Environnement::actuel()
        .map(|env| env.donnees.join("jdd").join("corbeille-macos"))
        .unwrap_or_default()
}

fn disposition_ici(dossier: &Path) -> Disposition {
    disposition(ICI, dossier, &descriptions_mac())
}

/// La corbeille d'un élément qu'on y a mis, d'après son chemin dans la
/// corbeille (`<corbeille>/files/<nom>` sous Linux, `<corbeille>/<nom>` sur
/// macOS).
pub fn dossier_de(systeme: Systeme, dans_la_corbeille: &Path) -> Option<&Path> {
    let parent = dans_la_corbeille.parent()?;
    match systeme {
        Systeme::Linux => parent.parent(),
        Systeme::Mac => Some(parent),
    }
}

/// [`dossier_de`] pour ce système.
pub fn dossier_de_ici(dans_la_corbeille: &Path) -> Option<&Path> {
    dossier_de(ICI, dans_la_corbeille)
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
    if ICI == Systeme::Mac {
        return prevoir_trashes(&fd_racine, &racine, &uid);
    }
    if let Ok(infos) = rustix::fs::statat(&fd_racine, ".Trash", AtFlags::SYMLINK_NOFOLLOW)
        && FileType::from_raw_mode(infos.st_mode) == FileType::Directory
        && infos.st_mode & 0o1000 != 0
        && let Ok(prevue) = prevoir_dans(&racine.join(".Trash").join(&uid), false)
    {
        return Ok(prevue);
    }
    prevoir_dans(&racine.join(format!(".Trash-{uid}")), false)
        .with_context(|| crate::textes::t().pas_de_corbeille_sur(&racine.display().to_string()))
}

/// macOS : [`prevoir`] pour `<racine>/.Trashes/<uid>`, sans lire
/// `.Trashes` (voir [`ouvrir_trashes`]).
fn prevoir_trashes(fd_racine: &OwnedFd, racine: &Path, uid: &str) -> anyhow::Result<Prevue> {
    if !trashes_du_finder(fd_racine) {
        bail!(crate::textes::t().pas_de_corbeille_finder(&racine.display().to_string()));
    }
    let dossier = racine.join(".Trashes").join(uid);
    let relatif = Path::new(".Trashes").join(uid);
    match rustix::fs::statat(fd_racine, &relatif, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => {
            ouvrir_dans_illisible(fd_racine, OsStr::new(".Trashes"), OsStr::new(uid), &dossier)?;
            Ok(Prevue {
                dossier,
                a_creer: false,
            })
        }
        Err(Errno::NOENT) => {
            rustix::fs::accessat(
                fd_racine,
                ".Trashes",
                rustix::fs::Access::WRITE_OK,
                AtFlags::EACCESS,
            )
            .with_context(|| crate::textes::t().creation_impossible(&dossier))?;
            Ok(Prevue {
                dossier,
                a_creer: true,
            })
        }
        Err(e) => Err(e).with_context(|| crate::textes::t().lecture_de(&dossier)),
    }
}

/// `dossier` existe et nous appartient (vrai dossier), ou peut être créé.
/// `parents` : ses dossiers parents peuvent manquer aussi (corbeille
/// personnelle, `create_dir_all`).
fn prevoir_dans(dossier: &Path, parents: bool) -> anyhow::Result<Prevue> {
    let parent = dossier
        .parent()
        .with_context(|| crate::textes::t().sans_dossier_parent(dossier))?;
    let nom = dossier
        .file_name()
        .with_context(|| crate::textes::t().sans_nom(dossier))?;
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
                .with_context(|| crate::textes::t().creation_impossible(dossier))?;
                Ok(Prevue {
                    dossier: dossier.to_path_buf(),
                    a_creer: true,
                })
            }
            Err(e) => Err(e).with_context(|| crate::textes::t().lecture_de(dossier)),
        },
        // Les parents manquent : on vérifie qu'ils pourraient être créés
        // depuis le plus proche qui existe.
        Err(_) if parents => {
            let existant = parent
                .ancestors()
                .find(|p| p.is_dir())
                .with_context(|| crate::textes::t().aucun_parent_existant(dossier))?;
            rustix::fs::access(existant, rustix::fs::Access::WRITE_OK)
                .with_context(|| crate::textes::t().creation_impossible(dossier))?;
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
                None => bail!("{}", crate::textes::t().aucun_parent_existant(chemin)),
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
            .with_context(|| crate::textes::t().lecture_de_impossible(parent))?;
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
        .with_context(|| crate::textes::t().sans_dossier_parent(dossier))?;
    let nom = dossier
        .file_name()
        .with_context(|| crate::textes::t().sans_nom(dossier))?;
    // `$XDG_DATA_HOME` est un dossier ordinaire de l'utilisateur.
    std::fs::create_dir_all(parent)
        .with_context(|| crate::textes::t().creation_impossible(parent))?;
    let fd_parent = ouvrir_dossier(parent)?;
    let fd = ouvrir_ou_creer(&fd_parent, nom, dossier).map_err(acces_refuse_par_macos)?;
    finir(fd, dossier.to_path_buf(), None)
}

/// macOS protège `~/.Trash` : sans l'« Accès complet au disque » pour le
/// terminal, l'ouverture est refusée (`EPERM`). Le message dit quoi faire.
fn acces_refuse_par_macos(erreur: anyhow::Error) -> anyhow::Error {
    let refuse = erreur
        .chain()
        .any(|cause| cause.downcast_ref::<Errno>() == Some(&Errno::PERM));
    if ICI == Systeme::Mac && refuse {
        anyhow::anyhow!(crate::textes::t().acces_complet_au_disque())
    } else {
        erreur
    }
}

pub(super) fn ouvrir_de_partition(racine: &Path) -> anyhow::Result<Corbeille> {
    if ICI == Systeme::Mac {
        return ouvrir_trashes(racine);
    }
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
    let fd = ouvrir_ou_creer(&fd_racine, OsStr::new(&nom), &dossier)
        .with_context(|| crate::textes::t().pas_de_corbeille_sur(&racine.display().to_string()))?;
    finir(fd, dossier, Some(racine.to_path_buf()))
}

/// macOS : `.Trashes` existe à la racine du disque, vrai dossier avec le
/// bit collant (créé par le Finder : chacun n'y touche qu'à son dossier).
fn trashes_du_finder(fd_racine: &OwnedFd) -> bool {
    rustix::fs::statat(fd_racine, ".Trashes", AtFlags::SYMLINK_NOFOLLOW).is_ok_and(|infos| {
        FileType::from_raw_mode(infos.st_mode) == FileType::Directory && infos.st_mode & 0o1000 != 0
    })
}

/// macOS : la corbeille du Finder sur un autre disque,
/// `<racine>/.Trashes/<uid>`. Jamais créée si le Finder n'a pas créé
/// `.Trashes` (choix 2 de D-110).
pub(super) fn ouvrir_trashes(racine: &Path) -> anyhow::Result<Corbeille> {
    let uid = rustix::process::geteuid().as_raw().to_string();
    let fd_racine = ouvrir_dossier(racine)?;
    if !trashes_du_finder(&fd_racine) {
        bail!(crate::textes::t().pas_de_corbeille_finder(&racine.display().to_string()));
    }
    let dossier = racine.join(".Trashes").join(&uid);
    // `.Trashes` (droits `1333`) se traverse mais ne se lit pas : il ne
    // peut pas être ouvert lui-même. `<uid>` est créé au travers, puis
    // [`ouvrir_dans_illisible`] vérifie qu'il est bien dedans.
    let relatif = Path::new(".Trashes").join(&uid);
    match rustix::fs::mkdirat(&fd_racine, &relatif, Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(e) => return Err(e).with_context(|| crate::textes::t().creation_impossible(&dossier)),
    }
    let fd = ouvrir_dans_illisible(
        &fd_racine,
        OsStr::new(".Trashes"),
        OsStr::new(&uid),
        &dossier,
    )?;
    finir(fd, dossier, Some(racine.to_path_buf()))
}

/// Ouvre `<parent>/<nom>` quand `parent` (un sous-dossier de `fd_haut`) se
/// traverse sans se lire. Garanties : `parent` n'est pas un lien, `nom`
/// non plus, `nom` est bien **dans ce `parent`-là** (son `..` a la même
/// identité, relevée avant) et nous appartient.
fn ouvrir_dans_illisible(
    fd_haut: &OwnedFd,
    parent: &OsStr,
    nom: &OsStr,
    affiche: &Path,
) -> anyhow::Result<OwnedFd> {
    let refus = || {
        anyhow::anyhow!(crate::textes::t().ouverture_vrai_dossier(&affiche.display().to_string()))
    };
    let avant =
        rustix::fs::statat(fd_haut, parent, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| refus())?;
    if FileType::from_raw_mode(avant.st_mode) != FileType::Directory {
        return Err(refus());
    }
    let fd = rustix::fs::openat(
        fd_haut,
        Path::new(parent).join(nom),
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| refus())?;
    let au_dessus =
        rustix::fs::statat(&fd, "..", AtFlags::SYMLINK_NOFOLLOW).map_err(|_| refus())?;
    if (au_dessus.st_dev, au_dessus.st_ino) != (avant.st_dev, avant.st_ino) {
        return Err(refus());
    }
    let infos = rustix::fs::fstat(&fd)?;
    let moi = rustix::process::geteuid().as_raw();
    if infos.st_uid != moi {
        bail!(crate::textes::t().appartient_a(&affiche.display().to_string(), infos.st_uid));
    }
    Ok(fd)
}

/// Ouvre une corbeille qui existe déjà, sans rien créer (pour la vider ou la
/// lister). Mêmes garanties : pas de lien, et elle doit nous appartenir.
pub fn ouvrir_existante(dossier: &Path, racine: Option<PathBuf>) -> anyhow::Result<Corbeille> {
    ouvrir_existante_sur(ICI, &descriptions_mac(), dossier, racine)
}

/// [`ouvrir_existante`] pour `systeme` (les tests ouvrent ainsi une
/// corbeille à la manière de macOS).
pub(super) fn ouvrir_existante_sur(
    systeme: Systeme,
    descriptions_mac: &Path,
    dossier: &Path,
    racine: Option<PathBuf>,
) -> anyhow::Result<Corbeille> {
    let parent = dossier
        .parent()
        .with_context(|| crate::textes::t().sans_dossier_parent(dossier))?;
    let nom = dossier
        .file_name()
        .with_context(|| crate::textes::t().sans_nom(dossier))?;
    let fd = match ouvrir_dossier(parent) {
        Ok(fd_parent) => ouvrir_a_nous(&fd_parent, nom, dossier)?,
        // `.Trashes/<uid>` sur macOS : `.Trashes` ne se lit pas.
        Err(_) => {
            let (Some(haut), Some(nom_parent)) = (parent.parent(), parent.file_name()) else {
                bail!(crate::textes::t().ouverture_impossible(parent));
            };
            ouvrir_dans_illisible(&ouvrir_dossier(haut)?, nom_parent, nom, dossier)?
        }
    };
    let d = disposition(systeme, dossier, descriptions_mac);
    let (fichiers, infos) = if d.seulement_decrits {
        (fd, ouvrir_chemin_a_nous(&d.infos)?)
    } else {
        (
            ouvrir_a_nous(&fd, OsStr::new("files"), &d.fichiers)?,
            ouvrir_a_nous(&fd, OsStr::new("info"), &d.infos)?,
        )
    };
    Ok(Corbeille {
        fichiers,
        infos,
        dossier: dossier.to_path_buf(),
        chemin_fichiers: d.fichiers,
        seulement_decrits: d.seulement_decrits,
        racine,
    })
}

/// Ouvre (ou crée) le dossier des éléments et celui des descriptions.
fn finir(fd: OwnedFd, dossier: PathBuf, racine: Option<PathBuf>) -> anyhow::Result<Corbeille> {
    let d = disposition_ici(&dossier);
    let (fichiers, infos) = if d.seulement_decrits {
        // macOS : les éléments vont dans le dossier même ; les descriptions
        // dans les données de jdd, créées à la demande.
        std::fs::create_dir_all(&d.infos)
            .with_context(|| crate::textes::t().creation_impossible(&d.infos))?;
        (fd, ouvrir_chemin_a_nous(&d.infos)?)
    } else {
        (
            ouvrir_ou_creer(&fd, OsStr::new("files"), &d.fichiers)?,
            ouvrir_ou_creer(&fd, OsStr::new("info"), &d.infos)?,
        )
    };
    Ok(Corbeille {
        dossier,
        chemin_fichiers: d.fichiers,
        seulement_decrits: d.seulement_decrits,
        racine,
        fichiers,
        infos,
    })
}

/// Ouvre le dossier `chemin` (sans suivre de lien pour lui-même) et vérifie
/// qu'il nous appartient.
fn ouvrir_chemin_a_nous(chemin: &Path) -> anyhow::Result<OwnedFd> {
    let parent = chemin
        .parent()
        .with_context(|| crate::textes::t().sans_dossier_parent(chemin))?;
    let nom = chemin
        .file_name()
        .with_context(|| crate::textes::t().sans_nom(chemin))?;
    ouvrir_a_nous(&ouvrir_dossier(parent)?, nom, chemin)
}

fn ouvrir_dossier(chemin: &Path) -> anyhow::Result<OwnedFd> {
    rustix::fs::open(
        chemin,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .with_context(|| crate::textes::t().ouverture_impossible(chemin))
}

/// Ouvre le sous-dossier `nom` de `parent`, en le créant en `0700` s'il
/// manque. Refuse un lien symbolique et un dossier qui ne nous appartient pas.
fn ouvrir_ou_creer(parent: &impl AsFd, nom: &OsStr, affiche: &Path) -> anyhow::Result<OwnedFd> {
    match rustix::fs::mkdirat(parent, nom, Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(e) => {
            return Err(e).with_context(|| crate::textes::t().creation_impossible(affiche));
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
    .with_context(|| crate::textes::t().ouverture_vrai_dossier(&affiche.display().to_string()))?;
    let infos = rustix::fs::fstat(&fd)?;
    let moi = rustix::process::geteuid().as_raw();
    if infos.st_uid != moi {
        bail!(crate::textes::t().appartient_a(&affiche.display().to_string(), infos.st_uid));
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

    #[test]
    fn macos_les_elements_vont_dans_le_dossier_et_les_descriptions_chez_jdd() {
        let d = disposition(
            Systeme::Mac,
            Path::new("/Users/ana/.Trash"),
            Path::new("/Users/ana/.local/share/jdd/corbeille-macos"),
        );
        assert_eq!(d.fichiers, Path::new("/Users/ana/.Trash"));
        assert_eq!(
            d.infos,
            Path::new("/Users/ana/.local/share/jdd/corbeille-macos/%2FUsers%2Fana%2F.Trash")
        );
        assert!(d.seulement_decrits);
        let l = disposition(Systeme::Linux, Path::new("/t"), Path::new("/x"));
        assert_eq!((l.fichiers, l.infos), ("/t/files".into(), "/t/info".into()));
        assert_eq!(
            dossier_de(Systeme::Mac, Path::new("/Users/ana/.Trash/a")),
            Some(Path::new("/Users/ana/.Trash"))
        );
        assert_eq!(
            dossier_de(Systeme::Linux, Path::new("/t/files/a")),
            Some(Path::new("/t"))
        );
    }

    #[test]
    fn macos_un_disque_sans_corbeille_du_finder_est_refuse() {
        let _fr = crate::textes::pour_ce_test(crate::textes::Langue::Francais);
        let racine = TempDir::new().unwrap();

        let erreur = ouvrir_trashes(racine.path()).unwrap_err();

        assert!(format!("{erreur:#}").contains("Finder"), "{erreur:#}");
        assert!(!racine.path().join(".Trashes").exists(), "rien n'est créé");
    }

    #[test]
    fn macos_la_corbeille_du_finder_d_un_disque_est_trashes_uid() {
        let racine = TempDir::new().unwrap();
        let trashes = racine.path().join(".Trashes");
        std::fs::create_dir(&trashes).unwrap();
        std::fs::set_permissions(&trashes, std::fs::Permissions::from_mode(0o1333)).unwrap();
        let uid = rustix::process::geteuid().as_raw();

        let corbeille = ouvrir_trashes(racine.path()).unwrap();

        assert_eq!(corbeille.dossier, trashes.join(uid.to_string()));
        let mode = std::fs::metadata(trashes.join(uid.to_string()))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        std::fs::set_permissions(&trashes, std::fs::Permissions::from_mode(0o1777)).unwrap();
    }

    #[test]
    fn macos_un_trashes_sans_bit_collant_ou_lien_est_refuse() {
        let racine = TempDir::new().unwrap();
        std::fs::create_dir(racine.path().join(".Trashes")).unwrap();
        assert!(ouvrir_trashes(racine.path()).is_err(), "sans bit collant");

        let autre = TempDir::new().unwrap();
        let ailleurs = TempDir::new().unwrap();
        std::fs::set_permissions(ailleurs.path(), std::fs::Permissions::from_mode(0o1777)).unwrap();
        std::os::unix::fs::symlink(ailleurs.path(), autre.path().join(".Trashes")).unwrap();
        assert!(ouvrir_trashes(autre.path()).is_err(), "lien");
        assert!(std::fs::read_dir(ailleurs.path()).unwrap().next().is_none());
    }

    #[test]
    fn macos_une_corbeille_trashes_existante_se_rouvre_malgre_le_dossier_illisible() {
        let racine = TempDir::new().unwrap();
        let trashes = racine.path().join(".Trashes");
        std::fs::create_dir(&trashes).unwrap();
        std::fs::set_permissions(&trashes, std::fs::Permissions::from_mode(0o1333)).unwrap();
        let dossier = ouvrir_trashes(racine.path()).unwrap().dossier;

        let rouverte = ouvrir_existante(&dossier, None);

        // Remettre des droits ordinaires, pour que le dossier jetable
        // puisse être effacé.
        std::fs::set_permissions(&trashes, std::fs::Permissions::from_mode(0o1777)).unwrap();
        assert_eq!(rouverte.unwrap().dossier, dossier);
    }

    #[test]
    fn macos_la_simulation_prevoit_trashes_uid_sans_rien_creer() {
        let racine = TempDir::new().unwrap();
        let fd = ouvrir_dossier(racine.path()).unwrap();
        assert!(
            prevoir_trashes(&fd, racine.path(), "501").is_err(),
            "pas de .Trashes"
        );

        let trashes = racine.path().join(".Trashes");
        std::fs::create_dir(&trashes).unwrap();
        std::fs::set_permissions(&trashes, std::fs::Permissions::from_mode(0o1333)).unwrap();
        let uid = rustix::process::geteuid().as_raw().to_string();
        let prevue = prevoir_trashes(&fd, racine.path(), &uid);
        std::fs::set_permissions(&trashes, std::fs::Permissions::from_mode(0o1777)).unwrap();

        let prevue = prevue.unwrap();
        assert!(prevue.a_creer);
        assert_eq!(prevue.dossier, trashes.join(&uid));
        assert!(!trashes.join(&uid).exists());
    }
}

//! Où ranger l'index, et pour qui (décision D-22).
//!
//! - En utilisateur normal : `$XDG_DATA_HOME/j-disk-doctor`, ou à défaut
//!   `~/.local/share/j-disk-doctor` (spécification XDG).
//! - En scan privilégié (`sudo`, `doas`, `pkexec`) : chez l'utilisateur
//!   **d'origine**, pas chez root, et les fichiers lui sont rendus.
//!
//! L'index contient la liste de tous les fichiers du disque : son dossier est
//! privé (`0700`, lisible par son seul propriétaire) et le fichier aussi (`0600`).

use std::os::fd::OwnedFd;
use std::os::unix::fs::{DirBuilderExt, lchown};
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags};

use anyhow::{Context, bail};
use nix::unistd::{Gid, Uid, User};

/// Nom du dossier de l'application dans le dossier de données.
const NOM_APPLI: &str = "j-disk-doctor";
/// Nom du fichier d'index.
pub const NOM_INDEX: &str = "index.sqlite";

/// Le propriétaire à qui rendre les fichiers créés en root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proprietaire {
    pub uid: u32,
    pub gid: u32,
}

/// Où écrire l'index, et à qui le donner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub dossier: PathBuf,
    /// `Some` en scan privilégié : les fichiers créés lui seront rendus.
    pub proprietaire: Option<Proprietaire>,
}

impl Destination {
    pub fn fichier_index(&self) -> PathBuf {
        self.dossier.join(NOM_INDEX)
    }
}

/// Le dossier de données selon la spécification XDG.
///
/// `XDG_DATA_HOME` n'est pris en compte que s'il est absolu : la
/// spécification demande d'ignorer une valeur relative.
pub fn dossier_donnees(xdg_data_home: Option<&str>, home: &Path) -> PathBuf {
    match xdg_data_home {
        Some(xdg) if Path::new(xdg).is_absolute() => Path::new(xdg).join(NOM_APPLI),
        _ => home.join(".local/share").join(NOM_APPLI),
    }
}

/// Qui a lancé `sudo`, `doas` ou `pkexec`, d'après les variables
/// d'environnement que ces outils définissent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origine {
    /// `sudo` donne directement les identifiants numériques.
    Identifiants { uid: u32, gid: Option<u32> },
    /// `doas` ne donne que le nom de l'utilisateur.
    Nom(String),
}

/// Lit l'origine dans l'environnement. `env` est une fonction pour pouvoir
/// tester sans toucher au vrai environnement.
pub fn origine(env: impl Fn(&str) -> Option<String>) -> Option<Origine> {
    let nombre = |cle: &str| env(cle).and_then(|v| v.parse::<u32>().ok());

    if let Some(uid) = nombre("SUDO_UID") {
        return Some(Origine::Identifiants {
            uid,
            gid: nombre("SUDO_GID"),
        });
    }
    if let Some(uid) = nombre("PKEXEC_UID") {
        return Some(Origine::Identifiants { uid, gid: None });
    }
    env("DOAS_USER")
        .filter(|nom| !nom.is_empty())
        .map(Origine::Nom)
}

/// La destination de l'index pour un scan en utilisateur normal.
pub fn destination_utilisateur() -> anyhow::Result<Destination> {
    let home = std::env::var_os("HOME").context("variable HOME absente")?;
    let xdg = std::env::var("XDG_DATA_HOME").ok();
    Ok(Destination {
        dossier: dossier_donnees(xdg.as_deref(), Path::new(&home)),
        proprietaire: None,
    })
}

/// La destination de l'index pour un scan privilégié : chez l'utilisateur
/// d'origine. Son `XDG_DATA_HOME` n'est pas connu sous root : on utilise
/// l'emplacement par défaut de son dossier personnel.
pub fn destination_privilegiee() -> anyhow::Result<Destination> {
    let (utilisateur, gid) = compte_d_origine()?;
    Ok(Destination {
        dossier: dossier_donnees(None, &utilisateur.dir),
        proprietaire: Some(Proprietaire {
            uid: utilisateur.uid.as_raw(),
            gid: gid.as_raw(),
        }),
    })
}

/// Le dossier personnel de l'utilisateur qui a lancé `sudo`, `doas` ou
/// `pkexec` (pour lire ses préférences, E1-9).
pub fn dossier_personnel_d_origine() -> anyhow::Result<PathBuf> {
    Ok(compte_d_origine()?.0.dir)
}

/// Le compte de l'utilisateur d'origine, et le groupe à qui rendre les
/// fichiers créés.
fn compte_d_origine() -> anyhow::Result<(User, Gid)> {
    let origine = origine(|cle| std::env::var(cle).ok()).context(
        "utilisateur d'origine introuvable : lancez le scan privilégié avec sudo, doas ou pkexec",
    )?;

    // `User::from_uid` interroge le système (NSS) : fonctionne aussi avec les
    // comptes réseau (LDAP…), pas seulement /etc/passwd.
    let utilisateur = match &origine {
        Origine::Identifiants { uid, .. } => User::from_uid(Uid::from_raw(*uid)),
        Origine::Nom(nom) => User::from_name(nom),
    }
    .context("lecture du compte utilisateur impossible")?
    .context("compte de l'utilisateur d'origine introuvable")?;

    if utilisateur.uid.is_root() {
        bail!("l'utilisateur d'origine est root : rien à rendre, lancez sans sudo");
    }
    let gid = match origine {
        Origine::Identifiants { gid: Some(gid), .. } => Gid::from_raw(gid),
        _ => utilisateur.gid,
    };
    Ok((utilisateur, gid))
}

/// Droits d'un dossier privé : lecture, écriture et accès pour le seul propriétaire.
pub const MODE_DOSSIER: u32 = 0o700;
/// Droits de l'index : lecture et écriture pour le seul propriétaire.
pub const MODE_FICHIER: u32 = 0o600;

/// Crée le dossier (et ses parents manquants), en mode privé `0700`. En scan
/// privilégié, chaque dossier **créé** est rendu au propriétaire ; les
/// dossiers existants ne sont pas touchés.
pub fn creer_dossier(dossier: &Path, proprietaire: Option<Proprietaire>) -> anyhow::Result<()> {
    // Les ancêtres manquants, du plus haut au plus bas.
    let manquants: Vec<&Path> = dossier
        .ancestors()
        .take_while(|p| p.symlink_metadata().is_err())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    for chemin in manquants {
        // `DirBuilder` permet de choisir les droits dès la création.
        std::fs::DirBuilder::new()
            .mode(MODE_DOSSIER)
            .create(chemin)
            .with_context(|| format!("création de {} impossible", chemin.display()))?;
        if let Some(p) = proprietaire {
            // `lchown` et non `chown` : si le chemin était remplacé entre-temps
            // par un lien, on changerait le lien lui-même, jamais sa cible.
            lchown(chemin, Some(p.uid), Some(p.gid)).with_context(|| {
                format!(
                    "impossible de rendre {} à son propriétaire",
                    chemin.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Ouvre le dossier de l'index pour y écrire en sécurité, et renvoie son
/// descripteur (une « poignée » vers le dossier ouvert).
///
/// - Le dossier ne doit pas être un lien symbolique (`O_NOFOLLOW`).
/// - Il doit appartenir à l'utilisateur concerné.
/// - S'il est ouvert aux autres, il est refermé en `0700`.
///
/// Toutes les écritures se font ensuite **par rapport à ce descripteur**
/// (`openat`, `renameat`…) : même si quelqu'un remplace le dossier par un lien
/// après la vérification, on continue d'écrire dans le dossier vérifié.
/// C'est essentiel en scan privilégié, où root écrit chez l'utilisateur.
pub fn ouvrir_dossier_prive(
    dossier: &Path,
    proprietaire: Option<Proprietaire>,
) -> anyhow::Result<OwnedFd> {
    let fd = rustix::fs::open(
        dossier,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .with_context(|| {
        format!(
            "ouverture de {} impossible (ce doit être un vrai dossier, pas un lien)",
            dossier.display()
        )
    })?;

    let infos = rustix::fs::fstat(&fd)?;
    let attendu = proprietaire.map_or_else(|| rustix::process::geteuid().as_raw(), |p| p.uid);
    if infos.st_uid != attendu {
        bail!(
            "{} appartient à l'utilisateur {} au lieu de {attendu} : index non écrit",
            dossier.display(),
            infos.st_uid
        );
    }
    if infos.st_mode & 0o077 != 0 {
        rustix::fs::fchmod(&fd, Mode::from_raw_mode(MODE_DOSSIER))
            .with_context(|| format!("impossible de rendre {} privé", dossier.display()))?;
    }
    Ok(fd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Fabrique un faux environnement à partir de paires (clé, valeur).
    fn env(paires: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let carte: HashMap<String, String> = paires
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |cle| carte.get(cle).cloned()
    }

    #[test]
    fn sans_xdg_l_index_va_dans_local_share() {
        let d = dossier_donnees(None, Path::new("/home/ana"));

        assert_eq!(d, PathBuf::from("/home/ana/.local/share/j-disk-doctor"));
    }

    #[test]
    fn xdg_data_home_absolu_est_respecte() {
        let d = dossier_donnees(Some("/data/ana"), Path::new("/home/ana"));

        assert_eq!(d, PathBuf::from("/data/ana/j-disk-doctor"));
    }

    #[test]
    fn xdg_data_home_relatif_ou_vide_est_ignore() {
        let relatif = dossier_donnees(Some("donnees"), Path::new("/home/ana"));
        let vide = dossier_donnees(Some(""), Path::new("/home/ana"));

        assert_eq!(
            relatif,
            PathBuf::from("/home/ana/.local/share/j-disk-doctor")
        );
        assert_eq!(vide, relatif);
    }

    #[test]
    fn sudo_donne_uid_et_gid() {
        let o = origine(env(&[("SUDO_UID", "1000"), ("SUDO_GID", "1001")]));

        assert_eq!(
            o,
            Some(Origine::Identifiants {
                uid: 1000,
                gid: Some(1001)
            })
        );
    }

    #[test]
    fn pkexec_donne_seulement_l_uid() {
        let o = origine(env(&[("PKEXEC_UID", "1000")]));

        assert_eq!(
            o,
            Some(Origine::Identifiants {
                uid: 1000,
                gid: None
            })
        );
    }

    #[test]
    fn doas_donne_le_nom() {
        let o = origine(env(&[("DOAS_USER", "ana")]));

        assert_eq!(o, Some(Origine::Nom("ana".into())));
    }

    #[test]
    fn sans_aucune_variable_l_origine_est_inconnue() {
        assert_eq!(origine(env(&[])), None);
    }

    #[test]
    fn une_valeur_non_numerique_est_ignoree() {
        assert_eq!(origine(env(&[("SUDO_UID", "abc")])), None);
    }

    use std::os::unix::fs::PermissionsExt;

    fn mode(chemin: &Path) -> u32 {
        std::fs::metadata(chemin).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn creer_dossier_cree_tous_les_parents_manquants_en_prive() {
        let tmp = tempfile::TempDir::new().unwrap();
        let cible = tmp.path().join("a/b/c");

        creer_dossier(&cible, None).unwrap();

        assert!(cible.is_dir());
        assert_eq!(mode(&cible), 0o700);
        assert_eq!(mode(&tmp.path().join("a")), 0o700);
    }

    #[test]
    fn un_dossier_ouvert_aux_autres_est_referme() {
        let tmp = tempfile::TempDir::new().unwrap();
        let dossier = tmp.path().join("donnees");
        std::fs::create_dir(&dossier).unwrap();
        std::fs::set_permissions(&dossier, std::fs::Permissions::from_mode(0o775)).unwrap();

        ouvrir_dossier_prive(&dossier, None).unwrap();

        assert_eq!(mode(&dossier), 0o700);
    }

    #[test]
    fn un_lien_a_la_place_du_dossier_est_refuse() {
        // Préparer : le dossier de l'index est un lien vers un autre dossier
        let tmp = tempfile::TempDir::new().unwrap();
        let ailleurs = tmp.path().join("ailleurs");
        std::fs::create_dir(&ailleurs).unwrap();
        let lien = tmp.path().join("donnees");
        std::os::unix::fs::symlink(&ailleurs, &lien).unwrap();

        // Agir et vérifier
        assert!(ouvrir_dossier_prive(&lien, None).is_err());
    }

    #[test]
    fn un_dossier_d_un_autre_proprietaire_est_refuse() {
        // On attend un autre propriétaire que le vrai : le dossier est refusé.
        let tmp = tempfile::TempDir::new().unwrap();
        let moi = rustix::process::geteuid().as_raw();
        let autre = Proprietaire {
            uid: moi + 1,
            gid: 0,
        };

        assert!(ouvrir_dossier_prive(tmp.path(), Some(autre)).is_err());
    }
}

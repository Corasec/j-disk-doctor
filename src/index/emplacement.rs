//! Où ranger l'index, et pour qui (décision D-22).
//!
//! - En utilisateur normal : `$XDG_DATA_HOME/j-disk-doctor`, ou à défaut
//!   `~/.local/share/j-disk-doctor` (spécification XDG).
//! - En scan privilégié (`sudo`, `doas`, `pkexec`) : chez l'utilisateur
//!   **d'origine**, pas chez root, et les fichiers lui sont rendus.

use std::path::{Path, PathBuf};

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

    Ok(Destination {
        dossier: dossier_donnees(None, &utilisateur.dir),
        proprietaire: Some(Proprietaire {
            uid: utilisateur.uid.as_raw(),
            gid: gid.as_raw(),
        }),
    })
}

/// Crée le dossier (et ses parents manquants). En scan privilégié, chaque
/// dossier **créé** est rendu au propriétaire ; les dossiers existants ne
/// sont pas touchés.
pub fn creer_dossier(dossier: &Path, proprietaire: Option<Proprietaire>) -> anyhow::Result<()> {
    // Les ancêtres manquants, du plus haut au plus bas.
    let manquants: Vec<&Path> = dossier
        .ancestors()
        .take_while(|p| !p.exists())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    for chemin in manquants {
        std::fs::create_dir(chemin)
            .with_context(|| format!("création de {} impossible", chemin.display()))?;
        if let Some(p) = proprietaire {
            rendre(chemin, p)?;
        }
    }
    Ok(())
}

/// Donne un fichier ou un dossier au propriétaire.
pub fn rendre(chemin: &Path, p: Proprietaire) -> anyhow::Result<()> {
    std::os::unix::fs::chown(chemin, Some(p.uid), Some(p.gid)).with_context(|| {
        format!(
            "impossible de rendre {} à son propriétaire",
            chemin.display()
        )
    })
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

    #[test]
    fn creer_dossier_cree_tous_les_parents_manquants() {
        let tmp = tempfile::TempDir::new().unwrap();
        let cible = tmp.path().join("a/b/c");

        creer_dossier(&cible, None).unwrap();

        assert!(cible.is_dir());
    }
}

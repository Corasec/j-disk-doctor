//! Le journal des actions (principe 4 de docs/SCOPE.md : tout est tracé).
//!
//! Chaque élément traité, réussi ou refusé, y laisse une ligne : quand, quoi,
//! combien, où il est parti, ou pourquoi il est resté. Le journal est à part
//! de l'index (`journal.sqlite`) : un nouveau scan remplace l'index, jamais
//! l'historique. Comme l'index, il est privé (`0600`, dossier `0700`).

use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::Context;
use rusqlite::{Connection, params};

pub const NOM_JOURNAL: &str = "journal.sqlite";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS actions (
    id          INTEGER PRIMARY KEY,
    date        INTEGER NOT NULL,   -- secondes depuis 1970
    action      TEXT NOT NULL,      -- « corbeille », « suppression », « restauration »
    chemin      BLOB NOT NULL,      -- octets bruts du chemin
    taille      INTEGER NOT NULL,
    resultat    TEXT NOT NULL,      -- « fait » ou « refuse »
    destination BLOB,               -- où l'élément est parti
    detail      TEXT NOT NULL       -- raison d'un refus
);";

/// Ce qu'est devenue une action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultat {
    /// Faite. `destination` : où est l'élément maintenant (aucune pour une
    /// suppression définitive).
    Fait { destination: Option<PathBuf> },
    /// Pas faite, pour cette raison. Rien n'a bougé.
    Refuse { raison: String },
}

/// Une ligne du journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entree {
    pub date: i64,
    pub action: String,
    pub chemin: PathBuf,
    pub taille: u64,
    pub resultat: Resultat,
}

pub struct Journal {
    connexion: Connection,
}

impl Journal {
    /// Ouvre le journal du dossier de données (déjà créé et privé), en le
    /// créant au besoin en `0600`, sans suivre de lien symbolique.
    pub fn ouvrir(dossier: &Path) -> anyhow::Result<Self> {
        let chemin = dossier.join(NOM_JOURNAL);
        // Créer le fichier nous-mêmes fixe ses droits avant que SQLite l'ouvre.
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&chemin)
            .with_context(|| format!("ouverture du journal {} impossible", chemin.display()))?;
        let connexion = Connection::open(&chemin)?;
        connexion.execute_batch(SCHEMA)?;
        Ok(Self { connexion })
    }

    pub fn noter(&self, entree: &Entree) -> anyhow::Result<()> {
        let (resultat, destination, detail) = match &entree.resultat {
            Resultat::Fait { destination } => (
                "fait",
                destination.as_ref().map(|d| d.as_os_str().as_bytes()),
                "",
            ),
            Resultat::Refuse { raison } => ("refuse", None, raison.as_str()),
        };
        self.connexion.execute(
            "INSERT INTO actions (date, action, chemin, taille, resultat, destination, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entree.date,
                entree.action,
                entree.chemin.as_os_str().as_bytes(),
                i64::try_from(entree.taille).unwrap_or(i64::MAX),
                resultat,
                destination,
                detail,
            ],
        )?;
        Ok(())
    }

    /// Les `nombre` dernières entrées, de la plus récente à la plus ancienne.
    pub fn dernieres(&self, nombre: usize) -> anyhow::Result<Vec<Entree>> {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let chemin = |octets: Vec<u8>| PathBuf::from(OsString::from_vec(octets));
        let mut requete = self.connexion.prepare(
            "SELECT date, action, chemin, taille, resultat, destination, detail
             FROM actions ORDER BY id DESC LIMIT ?1",
        )?;
        let lignes = requete.query_map([i64::try_from(nombre).unwrap_or(i64::MAX)], |r| {
            let resultat: String = r.get(4)?;
            let destination: Option<Vec<u8>> = r.get(5)?;
            Ok(Entree {
                date: r.get(0)?,
                action: r.get(1)?,
                chemin: chemin(r.get(2)?),
                taille: u64::try_from(r.get::<_, i64>(3)?).unwrap_or(0),
                resultat: if resultat == "fait" {
                    Resultat::Fait {
                        destination: destination.map(chemin),
                    }
                } else {
                    Resultat::Refuse { raison: r.get(6)? }
                },
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn noter_puis_relire() {
        let tmp = TempDir::new().unwrap();
        let journal = Journal::ouvrir(tmp.path()).unwrap();
        let fait = Entree {
            date: 100,
            action: "corbeille".into(),
            chemin: "/h/.cache/pip".into(),
            taille: 42,
            resultat: Resultat::Fait {
                destination: Some("/h/.local/share/Trash/files/pip".into()),
            },
        };
        let refuse = Entree {
            date: 101,
            chemin: "/h/projet".into(),
            resultat: Resultat::Refuse {
                raison: "fichiers ouverts".into(),
            },
            ..fait.clone()
        };

        let supprime = Entree {
            date: 102,
            action: "suppression".into(),
            resultat: Resultat::Fait { destination: None },
            ..fait.clone()
        };

        journal.noter(&fait).unwrap();
        journal.noter(&refuse).unwrap();
        journal.noter(&supprime).unwrap();

        assert_eq!(journal.dernieres(10).unwrap(), vec![supprime, refuse, fait]);
    }

    #[test]
    fn le_journal_est_prive_et_conserve_entre_deux_ouvertures() {
        let tmp = TempDir::new().unwrap();
        let entree = Entree {
            date: 1,
            action: "corbeille".into(),
            chemin: "/x".into(),
            taille: 1,
            resultat: Resultat::Refuse { raison: "r".into() },
        };
        Journal::ouvrir(tmp.path()).unwrap().noter(&entree).unwrap();

        let journal = Journal::ouvrir(tmp.path()).unwrap();

        assert_eq!(journal.dernieres(10).unwrap().len(), 1);
        let mode = std::fs::metadata(tmp.path().join(NOM_JOURNAL))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn un_journal_remplace_par_un_lien_est_refuse() {
        let tmp = TempDir::new().unwrap();
        let ailleurs = tmp.path().join("ailleurs");
        std::fs::write(&ailleurs, "").unwrap();
        std::os::unix::fs::symlink(&ailleurs, tmp.path().join(NOM_JOURNAL)).unwrap();

        assert!(Journal::ouvrir(tmp.path()).is_err());
    }
}

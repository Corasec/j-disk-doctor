//! Mémoire des empreintes d'images (E7-5) : `empreintes.sqlite`, dans le
//! dossier de données privé, à côté de l'index et du journal.
//!
//! Décoder une photo coûte 50 à 100 ms ; la mémoire évite de le refaire à
//! chaque recherche. Une empreinte est rattachée à un fichier par son
//! **identité** (système de fichiers, inode), sa taille et sa date de
//! modification : **aucun chemin n'est enregistré**. Un fichier modifié,
//! remplacé ou recopié change de clé et sera décodé à nouveau.
//!
//! Les échecs (image illisible, trop grande, trop uniforme) sont gardés
//! aussi : on ne retente pas à chaque fois un fichier abîmé.

use std::collections::HashSet;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::Context;
use rusqlite::{Connection, OptionalExtension, params};

use super::images::{Analyse, Ecart, Empreinte};

pub const NOM: &str = "empreintes.sqlite";

/// Version du calcul : si elle change, les anciennes empreintes sont
/// ignorées puis remplacées.
const VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS empreintes (
    peripherique INTEGER NOT NULL,
    inode        INTEGER NOT NULL,
    taille       INTEGER NOT NULL,
    modifie      INTEGER NOT NULL,
    version      INTEGER NOT NULL,
    etat         TEXT    NOT NULL,
    largeur      INTEGER NOT NULL,
    hauteur      INTEGER NOT NULL,
    courte       INTEGER NOT NULL,
    fine         BLOB    NOT NULL,
    PRIMARY KEY (peripherique, inode)
);";

/// Ce qui désigne un fichier dans la mémoire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cle {
    pub peripherique: u64,
    pub inode: u64,
    pub taille: u64,
    pub modifie: i64,
}

pub struct Empreintes {
    connexion: Connection,
}

impl Empreintes {
    /// Ouvre (ou crée, en `0600`) la mémoire dans `dossier`.
    pub fn ouvrir(dossier: &Path) -> anyhow::Result<Self> {
        let chemin = dossier.join(NOM);
        // Créer le fichier nous-mêmes fixe ses droits avant que SQLite l'ouvre.
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&chemin)
            .with_context(|| format!("ouverture de {} impossible", chemin.display()))?;
        Self::avec(Connection::open(&chemin)?)
    }

    /// Une mémoire qui ne dure que le temps du programme (sans dossier de
    /// données, et pour les tests).
    pub fn en_memoire() -> anyhow::Result<Self> {
        Self::avec(Connection::open_in_memory()?)
    }

    fn avec(connexion: Connection) -> anyhow::Result<Self> {
        connexion.execute_batch(SCHEMA)?;
        Ok(Self { connexion })
    }

    /// L'analyse déjà faite pour ce fichier, s'il n'a pas changé depuis.
    pub fn lire(&self, cle: Cle) -> anyhow::Result<Option<Analyse>> {
        let mut stmt = self.connexion.prepare_cached(
            "SELECT taille, modifie, version, etat, largeur, hauteur, courte, fine
             FROM empreintes WHERE peripherique = ?1 AND inode = ?2",
        )?;
        let ligne = stmt
            .query_row(params![cle.peripherique as i64, cle.inode as i64], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, Vec<u8>>(7)?,
                ))
            })
            .optional()?;
        let Some((taille, modifie, version, etat, largeur, hauteur, courte, fine)) = ligne else {
            return Ok(None);
        };
        if (taille as u64, modifie, version) != (cle.taille, cle.modifie, VERSION) {
            return Ok(None);
        }
        Ok(match etat.as_str() {
            "ok" => {
                let Ok(octets) = <[u8; 32]>::try_from(fine.as_slice()) else {
                    return Ok(None);
                };
                Some(Ok(Empreinte {
                    largeur: largeur as u32,
                    hauteur: hauteur as u32,
                    courte: courte as u64,
                    fine: depuis_octets(&octets),
                }))
            }
            "illisible" => Some(Err(Ecart::Illisible)),
            "trop_grande" => Some(Err(Ecart::TropGrande)),
            "uniforme" => Some(Err(Ecart::Uniforme)),
            _ => None,
        })
    }

    /// Enregistre des analyses, en une seule transaction.
    pub fn noter(&mut self, analyses: &[(Cle, Analyse)]) -> anyhow::Result<()> {
        let transaction = self.connexion.transaction()?;
        {
            let mut stmt = transaction.prepare_cached(
                "INSERT OR REPLACE INTO empreintes
                 (peripherique, inode, taille, modifie, version, etat, largeur, hauteur, courte, fine)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for (cle, analyse) in analyses {
                let (etat, e) = match analyse {
                    // Passager : le fichier sera revu au prochain scan.
                    Err(Ecart::Change) => continue,
                    Ok(e) => ("ok", *e),
                    Err(Ecart::Illisible) => ("illisible", Empreinte::default()),
                    Err(Ecart::TropGrande) => ("trop_grande", Empreinte::default()),
                    Err(Ecart::Uniforme) => ("uniforme", Empreinte::default()),
                };
                stmt.execute(params![
                    cle.peripherique as i64,
                    cle.inode as i64,
                    cle.taille as i64,
                    cle.modifie,
                    VERSION,
                    etat,
                    e.largeur,
                    e.hauteur,
                    e.courte as i64,
                    en_octets(&e.fine).to_vec(),
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Oublie les fichiers qui ne sont plus parmi `presents` (supprimés,
    /// déplacés hors des données examinées). Renvoie combien sont oubliés.
    pub fn oublier_sauf(&mut self, presents: &HashSet<Cle>) -> anyhow::Result<usize> {
        let identites: HashSet<(u64, u64)> =
            presents.iter().map(|c| (c.peripherique, c.inode)).collect();
        let connues: Vec<(i64, i64)> = {
            let mut stmt = self
                .connexion
                .prepare("SELECT peripherique, inode FROM empreintes")?;
            let lignes = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            lignes.collect::<Result<_, _>>()?
        };
        let transaction = self.connexion.transaction()?;
        let mut oubliees = 0;
        {
            let mut stmt = transaction
                .prepare_cached("DELETE FROM empreintes WHERE peripherique = ?1 AND inode = ?2")?;
            for (p, i) in connues {
                if !identites.contains(&(p as u64, i as u64)) {
                    oubliees += stmt.execute(params![p, i])?;
                }
            }
        }
        transaction.commit()?;
        Ok(oubliees)
    }

    /// Nombre d'empreintes gardées.
    pub fn nombre(&self) -> anyhow::Result<u64> {
        let n: i64 = self
            .connexion
            .query_row("SELECT COUNT(*) FROM empreintes", [], |r| r.get(0))?;
        Ok(n as u64)
    }
}

fn en_octets(fine: &[u64; 4]) -> [u8; 32] {
    let mut octets = [0; 32];
    for (morceau, mot) in octets.as_chunks_mut::<8>().0.iter_mut().zip(fine) {
        morceau.copy_from_slice(&mot.to_le_bytes());
    }
    octets
}

fn depuis_octets(octets: &[u8; 32]) -> [u64; 4] {
    let mut fine = [0; 4];
    for (mot, morceau) in fine.iter_mut().zip(octets.as_chunks::<8>().0) {
        *mot = u64::from_le_bytes(*morceau);
    }
    fine
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cle(inode: u64) -> Cle {
        Cle {
            peripherique: 7,
            inode,
            taille: 2_000_000,
            modifie: 1_700_000_000,
        }
    }

    fn empreinte() -> Empreinte {
        Empreinte {
            largeur: 4032,
            hauteur: 3024,
            courte: 0xDEAD_BEEF_0123_4567,
            fine: [1, u64::MAX, 3, 1 << 63],
        }
    }

    #[test]
    fn une_empreinte_notee_se_relit_telle_quelle() {
        let mut memoire = Empreintes::en_memoire().unwrap();
        memoire
            .noter(&[(cle(1), Ok(empreinte())), (cle(2), Err(Ecart::Uniforme))])
            .unwrap();

        assert_eq!(memoire.lire(cle(1)).unwrap(), Some(Ok(empreinte())));
        assert_eq!(memoire.lire(cle(2)).unwrap(), Some(Err(Ecart::Uniforme)));
        assert_eq!(memoire.lire(cle(3)).unwrap(), None);
    }

    #[test]
    fn un_fichier_modifie_depuis_n_est_pas_reconnu() {
        let mut memoire = Empreintes::en_memoire().unwrap();
        memoire.noter(&[(cle(1), Ok(empreinte()))]).unwrap();

        let modifie = Cle {
            modifie: 1_800_000_000,
            ..cle(1)
        };
        let autre_taille = Cle {
            taille: 1,
            ..cle(1)
        };

        assert_eq!(memoire.lire(modifie).unwrap(), None);
        assert_eq!(memoire.lire(autre_taille).unwrap(), None);
    }

    #[test]
    fn les_fichiers_absents_sont_oublies() {
        let mut memoire = Empreintes::en_memoire().unwrap();
        memoire
            .noter(&[(cle(1), Ok(empreinte())), (cle(2), Ok(empreinte()))])
            .unwrap();

        let oubliees = memoire.oublier_sauf(&HashSet::from([cle(2)])).unwrap();

        assert_eq!(oubliees, 1);
        assert_eq!(memoire.nombre().unwrap(), 1);
        assert!(memoire.lire(cle(1)).unwrap().is_none());
    }

    #[test]
    fn le_fichier_est_cree_prive() {
        use std::os::unix::fs::PermissionsExt;
        let dossier = tempfile::tempdir().unwrap();
        Empreintes::ouvrir(dossier.path()).unwrap();
        let mode = std::fs::metadata(dossier.path().join(NOM))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

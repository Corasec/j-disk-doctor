//! L'historique des scans (E1-8, D-48) : une mesure par scan complet, pour
//! suivre l'évolution de l'espace occupé et dire ce qui a grossi.
//!
//! Il vit à part (`historique.sqlite`, à côté de l'index et du journal) : un
//! nouveau scan remplace l'index, jamais l'historique. Il est **rempli à
//! partir de l'index** : après un scan en utilisateur, et à l'ouverture de
//! l'interface (ce qui couvre les scans faits avec `sudo` : root n'écrit
//! jamais ici). Un scan déjà noté (même date) ne l'est pas deux fois.
//!
//! Par scan : l'espace occupé, la capacité et le total indexé de chaque
//! partition, et les plus gros dossiers (`DOSSIERS_GARDES`, jusqu'à
//! `PROFONDEUR` niveaux). Quelques kilo-octets par scan.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::Context;
use rusqlite::{Connection, params};

use crate::index::Index;

pub const NOM_HISTORIQUE: &str = "historique.sqlite";

/// Combien de dossiers garder par scan, et jusqu'à quelle profondeur.
pub const DOSSIERS_GARDES: usize = 300;
pub const PROFONDEUR: usize = 4;

/// En dessous de cet écart, un dossier n'a « ni grossi ni diminué ».
pub const ECART_MINIMUM: u64 = 10 * 1024 * 1024;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS scans (
    id         INTEGER PRIMARY KEY,
    date       INTEGER NOT NULL UNIQUE,   -- date_scan de l'index
    privilegie INTEGER NOT NULL,
    duree_ms   INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS partitions (
    scan_id  INTEGER NOT NULL REFERENCES scans(id),
    point    BLOB NOT NULL,
    type_fs  TEXT NOT NULL,
    occupe   INTEGER NOT NULL,
    capacite INTEGER NOT NULL,
    indexe   INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS dossiers (
    scan_id INTEGER NOT NULL REFERENCES scans(id),
    chemin  BLOB NOT NULL,
    taille  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS dossiers_scan ON dossiers(scan_id);
";

/// Un scan passé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanPasse {
    pub id: i64,
    pub date: i64,
    /// Fait avec `sudo` : il voit plus que les scans en utilisateur, les
    /// deux ne se comparent pas directement.
    pub privilegie: bool,
    pub partitions: Vec<Partition>,
}

/// Une partition, telle que mesurée par un scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    pub point: PathBuf,
    pub type_fs: String,
    /// Espace occupé selon le système (`df`), 0 si inconnu.
    pub occupe: u64,
    pub capacite: u64,
    /// Ce que le scan a compté.
    pub indexe: u64,
}

impl ScanPasse {
    pub fn partition(&self, point: &Path) -> Option<&Partition> {
        self.partitions.iter().find(|p| p.point == point)
    }
}

impl Partition {
    /// L'espace occupé à suivre : celui du système s'il est connu, sinon
    /// ce que le scan a compté.
    pub fn valeur(&self) -> u64 {
        if self.occupe > 0 {
            self.occupe
        } else {
            self.indexe
        }
    }
}

/// L'écart d'un dossier entre deux scans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ecart {
    pub chemin: PathBuf,
    /// `None` : absent du relevé de ce scan (trop petit, ou pas encore créé).
    pub avant: Option<u64>,
    pub apres: Option<u64>,
}

impl Ecart {
    pub fn difference(&self) -> i128 {
        i128::from(self.apres.unwrap_or(0)) - i128::from(self.avant.unwrap_or(0))
    }
}

/// Ce qui a changé entre deux scans, du plus grand écart au plus petit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Comparaison {
    pub grossi: Vec<Ecart>,
    pub diminue: Vec<Ecart>,
}

pub struct Historique {
    connexion: Connection,
}

impl Historique {
    /// Ouvre l'historique du dossier de données (déjà créé et privé), en le
    /// créant au besoin en `0600`, sans suivre de lien symbolique.
    pub fn ouvrir(dossier: &Path) -> anyhow::Result<Self> {
        let chemin = dossier.join(NOM_HISTORIQUE);
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&chemin)
            .with_context(|| {
                crate::textes::t().ouverture_historique_impossible(&chemin.display().to_string())
            })?;
        let connexion = Connection::open(&chemin)?;
        connexion.execute_batch(SCHEMA)?;
        Ok(Self { connexion })
    }

    /// Note le scan de cet index, s'il ne l'est pas déjà. Renvoie `true` si
    /// une mesure a été ajoutée.
    pub fn importer(&mut self, index: &Index) -> anyhow::Result<bool> {
        let date: i64 = index
            .meta("date_scan")?
            .and_then(|v| v.parse().ok())
            .context(crate::textes::t().index_sans_date())?;
        let deja: bool = self
            .connexion
            .prepare_cached("SELECT 1 FROM scans WHERE date = ?1")?
            .exists(params![date])?;
        if deja {
            return Ok(false);
        }
        let nombre = |cle: &str| -> anyhow::Result<i64> {
            Ok(index.meta(cle)?.and_then(|v| v.parse().ok()).unwrap_or(0))
        };
        let racines = index.racines()?;
        let dossiers = index.gros_dossiers(PROFONDEUR, DOSSIERS_GARDES)?;

        // Tout ou rien : une mesure à moitié écrite fausserait le graphique.
        let tx = self.connexion.transaction()?;
        tx.execute(
            "INSERT INTO scans (date, privilegie, duree_ms) VALUES (?1, ?2, ?3)",
            params![date, nombre("privilegie")? == 1, nombre("duree_ms")?],
        )?;
        let scan_id = tx.last_insert_rowid();
        for r in &racines {
            tx.execute(
                "INSERT INTO partitions (scan_id, point, type_fs, occupe, capacite, indexe)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    scan_id,
                    r.chemin.as_os_str().as_bytes(),
                    r.type_fs,
                    entier(r.occupe),
                    entier(r.capacite),
                    entier(r.dossier.totaux.taille_disque),
                ],
            )?;
        }
        {
            let mut stmt =
                tx.prepare("INSERT INTO dossiers (scan_id, chemin, taille) VALUES (?1, ?2, ?3)")?;
            for (chemin, taille) in &dossiers {
                stmt.execute(params![
                    scan_id,
                    chemin.as_os_str().as_bytes(),
                    entier(*taille)
                ])?;
            }
        }
        tx.commit()?;
        Ok(true)
    }

    /// Tous les scans, du plus récent au plus ancien.
    pub fn scans(&self) -> anyhow::Result<Vec<ScanPasse>> {
        let mut scans: Vec<ScanPasse> = self
            .connexion
            .prepare("SELECT id, date, privilegie FROM scans ORDER BY date DESC")?
            .query_map([], |r| {
                Ok(ScanPasse {
                    id: r.get(0)?,
                    date: r.get(1)?,
                    privilegie: r.get(2)?,
                    partitions: Vec::new(),
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut stmt = self.connexion.prepare(
            "SELECT scan_id, point, type_fs, occupe, capacite, indexe FROM partitions ORDER BY rowid",
        )?;
        let partitions = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Partition {
                    point: chemin(r.get(1)?),
                    type_fs: r.get(2)?,
                    occupe: positif(r.get(3)?),
                    capacite: positif(r.get(4)?),
                    indexe: positif(r.get(5)?),
                },
            ))
        })?;
        let rang: HashMap<i64, usize> = scans.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
        for ligne in partitions {
            let (scan_id, partition) = ligne?;
            if let Some(&i) = rang.get(&scan_id) {
                scans[i].partitions.push(partition);
            }
        }
        Ok(scans)
    }

    /// Les dossiers relevés lors d'un scan.
    fn dossiers(&self, scan_id: i64) -> anyhow::Result<HashMap<PathBuf, u64>> {
        let mut stmt = self
            .connexion
            .prepare_cached("SELECT chemin, taille FROM dossiers WHERE scan_id = ?1")?;
        let lignes = stmt.query_map(params![scan_id], |r| {
            Ok((chemin(r.get(0)?), positif(r.get(1)?)))
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Ce qui a grossi et diminué entre deux scans (au plus `nombre` de
    /// chaque).
    pub fn comparer(&self, ancien: i64, recent: i64, nombre: usize) -> anyhow::Result<Comparaison> {
        Ok(comparer(
            &self.dossiers(ancien)?,
            &self.dossiers(recent)?,
            nombre,
        ))
    }
}

/// Compare deux relevés de dossiers.
///
/// Un dossier dont l'écart est expliqué à 80 % au moins par un de ses
/// sous-dossiers n'est pas répété : `~/VMs/debian +8 Go` suffit, sans
/// `~/VMs +8 Go` au-dessus. Un écart sous `ECART_MINIMUM` est ignoré.
pub fn comparer(
    avant: &HashMap<PathBuf, u64>,
    apres: &HashMap<PathBuf, u64>,
    nombre: usize,
) -> Comparaison {
    let mut chemins: Vec<&PathBuf> = avant.keys().chain(apres.keys()).collect();
    chemins.sort();
    chemins.dedup();
    let ecarts: Vec<Ecart> = chemins
        .into_iter()
        .map(|c| Ecart {
            chemin: c.clone(),
            avant: avant.get(c).copied(),
            apres: apres.get(c).copied(),
        })
        .filter(|e| e.difference().unsigned_abs() >= u128::from(ECART_MINIMUM))
        .collect();
    let explique = |e: &Ecart| {
        let d = e.difference();
        ecarts.iter().any(|f| {
            f.chemin != e.chemin
                && f.chemin.starts_with(&e.chemin)
                && f.difference().signum() == d.signum()
                && f.difference().abs() * 10 >= d.abs() * 8
        })
    };
    let mut gardes: Vec<Ecart> = ecarts.iter().filter(|e| !explique(e)).cloned().collect();
    gardes.sort_by_key(|e| std::cmp::Reverse(e.difference().abs()));
    let (mut grossi, mut diminue): (Vec<Ecart>, Vec<Ecart>) =
        gardes.into_iter().partition(|e| e.difference() > 0);
    grossi.truncate(nombre);
    diminue.truncate(nombre);
    Comparaison { grossi, diminue }
}

fn chemin(octets: Vec<u8>) -> PathBuf {
    PathBuf::from(OsString::from_vec(octets))
}

fn positif(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

fn entier(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GO: u64 = 1024 * 1024 * 1024;

    fn releve(lignes: &[(&str, u64)]) -> HashMap<PathBuf, u64> {
        lignes.iter().map(|(c, t)| (PathBuf::from(c), *t)).collect()
    }

    #[test]
    fn un_sous_dossier_qui_explique_l_ecart_remplace_son_parent() {
        let avant = releve(&[
            ("/h/VMs", GO),
            ("/h/VMs/debian", GO),
            ("/h/Musique", 3 * GO),
        ]);
        let apres = releve(&[
            ("/h/VMs", 9 * GO),
            ("/h/VMs/debian", 9 * GO),
            ("/h/Musique", GO),
        ]);

        let c = comparer(&avant, &apres, 5);

        let noms = |v: &[Ecart]| v.iter().map(|e| e.chemin.clone()).collect::<Vec<_>>();
        assert_eq!(noms(&c.grossi), vec![PathBuf::from("/h/VMs/debian")]);
        assert_eq!(noms(&c.diminue), vec![PathBuf::from("/h/Musique")]);
        assert_eq!(c.grossi[0].difference(), i128::from(8 * GO));
    }

    #[test]
    fn un_ecart_reparti_garde_le_parent_et_les_petits_ecarts_sont_ignores() {
        // +2 Go dans .cache, réparti sur deux sous-dossiers de 1 Go : le
        // parent reste ; 1 Mo de plus dans Documents ne compte pas.
        let avant = releve(&[
            ("/h/.cache", GO),
            ("/h/.cache/a", 0),
            ("/h/.cache/b", 0),
            ("/h/Documents", GO),
        ]);
        let apres = releve(&[
            ("/h/.cache", 3 * GO),
            ("/h/.cache/a", GO),
            ("/h/.cache/b", GO),
            ("/h/Documents", GO + 1024 * 1024),
        ]);

        let c = comparer(&avant, &apres, 5);

        assert_eq!(c.grossi[0].chemin, PathBuf::from("/h/.cache"));
        assert_eq!(c.grossi.len(), 3);
        assert!(c.diminue.is_empty());
    }

    #[test]
    fn un_dossier_nouveau_ou_disparu_compte_pour_toute_sa_taille() {
        let avant = releve(&[("/h/ancien", 2 * GO)]);
        let apres = releve(&[("/h/nouveau", GO)]);

        let c = comparer(&avant, &apres, 5);

        assert_eq!(c.grossi[0].avant, None);
        assert_eq!(c.diminue[0].apres, None);
        assert_eq!(c.diminue[0].difference(), -i128::from(2 * GO));
    }

    #[test]
    fn le_nombre_d_ecarts_est_borne() {
        let avant = releve(&[]);
        let lignes: Vec<(String, u64)> = (0..10).map(|i| (format!("/h/d{i}"), GO + i)).collect();
        let apres: HashMap<PathBuf, u64> =
            lignes.iter().map(|(c, t)| (PathBuf::from(c), *t)).collect();

        let c = comparer(&avant, &apres, 3);

        assert_eq!(c.grossi.len(), 3);
        assert_eq!(
            c.grossi[0].chemin,
            PathBuf::from("/h/d9"),
            "le plus gros d'abord"
        );
    }
}

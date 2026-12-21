//! Consultation de l'index, en lecture seule.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};

use super::VERSION_SCHEMA;
use crate::scan::arbre::{Fichier, Totaux};

/// Un index ouvert.
pub struct Index {
    connexion: Connection,
}

/// Un dossier tel qu'enregistré dans l'index (sans ses sous-dossiers, qu'on
/// lit à la demande avec `Index::sous_dossiers`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneDossier {
    pub id: i64,
    pub nom: OsString,
    pub totaux: Totaux,
    pub petits_fichiers: Totaux,
    pub plus_recent: i64,
    pub illisible: bool,
    /// Identité du dossier sur le disque (numéro du système de fichiers, inode).
    pub peripherique: u64,
    pub inode: u64,
    /// Date de naissance en nanosecondes, si connue (E4-17).
    pub naissance: Option<i64>,
    /// Fichiers repères présents dans le dossier (`dev::reperes`).
    pub reperes: crate::dev::reperes::Reperes,
    /// Exclu des scans (E1-9) : son contenu n'a pas été lu.
    pub exclu: bool,
    /// Instantané non monté (btrfs, ZFS, AUDIT P-3) : non parcouru non
    /// plus ; `exclu` est vrai aussi.
    pub instantane: bool,
}

/// Un dossier candidat aux dossiers identiques (voir
/// [`Index::dossiers_de_meme_signature`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureDossier {
    pub id: i64,
    pub fichiers: u64,
    pub sous_dossiers: u64,
    pub taille_apparente: u64,
    pub taille_disque: u64,
    pub plus_recent: i64,
    pub peripherique: u64,
    pub inode: u64,
    pub naissance: Option<i64>,
}

/// Une partition (ou un dossier) scannée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Racine {
    pub chemin: PathBuf,
    pub type_fs: String,
    pub source: String,
    /// Espace occupé et capacité du système de fichiers à la fin du scan.
    pub occupe: u64,
    pub capacite: u64,
    pub dossier: LigneDossier,
}

/// Vue d'ensemble du dernier scan, pour l'en-tête et l'accueil de l'interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resume {
    /// Date du scan, en secondes depuis le 1er janvier 1970.
    pub date_scan: i64,
    pub duree_ms: u64,
    pub privilegie: bool,
    /// Totaux de toutes les partitions scannées.
    pub total: Totaux,
    /// Chemin et type de système de fichiers de chaque partition.
    pub racines: Vec<(PathBuf, String)>,
    pub illisibles: u64,
}

/// Nombre de colonnes de `COLONNES_DOSSIER` : une requête qui lit une
/// colonne de plus après elles la trouve à cette position.
const NB_COLONNES_DOSSIER: usize = 16;

const COLONNES_DOSSIER: &str = "id, nom, fichiers, sous_dossiers, taille_apparente, taille_disque,
     petits_fichiers, petits_taille_apparente, petits_taille_disque, plus_recent, illisible,
     peripherique, inode, reperes, exclu, naissance";

impl Index {
    /// Ouvre un index existant, en lecture seule.
    pub fn ouvrir(chemin: &Path) -> anyhow::Result<Self> {
        if !chemin.exists() {
            bail!("{}", crate::textes::t().aucun_index());
        }
        let connexion = Connection::open_with_flags(
            chemin,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| crate::textes::t().ouverture_impossible(chemin))?;
        let index = Self { connexion };

        let version: Option<i64> = index.meta("version_schema")?.and_then(|v| v.parse().ok());
        if version != Some(VERSION_SCHEMA) {
            bail!("{}", crate::textes::t().index_autre_version());
        }
        Ok(index)
    }

    /// Une métadonnée du scan (`date_scan`, `duree_ms`, `privilegie`…).
    pub fn meta(&self, cle: &str) -> anyhow::Result<Option<String>> {
        // `.optional()` : « aucune ligne » devient `None` au lieu d'une erreur.
        // Une table `meta` absente (fichier qui n'est pas un index) donne `None` aussi.
        let resultat = self
            .connexion
            .query_row(
                "SELECT valeur FROM meta WHERE cle = ?1",
                params![cle],
                |r| r.get(0),
            )
            .optional();
        match resultat {
            Ok(valeur) => Ok(valeur),
            Err(rusqlite::Error::SqliteFailure(_, Some(msg))) if msg.contains("no such table") => {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Vue d'ensemble du scan enregistré.
    pub fn resume(&self) -> anyhow::Result<Resume> {
        let nombre = |cle: &str| -> anyhow::Result<i64> {
            Ok(self.meta(cle)?.and_then(|v| v.parse().ok()).unwrap_or(0))
        };
        let racines = self.racines()?;
        let mut total = Totaux::default();
        for r in &racines {
            total += r.dossier.totaux;
        }
        let illisibles: i64 =
            self.connexion
                .query_row("SELECT COUNT(*) FROM illisibles", [], |r| r.get(0))?;

        Ok(Resume {
            date_scan: nombre("date_scan")?,
            duree_ms: positif(nombre("duree_ms")?),
            privilegie: nombre("privilegie")? == 1,
            total,
            racines: racines.into_iter().map(|r| (r.chemin, r.type_fs)).collect(),
            illisibles: positif(illisibles),
        })
    }

    /// Les partitions scannées, dans l'ordre du scan.
    pub fn racines(&self) -> anyhow::Result<Vec<Racine>> {
        let mut stmt = self.connexion.prepare(&format!(
            "SELECT r.chemin, r.type_fs, r.source, r.occupe, r.capacite, {}
             FROM racines r JOIN dossiers d ON d.id = r.dossier_id
             ORDER BY r.rowid",
            prefixer("d", COLONNES_DOSSIER)
        ))?;
        let lignes = stmt.query_map([], |r| {
            Ok(Racine {
                chemin: PathBuf::from(octets_vers_os(r.get(0)?)),
                type_fs: r.get(1)?,
                source: r.get(2)?,
                occupe: positif(r.get(3)?),
                capacite: positif(r.get(4)?),
                dossier: ligne_dossier(r, 5)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les sous-dossiers directs d'un dossier, du plus lourd au plus léger.
    pub fn sous_dossiers(&self, id: i64) -> anyhow::Result<Vec<LigneDossier>> {
        // `prepare_cached` garde la requête compilée dans la connexion : elle
        // est appelée une fois par dossier visité.
        let mut stmt = self.connexion.prepare_cached(&format!(
            "SELECT {COLONNES_DOSSIER} FROM dossiers WHERE parent_id = ?1 ORDER BY taille_disque DESC"
        ))?;
        let lignes = stmt.query_map(params![id], |r| ligne_dossier(r, 0))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Tous les dossiers sous `id` (pas lui-même), à toute profondeur, avec
    /// l'id de leur parent, en une seule requête : `WITH RECURSIVE` part du
    /// dossier et ajoute à chaque tour les enfants des dossiers trouvés.
    /// L'ordre des lignes n'est pas garanti.
    pub fn descendants(&self, id: i64) -> anyhow::Result<Vec<(i64, LigneDossier)>> {
        let colonnes = COLONNES_DOSSIER
            .split(',')
            .map(|c| format!("d.{}", c.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        let mut stmt = self.connexion.prepare(&format!(
            "WITH RECURSIVE sous(id) AS (
                 SELECT id FROM dossiers WHERE parent_id = ?1
                 UNION ALL
                 SELECT d.id FROM dossiers d JOIN sous ON d.parent_id = sous.id
             )
             SELECT d.parent_id, {colonnes} FROM dossiers d JOIN sous ON d.id = sous.id"
        ))?;
        let lignes = stmt.query_map(params![id], |r| Ok((r.get(0)?, ligne_dossier(r, 1)?)))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les gros fichiers situés directement dans un dossier, du plus lourd au plus léger.
    pub fn gros_fichiers(&self, id: i64) -> anyhow::Result<Vec<Fichier>> {
        let mut stmt = self.connexion.prepare(
            "SELECT nom, taille_apparente, taille_disque, modifie, accede, proprietaire, inode, liens,
                    peripherique, naissance
             FROM fichiers WHERE dossier_id = ?1 ORDER BY taille_disque DESC",
        )?;
        let lignes = stmt.query_map(params![id], |r| fichier(r, 0))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les plus gros fichiers de tout l'index, avec l'identifiant de leur dossier.
    pub fn plus_gros_fichiers(&self, limite: usize) -> anyhow::Result<Vec<(i64, Fichier)>> {
        let mut stmt = self.connexion.prepare(
            "SELECT dossier_id, nom, taille_apparente, taille_disque, modifie, accede, proprietaire,
                    inode, liens, peripherique, naissance
             FROM fichiers ORDER BY taille_disque DESC LIMIT ?1",
        )?;
        let limite = i64::try_from(limite).unwrap_or(i64::MAX);
        let lignes = stmt.query_map(params![limite], |r| Ok((r.get(0)?, fichier(r, 1)?)))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Tous les fichiers de l'index (au moins 1 Mo, D-21), avec
    /// l'identifiant de leur dossier : les candidats aux images similaires.
    pub fn tous_les_fichiers(&self) -> anyhow::Result<Vec<(i64, Fichier)>> {
        let mut stmt = self.connexion.prepare(
            "SELECT dossier_id, nom, taille_apparente, taille_disque, modifie, accede, proprietaire,
                    inode, liens, peripherique, naissance
             FROM fichiers",
        )?;
        let lignes = stmt.query_map([], |r| Ok((r.get(0)?, fichier(r, 1)?)))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les fichiers qui ont au moins un autre fichier de **même taille
    /// exacte** dans l'index (seuls candidats possibles à être des doublons),
    /// avec l'identifiant de leur dossier. Les fichiers vides sont exclus.
    ///
    /// La sous-requête (`IN (SELECT …)`) liste les tailles présentes au moins
    /// deux fois ; SQLite fait ce tri bien plus vite que nous.
    pub fn fichiers_de_meme_taille(&self) -> anyhow::Result<Vec<(i64, Fichier)>> {
        let mut stmt = self.connexion.prepare(
            "SELECT dossier_id, nom, taille_apparente, taille_disque, modifie, accede, proprietaire,
                    inode, liens, peripherique, naissance
             FROM fichiers
             WHERE taille_apparente > 0 AND taille_apparente IN (
                 SELECT taille_apparente FROM fichiers GROUP BY taille_apparente HAVING COUNT(*) > 1
             )
             ORDER BY taille_apparente DESC",
        )?;
        let lignes = stmt.query_map([], |r| Ok((r.get(0)?, fichier(r, 1)?)))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les dossiers d'au moins `taille_min` octets dont la **signature**
    /// (nombre de fichiers, de sous-dossiers, taille cumulés) est partagée
    /// par un autre dossier : les candidats aux dossiers identiques (E7-4).
    /// Du plus gros au plus petit, ceux de même signature à la suite.
    pub fn dossiers_de_meme_signature(
        &self,
        taille_min: u64,
    ) -> anyhow::Result<Vec<SignatureDossier>> {
        let mut stmt = self.connexion.prepare(
            "SELECT d.id, d.fichiers, d.sous_dossiers, d.taille_apparente, d.taille_disque,
                    d.plus_recent, d.peripherique, d.inode, d.naissance
             FROM dossiers d
             JOIN (SELECT fichiers, sous_dossiers, taille_apparente FROM dossiers
                   WHERE taille_apparente >= ?1 AND fichiers > 0 AND illisible = 0 AND exclu = 0
                   GROUP BY fichiers, sous_dossiers, taille_apparente HAVING COUNT(*) > 1) s
               ON d.fichiers = s.fichiers AND d.sous_dossiers = s.sous_dossiers
                  AND d.taille_apparente = s.taille_apparente
             WHERE d.illisible = 0 AND d.exclu = 0 AND d.parent_id IS NOT NULL
             ORDER BY d.taille_apparente DESC, d.fichiers, d.sous_dossiers",
        )?;
        let taille_min = i64::try_from(taille_min).unwrap_or(i64::MAX);
        let lignes = stmt.query_map(params![taille_min], |r| {
            // SQLite ne stocke que des entiers signés : `positif` les relit.
            let c = |i: usize| -> rusqlite::Result<u64> { Ok(positif(r.get(i)?)) };
            Ok(SignatureDossier {
                id: r.get(0)?,
                fichiers: c(1)?,
                sous_dossiers: c(2)?,
                taille_apparente: c(3)?,
                taille_disque: c(4)?,
                plus_recent: r.get(5)?,
                peripherique: c(6)?,
                inode: c(7)?,
                naissance: r.get(8)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Tous les dépôts git de l'index : les dossiers qui contiennent un
    /// sous-dossier `.git`.
    pub fn tous_les_depots_git(&self) -> anyhow::Result<Vec<PathBuf>> {
        let mut stmt = self
            .connexion
            .prepare("SELECT parent_id FROM dossiers WHERE nom = ?1 AND parent_id IS NOT NULL")?;
        let parents: Vec<i64> = stmt
            .query_map(params![b".git".as_slice()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        parents.into_iter().map(|p| self.chemin(p)).collect()
    }

    /// Les dépôts git situés dans un dossier (lui compris) : les dossiers qui
    /// contiennent un sous-dossier `.git`.
    ///
    /// La requête « récursive » (`WITH RECURSIVE`) part du dossier et ajoute
    /// à chaque tour les enfants des dossiers déjà trouvés, jusqu'au bout.
    pub fn depots_git(&self, id: i64) -> anyhow::Result<Vec<PathBuf>> {
        let mut stmt = self.connexion.prepare(
            "WITH RECURSIVE sous(id) AS (
                 SELECT ?1
                 UNION ALL
                 SELECT d.id FROM dossiers d JOIN sous ON d.parent_id = sous.id
             )
             SELECT d.parent_id FROM dossiers d JOIN sous ON d.id = sous.id
             WHERE d.nom = ?2 AND d.id != ?1",
        )?;
        let parents: Vec<i64> = stmt
            .query_map(params![id, b".git".as_slice()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        parents.into_iter().map(|p| self.chemin(p)).collect()
    }

    /// Les dossiers qui sont peut-être des projets (E5-1, D-15) : ceux dont
    /// le masque de repères croise `masque`, ou qui contiennent un
    /// sous-dossier `.git`. Avec, pour chacun, s'il contient `.git`.
    pub fn projets_candidats(&self, masque: u64) -> anyhow::Result<Vec<(LigneDossier, bool)>> {
        let mut stmt = self.connexion.prepare(&format!(
            "SELECT {}, EXISTS (SELECT 1 FROM dossiers g WHERE g.parent_id = d.id AND g.nom = ?2)
             FROM dossiers d
             WHERE (d.reperes & ?1) != 0
                OR EXISTS (SELECT 1 FROM dossiers g WHERE g.parent_id = d.id AND g.nom = ?2)",
            prefixer("d", COLONNES_DOSSIER)
        ))?;
        // Le masque tient sur 63 bits (`dev::reperes`) : la conversion en
        // entier signé de SQLite est sans perte.
        let masque = i64::try_from(masque).unwrap_or(i64::MAX);
        let lignes = stmt.query_map(params![masque, b".git".as_slice()], |r| {
            // Les colonnes du dossier, puis la présence de `.git`.
            Ok((ligne_dossier(r, 0)?, r.get(NB_COLONNES_DOSSIER)?))
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les dossiers dont le masque de repères croise `masque` (les venv,
    /// par leur `pyvenv.cfg`, par exemple).
    pub fn dossiers_avec_reperes(&self, masque: u64) -> anyhow::Result<Vec<LigneDossier>> {
        let mut stmt = self.connexion.prepare(&format!(
            "SELECT {} FROM dossiers d WHERE (d.reperes & ?1) != 0",
            prefixer("d", COLONNES_DOSSIER)
        ))?;
        let masque = i64::try_from(masque).unwrap_or(i64::MAX);
        let lignes = stmt.query_map(params![masque], |r| ligne_dossier(r, 0))?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Le dossier de l'index à ce chemin : son identifiant, et s'il est
    /// exclu. `None` s'il n'est pas dans l'index.
    pub fn retrouver(&self, chemin: &Path) -> anyhow::Result<Option<(i64, bool)>> {
        Ok(trouver_dossier(&self.connexion, chemin)?)
    }

    /// Le dossier à rescanner pour mettre à jour `chemin` : lui-même s'il est
    /// dans l'index, sinon son plus proche parent qui y est (un dossier créé
    /// depuis le scan, ou un fichier). `None` hors des zones scannées. Les
    /// exclusions ne sont pas regardées ici : ce sont celles des Réglages
    /// actuels qui comptent, pas celles du scan.
    pub fn cible_de_rescan(&self, chemin: &Path) -> anyhow::Result<Option<PathBuf>> {
        // `ancestors()` : le chemin, puis son parent, et ainsi de suite jusqu'à `/`.
        for ancetre in chemin.ancestors() {
            if trouver_dossier(&self.connexion, ancetre)?.is_some() {
                return Ok(Some(ancetre.to_path_buf()));
            }
        }
        Ok(None)
    }

    /// La place sur le disque d'un dossier, sous-dossiers compris.
    pub fn taille_disque(&self, id: i64) -> anyhow::Result<u64> {
        let taille: i64 = self.connexion.query_row(
            "SELECT taille_disque FROM dossiers WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        Ok(u64::try_from(taille).unwrap_or(0))
    }

    /// La date du rescan ciblé le plus récent qui a mis ce dossier à jour (le
    /// sien ou celui d'un parent), s'il y en a eu un depuis le scan complet.
    pub fn rescanne_le(&self, id: i64) -> anyhow::Result<Option<i64>> {
        // Une requête récursive qui **remonte** : on part du dossier et on
        // ajoute à chaque tour le parent du dernier trouvé.
        let mut stmt = self.connexion.prepare_cached(
            "WITH RECURSIVE lignee(id) AS (
                 SELECT ?1
                 UNION ALL
                 SELECT d.parent_id FROM dossiers d JOIN lignee ON d.id = lignee.id
                 WHERE d.parent_id IS NOT NULL
             )
             SELECT MAX(r.date) FROM rescans r JOIN lignee ON r.dossier_id = lignee.id",
        )?;
        Ok(stmt.query_row(params![id], |r| r.get(0))?)
    }

    /// Les totaux par type de tous les dossiers qui en ont (1 Mo et plus,
    /// et les racines), par identifiant. Pour la répartition (E2-7) : lus
    /// une fois avec l'index, ils tiennent en mémoire (quelques Mo).
    pub fn types_des_dossiers(
        &self,
    ) -> anyhow::Result<std::collections::HashMap<i64, crate::types::TaillesParType>> {
        let mut stmt = self
            .connexion
            .prepare("SELECT dossier_id, type, taille FROM types")?;
        let mut resultat: std::collections::HashMap<i64, crate::types::TaillesParType> =
            std::collections::HashMap::new();
        let lignes = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for ligne in lignes {
            let (id, code, taille) = ligne?;
            // Un numéro inconnu (index d'une autre version) est ignoré.
            if let Some(t) = crate::types::TypeFichier::depuis_code(code) {
                resultat
                    .entry(id)
                    .or_default()
                    .ajouter(t, u64::try_from(taille).unwrap_or(0));
            }
        }
        Ok(resultat)
    }

    /// Les `nombre` plus gros dossiers jusqu'à `profondeur` niveaux sous
    /// chaque racine (la racine elle-même exclue), avec leur chemin complet,
    /// du plus gros au plus petit. Pour l'historique (E1-8).
    pub fn gros_dossiers(
        &self,
        profondeur: usize,
        nombre: usize,
    ) -> anyhow::Result<Vec<(PathBuf, u64)>> {
        let racines: Vec<(i64, PathBuf)> = self
            .racines()?
            .into_iter()
            .map(|r| (r.dossier.id, r.chemin))
            .collect();
        // Requête récursive qui descend en comptant les niveaux. Les chemins
        // sont reconstitués ensuite en Rust : les noms sont des octets.
        let mut stmt = self.connexion.prepare(
            "WITH RECURSIVE sous(id, niveau) AS (
                 SELECT dossier_id, 0 FROM racines
                 UNION ALL
                 SELECT d.id, sous.niveau + 1 FROM dossiers d JOIN sous ON d.parent_id = sous.id
                 WHERE sous.niveau < ?1
             )
             SELECT d.id, d.parent_id, d.nom, d.taille_disque, sous.niveau
             FROM dossiers d JOIN sous ON d.id = sous.id
             ORDER BY sous.niveau",
        )?;
        let lignes = stmt
            .query_map(
                params![i64::try_from(profondeur).unwrap_or(i64::MAX)],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        octets_vers_os(r.get(2)?),
                        positif(r.get(3)?),
                        r.get::<_, i64>(4)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        // Triées par niveau : un parent est toujours vu avant ses enfants.
        let mut chemins: std::collections::HashMap<i64, PathBuf> = racines.into_iter().collect();
        let mut resultat = Vec::new();
        for (id, parent, nom, taille, niveau) in lignes {
            if niveau == 0 {
                continue;
            }
            let Some(chemin) = parent.and_then(|p| chemins.get(&p)).map(|p| p.join(&nom)) else {
                continue;
            };
            resultat.push((chemin.clone(), taille));
            chemins.insert(id, chemin);
        }
        resultat.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        resultat.truncate(nombre);
        Ok(resultat)
    }

    /// Le chemin complet d'un dossier, reconstitué en remontant ses parents.
    pub fn chemin(&self, id: i64) -> anyhow::Result<PathBuf> {
        let mut noms: Vec<OsString> = Vec::new();
        let mut courant = Some(id);
        let mut stmt = self
            .connexion
            .prepare("SELECT nom, parent_id FROM dossiers WHERE id = ?1")?;
        while let Some(id) = courant {
            let (nom, parent): (Vec<u8>, Option<i64>) = stmt
                .query_row(params![id], |r| Ok((r.get(0)?, r.get(1)?)))
                .with_context(|| crate::textes::t().dossier_absent_de_l_index(id))?;
            noms.push(octets_vers_os(nom));
            courant = parent;
        }
        // Les noms ont été collectés du dossier vers la racine : on les remet dans l'ordre.
        Ok(noms.into_iter().rev().collect())
    }
}

/// Cherche un dossier par son chemin : on part de la partition (ou du
/// dossier scanné) qui le contient, puis on descend nom par nom.
pub(super) fn trouver_dossier(
    connexion: &Connection,
    chemin: &Path,
) -> rusqlite::Result<Option<(i64, bool)>> {
    // La racine scannée la plus longue qui contient le chemin : `/home` gagne
    // sur `/` si les deux sont des partitions.
    let mut stmt = connexion.prepare_cached("SELECT chemin, dossier_id FROM racines")?;
    let racines = stmt
        .query_map([], |r| {
            Ok((
                PathBuf::from(octets_vers_os(r.get(0)?)),
                r.get::<_, i64>(1)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let Some((racine, mut id)) = racines
        .into_iter()
        .filter(|(racine, _)| chemin.starts_with(racine))
        .max_by_key(|(racine, _)| racine.components().count())
    else {
        return Ok(None);
    };
    let mut exclu: bool = connexion
        .prepare_cached("SELECT exclu FROM dossiers WHERE id = ?1")?
        .query_row(params![id], |r| r.get(0))?;

    let reste = chemin.strip_prefix(&racine).unwrap_or(Path::new(""));
    let mut enfant = connexion
        .prepare_cached("SELECT id, exclu FROM dossiers WHERE parent_id = ?1 AND nom = ?2")?;
    for nom in reste.components() {
        match enfant
            .query_row(params![id, nom.as_os_str().as_bytes()], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?
        {
            Some((suivant, est_exclu)) => (id, exclu) = (suivant, est_exclu),
            None => return Ok(None),
        }
    }
    Ok(Some((id, exclu)))
}

/// `"id, nom"` → `"d.id, d.nom"`.
fn prefixer(alias: &str, colonnes: &str) -> String {
    colonnes
        .split(',')
        .map(|c| format!("{alias}.{}", c.trim()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn octets_vers_os(octets: Vec<u8>) -> OsString {
    OsString::from_vec(octets)
}

/// SQLite rend des entiers signés ; nos tailles sont positives.
fn positif(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// Lit un `LigneDossier` à partir de la colonne `debut`.
fn ligne_dossier(r: &Row, debut: usize) -> rusqlite::Result<LigneDossier> {
    let c = |i: usize| -> rusqlite::Result<u64> { Ok(positif(r.get(debut + i)?)) };
    Ok(LigneDossier {
        id: r.get(debut)?,
        nom: octets_vers_os(r.get(debut + 1)?),
        totaux: Totaux {
            fichiers: c(2)?,
            dossiers: c(3)?,
            taille_apparente: c(4)?,
            taille_disque: c(5)?,
        },
        petits_fichiers: Totaux {
            fichiers: c(6)?,
            dossiers: 0,
            taille_apparente: c(7)?,
            taille_disque: c(8)?,
        },
        plus_recent: r.get(debut + 9)?,
        illisible: r.get(debut + 10)?,
        peripherique: c(11)?,
        inode: c(12)?,
        reperes: crate::dev::reperes::Reperes(c(13)?),
        exclu: r.get::<_, i64>(debut + 14)? != 0,
        instantane: r.get::<_, i64>(debut + 14)? == 2,
        naissance: r.get(debut + 15)?,
    })
}

fn fichier(r: &Row, debut: usize) -> rusqlite::Result<Fichier> {
    let c = |i: usize| -> rusqlite::Result<u64> { Ok(positif(r.get(debut + i)?)) };
    Ok(Fichier {
        nom: octets_vers_os(r.get(debut)?),
        taille_apparente: c(1)?,
        taille_disque: c(2)?,
        modifie: r.get(debut + 3)?,
        accede: r.get(debut + 4)?,
        proprietaire: r.get(debut + 5)?,
        inode: c(6)?,
        liens: c(7)?,
        peripherique: c(8)?,
        naissance: r.get(debut + 9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_nombre_de_colonnes_de_dossier_suit_leur_liste() {
        assert_eq!(COLONNES_DOSSIER.split(',').count(), NB_COLONNES_DOSSIER);
    }
}

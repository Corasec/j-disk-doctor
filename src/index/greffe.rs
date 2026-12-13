//! Rescan ciblé (E1-7, D-47) : le nouveau scan d'un dossier remplace, dans
//! l'index, ce qu'en disait le scan précédent.
//!
//! Pour chaque dossier rescanné :
//!
//! 1. son ancien contenu (sous-dossiers, gros fichiers, zones illisibles)
//!    est retiré ;
//! 2. le nouveau est inséré ; le dossier lui-même garde son identifiant ;
//! 3. les totaux de tous ses parents sont corrigés **par différence** :
//!    s'il pèse 2 Go de moins, chacun de ses parents aussi.
//!
//! L'écriture suit le même principe que le scan complet (D-22) : on travaille
//! sur une copie, dans un brouillon privé, puis la copie remplace l'index
//! d'un seul coup. Une erreur laisse l'index précédent intact.
//!
//! Limites connues, acceptées :
//! - la date « plus récent » d'un parent ne peut que monter : si le fichier
//!   le plus récent est parti, le parent garde sa date jusqu'au scan complet ;
//! - un fichier à plusieurs noms, l'un dans le dossier rescanné et l'autre
//!   ailleurs, peut être compté deux fois jusqu'au scan complet.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use rusqlite::{Connection, Transaction, params};
use rustix::fs::{AtFlags, Mode, OFlags};

use super::VERSION_SCHEMA;
use super::ecriture::{self, entier};
use super::emplacement::{self, Proprietaire};
use super::lecture::trouver_dossier;
use crate::scan::parcours::Rapport;
use crate::types::{TaillesParType, TypeFichier};

/// Ce que la greffe a changé.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Greffe {
    /// Un élément par dossier rescanné et trouvé dans l'index.
    pub dossiers: Vec<Variation>,
    /// Les dossiers rescannés qui n'étaient plus dans l'index (un scan
    /// complet est passé entre-temps, par exemple) : rien n'en est gardé.
    pub absents: Vec<PathBuf>,
}

/// Taille sur disque d'un dossier avant et après son rescan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variation {
    pub chemin: PathBuf,
    pub avant: u64,
    pub apres: u64,
}

impl Greffe {
    /// La variation totale, en octets (négative : de l'espace a été gagné).
    pub fn difference(&self) -> i128 {
        self.dossiers
            .iter()
            .map(|v| i128::from(v.apres) - i128::from(v.avant))
            .sum()
    }
}

/// Greffe les `rapports` (un par dossier rescanné) dans `index`.
pub fn greffer(
    index: &Path,
    rapports: &[Rapport],
    proprietaire: Option<Proprietaire>,
) -> anyhow::Result<Greffe> {
    let dossier = index
        .parent()
        .with_context(|| crate::textes::t().sans_dossier_parent(index))?;
    let nom = index
        .file_name()
        .with_context(|| crate::textes::t().sans_nom(index))?;
    let dossier_fd = emplacement::ouvrir_dossier_prive(dossier, proprietaire)?;

    // 1. Copier l'index actuel dans un brouillon privé. Il est ouvert par
    //    rapport au dossier vérifié, sans suivre de lien.
    let temporaires = ecriture::dossier_brouillon(proprietaire.is_some());
    super::restes::retirer(&dossier_fd, nom, &temporaires);
    let dans_temporaires = || crate::textes::t().dossier_temporaire(&temporaires);
    let brouillon = tempfile::Builder::new()
        .prefix(&super::restes::prefixe_brouillon())
        .tempdir_in(&temporaires)
        .with_context(dans_temporaires)?;
    let base = brouillon.path().join("index.sqlite");
    let source = rustix::fs::openat(
        &dossier_fd,
        nom,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .context(crate::textes::t().aucun_index_a_mettre_a_jour())?;
    File::create(&base)
        .and_then(|mut copie| std::io::copy(&mut File::from(source), &mut copie))
        .context(crate::textes::t().copie_index_impossible())
        .with_context(dans_temporaires)?;

    // 2. Greffer dans la copie, en une seule transaction : tout ou rien.
    let greffe = greffer_dans(&base, rapports)?;

    // 3. Remplacer l'index d'un bloc.
    let temporaire = ecriture::nom_temporaire(nom);
    if let Err(erreur) =
        ecriture::copier_puis_remplacer(&dossier_fd, &base, &temporaire, nom, proprietaire)
    {
        let _ = rustix::fs::unlinkat(&dossier_fd, &temporaire, AtFlags::empty());
        return Err(erreur.context(crate::textes::t().dossier_de_l_index(dossier)));
    }
    Ok(greffe)
}

fn greffer_dans(base: &Path, rapports: &[Rapport]) -> anyhow::Result<Greffe> {
    let mut connexion = Connection::open(base)?;
    connexion.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
    let version: Option<String> = connexion
        .query_row(
            "SELECT valeur FROM meta WHERE cle = 'version_schema'",
            [],
            |r| r.get(0),
        )
        .ok();
    if version.and_then(|v| v.parse().ok()) != Some(VERSION_SCHEMA) {
        bail!("{}", crate::textes::t().index_autre_version_complet());
    }

    let maintenant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let tx = connexion.transaction()?;
    let mut greffe = Greffe::default();
    for rapport in rapports {
        match greffer_un(&tx, rapport, entier(maintenant))? {
            Some(variation) => greffe.dossiers.push(variation),
            None => greffe.absents.push(rapport.chemin.clone()),
        }
    }
    tx.commit()?;
    Ok(greffe)
}

/// Remplace un dossier de l'index par son nouveau scan. `None` s'il n'est
/// pas (ou plus) dans l'index.
fn greffer_un(tx: &Transaction, rapport: &Rapport, date: i64) -> anyhow::Result<Option<Variation>> {
    let Some((id, _)) = trouver_dossier(tx, &rapport.chemin)? else {
        return Ok(None);
    };
    let avant: [i64; 4] = tx.query_row(
        "SELECT fichiers, sous_dossiers, taille_apparente, taille_disque
         FROM dossiers WHERE id = ?1",
        params![id],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
    )?;

    // Ses anciens totaux par type (E2-7) ; un dossier de moins de 1 Mo n'en
    // a pas : tout compte alors comme « autre » (l'erreur reste sous 1 Mo).
    let mut types_avant = TaillesParType::default();
    {
        let mut stmt = tx.prepare("SELECT type, taille FROM types WHERE dossier_id = ?1")?;
        let lignes = stmt.query_map(params![id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for ligne in lignes {
            let (code, taille) = ligne?;
            if let Some(t) = TypeFichier::depuis_code(code) {
                types_avant.ajouter(t, u64::try_from(taille).unwrap_or(0));
            }
        }
    }
    if types_avant.total() == 0 {
        types_avant.ajouter(TypeFichier::Autre, u64::try_from(avant[3]).unwrap_or(0));
    }

    // 1. Retirer l'ancien contenu. La liste des descendants est rangée dans
    //    une table temporaire (propre à cette connexion), puis on supprime ce
    //    qui en dépend.
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS a_retirer (id INTEGER PRIMARY KEY);
         DELETE FROM a_retirer;",
    )?;
    tx.execute(
        "INSERT INTO a_retirer
         WITH RECURSIVE sous(id) AS (
             SELECT id FROM dossiers WHERE parent_id = ?1
             UNION ALL
             SELECT d.id FROM dossiers d JOIN sous ON d.parent_id = sous.id
         )
         SELECT id FROM sous",
        params![id],
    )?;
    tx.execute(
        "DELETE FROM fichiers WHERE dossier_id = ?1 OR dossier_id IN (SELECT id FROM a_retirer)",
        params![id],
    )?;
    tx.execute(
        "DELETE FROM rescans WHERE dossier_id = ?1 OR dossier_id IN (SELECT id FROM a_retirer)",
        params![id],
    )?;
    tx.execute(
        "DELETE FROM types WHERE dossier_id = ?1 OR dossier_id IN (SELECT id FROM a_retirer)",
        params![id],
    )?;
    tx.execute(
        "DELETE FROM dossiers WHERE id IN (SELECT id FROM a_retirer)",
        [],
    )?;

    // Les zones illisibles notées dans ce dossier ou dessous. Les chemins
    // sont des octets : on compare le début avec `substr`, qui compte en
    // octets sur un BLOB.
    let chemin = rapport.chemin.as_os_str().as_encoded_bytes();
    let mut prefixe = chemin.to_vec();
    if !prefixe.ends_with(b"/") {
        prefixe.push(b'/');
    }
    tx.execute(
        "DELETE FROM illisibles WHERE chemin = ?1 OR substr(chemin, 1, ?2) = ?3",
        params![chemin, entier(prefixe.len() as u64), prefixe],
    )?;
    for illisible in &rapport.illisibles {
        tx.execute(
            "INSERT INTO illisibles (chemin, raison) VALUES (?1, ?2)",
            params![
                illisible.chemin.as_os_str().as_encoded_bytes(),
                illisible.raison
            ],
        )?;
    }

    // 2. Insérer le nouveau contenu, à la suite des identifiants existants.
    let mut prochain_id: i64 =
        tx.query_row("SELECT COALESCE(MAX(id), 0) + 1 FROM dossiers", [], |r| {
            r.get(0)
        })?;
    ecriture::inserer_arbre(tx, &rapport.racine, Some(id), &mut prochain_id)?;

    // 3. Corriger les parents par différence.
    let t = &rapport.racine.totaux;
    let apres = [
        entier(t.fichiers),
        entier(t.dossiers),
        entier(t.taille_apparente),
        entier(t.taille_disque),
    ];
    let ecart = |i: usize| apres[i].saturating_sub(avant[i]);
    tx.execute(
        "UPDATE dossiers SET
             fichiers = fichiers + ?2,
             sous_dossiers = sous_dossiers + ?3,
             taille_apparente = taille_apparente + ?4,
             taille_disque = taille_disque + ?5,
             plus_recent = max(plus_recent, ?6)
         WHERE id IN (
             WITH RECURSIVE parents(id) AS (
                 SELECT parent_id FROM dossiers WHERE id = ?1 AND parent_id IS NOT NULL
                 UNION ALL
                 SELECT d.parent_id FROM dossiers d JOIN parents ON d.id = parents.id
                 WHERE d.parent_id IS NOT NULL
             )
             SELECT id FROM parents
         )",
        params![
            id,
            ecart(0),
            ecart(1),
            ecart(2),
            ecart(3),
            rapport.racine.plus_recent
        ],
    )?;
    corriger_types_des_parents(tx, id, &types_avant, rapport.racine.types.as_deref())?;
    tx.execute(
        "INSERT INTO rescans (dossier_id, date) VALUES (?1, ?2)",
        params![id, date],
    )?;

    Ok(Some(Variation {
        chemin: rapport.chemin.clone(),
        avant: u64::try_from(avant[3]).unwrap_or(0),
        apres: t.taille_disque,
    }))
}

/// E2-7 : les totaux par type des parents de `id`, corrigés par différence.
/// Un parent sans totaux (moins de 1 Mo) en reçoit pour les types qui
/// grossissent ; un total ne descend jamais sous zéro.
fn corriger_types_des_parents(
    tx: &Transaction,
    id: i64,
    avant: &TaillesParType,
    apres: Option<&TaillesParType>,
) -> anyhow::Result<()> {
    let apres = apres.copied().unwrap_or_default();
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS parents_greffe (id INTEGER PRIMARY KEY);
         DELETE FROM parents_greffe;",
    )?;
    tx.execute(
        "INSERT INTO parents_greffe
         WITH RECURSIVE parents(id) AS (
             SELECT parent_id FROM dossiers WHERE id = ?1 AND parent_id IS NOT NULL
             UNION ALL
             SELECT d.parent_id FROM dossiers d JOIN parents ON d.id = parents.id
             WHERE d.parent_id IS NOT NULL
         )
         SELECT id FROM parents",
        params![id],
    )?;
    for t in TypeFichier::TOUS {
        let ecart = i128::from(apres.de(t)) - i128::from(avant.de(t));
        let ecart = i64::try_from(ecart).unwrap_or(0);
        if ecart > 0 {
            // `WHERE true` : la syntaxe d'SQLite le demande avant `ON CONFLICT`.
            tx.execute(
                "INSERT INTO types (dossier_id, type, taille)
                 SELECT id, ?1, ?2 FROM parents_greffe WHERE true
                 ON CONFLICT (dossier_id, type) DO UPDATE SET taille = taille + excluded.taille",
                params![t.code(), ecart],
            )?;
        } else if ecart < 0 {
            tx.execute(
                "UPDATE types SET taille = max(0, taille + ?2)
                 WHERE type = ?1 AND dossier_id IN (SELECT id FROM parents_greffe)",
                params![t.code(), ecart],
            )?;
        }
    }
    tx.execute("DELETE FROM types WHERE taille = 0", [])?;
    Ok(())
}

//! Enregistrement d'un scan dans l'index, avec remplacement d'un bloc.
//!
//! Deux étapes :
//!
//! 1. SQLite construit la base dans un **brouillon**, un dossier temporaire
//!    privé créé pour l'occasion.
//! 2. On la copie dans un fichier temporaire **à côté** de l'index, puis on le
//!    renomme. Sous Linux, un renommage dans un même dossier est atomique : à
//!    tout instant, l'index est soit l'ancien complet, soit le nouveau complet.
//!    Un scan interrompu ou une erreur laisse donc l'ancien index intact.
//!
//! La copie se fait par rapport au descripteur du dossier vérifié (voir
//! `emplacement::ouvrir_dossier_prive`), sans jamais suivre de lien : en scan
//! privilégié, root n'écrit ainsi que là où il doit, même si l'utilisateur
//! modifie ses dossiers pendant ce temps.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Context;
use rusqlite::{Connection, Transaction, params};
use rustix::fs::{AtFlags, Gid, Mode, OFlags, Uid};

use super::emplacement::{self, Proprietaire};
use super::{INDEX_SQL, SCHEMA, VERSION_SCHEMA};
use crate::scan::arbre::Dossier;
use crate::scan::montages::Selection;
use crate::scan::parcours::Rapport;

/// Tout ce qu'il faut enregistrer d'un scan.
pub struct Scan<'a> {
    pub rapports: &'a [Rapport],
    /// La sélection des montages (scan complet du disque).
    pub selection: Option<&'a Selection>,
    pub duree: Duration,
    pub privilegie: bool,
    pub seuil_gros_fichier: u64,
}

/// Enregistre le scan dans `index` (remplacement d'un bloc). Le dossier de
/// l'index doit exister. Renvoie la taille du fichier écrit.
pub fn enregistrer(
    index: &Path,
    scan: &Scan,
    proprietaire: Option<Proprietaire>,
) -> anyhow::Result<u64> {
    let dossier = index
        .parent()
        .with_context(|| crate::textes::t().sans_dossier_parent(index))?;
    let nom = index
        .file_name()
        .with_context(|| crate::textes::t().sans_nom(index))?;
    let dossier_fd = emplacement::ouvrir_dossier_prive(dossier, proprietaire)?;
    let temporaires = dossier_brouillon(proprietaire.is_some());
    // Les restes d'une écriture interrompue par un `kill -9` (AUDIT L8-4).
    super::restes::retirer(&dossier_fd, nom, &temporaires);

    // 1. Construire la base dans un brouillon privé. Le brouillon (et tout
    //    son contenu) est supprimé automatiquement quand `brouillon` sort de
    //    la portée, même en cas d'erreur. Le numéro du processus dans son nom
    //    permet de retirer celui d'un processus disparu.
    // Le dossier en cause est nommé (AUDIT L8-8) : le dossier temporaire
    // (souvent `/tmp`, un petit disque en mémoire) n'est pas celui de l'index.
    let dans_temporaires = || crate::textes::t().dossier_temporaire(&temporaires);
    let brouillon = tempfile::Builder::new()
        .prefix(&super::restes::prefixe_brouillon())
        .tempdir_in(&temporaires)
        .with_context(dans_temporaires)?;
    let base = brouillon.path().join("index.sqlite");
    construire(&base, scan).with_context(dans_temporaires)?;

    // 2. Copier à côté de l'index, puis remplacer.
    let temporaire = nom_temporaire(nom);
    match copier_puis_remplacer(&dossier_fd, &base, &temporaire, nom, proprietaire) {
        Ok(taille) => Ok(taille),
        Err(erreur) => {
            // On ne laisse pas de déchet. `unlinkat` ne suit pas les liens.
            let _ = rustix::fs::unlinkat(&dossier_fd, &temporaire, AtFlags::empty());
            Err(erreur.context(crate::textes::t().dossier_de_l_index(dossier)))
        }
    }
}

/// Où construire le brouillon. En scan privilégié, toujours `/tmp`
/// (protégé par le « sticky bit » : personne ne peut y renommer ou supprimer
/// les fichiers des autres) et jamais un `TMPDIR` qui pourrait venir de
/// l'utilisateur.
pub(super) fn dossier_brouillon(privilegie: bool) -> PathBuf {
    if privilegie {
        PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    }
}

/// `index.sqlite` → `index.sqlite.tmp-<pid>`.
pub(super) fn nom_temporaire(nom: &OsStr) -> OsString {
    let mut temporaire = nom.to_owned();
    temporaire.push(format!(".tmp-{}", std::process::id()));
    temporaire
}

/// Le fichier temporaire utilisé à côté de l'index pendant le remplacement.
/// Il porte le numéro du processus, pour que deux scans simultanés ne se mélangent pas.
pub fn chemin_temporaire(index: &Path) -> PathBuf {
    let nom = index.file_name().unwrap_or_default();
    index.with_file_name(nom_temporaire(nom))
}

/// Construit la base SQLite complète dans `base`.
fn construire(base: &Path, scan: &Scan) -> anyhow::Result<()> {
    let mut connexion =
        Connection::open(base).with_context(|| crate::textes::t().creation_impossible(base))?;
    // Fichier neuf et temporaire : pas besoin de journal ni d'attendre le
    // disque à chaque écriture. En cas de panne, on jette simplement le
    // brouillon. C'est beaucoup plus rapide.
    connexion.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
    connexion.execute_batch(SCHEMA)?;

    let transaction = connexion.transaction()?;
    remplir(&transaction, scan)?;
    transaction.execute_batch(INDEX_SQL)?;
    transaction.commit()?;
    connexion.execute_batch("PRAGMA optimize;")?;
    Ok(())
}

pub(super) fn copier_puis_remplacer(
    dossier: &OwnedFd,
    base: &Path,
    temporaire: &OsStr,
    nom: &OsStr,
    proprietaire: Option<Proprietaire>,
) -> anyhow::Result<u64> {
    // Un reste d'une exécution précédente plantée est retiré (s'il s'agit
    // d'un lien, c'est le lien qui est retiré, jamais sa cible).
    let _ = rustix::fs::unlinkat(dossier, temporaire, AtFlags::empty());

    // `EXCL` : le fichier doit être neuf (échoue s'il existe, même sous forme
    // de lien). `NOFOLLOW` : ne jamais suivre de lien. Droits `0600` d'emblée.
    let fd = rustix::fs::openat(
        dossier,
        temporaire,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        // 0600, écrit avec les noms de rustix : `RawMode` est `u32` sur Linux,
        // `u16` sur macOS.
        Mode::RUSR | Mode::WUSR,
    )
    .context(crate::textes::t().temporaire_index_impossible())?;
    let mut destination = File::from(fd);
    std::io::copy(&mut File::open(base)?, &mut destination)?;
    // On s'assure que le contenu est bien sur le disque avant de remplacer.
    destination.sync_all()?;
    if let Some(p) = proprietaire {
        // `fchown` agit sur le fichier ouvert, pas sur un chemin.
        rustix::fs::fchown(
            &destination,
            Some(Uid::from_raw(p.uid)),
            Some(Gid::from_raw(p.gid)),
        )
        .context(crate::textes::t().rendre_index_impossible())?;
    }
    let taille = destination.metadata()?.len();

    rustix::fs::renameat(dossier, temporaire, dossier, nom)
        .context(crate::textes::t().remplacement_index_impossible())?;
    // Le renommage lui-même est mis sur le disque.
    let _ = rustix::fs::fsync(dossier);
    Ok(taille)
}

fn remplir(tx: &Transaction, scan: &Scan) -> anyhow::Result<()> {
    // Métadonnées
    let maintenant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let meta = [
        ("version_schema", VERSION_SCHEMA.to_string()),
        ("version_jdd", env!("CARGO_PKG_VERSION").to_string()),
        ("date_scan", maintenant.to_string()),
        ("duree_ms", scan.duree.as_millis().to_string()),
        ("privilegie", u8::from(scan.privilegie).to_string()),
        ("seuil_gros_fichier", scan.seuil_gros_fichier.to_string()),
    ];
    for (cle, valeur) in meta {
        tx.execute(
            "INSERT INTO meta (cle, valeur) VALUES (?1, ?2)",
            params![cle, valeur],
        )?;
    }

    // Les arbres, partition par partition
    let mut prochain_id: i64 = 1;
    for (i, rapport) in scan.rapports.iter().enumerate() {
        let id_racine = prochain_id;
        inserer_arbre(tx, &rapport.racine, None, &mut prochain_id)?;

        // Type et source de la partition, si on les connaît.
        let montage = scan.selection.and_then(|s| s.a_scanner.get(i));
        // L'espace du système de fichiers ne décrit la racine que si c'est
        // une partition entière (scan complet) ; pour un dossier seul, il
        // dirait l'espace de tout le disque.
        let (occupe, capacite) = if montage.is_some() {
            espace(&rapport.chemin)
        } else {
            (0, 0)
        };
        tx.execute(
            "INSERT INTO racines (dossier_id, chemin, type_fs, source, occupe, capacite)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id_racine,
                rapport.chemin.as_os_str().as_bytes(),
                montage.map_or("", |m| m.type_fs.as_str()),
                montage.map_or("", |m| m.source.as_str()),
                entier(occupe),
                entier(capacite),
            ],
        )?;

        let mut stmt = tx.prepare("INSERT INTO illisibles (chemin, raison) VALUES (?1, ?2)")?;
        for illisible in &rapport.illisibles {
            stmt.execute(params![
                illisible.chemin.as_os_str().as_bytes(),
                illisible.raison
            ])?;
        }
    }

    // Les montages ignorés
    if let Some(selection) = scan.selection {
        let mut stmt = tx.prepare(
            "INSERT INTO montages_ignores (point, type_fs, categorie) VALUES (?1, ?2, ?3)",
        )?;
        for (montage, categorie) in &selection.ignores {
            stmt.execute(params![
                montage.point.as_os_str().as_bytes(),
                montage.type_fs,
                categorie.description()
            ])?;
        }
        for montage in &selection.doublons {
            stmt.execute(params![
                montage.point.as_os_str().as_bytes(),
                montage.type_fs,
                "montage en double"
            ])?;
        }
    }
    Ok(())
}

/// Insère un arbre de dossiers. Les identifiants sont attribués dans l'ordre
/// du parcours ; on utilise une pile explicite plutôt que la récursion pour
/// supporter des arborescences très profondes.
///
/// `existant` : la racine de l'arbre est déjà dans l'index sous cet
/// identifiant (rescan ciblé, voir `greffe`) ; sa ligne est mise à jour au
/// lieu d'être créée, son nom et son parent restent ceux de l'index.
pub(super) fn inserer_arbre(
    tx: &Transaction,
    racine: &Dossier,
    existant: Option<i64>,
    prochain_id: &mut i64,
) -> anyhow::Result<()> {
    let mut stmt_dossier = tx.prepare(
        "INSERT INTO dossiers (id, parent_id, nom, fichiers, sous_dossiers, taille_apparente,
             taille_disque, petits_fichiers, petits_taille_apparente, petits_taille_disque,
             plus_recent, illisible, peripherique, inode, reperes, exclu, naissance)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
    )?;
    let mut stmt_fichier = tx.prepare(
        "INSERT INTO fichiers (dossier_id, nom, taille_apparente, taille_disque, modifie, accede,
             proprietaire, inode, liens, peripherique, naissance)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    let mut stmt_type =
        tx.prepare("INSERT INTO types (dossier_id, type, taille) VALUES (?1, ?2, ?3)")?;

    // Pile de (dossier à insérer, identifiant de son parent).
    let mut pile: Vec<(&Dossier, Option<i64>)> = vec![(racine, None)];
    // La racine, premier dossier sorti de la pile, garde l'identifiant de la
    // greffe : l'interface peut continuer à la désigner. `mut` + `take()` :
    // la valeur ne sert qu'une fois, au premier tour.
    let mut existant = existant;
    while let Some((dossier, parent)) = pile.pop() {
        let t = &dossier.totaux;
        let p = &dossier.petits_fichiers;
        let id = match existant.take() {
            Some(id) => {
                tx.execute(
                    "UPDATE dossiers SET fichiers = ?2, sous_dossiers = ?3,
                         taille_apparente = ?4, taille_disque = ?5, petits_fichiers = ?6,
                         petits_taille_apparente = ?7, petits_taille_disque = ?8,
                         plus_recent = ?9, illisible = ?10, peripherique = ?11,
                         inode = ?12, reperes = ?13, exclu = ?14, naissance = ?15
                     WHERE id = ?1",
                    params![
                        id,
                        entier(t.fichiers),
                        entier(t.dossiers),
                        entier(t.taille_apparente),
                        entier(t.taille_disque),
                        entier(p.fichiers),
                        entier(p.taille_apparente),
                        entier(p.taille_disque),
                        dossier.plus_recent,
                        dossier.illisible,
                        entier(dossier.peripherique),
                        entier(dossier.inode),
                        entier(dossier.reperes.0),
                        valeur_exclu(dossier),
                        dossier.naissance,
                    ],
                )?;
                id
            }
            None => {
                let id = *prochain_id;
                *prochain_id += 1;
                stmt_dossier.execute(params![
                    id,
                    parent,
                    dossier.nom.as_bytes(),
                    entier(t.fichiers),
                    entier(t.dossiers),
                    entier(t.taille_apparente),
                    entier(t.taille_disque),
                    entier(p.fichiers),
                    entier(p.taille_apparente),
                    entier(p.taille_disque),
                    dossier.plus_recent,
                    dossier.illisible,
                    entier(dossier.peripherique),
                    entier(dossier.inode),
                    entier(dossier.reperes.0),
                    valeur_exclu(dossier),
                    dossier.naissance,
                ])?;
                id
            }
        };

        for f in &dossier.gros_fichiers {
            stmt_fichier.execute(params![
                id,
                f.nom.as_bytes(),
                entier(f.taille_apparente),
                entier(f.taille_disque),
                f.modifie,
                f.accede,
                f.proprietaire,
                entier(f.inode),
                entier(f.liens),
                entier(f.peripherique),
                f.naissance,
            ])?;
        }

        // E2-7 : le scan n'a gardé les types que des dossiers qui comptent.
        if let Some(types) = &dossier.types {
            for (type_fichier, taille) in types.non_nuls() {
                stmt_type.execute(params![id, type_fichier.code(), entier(taille)])?;
            }
        }

        // `rev()` : pour que les sous-dossiers sortent de la pile dans leur ordre.
        for sous in dossier.sous_dossiers.iter().rev() {
            pile.push((sous, Some(id)));
        }
    }
    Ok(())
}

/// Espace occupé et capacité du système de fichiers qui contient `chemin`,
/// comme les donne `df` ; (0, 0) si `statvfs` échoue.
fn espace(chemin: &Path) -> (u64, u64) {
    match rustix::fs::statvfs(chemin) {
        Ok(s) => {
            let capacite = s.f_blocks.saturating_mul(s.f_frsize);
            let libre = s.f_bfree.saturating_mul(s.f_frsize);
            (capacite.saturating_sub(libre), capacite)
        }
        Err(_) => (0, 0),
    }
}

/// SQLite stocke des entiers signés sur 64 bits. Une valeur au-delà (plus de
/// 8 exaoctets !) est plafonnée plutôt que de faire échouer l'écriture.
pub(super) fn entier(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// La colonne `exclu` : 0 parcouru, 1 exclu par l'utilisateur (E1-9),
/// 2 instantané non monté (AUDIT P-3). Un index plus ancien, ou une version
/// plus ancienne de jdd, y lit simplement « exclu ».
fn valeur_exclu(dossier: &crate::scan::arbre::Dossier) -> i64 {
    match (dossier.instantane, dossier.exclu) {
        (true, _) => 2,
        (false, true) => 1,
        (false, false) => 0,
    }
}

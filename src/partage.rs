//! Copies qui partagent leurs blocs (D-105) : ce qu'une suppression libère
//! vraiment.
//!
//! Sur btrfs, XFS, bcachefs ou OCFS2, deux fichiers peuvent partager les
//! mêmes blocs sur le disque : `cp` le fait de lui-même depuis coreutils 9
//! (copie « reflink »), comme les outils de déduplication. Les deux fichiers
//! ont chacun leur taille, mais la place n'est comptée qu'une fois : mettre
//! l'un à la corbeille ne libère **rien** tant que l'autre reste.
//!
//! L'appel système `FIEMAP` donne la liste des blocs physiques d'un fichier
//! (ses « étendues ») et dit lesquels sont partagés. On compare les étendues
//! des copies qui partent à celles des copies qui restent : ce qui est
//! commun ne sera pas libéré.
//!
//! Limites, toujours dites à l'utilisateur :
//!
//! - un bloc peut être partagé avec autre chose qu'une copie du groupe (un
//!   instantané btrfs, un fichier ailleurs) : on ne sait pas s'il sera
//!   libéré ([`Mesure::incertain`]) ;
//! - ZFS (copie de blocs depuis OpenZFS 2.2) ne répond pas à `FIEMAP` : rien
//!   n'est vérifiable ([`Blocs::NonVerifiables`]) ;
//! - sur btrfs, une étendue compressée est décrite par sa longueur avant
//!   compression : la part commune est donc comptée **en proportion** de la
//!   place occupée par le fichier.
//!
//! Sur macOS (APFS, D-105, jamais essayé sur un Mac), le Finder et `cp -c`
//! font des « clones » qui partagent leurs blocs de même. APFS ne donne pas
//! les étendues, seulement la **place que le fichier est seul à occuper**
//! (`ATTR_CMNEXT_PRIVATESIZE`, macOS 10.15 et plus) : c'est ce que libère
//! sa suppression ([`Blocs::Privee`]). Quand plusieurs copies qui partent
//! partagent des blocs, peut-être entre elles, le gain peut être plus grand
//! que compté ([`Mesure::incertain`]).

use std::fs::File;
use std::mem::size_of;

/// Les blocs d'un fichier (ou de tous les fichiers d'un dossier).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Blocs {
    /// Système de fichiers sans blocs partagés (ext4, f2fs, FAT…) : la
    /// suppression libère toute la place occupée, comme jdd l'a toujours
    /// compté.
    #[default]
    Prives,
    /// Le partage est possible mais n'a pas pu être lu (ZFS, appel refusé,
    /// fichier trop morcelé) : jdd ne prétend rien.
    NonVerifiables,
    /// Les étendues du fichier.
    Etendues(Vec<Etendue>),
    /// APFS : la place que le fichier (ou le dossier) est seul à occuper,
    /// en octets ; le reste est partagé avec un clone ou un instantané.
    Privee(u64),
}

/// Une étendue : un morceau continu du fichier sur le disque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Etendue {
    /// Adresse physique du début, en octets. `None` : pas encore placée
    /// sur le disque (écriture en attente) ou rangée avec les métadonnées
    /// (petit fichier) ; elle ne peut alors rien partager.
    pub physique: Option<u64>,
    pub longueur: u64,
    /// Le système de fichiers la dit partagée (avec n'importe quoi).
    pub partagee: bool,
}

impl Blocs {
    /// Les blocs de plusieurs fichiers réunis (le contenu d'un dossier) :
    /// non vérifiables dès qu'un seul l'est. Les places privées d'APFS
    /// s'additionnent ; mêlées à autre chose (un fichier d'un autre volume),
    /// elles ne disent plus rien de sûr.
    pub fn reunir(tous: impl IntoIterator<Item = Blocs>) -> Blocs {
        let mut etendues = Vec::new();
        let mut privee: Option<u64> = None;
        let mut prives = false;
        for blocs in tous {
            match blocs {
                Blocs::Prives => prives = true,
                Blocs::NonVerifiables => return Blocs::NonVerifiables,
                Blocs::Etendues(e) => etendues.extend(e),
                Blocs::Privee(p) => privee = Some(privee.unwrap_or(0).saturating_add(p)),
            }
        }
        match privee {
            Some(_) if prives || !etendues.is_empty() => Blocs::NonVerifiables,
            Some(p) => Blocs::Privee(p),
            None if etendues.is_empty() => Blocs::Prives,
            None => Blocs::Etendues(etendues),
        }
    }
}

// --- Lecture des étendues ----------------------------------------------------

/// Numéros des systèmes de fichiers de Linux (`f_type` de `statfs`), 32
/// bits bas. macOS numérote autrement.
#[cfg(target_os = "linux")]
mod numeros {
    pub const BTRFS: u32 = 0x9123_683e;
    pub const XFS: u32 = 0x5846_5342;
    pub const BCACHEFS: u32 = 0xca45_1a4e;
    pub const OCFS2: u32 = 0x7461_636f;
    pub const ZFS: u32 = 0x2fc1_2fc1;
}

/// Au-delà, un fichier est trop morcelé pour que la mesure vaille la peine.
const ETENDUES_MAX: usize = 100_000;
/// Étendues demandées à chaque appel.
const PAR_APPEL: usize = 128;

/// Que peut-on savoir du partage sur ce système de fichiers ?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Chaque système n'en construit qu'une partie.
#[allow(dead_code)]
enum Genre {
    /// Pas de blocs partagés possibles.
    SansPartage,
    /// Blocs partagés possibles, lisibles par `FIEMAP`.
    Mesurable,
    /// Blocs partagés possibles, illisibles.
    Illisible,
    /// APFS (macOS) : place privée de chaque fichier.
    Apfs,
}

#[cfg(target_os = "linux")]
fn genre(numero: u32) -> Genre {
    use numeros::*;
    match numero {
        BTRFS | XFS | BCACHEFS | OCFS2 => Genre::Mesurable,
        ZFS => Genre::Illisible,
        _ => Genre::SansPartage,
    }
}

/// Le système de fichiers d'un fichier ouvert.
// Le type de `f_type` dépend de l'architecture (`i64` ici, `i32` ou `u32`
// ailleurs) : la conversion est inutile sur x86_64 mais pas partout (D-23).
#[cfg(target_os = "linux")]
#[allow(clippy::useless_conversion)]
fn genre_de(fichier: &File) -> Genre {
    match rustix::fs::fstatfs(fichier) {
        // Sur une machine 32 bits, le numéro de btrfs arrive négatif dans un
        // `i32` : on compare les 32 bits bas.
        Ok(s) => genre(i64::from(s.f_type) as u32),
        Err(_) => Genre::Illisible,
    }
}

/// macOS : seul APFS fait des clones.
#[cfg(target_os = "macos")]
fn genre_de(fichier: &File) -> Genre {
    match rustix::fs::fstatfs(fichier) {
        Ok(s) if nom_du_type(&s.f_fstypename) == "apfs" => Genre::Apfs,
        Ok(_) => Genre::SansPartage,
        Err(_) => Genre::Illisible,
    }
}

/// Le nom du type (`f_fstypename`), une chaîne C terminée par un zéro.
#[cfg(target_os = "macos")]
fn nom_du_type(champ: &[libc::c_char]) -> String {
    champ
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8 as char)
        .collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn genre_de(_fichier: &File) -> Genre {
    Genre::SansPartage
}

/// Des blocs partagés sont-ils possibles sous ce dossier ? Sinon (ext4,
/// f2fs…), inutile d'ouvrir chaque fichier : tous ont [`Blocs::Prives`].
#[cfg(target_os = "linux")]
#[allow(clippy::useless_conversion)]
pub fn possible(dossier: &std::path::Path) -> bool {
    rustix::fs::statfs(dossier).map_or(true, |s| {
        genre(i64::from(s.f_type) as u32) != Genre::SansPartage
    })
}

#[cfg(target_os = "macos")]
pub fn possible(dossier: &std::path::Path) -> bool {
    rustix::fs::statfs(dossier).map_or(true, |s| nom_du_type(&s.f_fstypename) == "apfs")
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn possible(_dossier: &std::path::Path) -> bool {
    false
}

/// Les blocs d'un fichier ouvert. Ne lit pas le contenu : une seule
/// question au système de fichiers par tranche de 128 étendues.
pub fn relever(fichier: &File) -> Blocs {
    match genre_de(fichier) {
        Genre::SansPartage => Blocs::Prives,
        Genre::Illisible => Blocs::NonVerifiables,
        Genre::Mesurable => match fiemap(fichier) {
            Some(etendues) => Blocs::Etendues(etendues),
            None => Blocs::NonVerifiables,
        },
        Genre::Apfs => match taille_privee(fichier) {
            Some(privee) => Blocs::Privee(privee),
            None => Blocs::NonVerifiables,
        },
    }
}

/// APFS : la place que ce fichier est seul à occuper
/// (`ATTR_CMNEXT_PRIVATESIZE`, demandé par `fgetattrlist`). `None` : non
/// fournie (macOS avant 10.15, appel refusé).
#[cfg(target_os = "macos")]
fn taille_privee(fichier: &File) -> Option<u64> {
    use std::os::fd::AsRawFd;
    let mut demande = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        // Le système dit en retour lesquels il a vraiment fournis.
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        // Avec `FSOPT_ATTR_CMN_EXTENDED`, ce champ porte les attributs
        // communs « étendus ».
        forkattr: libc::ATTR_CMNEXT_PRIVATESIZE,
    };
    // Réponse : longueur (u32), attributs fournis (5 × u32), taille (i64).
    let mut reponse = [0u8; 4 + 20 + 8];
    // `unsafe` : appel à la bibliothèque C ; les deux zones passées ont la
    // taille annoncée.
    let code = unsafe {
        libc::fgetattrlist(
            fichier.as_raw_fd(),
            (&mut demande as *mut libc::attrlist).cast(),
            reponse.as_mut_ptr().cast(),
            reponse.len(),
            libc::FSOPT_ATTR_CMN_EXTENDED,
        )
    };
    if code != 0 {
        return None;
    }
    lire_reponse_privee(&reponse)
}

#[cfg(not(target_os = "macos"))]
fn taille_privee(_fichier: &File) -> Option<u64> {
    None
}

/// Lit la réponse de `fgetattrlist` (séparé de l'appel pour être testé
/// sous Linux) : `None` si la taille privée n'y est pas.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn lire_reponse_privee(reponse: &[u8; 32]) -> Option<u64> {
    const PRIVATESIZE: u32 = 0x0000_0008;
    let u32_a = |i: usize| u32::from_ne_bytes(reponse[i..i + 4].try_into().unwrap());
    // Les attributs fournis : commonattr, volattr, dirattr, fileattr,
    // forkattr (où sont les étendus).
    let fournis_etendus = u32_a(4 + 16);
    if fournis_etendus & PRIVATESIZE == 0 {
        return None;
    }
    let taille = i64::from_ne_bytes(reponse[24..32].try_into().unwrap());
    u64::try_from(taille).ok()
}

#[cfg(target_os = "macos")]
const _: () = assert!(libc::ATTR_CMNEXT_PRIVATESIZE == 0x0000_0008);

// Les structures du noyau (`linux/fiemap.h`), à l'octet près : `#[repr(C)]`
// demande à Rust de ranger les champs dans l'ordre écrit, comme le C.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EnteteFiemap {
    fm_start: u64,
    fm_length: u64,
    fm_flags: u32,
    fm_mapped_extents: u32,
    fm_extent_count: u32,
    fm_reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EtendueFiemap {
    fe_logical: u64,
    fe_physical: u64,
    fe_length: u64,
    fe_reserved64: [u64; 2],
    fe_flags: u32,
    fe_reserved: [u32; 3],
}

/// L'en-tête suivi de la place pour les réponses : le noyau écrit les
/// étendues juste après l'en-tête.
#[repr(C)]
struct RequeteFiemap {
    entete: EnteteFiemap,
    etendues: [EtendueFiemap; PAR_APPEL],
}

// Vérifié à la compilation : les tailles du noyau.
const _: () = assert!(size_of::<EnteteFiemap>() == 32);
const _: () = assert!(size_of::<EtendueFiemap>() == 56);

/// `FS_IOC_FIEMAP`, soit `_IOWR('f', 11, struct fiemap)` : le numéro de
/// l'appel se calcule d'après la taille de l'en-tête seul.
const FS_IOC_FIEMAP: rustix::ioctl::Opcode =
    rustix::ioctl::opcode::read_write::<EnteteFiemap>(b'f', 11);

const EXTENT_LAST: u32 = 0x1;
const EXTENT_UNKNOWN: u32 = 0x2;
const EXTENT_DELALLOC: u32 = 0x4;
const EXTENT_DATA_INLINE: u32 = 0x200;
const EXTENT_SHARED: u32 = 0x2000;

/// Toutes les étendues d'un fichier, par tranches. `None` si l'appel est
/// refusé ou le fichier trop morcelé.
fn fiemap(fichier: &File) -> Option<Vec<Etendue>> {
    let mut etendues = Vec::new();
    let mut debut = 0u64;
    loop {
        // `Box` : 7 Ko de réponses, rangés sur le tas plutôt que sur la pile.
        let mut requete = Box::new(RequeteFiemap {
            entete: EnteteFiemap {
                fm_start: debut,
                fm_length: u64::MAX - debut,
                // Pas de `FIEMAP_FLAG_SYNC` : jdd n'oblige pas le système à
                // écrire ce qui attend ; une étendue pas encore placée est
                // simplement comptée comme non partagée.
                fm_flags: 0,
                fm_mapped_extents: 0,
                fm_extent_count: PAR_APPEL as u32,
                fm_reserved: 0,
            },
            etendues: [EtendueFiemap::default(); PAR_APPEL],
        });
        // `unsafe` : Rust ne peut pas vérifier ce que le noyau fait de la
        // mémoire qu'on lui prête. C'est sûr ici : la structure a la forme
        // attendue par `FS_IOC_FIEMAP` et la place annoncée
        // (`fm_extent_count`) existe bien derrière l'en-tête.
        let resultat = unsafe {
            let appel = rustix::ioctl::Updater::<FS_IOC_FIEMAP, RequeteFiemap>::new(&mut requete);
            rustix::ioctl::ioctl(fichier, appel)
        };
        resultat.ok()?;
        let lues = (requete.entete.fm_mapped_extents as usize).min(PAR_APPEL);
        if lues == 0 {
            return Some(etendues);
        }
        let mut fin = false;
        for e in &requete.etendues[..lues] {
            let placee = e.fe_flags & (EXTENT_UNKNOWN | EXTENT_DELALLOC | EXTENT_DATA_INLINE) == 0;
            etendues.push(Etendue {
                physique: placee.then_some(e.fe_physical),
                longueur: e.fe_length,
                partagee: placee && e.fe_flags & EXTENT_SHARED != 0,
            });
            fin |= e.fe_flags & EXTENT_LAST != 0;
        }
        if etendues.len() > ETENDUES_MAX {
            return None;
        }
        let derniere = &requete.etendues[lues - 1];
        let suite = derniere.fe_logical.saturating_add(derniere.fe_length);
        if fin || suite <= debut {
            return Some(etendues);
        }
        debut = suite;
    }
}

// --- Part partagée d'un élément du panier (AUDIT P-1) ------------------------

/// Bornes de la mesure d'un élément : au-delà, on renonce plutôt que de
/// faire attendre (un `node_modules` peut compter 200 000 fichiers).
#[derive(Debug, Clone, Copy)]
pub struct Bornes {
    pub fichiers: usize,
    pub duree: std::time::Duration,
}

impl Bornes {
    /// 20 000 fichiers ou 2 s par élément (validé le 2026-12-21).
    pub const PANIER: Bornes = Bornes {
        fichiers: 20_000,
        duree: std::time::Duration::from_secs(2),
    };
}

/// Ce qu'on sait du partage des blocs d'un élément (fichier ou dossier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Rien de partagé, ou système de fichiers sans partage possible (ext4,
    /// f2fs, FAT…) : la place entière sera libérée.
    Aucune,
    /// Octets occupés par des blocs partagés avec autre chose : un
    /// instantané (btrfs, APFS), une copie reflink, un outil de
    /// déduplication. `FIEMAP` ne dit pas avec quoi : ils ne seront
    /// peut-être pas libérés.
    Partagee(u64),
    /// Pas vérifiable : ZFS, appel refusé, ou élément trop gros pour les
    /// bornes.
    NonVerifiee,
}

/// La part partagée des blocs de `chemin`, fichier ou dossier (parcouru sans
/// suivre les liens symboliques, sans changer de système de fichiers).
/// Ne lit jamais le contenu : une question `FIEMAP` par fichier.
#[cfg(unix)]
pub fn part_partagee(chemin: &std::path::Path, bornes: Bornes) -> Part {
    use std::os::unix::fs::MetadataExt;
    let Ok(racine) = std::fs::symlink_metadata(chemin) else {
        return Part::NonVerifiee;
    };
    if !possible(chemin) {
        return Part::Aucune;
    }
    let depart = std::time::Instant::now();
    let mut partage = 0u64;
    let mut fichiers = 0usize;
    // Parcours en largeur sans récursion (même raison que AUDIT L2-3 :
    // une arborescence très profonde ne doit pas épuiser la pile).
    let mut a_voir = vec![(chemin.to_path_buf(), racine)];
    while let Some((chemin, meta)) = a_voir.pop() {
        if depart.elapsed() > bornes.duree {
            return Part::NonVerifiee;
        }
        if meta.is_dir() {
            let Ok(entrees) = std::fs::read_dir(&chemin) else {
                return Part::NonVerifiee;
            };
            for entree in entrees {
                let Ok(entree) = entree else {
                    return Part::NonVerifiee;
                };
                let Ok(meta_fille) = entree.metadata() else {
                    return Part::NonVerifiee;
                };
                // Un autre système de fichiers monté dessous : pas concerné.
                if meta_fille.dev() == meta.dev() {
                    a_voir.push((entree.path(), meta_fille));
                }
            }
            continue;
        }
        if !meta.is_file() || meta.blocks() == 0 {
            continue;
        }
        fichiers += 1;
        if fichiers > bornes.fichiers {
            return Part::NonVerifiee;
        }
        let Ok(fichier) = ouvrir_pour_fiemap(&chemin) else {
            return Part::NonVerifiee;
        };
        // `blocks()` compte des blocs de 512 octets, quel que soit le
        // système de fichiers.
        let disque = meta.blocks().saturating_mul(512);
        match relever(&fichier) {
            Blocs::Prives => {}
            Blocs::NonVerifiables => return Part::NonVerifiee,
            Blocs::Privee(privee) => partage += disque.saturating_sub(privee),
            Blocs::Etendues(etendues) => partage += part_des_etendues(&etendues, disque),
        }
    }
    if partage == 0 {
        Part::Aucune
    } else {
        Part::Partagee(partage)
    }
}

#[cfg(not(unix))]
pub fn part_partagee(_chemin: &std::path::Path, _bornes: Bornes) -> Part {
    Part::Aucune
}

/// Les octets occupés par les étendues partagées d'un fichier qui occupe
/// `disque` octets : en proportion, à cause des étendues compressées de
/// btrfs (voir en tête).
fn part_des_etendues(etendues: &[Etendue], disque: u64) -> u64 {
    let total: u64 = etendues.iter().map(|e| e.longueur).sum();
    let partagee: u64 = etendues
        .iter()
        .filter(|e| e.partagee && e.physique.is_some())
        .map(|e| e.longueur)
        .sum();
    if total == 0 {
        return 0;
    }
    (disque as u128 * partagee as u128 / total as u128) as u64
}

/// Ouvre un fichier pour `FIEMAP` : sans suivre de lien, sans bloquer (un
/// tube nommé mis à la place entre-temps ne doit pas figer la mesure), sans
/// changer la date d'ouverture quand c'est permis.
#[cfg(unix)]
fn ouvrir_pour_fiemap(chemin: &std::path::Path) -> std::io::Result<File> {
    use rustix::fs::OFlags;
    use std::os::unix::fs::OpenOptionsExt;
    let ouvrir = |drapeaux: OFlags| {
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(drapeaux.bits() as i32)
            .open(chemin)
    };
    let base = OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let fichier = match crate::plateforme::SANS_DATE_D_OUVERTURE {
        Some(sans_date) => match ouvrir(base | sans_date) {
            // `EPERM` : pas propriétaire ; on ouvre quand même (FIEMAP ne
            // lit pas le contenu, la date ne change pas pour autant).
            Err(e) if e.raw_os_error() == Some(rustix::io::Errno::PERM.raw_os_error()) => {
                ouvrir(base)?
            }
            resultat => resultat?,
        },
        None => ouvrir(base)?,
    };
    // Changé entre-temps en autre chose qu'un fichier ordinaire : on refuse.
    if !fichier.metadata()?.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(fichier)
}

// --- Calcul ------------------------------------------------------------------

/// Un exemplaire, vu par le calcul : sa place occupée et ses blocs.
#[derive(Debug, Clone, Copy)]
pub struct Exemplaire<'a> {
    pub disque: u64,
    pub blocs: &'a Blocs,
}

/// Ce que libère la suppression d'une partie des exemplaires.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mesure {
    /// Place occupée par ceux qui partent, comme si rien n'était partagé.
    pub brut: u64,
    /// Part de `brut` partagée avec ce qui reste (ou comptée deux fois entre
    /// ceux qui partent) : elle ne sera pas libérée.
    pub commun: u64,
    /// Une partie de ce qui part est partagée avec autre chose (instantané,
    /// fichier hors du groupe) : peut-être pas libérée non plus.
    pub incertain: bool,
    /// Le partage n'a pas pu être vérifié pour l'un d'eux (ZFS…).
    pub non_verifiable: bool,
    /// Mesuré par APFS : on sait combien est partagé, pas avec quoi ; et
    /// `incertain` veut dire que le gain peut être **plus grand**.
    pub apfs: bool,
}

impl Mesure {
    /// Ce qui sera libéré.
    pub fn libere(&self) -> u64 {
        self.brut.saturating_sub(self.commun)
    }
}

/// Ce que libère la suppression de `partent` quand `restent` sont gardés.
pub fn mesurer(partent: &[Exemplaire], restent: &[Exemplaire]) -> Mesure {
    let mut mesure = Mesure::default();
    let intervalles = |blocs: &Blocs| -> Vec<(u64, u64)> {
        match blocs {
            Blocs::Etendues(e) => e
                .iter()
                .filter_map(|e| e.physique.map(|p| (p, p.saturating_add(e.longueur))))
                .collect(),
            _ => Vec::new(),
        }
    };
    let gardes = fusionner(restent.iter().flat_map(|x| intervalles(x.blocs)).collect());
    for x in partent.iter().chain(restent) {
        mesure.non_verifiable |= *x.blocs == Blocs::NonVerifiables;
    }

    // APFS : chaque copie qui part libère sa place privée.
    let mut partagees = 0;
    for x in partent {
        if let Blocs::Privee(privee) = x.blocs {
            mesure.apfs = true;
            let privee = (*privee).min(x.disque);
            mesure.commun += x.disque - privee;
            if privee < x.disque {
                partagees += 1;
            }
        }
    }
    // Deux copies qui partent et partagent des blocs : peut-être entre
    // elles, et ces blocs-là seraient libérés aussi.
    mesure.incertain |= partagees >= 2;

    // Ce qui part, mesuré (étendues connues) et le reste.
    let mut connus_disque = 0u64;
    let mut longueur_totale = 0u64;
    let mut partis = Vec::new();
    for x in partent {
        mesure.brut += x.disque;
        if let Blocs::Etendues(e) = x.blocs {
            connus_disque += x.disque;
            longueur_totale += e.iter().map(|e| e.longueur).sum::<u64>();
            partis.extend(intervalles(x.blocs));
        }
    }
    if longueur_totale == 0 {
        return mesure;
    }
    // Longueur physique réellement rendue : ce qui part, une seule fois,
    // moins ce qui reste.
    let union_partis = fusionner(partis);
    let rendue = longueur(&soustraire(&union_partis, &gardes))
        // Les étendues non placées ne partagent rien : rendues en entier.
        + non_placees(partent);
    let gardee = longueur_totale.saturating_sub(rendue);
    // En proportion de la place occupée (étendues compressées, voir en tête).
    mesure.commun = (connus_disque as u128 * gardee as u128 / longueur_totale as u128) as u64;

    // Incertain : une étendue partagée, ni gardée ni comptée deux fois parmi
    // celles qui partent, est partagée avec autre chose.
    for (i, x) in partent.iter().enumerate() {
        let Blocs::Etendues(etendues) = x.blocs else {
            continue;
        };
        let autres = fusionner(
            partent
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .flat_map(|(_, y)| intervalles(y.blocs))
                .chain(gardes.iter().copied())
                .collect(),
        );
        mesure.incertain |= etendues.iter().any(|e| {
            e.partagee
                && e.physique.is_some_and(|p| {
                    longueur(&soustraire(&[(p, p.saturating_add(e.longueur))], &autres)) > 0
                })
        });
    }
    mesure
}

fn non_placees(exemplaires: &[Exemplaire]) -> u64 {
    exemplaires
        .iter()
        .filter_map(|x| match x.blocs {
            Blocs::Etendues(e) => Some(e),
            _ => None,
        })
        .flatten()
        .filter(|e| e.physique.is_none())
        .map(|e| e.longueur)
        .sum()
}

/// Range des intervalles `[début, fin)` et réunit ceux qui se touchent.
fn fusionner(mut intervalles: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    intervalles.retain(|(a, b)| a < b);
    intervalles.sort_unstable();
    let mut fusion: Vec<(u64, u64)> = Vec::with_capacity(intervalles.len());
    for (a, b) in intervalles {
        match fusion.last_mut() {
            Some(dernier) if a <= dernier.1 => dernier.1 = dernier.1.max(b),
            _ => fusion.push((a, b)),
        }
    }
    fusion
}

fn longueur(intervalles: &[(u64, u64)]) -> u64 {
    intervalles.iter().map(|(a, b)| b - a).sum()
}

/// `a` privé de `b` ; tous deux rangés et réunis (voir [`fusionner`]).
fn soustraire(a: &[(u64, u64)], b: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut reste = Vec::new();
    let mut j = 0;
    for &(mut debut, fin) in a {
        // Les intervalles de `b` finis avant celui-ci ne servent plus.
        while j < b.len() && b[j].1 <= debut {
            j += 1;
        }
        let mut k = j;
        while k < b.len() && b[k].0 < fin {
            if b[k].0 > debut {
                reste.push((debut, b[k].0));
            }
            debut = debut.max(b[k].1);
            k += 1;
        }
        if debut < fin {
            reste.push((debut, fin));
        }
    }
    reste
}

#[cfg(test)]
mod tests {
    use super::*;

    fn etendue(physique: u64, longueur: u64, partagee: bool) -> Etendue {
        Etendue {
            physique: Some(physique),
            longueur,
            partagee,
        }
    }

    fn blocs(e: &[(u64, u64, bool)]) -> Blocs {
        Blocs::Etendues(e.iter().map(|&(p, l, s)| etendue(p, l, s)).collect())
    }

    fn x(disque: u64, blocs: &Blocs) -> Exemplaire<'_> {
        Exemplaire { disque, blocs }
    }

    #[test]
    fn deux_copies_ordinaires_liberent_toute_la_place_de_celle_qui_part() {
        let (a, b) = (blocs(&[(0, 100, false)]), blocs(&[(1000, 100, false)]));
        let m = mesurer(&[x(100, &b)], &[x(100, &a)]);
        assert_eq!(m.libere(), 100);
        assert!(!m.incertain && !m.non_verifiable);
    }

    #[test]
    fn une_copie_reflink_entiere_ne_libere_rien() {
        let a = blocs(&[(0, 100, true)]);
        let b = blocs(&[(0, 100, true)]);
        let m = mesurer(&[x(100, &b)], &[x(100, &a)]);
        assert_eq!((m.brut, m.commun, m.libere()), (100, 100, 0));
        assert!(!m.incertain, "partagée avec la copie gardée : certain");
    }

    #[test]
    fn une_copie_reflink_modifiee_en_partie_libere_la_partie_modifiee() {
        // 3 étendues sur 4 encore communes : un quart rendu.
        let a = blocs(&[(0, 400, true)]);
        let b = blocs(&[(0, 300, true), (5000, 100, false)]);
        let m = mesurer(&[x(400, &b)], &[x(400, &a)]);
        assert_eq!(m.libere(), 100);
    }

    #[test]
    fn deux_copies_qui_partent_et_partagent_entre_elles_sont_comptees_une_fois() {
        // b et c partagent leurs blocs, pas avec a qui reste.
        let a = blocs(&[(0, 100, false)]);
        let b = blocs(&[(1000, 100, true)]);
        let c = blocs(&[(1000, 100, true)]);
        let m = mesurer(&[x(100, &b), x(100, &c)], &[x(100, &a)]);
        assert_eq!((m.brut, m.libere()), (200, 100));
        assert!(!m.incertain);
    }

    #[test]
    fn une_etendue_partagee_avec_autre_chose_rend_le_gain_incertain() {
        // Partagée, mais avec rien du groupe : un instantané, par exemple.
        let a = blocs(&[(0, 100, false)]);
        let b = blocs(&[(1000, 100, true)]);
        let m = mesurer(&[x(100, &b)], &[x(100, &a)]);
        assert_eq!(m.libere(), 100, "le gain affiché reste entier");
        assert!(m.incertain);
    }

    #[test]
    fn sans_partage_possible_tout_est_libere_comme_avant() {
        let m = mesurer(&[x(100, &Blocs::Prives)], &[x(100, &Blocs::Prives)]);
        assert_eq!(m.libere(), 100);
        assert!(!m.incertain && !m.non_verifiable);
    }

    #[test]
    fn un_systeme_illisible_est_annonce_sans_rien_retirer() {
        let a = blocs(&[(0, 100, true)]);
        let m = mesurer(&[x(100, &Blocs::NonVerifiables)], &[x(100, &a)]);
        assert_eq!(m.libere(), 100);
        assert!(m.non_verifiable);
    }

    #[test]
    fn la_part_commune_suit_la_place_occupee_pour_une_etendue_compressee() {
        // 400 octets décrits, 100 occupés (compressés) ; moitié commune.
        let a = blocs(&[(0, 200, true)]);
        let b = blocs(&[(0, 200, true), (1000, 200, false)]);
        let m = mesurer(&[x(100, &b)], &[x(100, &a)]);
        assert_eq!(m.libere(), 50);
    }

    #[test]
    fn une_etendue_pas_encore_placee_compte_comme_rendue() {
        let a = blocs(&[(0, 100, true)]);
        let b = Blocs::Etendues(vec![
            etendue(0, 100, true),
            Etendue {
                physique: None,
                longueur: 100,
                partagee: false,
            },
        ]);
        let m = mesurer(&[x(200, &b)], &[x(100, &a)]);
        assert_eq!(m.libere(), 100);
    }

    #[test]
    fn les_blocs_d_un_dossier_reunissent_ceux_de_ses_fichiers() {
        assert_eq!(Blocs::reunir([Blocs::Prives, Blocs::Prives]), Blocs::Prives);
        assert_eq!(
            Blocs::reunir([blocs(&[(0, 1, false)]), Blocs::NonVerifiables]),
            Blocs::NonVerifiables
        );
        assert_eq!(
            Blocs::reunir([
                blocs(&[(0, 1, false)]),
                Blocs::Prives,
                blocs(&[(5, 1, true)])
            ]),
            blocs(&[(0, 1, false), (5, 1, true)])
        );
    }

    #[test]
    fn soustraire_des_intervalles() {
        let a = fusionner(vec![(0, 10), (20, 30)]);
        let b = fusionner(vec![(5, 25)]);
        assert_eq!(soustraire(&a, &b), vec![(0, 5), (25, 30)]);
        assert_eq!(soustraire(&a, &[]), a);
        assert_eq!(soustraire(&a, &[(0, 100)]), vec![]);
        assert_eq!(
            fusionner(vec![(5, 8), (0, 5), (7, 9), (3, 3)]),
            vec![(0, 9)]
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn les_systemes_de_fichiers_sont_reconnus() {
        use numeros::*;
        assert_eq!(genre(BTRFS), Genre::Mesurable);
        assert_eq!(genre(XFS), Genre::Mesurable);
        assert_eq!(genre(ZFS), Genre::Illisible);
        assert_eq!(genre(0xef53), Genre::SansPartage, "ext4");
    }

    #[test]
    fn un_fichier_ordinaire_du_disque_de_test_se_releve() {
        // Dossier temporaire : ext4, tmpfs, btrfs ou XFS selon la machine.
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("f");
        std::fs::write(&chemin, vec![7u8; 64 * 1024]).unwrap();
        let fichier = File::open(&chemin).unwrap();
        match relever(&fichier) {
            Blocs::Prives | Blocs::NonVerifiables => {}
            Blocs::Etendues(e) => assert!(!e.is_empty()),
            // APFS : un fichier tout juste écrit n'est partagé avec rien.
            Blocs::Privee(p) => assert!(p > 0),
        }
    }

    #[test]
    fn apfs_une_copie_clonee_ne_libere_que_sa_place_privee() {
        // Un clone intact : rien à lui seul ; puis un clone modifié sur
        // 30 Ko de ses 100.
        let (gardee, clone, modifie) = (Blocs::Privee(0), Blocs::Privee(0), Blocs::Privee(30));
        let m = mesurer(&[x(100, &clone)], &[x(100, &gardee)]);
        assert_eq!((m.brut, m.commun, m.libere()), (100, 100, 0));
        assert!(m.apfs && !m.incertain);
        let m = mesurer(&[x(100, &modifie)], &[x(100, &gardee)]);
        assert_eq!(m.libere(), 30);
        // Une vraie copie : tout est privé.
        let copie = Blocs::Privee(100);
        assert_eq!(mesurer(&[x(100, &copie)], &[x(100, &gardee)]).libere(), 100);
    }

    #[test]
    fn apfs_deux_clones_qui_partent_rendent_le_gain_incertain_vers_le_haut() {
        let (a, b, c) = (Blocs::Privee(100), Blocs::Privee(0), Blocs::Privee(0));
        let m = mesurer(&[x(100, &b), x(100, &c)], &[x(100, &a)]);
        // Peut-être clones l'un de l'autre : leurs blocs partiraient aussi.
        assert_eq!(m.libere(), 0);
        assert!(m.incertain && m.apfs);
        // Une seule copie partagée parmi celles qui partent : certain.
        let d = Blocs::Privee(100);
        assert!(!mesurer(&[x(100, &b), x(100, &d)], &[x(100, &a)]).incertain);
    }

    #[test]
    fn apfs_une_place_privee_plus_grande_que_la_taille_est_bornee() {
        let (a, b) = (Blocs::Privee(4096), Blocs::Privee(8192));
        assert_eq!(mesurer(&[x(4096, &b)], &[x(4096, &a)]).libere(), 4096);
    }

    #[test]
    fn apfs_les_places_privees_d_un_dossier_s_additionnent() {
        assert_eq!(
            Blocs::reunir([Blocs::Privee(10), Blocs::Privee(5)]),
            Blocs::Privee(15)
        );
        // Mêlées à un fichier d'un autre système : rien de sûr.
        assert_eq!(
            Blocs::reunir([Blocs::Privee(10), Blocs::Prives]),
            Blocs::NonVerifiables
        );
        assert_eq!(Blocs::reunir([Blocs::Prives, Blocs::Prives]), Blocs::Prives);
    }

    #[test]
    fn apfs_la_reponse_de_fgetattrlist_est_lue_seulement_si_fournie() {
        let mut reponse = [0u8; 32];
        reponse[0..4].copy_from_slice(&32u32.to_ne_bytes());
        reponse[24..32].copy_from_slice(&12_288i64.to_ne_bytes());
        // Taille présente, mais non signalée comme fournie.
        assert_eq!(lire_reponse_privee(&reponse), None);
        reponse[20..24].copy_from_slice(&8u32.to_ne_bytes());
        assert_eq!(lire_reponse_privee(&reponse), Some(12_288));
        reponse[24..32].copy_from_slice(&(-1i64).to_ne_bytes());
        assert_eq!(lire_reponse_privee(&reponse), None);
    }

    // --- Part partagée d'un élément du panier (AUDIT P-1) ---

    #[test]
    fn la_part_partagee_d_un_fichier_se_compte_en_proportion_de_sa_place() {
        // 100 octets d'étendues dont 25 partagés, fichier de 4 096 octets
        // sur le disque (compression btrfs) : le quart.
        let etendues = [etendue(0, 75, false), etendue(1000, 25, true)];
        assert_eq!(part_des_etendues(&etendues, 4096), 1024);
    }

    #[test]
    fn une_etendue_non_placee_ne_compte_pas_comme_partagee() {
        let etendues = [Etendue {
            physique: None,
            longueur: 100,
            partagee: true,
        }];
        assert_eq!(part_des_etendues(&etendues, 4096), 0);
        assert_eq!(part_des_etendues(&[], 4096), 0);
    }

    #[test]
    fn un_element_disparu_n_est_pas_verifie() {
        let dossier = tempfile::tempdir().unwrap();
        assert_eq!(
            part_partagee(&dossier.path().join("absent"), Bornes::PANIER),
            Part::NonVerifiee
        );
    }

    #[test]
    fn sans_partage_possible_rien_n_est_partage() {
        // Le dossier temporaire des tests est sur ext4 ou tmpfs ; sur btrfs
        // ou XFS (essai-root), la copie ordinaire ne partage rien non plus.
        let dossier = tempfile::tempdir().unwrap();
        std::fs::create_dir(dossier.path().join("cache")).unwrap();
        std::fs::write(dossier.path().join("cache/a"), vec![1u8; 8192]).unwrap();
        assert_eq!(
            part_partagee(&dossier.path().join("cache"), Bornes::PANIER),
            Part::Aucune
        );
    }
}

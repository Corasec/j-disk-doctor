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
    /// non vérifiables dès qu'un seul l'est.
    pub fn reunir(tous: impl IntoIterator<Item = Blocs>) -> Blocs {
        let mut etendues = Vec::new();
        let mut aucun = true;
        for blocs in tous {
            match blocs {
                Blocs::Prives => {}
                Blocs::NonVerifiables => return Blocs::NonVerifiables,
                Blocs::Etendues(e) => {
                    aucun = false;
                    etendues.extend(e);
                }
            }
        }
        if aucun {
            Blocs::Prives
        } else {
            Blocs::Etendues(etendues)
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
// Hors de Linux, seul `SansPartage` sert (pas de `FIEMAP`).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum Genre {
    /// Pas de blocs partagés possibles.
    SansPartage,
    /// Blocs partagés possibles, lisibles par `FIEMAP`.
    Mesurable,
    /// Blocs partagés possibles, illisibles.
    Illisible,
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

/// Ailleurs que sur Linux, `FIEMAP` n'existe pas : aucun partage connu
/// (APFS : `feat/macos-socle`, D-105).
#[cfg(not(target_os = "linux"))]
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

#[cfg(not(target_os = "linux"))]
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
    }
}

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
        }
    }
}

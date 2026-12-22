//! Suppression définitive d'éléments **de la corbeille** (D-12).
//!
//! C'est la seule suppression de l'outil, et elle ne vise que la corbeille :
//! un élément y passe toujours d'abord. On supprime l'élément de `files/`,
//! puis son `.trashinfo`.
//!
//! - Tout se fait par rapport à des dossiers ouverts, sans jamais suivre de
//!   lien : un lien dans la corbeille est supprimé, pas sa cible.
//! - On ne traverse pas de point de montage (S-5) : un disque, ou un dossier
//!   monté ailleurs (montage *bind*, même numéro de disque), dans l'élément
//!   arrête la suppression avant qu'elle commence (AUDIT L1-1).
//! - L'espace libéré est compté honnêtement (S-7) : un fichier qui a d'autres
//!   noms (liens physiques) ne libère rien ; sur btrfs ou ZFS, un instantané
//!   peut encore garder les données.

use crate::erreur::Traduite;
use std::ffi::{CString, OsStr};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, Stat};
use rustix::io::Errno;

use super::emplacement::Corbeille;
use crate::panier::Identite;
use crate::scan::montages::{self, Montage};

/// Systèmes de fichiers à instantanés (numéros donnés par `statfs`, Linux).
#[cfg(not(target_os = "macos"))]
const BTRFS: u32 = 0x9123_683E;
#[cfg(not(target_os = "macos"))]
const ZFS: u32 = 0x2FC1_2FC1;

/// L'espace rendu par une suppression.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bilan {
    /// Octets réellement rendus au disque.
    pub liberes: u64,
    /// Octets de fichiers qui ont d'autres noms ailleurs : rien n'est rendu.
    pub partages: u64,
    /// Sur btrfs ou ZFS : un instantané peut encore garder ces données.
    pub instantanes_possibles: bool,
}

impl std::ops::AddAssign for Bilan {
    fn add_assign(&mut self, autre: Self) {
        self.liberes += autre.liberes;
        self.partages += autre.partages;
        self.instantanes_possibles |= autre.instantanes_possibles;
    }
}

/// Supprime définitivement l'élément `nom` de la corbeille.
///
/// `identite` : si elle est donnée, l'élément doit l'avoir encore (un
/// renommage garde l'inode : c'est celle notée au scan). Sinon rien n'est fait.
///
/// En cas d'erreur en cours de route, le `.trashinfo` est gardé : ce qui reste
/// est toujours visible (et supprimable) dans la corbeille.
///
/// La table des montages est relue à chaque appel : un montage fait depuis
/// l'ouverture de la vue Corbeille compte aussi.
pub fn supprimer(
    corbeille: &Corbeille,
    nom: &OsStr,
    identite: Option<Identite>,
) -> Result<Bilan, String> {
    let montages = montages::lire()
        .map_err(|e| crate::textes::t().montages_illisibles_rien_supprime(&e.texte()))?;
    supprimer_selon(corbeille, nom, identite, &montages)
}

/// [`supprimer`], avec la table des montages donnée par l'appelant (les
/// essais s'en servent pour simuler une table où le montage manque).
pub fn supprimer_selon(
    corbeille: &Corbeille,
    nom: &OsStr,
    identite: Option<Identite>,
    montages: &[Montage],
) -> Result<Bilan, String> {
    super::disponible(crate::plateforme::corbeille_disponible())?;
    // S-5, d'abord par la table : un montage *bind* du même système de
    // fichiers a le même numéro de disque, seul son point le trahit. On
    // refuse avant d'avoir rien supprimé. Le chemin de la corbeille est
    // rendu canonique, comme les points de la table (sans lien).
    let dossier = std::fs::canonicalize(&corbeille.chemin_fichiers)
        .map_err(|e| crate::textes::t().corbeille_introuvable_court(&e.texte()))?;
    let chemin = dossier.join(nom);
    if let Some(point) = super::verifications::montages_dedans(&chemin, montages).first() {
        return Err(
            crate::textes::t().monte_dedans_rien_supprime(&crate::format::nom_affichable(
                &point.display().to_string(),
            )),
        );
    }
    let infos = match rustix::fs::statat(&corbeille.fichiers, nom, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(infos) => infos,
        Err(Errno::NOENT) => return Err(crate::textes::t().plus_dans_la_corbeille().into()),
        Err(e) => return Err(crate::textes::t().lecture_impossible(&e.texte())),
    };
    if let Some(identite) = identite
        && (crate::plateforme::peripherique(&infos), infos.st_ino)
            != (identite.peripherique, identite.inode)
    {
        return Err(crate::textes::t().plus_le_meme_rien_supprime().into());
    }

    let mut bilan = Bilan {
        instantanes_possibles: a_instantanes(&corbeille.fichiers),
        ..Bilan::default()
    };
    supprimer_entree(
        &corbeille.fichiers,
        nom,
        &infos,
        crate::plateforme::peripherique(&infos),
        &mut bilan,
    )?;

    let mut nom_info = nom.to_os_string();
    nom_info.push(".trashinfo");
    match rustix::fs::unlinkat(&corbeille.infos, &nom_info, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(bilan),
        Err(e) => Err(crate::textes::t().supprime_sans_trashinfo(&e.texte())),
    }
}

/// Supprime une entrée de `parent` (et tout son contenu si c'est un dossier).
///
/// **Sans récursion** (AUDIT L2-3) : une fonction qui s'appelle elle-même
/// pour chaque niveau ferait déborder la pile sur une arborescence très
/// profonde (des dizaines de milliers de niveaux), et le programme
/// s'arrêterait net. On garde à la place une pile explicite (`Vec`) des
/// dossiers ouverts, du plus haut au plus profond.
fn supprimer_entree(
    parent: &OwnedFd,
    nom: &OsStr,
    infos: &Stat,
    peripherique: u64,
    bilan: &mut Bilan,
) -> Result<(), String> {
    if !est_dossier(infos) {
        compter(infos, bilan);
        return rustix::fs::unlinkat(parent, nom, AtFlags::empty()).map_err(|e| erreur(nom, e));
    }
    let mut pile = vec![Niveau::ouvrir(parent, nom, infos, peripherique)?];
    // `while let` : tant que la pile n'est pas vide, on regarde le dossier
    // le plus profond.
    while let Some(haut) = pile.last_mut() {
        if let Some(sous) = haut.restants.pop() {
            let sous = OsStr::from_bytes(sous.as_bytes());
            let infos_sous = rustix::fs::statat(&haut.fd, sous, AtFlags::SYMLINK_NOFOLLOW)
                .map_err(|e| erreur(sous, e))?;
            if est_dossier(&infos_sous) {
                let niveau = Niveau::ouvrir(&haut.fd, sous, &infos_sous, haut.peripherique)?;
                pile.push(niveau);
            } else {
                compter(&infos_sous, bilan);
                rustix::fs::unlinkat(&haut.fd, sous, AtFlags::empty())
                    .map_err(|e| erreur(sous, e))?;
            }
            continue;
        }
        // Dossier vidé : on le retire de son parent (le niveau au-dessus,
        // ou `parent` pour le premier).
        let Some(vide) = pile.pop() else { break };
        compter(&vide.infos, bilan);
        let au_dessus = pile.last().map_or(parent, |n| &n.fd);
        let nom_vide = OsStr::from_bytes(vide.nom.as_bytes());
        // Un sous-volume btrfs vide se retire comme un dossier depuis
        // Linux 4.18 ; avant, le noyau refuse : le message dit quoi faire.
        rustix::fs::unlinkat(au_dessus, nom_vide, AtFlags::REMOVEDIR).map_err(|e| {
            if vide.sous_volume {
                crate::textes::t().sous_volume_a_supprimer_a_la_main(&affichable(nom_vide))
            } else {
                erreur(nom_vide, e)
            }
        })?;
    }
    Ok(())
}

fn est_dossier(infos: &Stat) -> bool {
    FileType::from_raw_mode(infos.st_mode) == FileType::Directory
}

/// Un dossier en cours de vidage : ouvert, avec les noms qu'il reste à
/// supprimer.
struct Niveau {
    fd: OwnedFd,
    /// Son nom dans le dossier au-dessus.
    nom: CString,
    infos: Stat,
    restants: Vec<CString>,
    /// Le numéro de disque attendu dedans : le sien.
    peripherique: u64,
    /// La racine d'un sous-volume btrfs imbriqué (AUDIT P-10).
    sous_volume: bool,
}

impl Niveau {
    /// Ouvre le dossier `nom` de `parent` après les gardes (S-5) et lit ses
    /// noms. On lit tous les noms d'abord, puis on supprime : modifier un
    /// dossier pendant qu'on le parcourt peut faire sauter des entrées.
    fn ouvrir(
        parent: &OwnedFd,
        nom: &OsStr,
        infos: &Stat,
        peripherique: u64,
    ) -> Result<Self, String> {
        // S-5, ensuite en chemin (un montage apparu pendant la suppression) :
        // racine d'un montage selon le noyau, ou autre numéro de disque.
        let monte = est_point_de_montage(parent, nom);
        if monte == Some(true) {
            return Err(crate::textes::t().monte_pendant_suppression(&affichable(nom)));
        }
        let sous_volume = crate::plateforme::peripherique(infos) != peripherique;
        if sous_volume {
            entrer_dans_un_sous_volume(parent, nom, infos, monte)?;
        }
        let fd = ouvrir_pour_vider(parent, nom, infos)?;
        let mut restants = Vec::new();
        let dossier = match Dir::read_from(&fd) {
            Ok(dossier) => dossier,
            Err(Errno::MFILE) => return Err(trop_profond()),
            Err(e) => return Err(crate::textes::t().lecture_impossible(&e.texte())),
        };
        for entree in dossier {
            let entree = entree.map_err(|e| crate::textes::t().lecture_impossible(&e.texte()))?;
            let sous = entree.file_name();
            if sous != c"." && sous != c".." {
                restants.push(sous.to_owned());
            }
        }
        Ok(Self {
            fd,
            nom: CString::new(nom.as_bytes()).map_err(|_| erreur(nom, Errno::INVAL))?,
            infos: *infos,
            restants,
            peripherique: crate::plateforme::peripherique(infos),
            sous_volume,
        })
    }
}

/// Le nom à montrer dans un message.
fn affichable(nom: &OsStr) -> String {
    crate::format::nom_affichable(&nom.to_string_lossy())
}

/// Un dossier d'un autre numéro de disque que son parent, dans ce qu'on
/// vide : on n'y entre que si c'est la racine d'un sous-volume btrfs
/// imbriqué, ordinaire (AUDIT P-10). Il fait alors partie de l'élément,
/// emporté avec lui par le renommage. La table des montages a déjà été lue
/// au départ (S-5) ; le noyau doit dire en plus que ce n'est pas un point
/// de montage (`monte`, `statx`, Linux 5.8). Un instantané arrête tout :
/// il se supprime avec l'outil qui l'a créé (snapper, Timeshift).
fn entrer_dans_un_sous_volume(
    parent: &OwnedFd,
    nom: &OsStr,
    infos: &Stat,
    monte: Option<bool>,
) -> Result<(), String> {
    use crate::scan::instantanes::{SousVolume, sous_volume};
    let t = crate::textes::t();
    let fd = rustix::fs::openat(
        parent,
        nom,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| erreur(nom, e))?;
    let ouvert = rustix::fs::fstat(&fd).map_err(|e| erreur(nom, e))?;
    if (crate::plateforme::peripherique(&ouvert), ouvert.st_ino)
        != (crate::plateforme::peripherique(infos), infos.st_ino)
    {
        return Err(t.change_pendant_suppression(&affichable(nom)));
    }
    match (sous_volume(&fd, ouvert.st_ino), monte) {
        (SousVolume::Ordinaire, Some(false)) => Ok(()),
        (SousVolume::Ordinaire, None) => Err(t.sous_volume_a_supprimer_a_la_main(&affichable(nom))),
        (SousVolume::Instantane, _) => Err(t.instantane_pendant_suppression(&affichable(nom))),
        _ => Err(t.monte_pendant_suppression(&affichable(nom))),
    }
}

/// Ouvre un sous-dossier pour le vider. Un dossier à nous en lecture seule
/// (fréquent dans les caches : modules Go, paquets…) est d'abord rendu
/// modifiable par nous seuls, sinon son contenu ne pourrait pas être supprimé.
///
/// Les droits sont changés **par le descripteur** du dossier ouvert, jamais
/// par son nom : si l'entrée était remplacée par un lien entre-temps, on ne
/// toucherait pas à la cible (AUDIT L1-4). L'identité ouverte doit être
/// celle qu'on vient de lire.
fn ouvrir_pour_vider(parent: &OwnedFd, nom: &OsStr, infos: &Stat) -> Result<OwnedFd, String> {
    let ouvrir = |drapeau: OFlags| {
        rustix::fs::openat(
            parent,
            nom,
            drapeau | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
    };
    // Sans droit de lecture, `O_RDONLY` échoue ; `O_PATH` (« seulement pour
    // s'y repérer ») ne demande aucun droit.
    let (fd, lisible) = match ouvrir(OFlags::RDONLY) {
        Ok(fd) => (fd, true),
        Err(Errno::ACCESS) => (
            ouvrir(crate::plateforme::REPERE_SEUL).map_err(|e| erreur(nom, e))?,
            false,
        ),
        Err(Errno::MFILE) => return Err(trop_profond()),
        Err(e) => return Err(erreur(nom, e)),
    };
    let ouvert = rustix::fs::fstat(&fd).map_err(|e| erreur(nom, e))?;
    if (crate::plateforme::peripherique(&ouvert), ouvert.st_ino)
        != (crate::plateforme::peripherique(infos), infos.st_ino)
    {
        return Err(crate::textes::t()
            .change_pendant_suppression(&crate::format::nom_affichable(&nom.to_string_lossy())));
    }
    let moi = rustix::process::geteuid().as_raw();
    if ouvert.st_uid != moi || ouvert.st_mode & 0o700 == 0o700 {
        return if lisible {
            Ok(fd)
        } else {
            Err(erreur(nom, Errno::ACCESS))
        };
    }
    let mode = Mode::from_raw_mode((ouvert.st_mode & 0o7777) | 0o700);
    if lisible {
        rustix::fs::fchmod(&fd, mode).map_err(|e| erreur(nom, e))?;
        return Ok(fd);
    }
    // Un descripteur `O_PATH` ne permet pas `fchmod` : on passe par son
    // lien dans `/proc/self/fd`, qui désigne exactement ce dossier ouvert.
    let lien = format!("/proc/self/fd/{}", fd.as_raw_fd());
    rustix::fs::chmod(lien.as_str(), mode).map_err(|e| erreur(nom, e))?;
    rustix::fs::open(
        lien.as_str(),
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| erreur(nom, e))
}

/// L'entrée `nom` de `parent` est-elle la racine d'un montage, *bind*
/// compris ? Le noyau le dit depuis Linux 5.8 (`statx`, attribut
/// `MOUNT_ROOT`) ; `None` s'il ne sait pas le dire, la table des montages
/// lue au début reste alors la seule garde.
#[cfg(target_os = "linux")]
pub(super) fn est_point_de_montage(parent: &OwnedFd, nom: &OsStr) -> Option<bool> {
    use rustix::fs::{StatxAttributes, StatxFlags};
    let infos = rustix::fs::statx(
        parent,
        nom,
        AtFlags::SYMLINK_NOFOLLOW | AtFlags::NO_AUTOMOUNT,
        StatxFlags::empty(),
    )
    .ok()?;
    // `then` : `Some(valeur)` si la condition est vraie, `None` sinon.
    infos
        .stx_attributes_mask
        .contains(StatxAttributes::MOUNT_ROOT)
        .then(|| infos.stx_attributes.contains(StatxAttributes::MOUNT_ROOT))
}

/// Ailleurs que sur Linux, `statx` n'existe pas : on ne sait pas le dire.
#[cfg(not(target_os = "linux"))]
pub(super) fn est_point_de_montage(_parent: &OwnedFd, _nom: &OsStr) -> Option<bool> {
    None
}

/// Le système de fichiers sait-il faire des instantanés (btrfs, ZFS) ?
// Le type de `f_type` dépend de l'architecture (`i64` ici, `i32` ou `u32`
// ailleurs) : la conversion est inutile sur x86_64 mais pas partout (D-23).
#[cfg(not(target_os = "macos"))]
#[allow(clippy::useless_conversion)]
fn a_instantanes(dossier: &OwnedFd) -> bool {
    // Les numéros tiennent sur 32 bits ; sur une machine 32 bits, celui de btrfs
    // arrive négatif dans un `i32` : on compare donc les 32 bits bas.
    rustix::fs::fstatfs(dossier).is_ok_and(|s| matches!(i64::from(s.f_type) as u32, BTRFS | ZFS))
}

/// macOS : APFS fait des instantanés (Time Machine en garde sur le disque).
#[cfg(target_os = "macos")]
fn a_instantanes(dossier: &OwnedFd) -> bool {
    rustix::fs::fstatfs(dossier).is_ok_and(|s| {
        s.f_fstypename
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| *c as u8)
            .eq(*b"apfs")
    })
}

/// Ajoute au bilan la place qu'occupe une entrée sur le disque.
fn compter(infos: &Stat, bilan: &mut Bilan) {
    // `st_blocks` compte des blocs de 512 octets, quelle que soit la taille
    // des blocs du système de fichiers.
    let octets = u64::try_from(infos.st_blocks).unwrap_or(0) * 512;
    let est_dossier = FileType::from_raw_mode(infos.st_mode) == FileType::Directory;
    if !est_dossier && infos.st_nlink > 1 {
        bilan.partages += octets;
    } else {
        bilan.liberes += octets;
    }
}

/// Plus de dossiers ouverts que le système n'en permet (AUDIT P-21).
fn trop_profond() -> String {
    crate::textes::t().trop_profond(crate::ressources::fichiers_ouverts())
}

fn erreur(nom: &OsStr, e: Errno) -> String {
    crate::textes::t().suppression_impossible(
        &crate::format::nom_affichable(&nom.to_string_lossy()),
        &crate::erreur::errno(e),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::emplacement;
    use super::*;
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::Path;
    use tempfile::TempDir;

    /// Une fausse corbeille avec l'élément `nom` (créé par `remplir`).
    fn corbeille_avec(tmp: &TempDir, nom: &str, remplir: impl FnOnce(&Path)) -> Corbeille {
        let dossier = tmp.path().join("Trash");
        let corbeille = emplacement::ouvrir_personnelle(&dossier).unwrap();
        remplir(&dossier.join("files").join(nom));
        fs::write(
            dossier.join("info").join(format!("{nom}.trashinfo")),
            "[Trash Info]\n",
        )
        .unwrap();
        corbeille
    }

    #[test]
    fn un_dossier_et_son_trashinfo_sont_supprimes() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "cache", |p| {
            fs::create_dir_all(p.join("a/b")).unwrap();
            fs::write(p.join("a/b/f"), vec![1; 10_000]).unwrap();
        });

        let bilan = supprimer(&corbeille, OsStr::new("cache"), None).unwrap();

        assert!(!tmp.path().join("Trash/files/cache").exists());
        assert!(!tmp.path().join("Trash/info/cache.trashinfo").exists());
        assert!(bilan.liberes >= 10_000, "{bilan:?}");
        assert_eq!(bilan.partages, 0);
    }

    #[test]
    fn un_lien_dans_la_corbeille_est_supprime_mais_pas_sa_cible() {
        let tmp = TempDir::new().unwrap();
        let precieux = tmp.path().join("precieux");
        fs::create_dir(&precieux).unwrap();
        fs::write(precieux.join("photo.jpg"), "x").unwrap();
        let corbeille = corbeille_avec(&tmp, "dossier", |p| {
            fs::create_dir(p).unwrap();
            std::os::unix::fs::symlink(&precieux, p.join("lien")).unwrap();
        });

        supprimer(&corbeille, OsStr::new("dossier"), None).unwrap();

        assert!(precieux.join("photo.jpg").exists());
    }

    #[test]
    fn un_fichier_avec_un_autre_nom_ne_libere_rien() {
        // Le même fichier a un second nom hors de la corbeille (lien physique).
        let tmp = TempDir::new().unwrap();
        let autre_nom = tmp.path().join("autre-nom.iso");
        let corbeille = corbeille_avec(&tmp, "image.iso", |p| {
            fs::write(p, vec![7; 50_000]).unwrap();
            fs::hard_link(p, &autre_nom).unwrap();
        });

        let bilan = supprimer(&corbeille, OsStr::new("image.iso"), None).unwrap();

        assert_eq!(bilan.liberes, 0);
        assert!(bilan.partages >= 50_000);
        assert!(autre_nom.exists());
    }

    #[test]
    fn un_dossier_en_lecture_seule_est_quand_meme_vide() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "mod", |p| {
            fs::create_dir_all(p.join("v1")).unwrap();
            fs::write(p.join("v1/go.mod"), "x").unwrap();
            fs::set_permissions(p.join("v1"), fs::Permissions::from_mode(0o555)).unwrap();
        });

        supprimer(&corbeille, OsStr::new("mod"), None).unwrap();

        assert!(!tmp.path().join("Trash/files/mod").exists());
    }

    #[test]
    fn un_dossier_sans_droit_de_lecture_est_quand_meme_vide() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "cache", |p| {
            fs::create_dir_all(p.join("secret")).unwrap();
            fs::write(p.join("secret/f"), "x").unwrap();
            // Traversable et modifiable, mais pas lisible.
            fs::set_permissions(p.join("secret"), fs::Permissions::from_mode(0o300)).unwrap();
        });

        supprimer(&corbeille, OsStr::new("cache"), None).unwrap();

        assert!(!tmp.path().join("Trash/files/cache").exists());
    }

    #[test]
    fn les_droits_ne_changent_que_sur_le_dossier_vu() {
        // `nom` désigne maintenant un autre dossier que celui lu (`infos`) :
        // rien n'est ouvert, aucun droit ne change.
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("lu")).unwrap();
        fs::create_dir(tmp.path().join("autre")).unwrap();
        fs::set_permissions(tmp.path().join("autre"), fs::Permissions::from_mode(0o500)).unwrap();
        let parent = rustix::fs::open(
            tmp.path(),
            OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
        )
        .unwrap();
        let infos_lu = rustix::fs::statat(&parent, "lu", AtFlags::SYMLINK_NOFOLLOW).unwrap();

        let resultat = ouvrir_pour_vider(&parent, OsStr::new("autre"), &infos_lu);

        assert!(resultat.unwrap_err().contains("a changé"));
        let mode = fs::metadata(tmp.path().join("autre"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o500);
        fs::set_permissions(tmp.path().join("autre"), fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn un_element_qui_n_a_plus_la_bonne_identite_est_garde() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "x", |p| fs::write(p, "x").unwrap());
        let meta = fs::metadata(tmp.path().join("Trash/files/x")).unwrap();
        let autre = Identite {
            peripherique: meta.dev(),
            inode: meta.ino() + 1,
            naissance: None,
        };

        let resultat = supprimer(&corbeille, OsStr::new("x"), Some(autre));

        assert!(resultat.is_err());
        assert!(tmp.path().join("Trash/files/x").exists());
        assert!(tmp.path().join("Trash/info/x.trashinfo").exists());
    }

    #[test]
    fn un_montage_dans_l_element_arrete_tout_avant_de_commencer() {
        // La table annonce un montage dans `photos/vacances` (montage *bind*,
        // même numéro de disque) : rien ne doit être supprimé, pas même le
        // fichier à côté.
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "photos", |p| {
            fs::create_dir_all(p.join("vacances")).unwrap();
            fs::write(p.join("a-cote.txt"), "x").unwrap();
        });
        let point = fs::canonicalize(tmp.path().join("Trash/files/photos/vacances")).unwrap();
        let montages = [Montage {
            peripherique: "0:42".into(),
            racine: "/home/ana/Images".into(),
            point,
            type_fs: "ext4".into(),
            source: "/dev/sda2".into(),
            options: "rw".into(),
        }];

        let erreur =
            supprimer_selon(&corbeille, OsStr::new("photos"), None, &montages).unwrap_err();

        assert!(erreur.contains("monté à l'intérieur"), "{erreur}");
        assert!(tmp.path().join("Trash/files/photos/a-cote.txt").exists());
        assert!(tmp.path().join("Trash/info/photos.trashinfo").exists());
    }

    #[test]
    fn un_dossier_ordinaire_n_est_pas_un_point_de_montage() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("d")).unwrap();
        let parent = rustix::fs::open(
            tmp.path(),
            OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
        )
        .unwrap();

        // `None` admis : noyau d'avant 5.8.
        assert_ne!(est_point_de_montage(&parent, OsStr::new("d")), Some(true));
    }

    /// Une arborescence de `niveaux` dossiers imbriqués, créée par rapport à
    /// des dossiers ouverts (un chemin aussi long serait refusé).
    pub(crate) fn imbriquer(racine: &Path, niveaux: usize) {
        fs::create_dir(racine).unwrap();
        let mut fd =
            rustix::fs::open(racine, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty()).unwrap();
        for _ in 0..niveaux {
            rustix::fs::mkdirat(&fd, "d", Mode::from_raw_mode(0o700)).unwrap();
            fd = rustix::fs::openat(&fd, "d", OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty())
                .unwrap();
        }
        let f = rustix::fs::openat(
            &fd,
            "f",
            OFlags::WRONLY | OFlags::CREATE,
            Mode::from_raw_mode(0o600),
        )
        .unwrap();
        rustix::io::write(&f, b"x").unwrap();
    }

    /// Relance ce test dans un processus à part, sous `ulimit -n 1024` (la
    /// limite courante des distributions) : changer la limite ici toucherait
    /// les autres tests qui tournent en même temps.
    fn sous_limite_1024(test: &str, variable: &str) -> std::process::Output {
        std::process::Command::new("sh")
            .arg("-c")
            .arg("ulimit -Sn 1024 && exec \"$0\" \"$@\"")
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture", "--test-threads=1"])
            .env(variable, "1")
            .output()
            .unwrap()
    }

    #[test]
    fn sous_la_limite_courante_1500_niveaux_se_vident_une_fois_la_limite_relevee() {
        if std::env::var_os("JDD_ENFANT_LIMITE").is_some() {
            // Dans le processus à part : comme au lancement de jdd.
            crate::ressources::relever_fichiers_ouverts();
            let tmp = TempDir::new().unwrap();
            let corbeille = corbeille_avec(&tmp, "profond", |p| imbriquer(p, 1500));
            let resultat = supprimer(&corbeille, OsStr::new("profond"), None);
            assert!(resultat.is_ok(), "{resultat:?}");
            assert!(!tmp.path().join("Trash/files/profond").exists());
            return;
        }
        let sortie = sous_limite_1024(
            "corbeille::vidage::tests::sous_la_limite_courante_1500_niveaux_se_vident_une_fois_la_limite_relevee",
            "JDD_ENFANT_LIMITE",
        );
        assert!(
            sortie.status.success(),
            "{}",
            String::from_utf8_lossy(&sortie.stdout)
        );
    }

    #[test]
    fn sans_limite_relevee_le_message_dit_que_c_est_trop_profond() {
        if std::env::var_os("JDD_ENFANT_SANS_RELEVER").is_some() {
            let tmp = TempDir::new().unwrap();
            let corbeille = corbeille_avec(&tmp, "profond", |p| imbriquer(p, 1500));
            let erreur = supprimer(&corbeille, OsStr::new("profond"), None).unwrap_err();
            assert!(erreur.contains("trop profondément"), "{erreur}");
            assert!(erreur.contains("ulimit -n"), "{erreur}");
            return;
        }
        let sortie = sous_limite_1024(
            "corbeille::vidage::tests::sans_limite_relevee_le_message_dit_que_c_est_trop_profond",
            "JDD_ENFANT_SANS_RELEVER",
        );
        assert!(
            sortie.status.success(),
            "{}",
            String::from_utf8_lossy(&sortie.stdout)
        );
    }

    #[test]
    fn une_arborescence_tres_profonde_est_videe_sans_deborder_la_pile() {
        // 900 niveaux dans un fil à la pile minuscule (64 Kio) : une
        // fonction récursive déborderait (AUDIT L2-3).
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "profond", |p| imbriquer(p, 900));

        let resultat = std::thread::Builder::new()
            .stack_size(64 * 1024)
            .spawn(move || supprimer(&corbeille, OsStr::new("profond"), None))
            .unwrap()
            .join()
            .unwrap();

        assert!(resultat.is_ok(), "{resultat:?}");
        assert!(!tmp.path().join("Trash/files/profond").exists());
    }

    #[test]
    fn un_element_absent_est_signale() {
        let tmp = TempDir::new().unwrap();
        let corbeille = corbeille_avec(&tmp, "x", |p| fs::write(p, "x").unwrap());

        let erreur = supprimer(&corbeille, OsStr::new("autre"), None).unwrap_err();

        assert!(erreur.contains("plus dans la corbeille"));
    }
}

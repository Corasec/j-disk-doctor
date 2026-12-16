//! Le contenu des corbeilles : lister, mesurer, restaurer (E4-7).
//!
//! On lit les corbeilles comme le font les gestionnaires de fichiers : chaque
//! élément de `files/` a sa description dans `info/<nom>.trashinfo` (chemin
//! d'origine, date). Un élément sans description est listé quand même, sans
//! origine connue : il peut être supprimé, pas restauré.

use crate::erreur::Traduite;
use std::ffi::{CString, OsStr, OsString};
use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStringExt;
use std::path::{Component, PathBuf};
use std::rc::Rc;

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;

use super::emplacement::{self, Corbeille};
use super::{Contexte, renommer};
use crate::scan::montages::{self, Categorie};

/// Une corbeille à lire, et la racine de son système de fichiers (les chemins
/// d'origine y sont relatifs) ; `None` pour la corbeille personnelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emplacement {
    pub dossier: PathBuf,
    pub racine: Option<PathBuf>,
}

/// Un élément de la corbeille.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntreeCorbeille {
    /// La corbeille qui le contient.
    pub corbeille: PathBuf,
    /// Son nom dans `files/`.
    pub nom: OsString,
    /// D'où il vient, si son `.trashinfo` est lisible.
    pub origine: Option<PathBuf>,
    /// Date de mise à la corbeille, telle qu'écrite (`2026-12-07T15:42:00`).
    pub date: Option<String>,
    /// Place occupée sur le disque.
    pub taille: u64,
    pub est_dossier: bool,
    /// Disque et inode lus avec la liste : le vidage les exige, pour ne
    /// jamais supprimer un autre élément arrivé depuis sous le même nom
    /// (AUDIT L1-6).
    pub identite: crate::panier::Identite,
}

/// Les corbeilles de l'utilisateur : la personnelle, puis celles des disques
/// locaux et amovibles montés (`.Trash/<uid>` et `.Trash-<uid>`), si elles existent.
pub fn corbeilles_connues(ctx: &Contexte) -> Vec<Emplacement> {
    let uid = rustix::process::geteuid().as_raw();
    let mut liste = vec![Emplacement {
        dossier: ctx.personnelle.clone(),
        racine: None,
    }];
    for montage in &ctx.montages {
        if !matches!(
            montages::categorie(montage),
            Categorie::DisqueLocal | Categorie::Amovible
        ) {
            continue;
        }
        let point = &montage.point;
        for dossier in [
            point.join(".Trash").join(uid.to_string()),
            point.join(format!(".Trash-{uid}")),
        ] {
            let deja = liste.iter().any(|e| e.dossier == dossier);
            if !deja && dossier.is_dir() {
                liste.push(Emplacement {
                    dossier,
                    racine: Some(point.clone()),
                });
            }
        }
    }
    liste
}

/// Tout le contenu de ces corbeilles, du plus récent au plus ancien.
/// Une corbeille absente ou suspecte (lien, autre propriétaire) est ignorée.
pub fn lister(emplacements: &[Emplacement]) -> Vec<EntreeCorbeille> {
    let mut entrees = Vec::new();
    for emplacement in emplacements {
        let Ok(corbeille) = emplacement::ouvrir_existante(&emplacement.dossier, None) else {
            continue;
        };
        for nom in noms(&corbeille.fichiers) {
            let Ok(infos) =
                rustix::fs::statat(&corbeille.fichiers, &nom, AtFlags::SYMLINK_NOFOLLOW)
            else {
                continue;
            };
            let (origine, date) = lire_info(&corbeille, &nom)
                .map(|(chemin, date)| (Some(absolu(chemin, emplacement)), date))
                .unwrap_or((None, None));
            entrees.push(EntreeCorbeille {
                corbeille: emplacement.dossier.clone(),
                taille: mesurer(
                    &corbeille.fichiers,
                    &nom,
                    crate::plateforme::peripherique(&infos),
                ),
                est_dossier: FileType::from_raw_mode(infos.st_mode) == FileType::Directory,
                identite: crate::panier::Identite {
                    peripherique: crate::plateforme::peripherique(&infos),
                    inode: infos.st_ino,
                    // Les entrées de la corbeille gardent leur propre
                    // vérification (L1-2) ; la naissance n'y sert pas.
                    naissance: None,
                },
                nom,
                origine,
                date,
            });
        }
    }
    // Les dates ISO se trient comme du texte ; `b` avant `a` : plus récent d'abord.
    entrees.sort_by(|a, b| b.date.cmp(&a.date));
    entrees
}

/// Remet un élément à son emplacement d'origine. Refuse d'écraser quoi que
/// ce soit : si un élément y porte déjà ce nom, rien ne bouge.
pub fn restaurer(entree: &EntreeCorbeille) -> Result<PathBuf, String> {
    super::disponible(crate::plateforme::CORBEILLE_DISPONIBLE)?;
    let origine = entree
        .origine
        .clone()
        .ok_or(crate::textes::t().origine_inconnue_trashinfo())?;
    let (Some(parent), Some(nom_origine)) = (origine.parent(), origine.file_name()) else {
        return Err(crate::textes::t().origine_invalide().into());
    };
    // `.` ou `..` dans un `.trashinfo` : écrit à la main ou par un autre
    // programme ; on ne restaure pas ailleurs que là où il est dit.
    if origine
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(crate::textes::t().origine_anormale().into());
    }
    // Comme pour la mise à la corbeille : aucun lien dans le chemin, ouvert
    // dossier par dossier.
    let fd_parent = super::ouvrir_sans_lien(parent).map_err(|e| match e {
        Errno::NOENT => crate::textes::t().dossier_origine_disparu().to_string(),
        Errno::NOTDIR | Errno::LOOP => crate::textes::t().dossier_origine_lien().into(),
        e => crate::textes::t().ouverture_origine_impossible(&e.texte()),
    })?;
    let corbeille = emplacement::ouvrir_existante(&entree.corbeille, None)
        .map_err(|e| crate::erreur::chaine(&e))?;

    renommer(&corbeille.fichiers, &entree.nom, &fd_parent, nom_origine).map_err(|e| match e {
        Errno::EXIST | Errno::NOTEMPTY => crate::textes::t().nom_deja_pris().to_string(),
        Errno::XDEV => crate::textes::t().origine_autre_disque().to_string(),
        Errno::NOENT => crate::textes::t().plus_dans_la_corbeille().to_string(),
        e => crate::textes::t().restauration_impossible(&e.texte()),
    })?;
    let mut nom_info = entree.nom.clone();
    nom_info.push(".trashinfo");
    let _ = rustix::fs::unlinkat(&corbeille.infos, &nom_info, AtFlags::empty());
    Ok(origine)
}

/// Les noms d'un dossier ouvert, sans `.` ni `..`.
fn noms(dossier: &OwnedFd) -> Vec<OsString> {
    let Ok(lecteur) = Dir::read_from(dossier) else {
        return Vec::new();
    };
    lecteur
        .flatten()
        .map(|e| e.file_name().to_owned())
        .filter(|n: &CString| n.as_c_str() != c"." && n.as_c_str() != c"..")
        .map(|n| OsString::from_vec(n.into_bytes()))
        .collect()
}

/// Lit `info/<nom>.trashinfo` : chemin d'origine (en octets) et date.
fn lire_info(corbeille: &Corbeille, nom: &OsStr) -> Option<(Vec<u8>, Option<String>)> {
    let mut nom_info = nom.to_os_string();
    nom_info.push(".trashinfo");
    let fd = rustix::fs::openat(
        &corbeille.infos,
        &nom_info,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    // Une description fait quelques lignes : on n'en lit jamais plus de 64 Kio.
    let mut texte = String::new();
    std::fs::File::from(fd)
        .take(64 * 1024)
        .read_to_string(&mut texte)
        .ok()?;
    analyser_info(&texte)
}

/// Analyse le texte d'un `.trashinfo`.
fn analyser_info(texte: &str) -> Option<(Vec<u8>, Option<String>)> {
    let mut lignes = texte.lines();
    if lignes.next()?.trim() != "[Trash Info]" {
        return None;
    }
    let mut chemin = None;
    let mut date = None;
    for ligne in lignes {
        if let Some(valeur) = ligne.strip_prefix("Path=") {
            chemin = decoder(valeur.trim());
        } else if let Some(valeur) = ligne.strip_prefix("DeletionDate=") {
            date = Some(valeur.trim().to_string());
        }
    }
    Some((chemin?, date))
}

/// Inverse de l'encodage « URL » : `%20` → espace, etc. `None` si mal formé.
fn decoder(texte: &str) -> Option<Vec<u8>> {
    let octets = texte.as_bytes();
    let mut sortie = Vec::with_capacity(octets.len());
    let mut i = 0;
    while i < octets.len() {
        if octets[i] == b'%' {
            let hex = std::str::from_utf8(octets.get(i + 1..i + 3)?).ok()?;
            sortie.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            sortie.push(octets[i]);
            i += 1;
        }
    }
    Some(sortie)
}

/// Chemin d'origine absolu : un chemin relatif l'est à la racine du disque.
fn absolu(octets: Vec<u8>, emplacement: &Emplacement) -> PathBuf {
    let chemin = PathBuf::from(OsString::from_vec(octets));
    match &emplacement.racine {
        Some(racine) if chemin.is_relative() => racine.join(chemin),
        _ => chemin,
    }
}

/// Place occupée par une entrée et tout son contenu, sans suivre de lien ni
/// changer de disque, ni entrer dans un montage *bind*.
///
/// Sans récursion (AUDIT L2-3) : une pile explicite des dossiers à lire, pour
/// ne jamais déborder la pile du programme sur une arborescence très profonde.
fn mesurer(parent: &OwnedFd, nom: &OsStr, peripherique: u64) -> u64 {
    // Une copie du descripteur (`try_clone`), pour la partager avec `Rc`.
    let Ok(parent) = parent.try_clone() else {
        return 0;
    };
    // Les entrées à mesurer : leur dossier, partagé (`Rc`, un compteur de
    // références : le dossier reste ouvert tant qu'une entrée en dépend), et
    // leur nom. On garde des noms en attente, pas des dossiers ouverts : un
    // dossier très large n'ouvre pas des milliers de descripteurs à la fois.
    let mut a_mesurer: Vec<(Rc<OwnedFd>, OsString)> = vec![(Rc::new(parent), nom.to_os_string())];
    let mut total = 0;
    while let Some((dossier, nom)) = a_mesurer.pop() {
        let Ok(infos) = rustix::fs::statat(&*dossier, &nom, AtFlags::SYMLINK_NOFOLLOW) else {
            continue;
        };
        total += u64::try_from(infos.st_blocks).unwrap_or(0) * 512;
        if FileType::from_raw_mode(infos.st_mode) == FileType::Directory
            && crate::plateforme::peripherique(&infos) == peripherique
            && super::vidage::est_point_de_montage(&dossier, &nom) != Some(true)
            && let Ok(sous) = rustix::fs::openat(
                &*dossier,
                &nom,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
        {
            let sous = Rc::new(sous);
            for nom_sous in noms(&sous) {
                a_mesurer.push((Rc::clone(&sous), nom_sous));
            }
        }
    }
    total
}

/// Pour les tests : la taille d'un chemin, mesurée comme dans la corbeille.
#[cfg(test)]
fn mesurer_chemin(chemin: &std::path::Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let parent = rustix::fs::open(
        chemin.parent().unwrap(),
        OFlags::RDONLY | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .unwrap();
    let dev = std::fs::symlink_metadata(chemin).unwrap().dev();
    mesurer(&parent, chemin.file_name().unwrap(), dev)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_arborescence_tres_profonde_est_mesuree_sans_deborder_la_pile() {
        let tmp = tempfile::TempDir::new().unwrap();
        let racine = tmp.path().join("profond");
        crate::corbeille::vidage::tests::imbriquer(&racine, 900);

        let taille = std::thread::Builder::new()
            .stack_size(64 * 1024)
            .spawn(move || mesurer_chemin(&racine))
            .unwrap()
            .join()
            .unwrap();

        assert!(taille >= 900 * 512, "{taille}");
    }

    #[test]
    fn un_trashinfo_est_lu_et_decode() {
        let (chemin, date) = analyser_info(
            "[Trash Info]\nPath=/home/ana/Mes%20photos/%C3%A9t%C3%A9\nDeletionDate=2026-12-07T15:42:00\n",
        )
        .unwrap();

        assert_eq!(chemin, "/home/ana/Mes photos/été".as_bytes());
        assert_eq!(date.as_deref(), Some("2026-12-07T15:42:00"));
    }

    #[test]
    fn un_trashinfo_mal_forme_est_ignore() {
        assert_eq!(analyser_info("Path=/x\n"), None, "pas d'en-tête");
        assert_eq!(
            analyser_info("[Trash Info]\nDeletionDate=x\n"),
            None,
            "pas de chemin"
        );
        assert_eq!(
            analyser_info("[Trash Info]\nPath=/a%2\n"),
            None,
            "% tronqué"
        );
        assert_eq!(
            analyser_info("[Trash Info]\nPath=/a%zz\n"),
            None,
            "% invalide"
        );
    }

    #[test]
    fn un_chemin_relatif_l_est_a_la_racine_du_disque() {
        let emplacement = Emplacement {
            dossier: "/mnt/data/.Trash-1000".into(),
            racine: Some("/mnt/data".into()),
        };

        assert_eq!(
            absolu(b"films/x.mkv".to_vec(), &emplacement),
            PathBuf::from("/mnt/data/films/x.mkv")
        );
        assert_eq!(
            absolu(b"/abs".to_vec(), &emplacement),
            PathBuf::from("/abs")
        );
    }

    #[test]
    fn la_mesure_ne_suit_pas_les_liens() {
        let tmp = tempfile::TempDir::new().unwrap();
        let gros = tmp.path().join("gros");
        std::fs::write(&gros, vec![1; 1_000_000]).unwrap();
        let dossier = tmp.path().join("d");
        std::fs::create_dir(&dossier).unwrap();
        std::os::unix::fs::symlink(&gros, dossier.join("lien")).unwrap();

        assert!(mesurer_chemin(&dossier) < 100_000);
        assert!(mesurer_chemin(&gros) >= 1_000_000);
    }
}

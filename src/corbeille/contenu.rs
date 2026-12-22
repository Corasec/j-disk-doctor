//! Le contenu des corbeilles : lister, mesurer, restaurer (E4-7).
//!
//! On lit les corbeilles comme le font les gestionnaires de fichiers : chaque
//! élément de `files/` a sa description dans `info/<nom>.trashinfo` (chemin
//! d'origine, date). Un élément sans description est listé quand même, sans
//! origine connue : il peut être supprimé, pas restauré.
//!
//! macOS (D-110) : la corbeille appartient au Finder ; seuls les éléments
//! que jdd y a mis, décrits **et** qui ont encore l'identité notée dans leur
//! description, sont listés. Le reste n'est jamais touché.

use crate::erreur::Traduite;
use std::ffi::{CString, OsStr, OsString};
use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf};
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
/// locaux et amovibles montés (`.Trash/<uid>` et `.Trash-<uid>` ; sur macOS
/// `.Trashes/<uid>`), si elles existent.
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
        let candidats = match crate::plateforme::ICI {
            crate::plateforme::Systeme::Linux => vec![
                point.join(".Trash").join(uid.to_string()),
                point.join(format!(".Trash-{uid}")),
            ],
            crate::plateforme::Systeme::Mac => vec![point.join(".Trashes").join(uid.to_string())],
        };
        for dossier in candidats {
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

/// Ajoute à `liste` les corbeilles où jdd a lui-même mis des éléments
/// ([`crate::journal::Journal::corbeilles_utilisees`]), si elles existent
/// encore et n'y sont pas déjà (AUDIT P-8). Ce sont celles qu'aucun point de
/// montage ne désigne : un sous-volume btrfs non monté à part a sa propre
/// corbeille à sa racine, car un renommage n'en sort pas.
pub fn ajouter_utilisees(liste: &mut Vec<Emplacement>, utilisees: &[PathBuf]) {
    for dossier in utilisees {
        let deja = liste.iter().any(|e| &e.dossier == dossier);
        if !deja && dossier.is_dir() {
            liste.push(Emplacement {
                dossier: dossier.clone(),
                racine: racine_d_apres_le_nom(crate::plateforme::ICI, dossier),
            });
        }
    }
}

/// La racine du système de fichiers d'une corbeille de partition, d'après
/// son nom : `<racine>/.Trash-<uid>` ou `<racine>/.Trash/<uid>` (macOS :
/// `<racine>/.Trashes/<uid>`). `None` pour une autre forme : celle d'une
/// corbeille personnelle, dont les chemins d'origine sont absolus.
fn racine_d_apres_le_nom(systeme: crate::plateforme::Systeme, dossier: &Path) -> Option<PathBuf> {
    let nom = |chemin: &Path| chemin.file_name().map(|n| n.as_bytes().to_vec());
    let parent = dossier.parent()?;
    let partage = match systeme {
        crate::plateforme::Systeme::Linux => {
            if nom(dossier)?.starts_with(b".Trash-") {
                return Some(parent.to_path_buf());
            }
            ".Trash"
        }
        crate::plateforme::Systeme::Mac => ".Trashes",
    };
    (nom(parent)? == partage.as_bytes())
        .then(|| parent.parent().map(Path::to_path_buf))
        .flatten()
}

/// Tout le contenu de ces corbeilles, du plus récent au plus ancien.
/// Une corbeille absente ou suspecte (lien, autre propriétaire) est ignorée.
pub fn lister(emplacements: &[Emplacement]) -> Vec<EntreeCorbeille> {
    lister_sur(
        crate::plateforme::ICI,
        &emplacement::descriptions_mac(),
        emplacements,
    )
}

/// [`lister`] pour `systeme` (les tests lisent ainsi une corbeille à la
/// manière de macOS).
pub(super) fn lister_sur(
    systeme: crate::plateforme::Systeme,
    descriptions_mac: &std::path::Path,
    emplacements: &[Emplacement],
) -> Vec<EntreeCorbeille> {
    let mut entrees = Vec::new();
    for emplacement in emplacements {
        let Ok(corbeille) = emplacement::ouvrir_existante_sur(
            systeme,
            descriptions_mac,
            &emplacement.dossier,
            None,
        ) else {
            continue;
        };
        // macOS : les noms décrits par jdd, pas tout le dossier du Finder.
        let noms_a_lire = if corbeille.seulement_decrits {
            noms(&corbeille.infos)
                .into_iter()
                .filter_map(|n| {
                    n.as_bytes()
                        .strip_suffix(b".trashinfo")
                        .map(|n| OsString::from_vec(n.to_vec()))
                })
                .collect()
        } else {
            noms(&corbeille.fichiers)
        };
        for nom in noms_a_lire {
            let Ok(infos) =
                rustix::fs::statat(&corbeille.fichiers, &nom, AtFlags::SYMLINK_NOFOLLOW)
            else {
                continue;
            };
            let description = lire_info(&corbeille, &nom);
            let decrite = description.as_ref().and_then(|d| d.identite);
            if corbeille.seulement_decrits
                && !decrite.is_some_and(|id| est_celui_decrit(&corbeille, &nom, &infos, &id))
            {
                // Pas (ou plus) l'élément mis par jdd : celui du Finder.
                continue;
            }
            let (origine, date) = description
                .map(|d| (Some(absolu(d.chemin, emplacement)), d.date))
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
                    // Sous Linux, les entrées de la corbeille gardent leur
                    // propre vérification (L1-2) ; sur macOS, la naissance
                    // notée par jdd sert à la restauration.
                    naissance: decrite.and_then(|id| id.naissance),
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
    super::disponible(crate::plateforme::corbeille_disponible())?;
    restaurer_sur(
        crate::plateforme::ICI,
        &emplacement::descriptions_mac(),
        entree,
    )
}

/// [`restaurer`] pour `systeme`, sans la garde de disponibilité (tests).
pub(super) fn restaurer_sur(
    systeme: crate::plateforme::Systeme,
    descriptions_mac: &std::path::Path,
    entree: &EntreeCorbeille,
) -> Result<PathBuf, String> {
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
    let corbeille =
        emplacement::ouvrir_existante_sur(systeme, descriptions_mac, &entree.corbeille, None)
            .map_err(|e| crate::erreur::chaine(&e))?;
    // macOS : l'élément doit être encore celui que jdd y a mis (un élément
    // du Finder arrivé depuis sous ce nom n'est jamais déplacé).
    let infos = rustix::fs::statat(&corbeille.fichiers, &entree.nom, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| crate::textes::t().plus_dans_la_corbeille().to_string())?;
    let attendue = if corbeille.seulement_decrits {
        lire_info(&corbeille, &entree.nom).and_then(|d| d.identite)
    } else {
        Some(entree.identite)
    };
    if !attendue.is_some_and(|id| {
        (id.peripherique, id.inode) == (entree.identite.peripherique, entree.identite.inode)
            && est_celui_decrit(&corbeille, &entree.nom, &infos, &id)
    }) {
        return Err(crate::textes::t().plus_dans_la_corbeille().into());
    }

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

/// Une description `.trashinfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Description {
    /// Chemin d'origine, en octets.
    chemin: Vec<u8>,
    date: Option<String>,
    /// macOS : identité de l'élément (`X-Jdd-Identite`).
    identite: Option<crate::panier::Identite>,
}

/// Lit `info/<nom>.trashinfo`.
fn lire_info(corbeille: &Corbeille, nom: &OsStr) -> Option<Description> {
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
fn analyser_info(texte: &str) -> Option<Description> {
    let mut lignes = texte.lines();
    if lignes.next()?.trim() != "[Trash Info]" {
        return None;
    }
    let mut chemin = None;
    let mut date = None;
    let mut identite = None;
    for ligne in lignes {
        if let Some(valeur) = ligne.strip_prefix("Path=") {
            chemin = decoder(valeur.trim());
        } else if let Some(valeur) = ligne.strip_prefix("DeletionDate=") {
            date = Some(valeur.trim().to_string());
        } else if let Some(valeur) = ligne.strip_prefix("X-Jdd-Identite=") {
            identite = lire_identite(valeur.trim());
        }
    }
    Some(Description {
        chemin: chemin?,
        date,
        identite,
    })
}

/// `<disque>:<inode>[:<naissance>]` ; `None` si mal formé.
fn lire_identite(texte: &str) -> Option<crate::panier::Identite> {
    let mut parties = texte.split(':');
    let peripherique = parties.next()?.parse().ok()?;
    let inode = parties.next()?.parse().ok()?;
    let naissance = match parties.next() {
        Some(n) => Some(n.parse().ok()?),
        None => None,
    };
    if parties.next().is_some() {
        return None;
    }
    Some(crate::panier::Identite {
        peripherique,
        inode,
        naissance,
    })
}

/// L'élément `nom` de la corbeille est-il celui que décrit `identite` ?
/// Disque et inode, puis naissance (un inode est vite redonné).
fn est_celui_decrit(
    corbeille: &Corbeille,
    nom: &OsStr,
    infos: &rustix::fs::Stat,
    identite: &crate::panier::Identite,
) -> bool {
    (crate::plateforme::peripherique(infos), infos.st_ino)
        == (identite.peripherique, identite.inode)
        && super::meme_naissance(&corbeille.fichiers, nom, identite)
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
        let d = analyser_info(
            "[Trash Info]\nPath=/home/ana/Mes%20photos/%C3%A9t%C3%A9\nDeletionDate=2026-12-07T15:42:00\n",
        )
        .unwrap();

        assert_eq!(d.chemin, "/home/ana/Mes photos/été".as_bytes());
        assert_eq!(d.date.as_deref(), Some("2026-12-07T15:42:00"));
        assert_eq!(d.identite, None);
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

    #[test]
    fn macos_l_identite_notee_dans_la_description_est_lue() {
        let d = analyser_info(
            "[Trash Info]\nPath=/Users/ana/x\nDeletionDate=2026-12-16T10:00:00\n\
             X-Jdd-Identite=16777233:4242\n",
        )
        .unwrap();
        let id = d.identite.unwrap();
        assert_eq!(
            (id.peripherique, id.inode, id.naissance),
            (16_777_233, 4242, None)
        );
        let complete = lire_identite("1:2:1765880000123456789").unwrap();
        assert_eq!(complete.naissance, Some(1_765_880_000_123_456_789));
        for abimee in ["12", "1:x", "1:2:3:4", "1:2:n"] {
            assert_eq!(lire_identite(abimee), None, "{abimee}");
        }
    }

    #[test]
    fn la_racine_d_une_corbeille_se_lit_dans_son_nom() {
        use crate::plateforme::Systeme::{Linux, Mac};
        let racine = |systeme, chemin: &str| racine_d_apres_le_nom(systeme, Path::new(chemin));
        assert_eq!(
            racine(Linux, "/mnt/d/projets/.Trash-1000"),
            Some("/mnt/d/projets".into())
        );
        assert_eq!(
            racine(Linux, "/mnt/d/projets/.Trash/1000"),
            Some("/mnt/d/projets".into())
        );
        assert_eq!(racine(Linux, "/home/ana/.local/share/Trash"), None);
        assert_eq!(
            racine(Mac, "/Volumes/Cle/.Trashes/501"),
            Some("/Volumes/Cle".into())
        );
        assert_eq!(racine(Mac, "/Users/ana/.Trash"), None);
    }

    #[test]
    fn une_corbeille_utilisee_s_ajoute_une_fois_si_elle_existe() {
        // Préparer : la personnelle déjà listée, une corbeille de
        // sous-volume qui existe, une qui a disparu.
        let tmp = tempfile::TempDir::new().unwrap();
        let personnelle = tmp.path().join("Trash");
        let sous_volume = tmp.path().join("projets/.Trash-1000");
        std::fs::create_dir_all(&personnelle).unwrap();
        std::fs::create_dir_all(&sous_volume).unwrap();
        let mut liste = vec![Emplacement {
            dossier: personnelle.clone(),
            racine: None,
        }];

        // Agir
        let disparue = tmp.path().join("ancienne/.Trash-1000");
        ajouter_utilisees(
            &mut liste,
            &[personnelle.clone(), sous_volume.clone(), disparue],
        );

        // Vérifier
        assert_eq!(liste.len(), 2);
        assert_eq!(liste[1].dossier, sous_volume);
        if crate::plateforme::ICI == crate::plateforme::Systeme::Linux {
            assert_eq!(liste[1].racine, Some(tmp.path().join("projets")));
        }
    }
}

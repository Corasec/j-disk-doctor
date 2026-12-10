//! Les restes d'une écriture de l'index interrompue (AUDIT L8-4).
//!
//! Un `kill -9`, une panne de courant ou un manque de mémoire pendant
//! l'écriture laissent :
//!
//! - `index.sqlite.tmp-<pid>` à côté de l'index (de la taille de l'index) ;
//! - le brouillon `jdd-<pid>-XXXXXX` dans le dossier temporaire.
//!
//! Ils sont retirés à l'écriture suivante, à quatre conditions : le nom est
//! exactement le nôtre, le processus `<pid>` n'existe plus, le reste a plus
//! d'une heure (un autre `jdd`, dans un conteneur qui partage le dossier
//! personnel, a d'autres numéros de processus : son écriture en cours ne
//! dure jamais une heure), et c'est un vrai fichier ou dossier à nous,
//! jamais un lien. Dans le dossier temporaire, partagé avec les autres
//! comptes, un brouillon n'est vidé que s'il ne contient que des fichiers.
//! Le tout au mieux : une erreur ici n'empêche jamais d'écrire l'index.

use std::ffi::OsStr;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rustix::fs::{AtFlags, FileType, Mode, OFlags};

/// L'âge à partir duquel un reste est retiré.
const AGE_MINIMUM: Duration = Duration::from_secs(3600);

/// Le début du nom des brouillons de ce processus (`jdd-<pid>-`).
pub(super) fn prefixe_brouillon() -> String {
    format!("jdd-{}-", std::process::id())
}

/// Retire les restes : `<nom>.tmp-<pid>` dans `dossier` (le dossier de
/// l'index, déjà ouvert et vérifié) et les brouillons `jdd-<pid>-…` de
/// `brouillons`.
pub(super) fn retirer(dossier: &OwnedFd, nom: &OsStr, brouillons: &Path) {
    retirer_fichiers_temporaires(dossier, nom);
    if let Ok(fd) = rustix::fs::open(
        brouillons,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        retirer_brouillons(&fd);
    }
}

fn retirer_fichiers_temporaires(dossier: &OwnedFd, nom: &OsStr) {
    let mut debut = nom.as_bytes().to_vec();
    debut.extend_from_slice(b".tmp-");
    for entree in noms(dossier) {
        let Some(pid) = numero_apres(&entree, &debut, b"") else {
            continue;
        };
        if abandonne(pid) && est_vieux(dossier, &entree, FileType::RegularFile) {
            let _ = rustix::fs::unlinkat(dossier, entree.as_slice(), AtFlags::empty());
        }
    }
}

fn retirer_brouillons(brouillons: &OwnedFd) {
    let moi = rustix::process::geteuid().as_raw();
    for entree in noms(brouillons) {
        let Some(pid) = numero_apres(&entree, b"jdd-", b"-") else {
            continue;
        };
        if !abandonne(pid) || !est_vieux(brouillons, &entree, FileType::Directory) {
            continue;
        }
        // Ouvert sans suivre de lien, puis vérifié : à nous seulement.
        let Ok(fd) = rustix::fs::openat(
            brouillons,
            entree.as_slice(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) else {
            continue;
        };
        if rustix::fs::fstat(&fd).map_or(true, |s| s.st_uid != moi) {
            continue;
        }
        let contenu = noms(&fd);
        let que_des_fichiers = contenu.iter().all(|n| {
            rustix::fs::statat(&fd, n.as_slice(), AtFlags::SYMLINK_NOFOLLOW)
                .is_ok_and(|s| FileType::from_raw_mode(s.st_mode) == FileType::RegularFile)
        });
        if !que_des_fichiers {
            continue;
        }
        for n in &contenu {
            let _ = rustix::fs::unlinkat(&fd, n.as_slice(), AtFlags::empty());
        }
        let _ = rustix::fs::unlinkat(brouillons, entree.as_slice(), AtFlags::REMOVEDIR);
    }
}

/// Les noms d'un dossier, sans `.` ni `..`.
fn noms(dossier: &impl AsFd) -> Vec<Vec<u8>> {
    let Ok(lecture) = rustix::fs::Dir::read_from(dossier) else {
        return Vec::new();
    };
    lecture
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_bytes().to_vec())
        .filter(|n| n != b"." && n != b"..")
        .collect()
}

/// `debut` + chiffres + `fin` (+ n'importe quoi si `fin` n'est pas vide) :
/// le numéro du milieu. `index.sqlite.tmp-123` → 123 ; `jdd-123-Ab9x` → 123.
fn numero_apres(nom: &[u8], debut: &[u8], fin: &[u8]) -> Option<u32> {
    let reste = nom.strip_prefix(debut)?;
    let chiffres = reste.iter().take_while(|c| c.is_ascii_digit()).count();
    let (numero, apres) = reste.split_at(chiffres);
    let fin_correcte = if fin.is_empty() {
        apres.is_empty()
    } else {
        apres.starts_with(fin)
    };
    if numero.is_empty() || !fin_correcte {
        return None;
    }
    std::str::from_utf8(numero).ok()?.parse().ok()
}

/// Le processus qui a laissé le reste n'existe plus (et ce n'est pas nous).
fn abandonne(pid: u32) -> bool {
    if pid == std::process::id() {
        return false;
    }
    let Some(pid) = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return false;
    };
    // `ESRCH` : aucun processus de ce numéro. `EPERM` : il existe (à un autre).
    matches!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH)
    )
}

/// L'entrée est du type attendu (jamais un lien) et a plus d'une heure.
fn est_vieux(dossier: &impl AsFd, nom: &[u8], attendu: FileType) -> bool {
    let Ok(infos) = rustix::fs::statat(dossier, nom, AtFlags::SYMLINK_NOFOLLOW) else {
        return false;
    };
    if FileType::from_raw_mode(infos.st_mode) != attendu {
        return false;
    }
    let modifie =
        SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(infos.st_mtime).unwrap_or(0));
    SystemTime::now()
        .duration_since(modifie)
        .is_ok_and(|age| age >= AGE_MINIMUM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Un numéro de processus qui n'existe pas : celui d'un enfant fini.
    fn pid_mort() -> u32 {
        let mut enfant = std::process::Command::new("true").spawn().unwrap();
        let pid = enfant.id();
        enfant.wait().unwrap();
        pid
    }

    fn vieillir(chemin: &Path) {
        let il_y_a_2_h = SystemTime::now() - Duration::from_secs(7200);
        fs::File::open(chemin)
            .unwrap()
            .set_modified(il_y_a_2_h)
            .unwrap();
    }

    fn ouvrir(dossier: &Path) -> OwnedFd {
        rustix::fs::open(dossier, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty()).unwrap()
    }

    #[test]
    fn le_numero_est_lu_seulement_dans_un_nom_exact() {
        assert_eq!(
            numero_apres(b"index.sqlite.tmp-123", b"index.sqlite.tmp-", b""),
            Some(123)
        );
        assert_eq!(
            numero_apres(b"index.sqlite.tmp-12a", b"index.sqlite.tmp-", b""),
            None
        );
        assert_eq!(
            numero_apres(b"index.sqlite.tmp-", b"index.sqlite.tmp-", b""),
            None
        );
        assert_eq!(numero_apres(b"jdd-42-Ab9x", b"jdd-", b"-"), Some(42));
        assert_eq!(
            numero_apres(b"jdd-Ab9xQz", b"jdd-", b"-"),
            None,
            "ancien nom, sans numéro"
        );
        assert_eq!(numero_apres(b"autre-42-x", b"jdd-", b"-"), None);
    }

    #[test]
    fn un_vieux_fichier_temporaire_d_un_processus_disparu_est_retire() {
        // Préparer
        let donnees = TempDir::new().unwrap();
        let brouillons = TempDir::new().unwrap();
        let mort = pid_mort();
        let abandonne = donnees.path().join(format!("index.sqlite.tmp-{mort}"));
        let recent = donnees
            .path()
            .join(format!("index.sqlite.tmp-{}", mort + 1));
        let vivant = donnees
            .path()
            .join(format!("index.sqlite.tmp-{}", std::process::id()));
        let index = donnees.path().join("index.sqlite");
        for f in [&abandonne, &recent, &vivant, &index] {
            fs::write(f, "x").unwrap();
        }
        for f in [&abandonne, &vivant, &index] {
            vieillir(f);
        }

        // Agir
        retirer(
            &ouvrir(donnees.path()),
            OsStr::new("index.sqlite"),
            brouillons.path(),
        );

        // Vérifier : seul le vieux reste d'un processus disparu est parti
        assert!(!abandonne.exists());
        assert!(
            recent.exists(),
            "moins d'une heure : peut-être une écriture en cours"
        );
        assert!(vivant.exists(), "le nôtre");
        assert!(index.exists());
    }

    #[test]
    fn un_lien_n_est_jamais_retire_ni_suivi() {
        let donnees = TempDir::new().unwrap();
        let brouillons = TempDir::new().unwrap();
        let cible = donnees.path().join("precieux");
        fs::write(&cible, "x").unwrap();
        vieillir(&cible);
        let lien = donnees
            .path()
            .join(format!("index.sqlite.tmp-{}", pid_mort()));
        std::os::unix::fs::symlink(&cible, &lien).unwrap();

        retirer(
            &ouvrir(donnees.path()),
            OsStr::new("index.sqlite"),
            brouillons.path(),
        );

        assert!(lien.symlink_metadata().is_ok());
        assert!(cible.exists());
    }

    #[test]
    fn un_vieux_brouillon_abandonne_est_vide_et_retire_sauf_s_il_contient_un_dossier() {
        // Préparer
        let donnees = TempDir::new().unwrap();
        let brouillons = TempDir::new().unwrap();
        let mort = pid_mort();
        let abandonne = brouillons.path().join(format!("jdd-{mort}-Ab9x"));
        fs::create_dir(&abandonne).unwrap();
        fs::write(abandonne.join("index.sqlite"), "x").unwrap();
        let etrange = brouillons.path().join(format!("jdd-{mort}-Zz00"));
        fs::create_dir_all(etrange.join("sous-dossier")).unwrap();
        let ancien_nom = brouillons.path().join("jdd-Qw12Er");
        fs::create_dir(&ancien_nom).unwrap();
        for d in [&abandonne, &etrange, &ancien_nom] {
            vieillir(d);
        }

        // Agir
        retirer(
            &ouvrir(donnees.path()),
            OsStr::new("index.sqlite"),
            brouillons.path(),
        );

        // Vérifier
        assert!(!abandonne.exists());
        assert!(
            etrange.join("sous-dossier").exists(),
            "contenu inattendu : laissé"
        );
        assert!(ancien_nom.exists(), "sans numéro : on ne sait pas, laissé");
    }
}

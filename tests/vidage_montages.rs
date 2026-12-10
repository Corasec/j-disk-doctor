//! Essais en root : de **vrais montages** dans la corbeille (AUDIT L1-1).
//!
//! Un montage demande les droits root : ces tests sont marqués `#[ignore]`,
//! un `cargo test` ordinaire ne les lance pas. Ils tournent :
//! - dans la CI, avec `sudo` (étape « Essais en root ») ;
//! - en local, dans un conteneur Docker jetable : `scripts/essai-root.sh`.
//!
//! Sans root, chacun s'arrête aussitôt en le disant.
//!
//! Le piège : un montage *bind* rend un dossier visible à un second endroit,
//! avec le **même numéro de disque**. Sans garde, vider la corbeille
//! effacerait le contenu du dossier d'origine, hors de la corbeille.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::corbeille::{self, Blocage, Contexte, emplacement, vidage};
use j_disk_doctor::panier::{Element, Identite};
use j_disk_doctor::scan::montages;
use tempfile::TempDir;

fn root() -> bool {
    let root = rustix::process::geteuid().is_root();
    if !root {
        eprintln!("pas root : essai sauté (voir scripts/essai-root.sh)");
    }
    root
}

/// Un montage *bind* de `source` sur `point`, démonté à la fin du test
/// (même s'il échoue : `Drop`).
struct Bind(PathBuf);

impl Bind {
    fn monter(source: &Path, point: &Path) -> Self {
        let ok = Command::new("mount")
            .arg("--bind")
            .arg(source)
            .arg(point)
            .status()
            .unwrap();
        assert!(ok.success(), "mount --bind a échoué");
        Bind(point.to_path_buf())
    }
}

impl Drop for Bind {
    fn drop(&mut self) {
        let _ = Command::new("umount").arg(&self.0).status();
    }
}

/// Un dossier précieux hors de la corbeille, et une corbeille dont l'élément
/// `dossier` contient un montage de ce dossier précieux.
struct Banc {
    tmp: TempDir,
    _bind: Bind,
}

impl Banc {
    fn nouveau() -> Self {
        let tmp = tempfile::Builder::new().prefix("jdd-").tempdir().unwrap();
        let precieux = tmp.path().join("Images");
        fs::create_dir(&precieux).unwrap();
        fs::write(precieux.join("photo.jpg"), "souvenir").unwrap();
        let point = tmp.path().join("Trash/files/dossier/montage");
        fs::create_dir_all(&point).unwrap();
        fs::write(tmp.path().join("Trash/files/dossier/a-cote.txt"), "x").unwrap();
        fs::create_dir_all(tmp.path().join("Trash/info")).unwrap();
        fs::write(
            tmp.path().join("Trash/info/dossier.trashinfo"),
            "[Trash Info]\n",
        )
        .unwrap();
        let bind = Bind::monter(&precieux, &point);
        Self { tmp, _bind: bind }
    }

    fn corbeille(&self) -> emplacement::Corbeille {
        emplacement::ouvrir_existante(&self.tmp.path().join("Trash"), None).unwrap()
    }

    fn photo(&self) -> PathBuf {
        self.tmp.path().join("Images/photo.jpg")
    }

    fn a_cote(&self) -> PathBuf {
        self.tmp.path().join("Trash/files/dossier/a-cote.txt")
    }
}

#[test]
#[ignore = "demande root : scripts/essai-root.sh"]
fn vider_un_element_qui_contient_un_montage_ne_supprime_rien() {
    if !root() {
        return;
    }
    let banc = Banc::nouveau();

    let erreur = vidage::supprimer(&banc.corbeille(), OsStr::new("dossier"), None).unwrap_err();

    assert!(erreur.contains("monté à l'intérieur"), "{erreur}");
    assert_eq!(fs::read_to_string(banc.photo()).unwrap(), "souvenir");
    assert!(banc.a_cote().exists(), "refus avant de rien supprimer");
}

#[test]
#[ignore = "demande root : scripts/essai-root.sh"]
fn un_montage_absent_de_la_table_est_quand_meme_vu_par_le_noyau() {
    // Deuxième garde : la table des montages ne le montre pas (montage fait
    // pendant la suppression) ; le noyau dit que c'est une racine de montage.
    if !root() {
        return;
    }
    let banc = Banc::nouveau();

    let erreur =
        vidage::supprimer_selon(&banc.corbeille(), OsStr::new("dossier"), None, &[]).unwrap_err();

    assert!(erreur.contains("suppression arrêtée"), "{erreur}");
    assert_eq!(fs::read_to_string(banc.photo()).unwrap(), "souvenir");
}

#[test]
#[ignore = "demande root : scripts/essai-root.sh"]
fn mettre_a_la_corbeille_un_dossier_qui_contient_un_montage_le_laisse_en_place() {
    if !root() {
        return;
    }
    let tmp = tempfile::Builder::new().prefix("jdd-").tempdir().unwrap();
    let precieux = tmp.path().join("Images");
    fs::create_dir(&precieux).unwrap();
    let projet = tmp.path().join("projet");
    fs::create_dir_all(projet.join("montage")).unwrap();
    let _bind = Bind::monter(&precieux, &projet.join("montage"));
    let meta = fs::symlink_metadata(&projet).unwrap();
    let element = Element {
        chemin: projet.clone(),
        identite: Identite {
            peripherique: std::os::unix::fs::MetadataExt::dev(&meta),
            inode: std::os::unix::fs::MetadataExt::ino(&meta),
        },
        taille: 0,
        est_dossier: true,
        risque: None,
        regle: None,
        fermer_avant: Vec::new(),
        depots: Vec::new(),
        ignore_dans: None,
        avertissement: None,
        doublon: None,
        reinstaller: None,
    };
    let ctx = Contexte {
        personnelle: tmp.path().join("donnees/Trash"),
        montages: montages::lire().unwrap(),
        regles: Default::default(),
    };

    let resultat = corbeille::mettre(&element, &ctx);

    assert!(matches!(resultat, Err(Blocage::Montage(_))), "{resultat:?}");
    assert!(projet.join("montage").exists());
}

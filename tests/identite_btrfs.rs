//! Essai sur un **vrai** btrfs remonté (AUDIT P-4) : btrfs redonne d'autres
//! numéros de périphérique à chaque montage. Un élément du panier noté
//! avant doit pouvoir aller à la corbeille après, reconnu par son inode et
//! sa date de naissance ; sans date de naissance connue, il reste refusé.
//!
//! Il faut monter des images, donc root : tests marqués `#[ignore]`, lancés
//! par `scripts/essai-root.sh` dans un conteneur jetable avec
//! `JDD_ESSAI_REMONTAGE=1`. Sans la variable, chacun s'arrête en le disant.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::corbeille::{self, Blocage, Contexte};
use j_disk_doctor::panier::{Element, Identite};
use tempfile::TempDir;

/// Deux btrfs dans des images : `a` (l'essai) et `b` (monté entre deux pour
/// que `a` reçoive un autre numéro de périphérique).
struct Banc {
    dossier: TempDir,
}

impl Banc {
    fn nouveau() -> Option<Self> {
        if std::env::var_os("JDD_ESSAI_REMONTAGE").is_none() {
            eprintln!("JDD_ESSAI_REMONTAGE absente : essai sauté (voir scripts/essai-root.sh)");
            return None;
        }
        let dossier = TempDir::new().unwrap();
        for nom in ["a", "b"] {
            let image = dossier.path().join(format!("{nom}.img"));
            lancer("truncate", &["-s", "300M", texte(&image)]);
            lancer("mkfs.btrfs", &["-q", texte(&image)]);
            fs::create_dir(dossier.path().join(nom)).unwrap();
        }
        let banc = Banc { dossier };
        banc.monter("a");
        Some(banc)
    }

    fn point(&self, nom: &str) -> PathBuf {
        self.dossier.path().join(nom)
    }

    fn monter(&self, nom: &str) {
        let image = self.dossier.path().join(format!("{nom}.img"));
        lancer(
            "mount",
            &["-o", "loop", texte(&image), texte(&self.point(nom))],
        );
    }

    fn demonter(&self, nom: &str) {
        lancer("umount", &[texte(&self.point(nom))]);
    }

    /// Démonte `a`, monte `b`, remonte `a` : `a` change de numéro.
    fn remonter_a(&self) {
        self.demonter("a");
        self.monter("b");
        let _ = fs::metadata(self.point("b"));
        self.monter("a");
    }
}

impl Drop for Banc {
    fn drop(&mut self) {
        for nom in ["a", "b"] {
            let _ = Command::new("umount").arg(self.point(nom)).status();
        }
    }
}

fn texte(chemin: &Path) -> &str {
    chemin.to_str().unwrap()
}

fn lancer(programme: &str, arguments: &[&str]) {
    let ok = Command::new(programme)
        .args(arguments)
        .status()
        .unwrap()
        .success();
    assert!(ok, "{programme} {arguments:?}");
}

fn element(chemin: &Path, identite: Identite) -> Element {
    Element {
        chemin: chemin.to_path_buf(),
        identite,
        taille: fs::metadata(chemin).unwrap().blocks() * 512,
        est_dossier: false,
        risque: None,
        regle: None,
        fermer_avant: Vec::new(),
        depots: Vec::new(),
        ignore_dans: None,
        avertissement: None,
        doublon: None,
        reinstaller: None,
    }
}

/// La corbeille personnelle sur le même btrfs, comme `~/.local/share/Trash`
/// à côté du dossier personnel.
fn contexte(banc: &Banc) -> Contexte {
    Contexte {
        personnelle: banc.point("a").join("donnees/Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    }
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn apres_un_remontage_btrfs_l_element_est_reconnu_par_son_inode_et_sa_naissance() {
    let Some(banc) = Banc::nouveau() else { return };
    // Préparer : un fichier noté au panier, puis le disque remonté.
    let rapport = banc.point("a").join("rapport.pdf");
    fs::write(&rapport, b"contenu").unwrap();
    fs::create_dir_all(banc.point("a").join("donnees")).unwrap();
    let avant = Identite::de(&fs::symlink_metadata(&rapport).unwrap());
    assert!(
        avant.naissance.is_some(),
        "btrfs donne la date de naissance"
    );
    banc.remonter_a();
    let apres = fs::symlink_metadata(&rapport).unwrap();
    assert_ne!(apres.dev(), avant.peripherique, "le numéro a changé");

    // Agir
    let resultat = corbeille::mettre(&element(&rapport, avant), &contexte(&banc));

    // Vérifier
    let arrivee = resultat.expect("reconnu malgré le nouveau numéro");
    assert!(arrivee.exists() && !rapport.exists());
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn apres_un_remontage_btrfs_sans_date_de_naissance_l_element_reste_refuse() {
    let Some(banc) = Banc::nouveau() else { return };
    // Préparer : une identité sans naissance (noyau ancien, par exemple).
    let rapport = banc.point("a").join("rapport.pdf");
    fs::write(&rapport, b"contenu").unwrap();
    fs::create_dir_all(banc.point("a").join("donnees")).unwrap();
    let avant = Identite {
        naissance: None,
        ..Identite::de(&fs::symlink_metadata(&rapport).unwrap())
    };
    banc.remonter_a();

    // Agir
    let resultat = corbeille::mettre(&element(&rapport, avant), &contexte(&banc));

    // Vérifier
    assert!(matches!(resultat, Err(Blocage::Change(_))), "{resultat:?}");
    assert!(rapport.exists());
}

//! Essais sur de **vrais** btrfs et XFS : la part du panier gardée par un
//! instantané ou une copie qui partage ses blocs (AUDIT P-1).
//!
//! Comme `tests/copies_partagees.rs` : il faut des systèmes de fichiers
//! montés, donc root. Tests marqués `#[ignore]`, dossiers lus dans
//! `JDD_ESSAI_PARTAGE` (séparés par `:`), lancés par `scripts/essai-root.sh`
//! (CI locale complète). Sans la variable, chacun s'arrête en le disant.
//!
//! ZFS n'est pas essayé : `FIEMAP` n'y répond pas, la mesure dit « non
//! vérifié » (contrôlé par les tests unitaires de `partage`).

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::corbeille::execution::{BilanPartage, partage_du_panier};
use j_disk_doctor::panier::{Element, Identite};
use j_disk_doctor::partage::{Bornes, Part, part_partagee};

/// Les dossiers de l'essai (un par système de fichiers) et leur type
/// (`btrfs`, `xfs`). Vide sans `JDD_ESSAI_PARTAGE`.
fn terrains(test: &str) -> Vec<(PathBuf, String)> {
    let Some(liste) = std::env::var_os("JDD_ESSAI_PARTAGE") else {
        eprintln!("JDD_ESSAI_PARTAGE absente : essai sauté (voir scripts/essai-root.sh)");
        return Vec::new();
    };
    std::env::split_paths(&liste)
        .map(|racine| {
            let sorte = sortie("stat", &["-f", "-c", "%T"], &racine);
            (racine.join(test), sorte.trim().to_string())
        })
        .collect()
}

fn sortie(programme: &str, arguments: &[&str], chemin: &Path) -> String {
    let resultat = Command::new(programme)
        .args(arguments)
        .arg(chemin)
        .output()
        .unwrap();
    assert!(
        resultat.status.success(),
        "{programme} {arguments:?} {} : {}",
        chemin.display(),
        String::from_utf8_lossy(&resultat.stderr)
    );
    String::from_utf8(resultat.stdout).unwrap()
}

fn lancer(programme: &str, arguments: &[&str]) {
    let ok = Command::new(programme)
        .args(arguments)
        .status()
        .unwrap()
        .success();
    assert!(ok, "{programme} {arguments:?}");
    // Les blocs sont placés sur le disque : FIEMAP les décrit tous.
    let _ = Command::new("sync").status();
}

/// Un dossier « cache » de trois fichiers de 1 Mo, contenus variés.
fn remplir(dossier: &Path) {
    fs::create_dir_all(dossier).unwrap();
    for (i, nom) in ["a.bin", "b.bin", "c.bin"].into_iter().enumerate() {
        let contenu: Vec<u8> = (0..1024 * 1024u32)
            .map(|j| (j as u8).wrapping_mul(17).wrapping_add(i as u8) ^ (j >> 10) as u8)
            .collect();
        fs::write(dossier.join(nom), contenu).unwrap();
    }
    let _ = Command::new("sync").status();
}

/// Place occupée par un dossier sur le disque (comme l'index la compte).
fn place(dossier: &Path) -> u64 {
    fs::read_dir(dossier)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().blocks() * 512)
        .sum()
}

fn element(dossier: &Path) -> Element {
    let m = fs::symlink_metadata(dossier).unwrap();
    Element {
        chemin: dossier.to_path_buf(),
        identite: Identite::de(&m),
        taille: place(dossier),
        est_dossier: true,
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

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn un_instantane_btrfs_garde_les_blocs_puis_les_rend_une_fois_supprime() {
    for (racine, sorte) in terrains("instantane") {
        if sorte != "btrfs" {
            continue;
        }
        let _ = Command::new("btrfs")
            .args(["subvolume", "delete", "-c"])
            .arg(racine.join("instantane"))
            .output();
        let _ = fs::remove_dir_all(&racine);
        fs::create_dir_all(&racine).unwrap();
        let volume = racine.join("volume");
        lancer("btrfs", &["subvolume", "create", volume.to_str().unwrap()]);
        let cache = volume.join("cache");
        remplir(&cache);

        // Avant l'instantané : rien de partagé.
        assert_eq!(part_partagee(&cache, Bornes::PANIER), Part::Aucune);

        // Un instantané en lecture seule, comme snapper ou Timeshift.
        let instantane = racine.join("instantane");
        lancer(
            "btrfs",
            &[
                "subvolume",
                "snapshot",
                "-r",
                volume.to_str().unwrap(),
                instantane.to_str().unwrap(),
            ],
        );
        let total = place(&cache);
        let bilan = partage_du_panier(&[element(&cache)], Bornes::PANIER);
        assert_eq!(
            bilan,
            BilanPartage {
                partages: total,
                non_verifies: 0
            },
            "tout le cache est gardé par l'instantané"
        );

        // Trop de fichiers pour les bornes : rien n'est prétendu.
        let une_seule = Bornes {
            fichiers: 1,
            ..Bornes::PANIER
        };
        assert_eq!(part_partagee(&cache, une_seule), Part::NonVerifiee);

        // L'instantané supprimé (et nettoyé), plus rien de partagé.
        lancer(
            "btrfs",
            &["subvolume", "delete", "-c", instantane.to_str().unwrap()],
        );
        lancer("btrfs", &["subvolume", "sync", racine.to_str().unwrap()]);
        assert_eq!(part_partagee(&cache, Bornes::PANIER), Part::Aucune);
    }
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn une_copie_reflink_rend_partage_un_seul_fichier_du_dossier() {
    for (racine, _) in terrains("reflink") {
        let _ = fs::remove_dir_all(&racine);
        let cache = racine.join("cache");
        remplir(&cache);
        assert_eq!(part_partagee(&cache, Bornes::PANIER), Part::Aucune);

        let a = cache.join("a.bin");
        let ailleurs = racine.join("copie-de-a.bin");
        lancer(
            "cp",
            &[
                "--reflink=always",
                a.to_str().unwrap(),
                ailleurs.to_str().unwrap(),
            ],
        );
        // Seul a.bin est partagé : un tiers du dossier.
        let attendu = fs::metadata(&a).unwrap().blocks() * 512;
        assert_eq!(
            part_partagee(&cache, Bornes::PANIER),
            Part::Partagee(attendu)
        );
        // Un fichier seul, pas seulement un dossier.
        assert_eq!(part_partagee(&a, Bornes::PANIER), Part::Partagee(attendu));
        let b = cache.join("b.bin");
        assert_eq!(part_partagee(&b, Bornes::PANIER), Part::Aucune);
    }
}

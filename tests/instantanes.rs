//! Essais sur de **vrais** btrfs et XFS : la part du panier gardée par un
//! instantané ou une copie qui partage ses blocs (AUDIT P-1).
//!
//! Comme `tests/copies_partagees.rs` : il faut des systèmes de fichiers
//! montés, donc root. Tests marqués `#[ignore]`, dossiers lus dans
//! `JDD_ESSAI_PARTAGE` (séparés par `:`), lancés par `scripts/essai-root.sh`
//! (CI locale complète). Sans la variable, chacun s'arrête en le disant.
//!
//! Et le scan devant des instantanés btrfs **non montés** (AUDIT P-3) :
//! `/.snapshots` de snapper en sous-volume imbriqué.
//!
//! ZFS n'est pas essayé : `FIEMAP` n'y répond pas, la mesure dit « non
//! vérifié » (contrôlé par les tests unitaires de `partage`) ; ses
//! instantanés `.zfs` (P-5) sont reconnus d'après la documentation.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::corbeille::execution::{BilanPartage, partage_du_panier};
use j_disk_doctor::panier::{Element, Identite};
use j_disk_doctor::partage::{Bornes, Part, part_partagee};
use j_disk_doctor::scan::{self, progression::Progression};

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

/// `btrfs subvolume …`, en vérifiant qu'il réussit.
fn btrfs(arguments: &[&str], chemin: &Path) {
    let ok = Command::new("btrfs")
        .args(arguments)
        .arg(chemin)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "btrfs {arguments:?} {}", chemin.display());
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn le_scan_n_entre_pas_dans_les_instantanes_btrfs_non_montes() {
    for (racine, sorte) in terrains("non-montes") {
        if sorte != "btrfs" {
            continue;
        }
        // Préparer : un volume de 3 Mo, un sous-volume ordinaire (comme
        // `@home`) de 3 Mo, et `/.snapshots` à la façon de snapper, non
        // monté, avec trois instantanés en lecture seule.
        let _ = fs::remove_dir_all(&racine);
        fs::create_dir_all(&racine).unwrap();
        let volume = racine.join("volume");
        btrfs(&["subvolume", "create"], &volume);
        remplir(&volume.join("cache"));
        btrfs(&["subvolume", "create"], &volume.join("maison"));
        remplir(&volume.join("maison/photos"));
        btrfs(&["subvolume", "create"], &volume.join(".snapshots"));
        for i in 1..=3 {
            let dossier = volume.join(format!(".snapshots/{i}"));
            fs::create_dir(&dossier).unwrap();
            let ok = Command::new("btrfs")
                .args(["subvolume", "snapshot", "-r"])
                .arg(&volume)
                .arg(dossier.join("snapshot"))
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "instantané {i}");
        }
        let _ = Command::new("sync").status();
        let reel = place(&volume.join("cache")) + place(&volume.join("maison/photos"));

        // Agir
        let plan = scan::planifier(Some(&volume)).unwrap();
        let rapports = scan::executer(&plan, &Progression::default()).unwrap();

        // Vérifier : les données comptées une fois, le sous-volume ordinaire
        // parcouru, les trois instantanés notés et non parcourus.
        let r = &rapports[0];
        let attendus: Vec<PathBuf> = (1..=3)
            .map(|i| volume.join(format!(".snapshots/{i}/snapshot")))
            .collect();
        assert_eq!(r.instantanes, attendus);
        assert!(r.exclus.is_empty(), "{:?}", r.exclus);
        let fichiers = r.racine.totaux.fichiers;
        assert_eq!(fichiers, 6, "3 fichiers du cache + 3 des photos");
        assert!(
            r.racine.totaux.taille_disque < reel + 1024 * 1024,
            "compté une fois : {} pour {reel}",
            r.racine.totaux.taille_disque
        );
        let instantane = r
            .racine
            .sous_dossier(".snapshots")
            .and_then(|d| d.sous_dossier("1"))
            .and_then(|d| d.sous_dossier("snapshot"))
            .unwrap();
        assert!(instantane.instantane && instantane.exclu);
        assert!(
            r.racine
                .sous_dossier("maison")
                .is_some_and(|m| !m.instantane && m.totaux.fichiers == 3),
            "le sous-volume ordinaire est parcouru"
        );

        // `R` sur un instantané : rien n'est parcouru.
        assert!(scan::planifier_rescan(&attendus[..1]).racines.is_empty());
    }
}

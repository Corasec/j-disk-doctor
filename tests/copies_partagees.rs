//! Essais sur de **vrais** btrfs et XFS : des copies qui partagent leurs
//! blocs (copies « reflink », D-105).
//!
//! Il faut des systèmes de fichiers montés, donc root : ces tests sont
//! marqués `#[ignore]` et lisent dans `JDD_ESSAI_PARTAGE` les dossiers où
//! travailler (séparés par `:`). `scripts/essai-root.sh` crée un btrfs et
//! un XFS dans des fichiers image, dans un conteneur Docker jetable, et les
//! lance (CI locale complète).
//!
//! Sans la variable, chacun s'arrête aussitôt en le disant.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::doublons::{
    self, Avancement, Copie, InfosDossier, Preferences, dossiers, presque,
};
use j_disk_doctor::panier::Identite;
use j_disk_doctor::partage::Blocs;

/// Les dossiers de l'essai, chacun sur un système de fichiers à copies
/// partagées. Vide sans `JDD_ESSAI_PARTAGE`.
fn terrains(test: &str) -> Vec<PathBuf> {
    let Some(liste) = std::env::var_os("JDD_ESSAI_PARTAGE") else {
        eprintln!("JDD_ESSAI_PARTAGE absente : essai sauté (voir scripts/essai-root.sh)");
        return Vec::new();
    };
    std::env::split_paths(&liste)
        .map(|racine| {
            let dossier = racine.join(test);
            let _ = fs::remove_dir_all(&dossier);
            fs::create_dir_all(&dossier).unwrap();
            dossier
        })
        .collect()
}

/// 4 Mo variés : assez pour plusieurs étendues, jamais rangés avec les
/// métadonnées.
fn contenu(graine: u8) -> Vec<u8> {
    (0..4 * 1024 * 1024u32)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(graine) ^ (i >> 12) as u8)
        .collect()
}

/// `cp`, avec ou sans partage des blocs.
fn cp(options: &[&str], source: &Path, cible: &Path) {
    let ok = Command::new("cp")
        .args(options)
        .arg(source)
        .arg(cible)
        .status()
        .unwrap()
        .success();
    assert!(
        ok,
        "cp {options:?} {} {}",
        source.display(),
        cible.display()
    );
    // Les blocs sont placés sur le disque : FIEMAP les décrit tous.
    let _ = Command::new("sync").status();
}

fn copie(chemin: &Path) -> Copie {
    let m = fs::symlink_metadata(chemin).unwrap();
    Copie {
        chemin: chemin.to_path_buf(),
        identite: Identite::de(&m),
        taille: m.len(),
        taille_disque: m.blocks() * 512,
        blocs: Blocs::Prives,
        modifie: m.mtime(),
        protegee: false,
        dossier: None,
    }
}

fn copie_dossier(chemin: &Path) -> Copie {
    Copie {
        dossier: Some(InfosDossier {
            id: 0,
            fichiers: 0,
            sous_dossiers: 0,
        }),
        ..copie(chemin)
    }
}

fn chercher(copies: Vec<Copie>) -> Vec<doublons::Groupe> {
    doublons::rechercher(
        vec![copies],
        &Preferences::default(),
        &Avancement::default(),
    )
}

#[test]
#[ignore = "demande de vrais btrfs et XFS : scripts/essai-root.sh"]
fn une_copie_reflink_est_trouvee_mais_ne_libere_rien() {
    for d in terrains("reflink") {
        let original = d.join("a");
        fs::write(&original, contenu(1)).unwrap();
        fs::create_dir(d.join("sous")).unwrap();
        let reflink = d.join("sous/b");
        cp(&["--reflink=always"], &original, &reflink);

        let groupes = chercher(vec![copie(&original), copie(&reflink)]);

        assert_eq!(groupes.len(), 1, "{}", d.display());
        let g = &groupes[0];
        assert_eq!(
            g.exemplaire_garde().chemin,
            original,
            "chemin le plus court"
        );
        assert!(g.gain_brut() >= 4 * 1024 * 1024, "{g:?}");
        assert_eq!(g.gain(), 0, "{}: {:?}", d.display(), g.mesure());
        let rang = 1 - g.garde;
        assert!(g.ne_libere_rien(rang));
        assert!(
            !g.mesure().incertain,
            "partagée avec l'exemplaire gardé : certain"
        );
    }
}

#[test]
#[ignore = "demande de vrais btrfs et XFS : scripts/essai-root.sh"]
fn une_vraie_copie_a_cote_d_une_copie_reflink_libere_sa_place() {
    for d in terrains("melange") {
        let original = d.join("a");
        fs::write(&original, contenu(2)).unwrap();
        fs::create_dir_all(d.join("x/y")).unwrap();
        let (reflink, vraie) = (d.join("x/b"), d.join("x/y/c"));
        cp(&["--reflink=always"], &original, &reflink);
        cp(&["--reflink=never"], &original, &vraie);

        let groupes = chercher(vec![copie(&original), copie(&reflink), copie(&vraie)]);

        let g = &groupes[0];
        let place_vraie = copie(&vraie).taille_disque;
        assert_eq!(g.gain(), place_vraie, "{}: {:?}", d.display(), g.mesure());
        let rang = |p: &Path| g.copies.iter().position(|c| c.chemin == p).unwrap();
        assert!(g.ne_libere_rien(rang(&reflink)));
        assert_eq!(g.gain_copie(rang(&vraie)), place_vraie);
    }
}

#[test]
#[ignore = "demande de vrais btrfs et XFS : scripts/essai-root.sh"]
fn des_blocs_partages_hors_du_groupe_rendent_le_gain_incertain() {
    for d in terrains("ailleurs") {
        let original = d.join("a");
        fs::write(&original, contenu(3)).unwrap();
        fs::create_dir_all(d.join("x/y")).unwrap();
        let copie_b = d.join("x/b");
        cp(&["--reflink=never"], &original, &copie_b);
        // Une copie « reflink » de b, hors du groupe (comme un instantané).
        cp(
            &["--reflink=always"],
            &copie_b,
            &d.join("x/y/hors-du-groupe"),
        );

        let groupes = chercher(vec![copie(&original), copie(&copie_b)]);

        let m = groupes[0].mesure();
        assert!(m.incertain, "{}: {m:?}", d.display());
        assert_eq!(m.libere(), m.brut, "le gain affiché reste entier");
    }
}

#[test]
#[ignore = "demande de vrais btrfs et XFS : scripts/essai-root.sh"]
fn un_dossier_copie_en_reflink_ne_libere_rien() {
    for d in terrains("dossier") {
        let album = d.join("album");
        fs::create_dir_all(album.join("2024")).unwrap();
        fs::write(album.join("un.raw"), contenu(4)).unwrap();
        fs::write(album.join("2024/deux.raw"), contenu(5)).unwrap();
        fs::write(album.join("notes.txt"), b"petit fichier").unwrap();
        fs::create_dir(d.join("sauvegarde")).unwrap();
        let copie_album = d.join("sauvegarde/album");
        cp(&["-r", "--reflink=always"], &album, &copie_album);

        let groupes = dossiers::rechercher(
            vec![vec![copie_dossier(&album), copie_dossier(&copie_album)]],
            &Preferences::default(),
            &Avancement::default(),
        );

        assert_eq!(groupes.len(), 1, "{}", d.display());
        let g = &groupes[0];
        assert!(g.gain_brut() >= 8 * 1024 * 1024);
        // Le petit fichier peut être rangé avec les métadonnées (btrfs) : il
        // n'est pas partagé, quelques Ko au plus.
        assert!(g.gain() < 64 * 1024, "{}: {:?}", d.display(), g.mesure());
    }
}

#[test]
#[ignore = "demande de vrais btrfs et XFS : scripts/essai-root.sh"]
fn un_dossier_presque_identique_copie_en_reflink_libere_seulement_ce_qui_a_change() {
    for d in terrains("presque") {
        let site = d.join("site");
        fs::create_dir_all(&site).unwrap();
        for (i, nom) in ["a.bin", "b.bin", "c.bin"].iter().enumerate() {
            fs::write(site.join(nom), contenu(10 + i as u8)).unwrap();
        }
        fs::create_dir(d.join("ancien")).unwrap();
        let ancien = d.join("ancien/site");
        cp(&["-r", "--reflink=always"], &site, &ancien);
        // Un fichier réécrit dans l'ancienne version : ses blocs sont neufs.
        fs::write(ancien.join("c.bin"), contenu(99)).unwrap();
        let _ = Command::new("sync").status();

        let r = presque::mesurer(&site, &ancien, 0, &Avancement::default())
            .unwrap()
            .expect("deux fichiers sur trois en commun : une paire");

        let cote = if r.a.chemin == ancien { &r.a } else { &r.b };
        let un_fichier = 4 * 1024 * 1024;
        assert_eq!(cote.total(), 3 * un_fichier);
        assert_eq!(
            cote.liberable(),
            un_fichier,
            "{}: {:?}",
            d.display(),
            cote.partage
        );
    }
}

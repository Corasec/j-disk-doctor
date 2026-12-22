//! Essais sur de **vrais** systèmes de fichiers (E11-5, lot 2) : mettre à la
//! corbeille, retrouver dans la vue Corbeille, restaurer, vider. Sur vfat,
//! exFAT, XFS et btrfs (dont un sous-volume imbriqué, non monté à part),
//! chacun dans une image montée, comme une clé USB ou un second disque :
//! la corbeille personnelle est ailleurs, l'élément va dans
//! `<racine>/.Trash-<uid>`.
//!
//! Il faut monter des images, donc root : tests marqués `#[ignore]`, lancés
//! par `scripts/essai-root.sh` dans un conteneur jetable avec
//! `JDD_ESSAI_CORBEILLE=1`. Sans la variable, chacun s'arrête en le disant.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::corbeille::{self, Blocage, Contexte, contenu, emplacement, vidage};
use j_disk_doctor::panier::{Element, Identite};
use j_disk_doctor::scan::montages;
use tempfile::TempDir;

/// Une image montée, démontée à la fin (même en cas d'échec : `Drop`).
struct Disque {
    _dossier: TempDir,
    point: PathBuf,
}

impl Disque {
    /// `None` sans `JDD_ESSAI_CORBEILLE`, ou si ce système de fichiers ne
    /// peut pas être créé ici (outil ou module absent : dit, pas un échec).
    fn monter(type_fs: &str) -> Option<Self> {
        if std::env::var_os("JDD_ESSAI_CORBEILLE").is_none() {
            eprintln!("JDD_ESSAI_CORBEILLE absente : essai sauté (voir scripts/essai-root.sh)");
            return None;
        }
        let dossier = TempDir::new().unwrap();
        let image = dossier.path().join("image");
        let point = dossier.path().join("point");
        fs::create_dir(&point).unwrap();
        lancer("truncate", &["-s", "400M", texte(&image)]);
        let (mkfs, options): (&str, &[&str]) = match type_fs {
            "vfat" => ("mkfs.vfat", &["-F", "32"]),
            "exfat" => ("mkfs.exfat", &[]),
            "xfs" => ("mkfs.xfs", &["-q"]),
            "btrfs" => ("mkfs.btrfs", &["-q"]),
            autre => panic!("type inconnu : {autre}"),
        };
        let mut arguments: Vec<&str> = options.to_vec();
        arguments.push(texte(&image));
        if !Command::new(mkfs)
            .args(&arguments)
            .output()
            .is_ok_and(|s| s.status.success())
        {
            eprintln!("{mkfs} indisponible : {type_fs} sauté");
            return None;
        }
        lancer(
            "mount",
            &["-o", "loop", "-t", type_fs, texte(&image), texte(&point)],
        );
        Some(Disque {
            _dossier: dossier,
            point,
        })
    }
}

impl Drop for Disque {
    fn drop(&mut self) {
        let _ = Command::new("umount").arg(&self.point).status();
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

fn element(chemin: &Path) -> Element {
    let meta = fs::symlink_metadata(chemin).unwrap();
    Element {
        chemin: chemin.to_path_buf(),
        identite: Identite::de(&meta),
        taille: meta.len(),
        est_dossier: meta.is_dir(),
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

/// Le contexte de la corbeille : la personnelle sur un autre système de
/// fichiers (celui du conteneur), la vraie table des montages.
fn contexte(personnelle: &TempDir) -> Contexte {
    Contexte {
        personnelle: personnelle.path().join("Trash"),
        regles: Default::default(),
        montages: montages::lire().unwrap(),
    }
}

/// Le cycle complet dans `dossier` (sur le disque essayé) : un fichier et
/// un dossier à la corbeille, retrouvés dans la vue, l'un restauré, l'autre
/// vidé.
fn cycle_complet(dossier: &Path, racine_attendue: &Path) {
    let personnelle = TempDir::new().unwrap();
    let ctx = contexte(&personnelle);
    let uid = rustix::process::geteuid().as_raw();
    fs::create_dir_all(dossier.join("photos/2024")).unwrap();
    fs::write(dossier.join("photos/2024/plage.jpg"), vec![7u8; 300_000]).unwrap();
    fs::write(dossier.join("rapport.pdf"), b"rapport").unwrap();

    // Mettre à la corbeille : celle de la racine du système de fichiers.
    let photos = corbeille::mettre(&element(&dossier.join("photos")), &ctx).unwrap();
    let rapport = corbeille::mettre(&element(&dossier.join("rapport.pdf")), &ctx).unwrap();
    let attendue = racine_attendue.join(format!(".Trash-{uid}"));
    assert!(photos.starts_with(&attendue), "{}", photos.display());
    assert!(!dossier.join("photos").exists() && !dossier.join("rapport.pdf").exists());

    // La vue Corbeille les montre, avec leur origine.
    // La vue ajoute les corbeilles notées au Journal (ici, le dossier des
    // deux destinations), comme `App` le fait (AUDIT P-8).
    let mut corbeilles = contenu::corbeilles_connues(&ctx);
    let utilisees: Vec<PathBuf> = [&photos, &rapport]
        .iter()
        .filter_map(|d| emplacement::dossier_de_ici(d).map(Path::to_path_buf))
        .collect();
    contenu::ajouter_utilisees(&mut corbeilles, &utilisees);
    let entrees = contenu::lister(&corbeilles);
    let trouver = |nom: &str| {
        entrees
            .iter()
            .find(|e| e.origine.as_deref() == Some(&*dossier.join(nom)))
            .cloned()
    };
    let entree_photos = trouver("photos").expect("photos visibles dans la vue Corbeille");
    let entree_rapport = trouver("rapport.pdf").expect("rapport visible dans la vue Corbeille");

    // Restaurer : revient à sa place, avec son contenu.
    let revenu = contenu::restaurer(&entree_rapport).unwrap();
    assert_eq!(revenu, dossier.join("rapport.pdf"));
    assert_eq!(fs::read(&revenu).unwrap(), b"rapport");

    // Vider : le dossier disparaît de la corbeille.
    let corbeille = emplacement::ouvrir_existante(&entree_photos.corbeille, None).unwrap();
    vidage::supprimer(&corbeille, &entree_photos.nom, Some(entree_photos.identite)).unwrap();
    assert!(!photos.exists());
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn vfat_cycle_complet_de_la_corbeille() {
    let Some(disque) = Disque::monter("vfat") else {
        return;
    };
    cycle_complet(&disque.point.join("donnees"), &disque.point);
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn exfat_cycle_complet_de_la_corbeille() {
    let Some(disque) = Disque::monter("exfat") else {
        return;
    };
    cycle_complet(&disque.point.join("donnees"), &disque.point);
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn xfs_cycle_complet_de_la_corbeille() {
    let Some(disque) = Disque::monter("xfs") else {
        return;
    };
    cycle_complet(&disque.point.join("donnees"), &disque.point);
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn btrfs_cycle_complet_de_la_corbeille() {
    let Some(disque) = Disque::monter("btrfs") else {
        return;
    };
    cycle_complet(&disque.point.join("donnees"), &disque.point);
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn btrfs_sous_volume_imbrique_cycle_complet_de_la_corbeille() {
    // Un sous-volume non monté à part (`~/projets` créé en sous-volume) :
    // un renommage n'en sort pas, sa corbeille est à sa racine, comme le
    // fait GLib ; la vue Corbeille la trouve par le Journal (AUDIT P-8).
    let Some(disque) = Disque::monter("btrfs") else {
        return;
    };
    let projets = disque.point.join("projets");
    lancer("btrfs", &["-q", "subvolume", "create", texte(&projets)]);
    cycle_complet(&projets.join("donnees"), &projets);
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn btrfs_la_racine_d_un_sous_volume_ne_part_pas_et_reste_en_place() {
    // Le sous-volume lui-même au panier : sa corbeille serait en lui, il
    // ne peut pas y entrer. Refus franc, rien ne bouge.
    let Some(disque) = Disque::monter("btrfs") else {
        return;
    };
    let personnelle = TempDir::new().unwrap();
    let ctx = contexte(&personnelle);
    let projets = disque.point.join("projets");
    lancer("btrfs", &["-q", "subvolume", "create", texte(&projets)]);
    fs::write(projets.join("notes.txt"), b"notes").unwrap();

    let resultat = corbeille::mettre(&element(&projets), &ctx);

    let erreur = resultat.expect_err("la racine d'un sous-volume ne doit pas partir");
    assert!(matches!(erreur, Blocage::RacineDeSousVolume), "{erreur:?}");
    assert_eq!(fs::read(projets.join("notes.txt")).unwrap(), b"notes");
    // Refusé avant de rien créer : pas de corbeille dans le sous-volume.
    let uid = rustix::process::geteuid().as_raw();
    assert!(!projets.join(format!(".Trash-{uid}")).exists());
    // La simulation le dit aussi.
    let simule = corbeille::simuler(&element(&projets), &ctx);
    assert!(matches!(simule, Err(Blocage::RacineDeSousVolume)));
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn btrfs_un_dossier_qui_contient_un_sous_volume_part_et_se_vide() {
    // `dev/` contient le sous-volume `dev/projets` : le dossier part entier
    // (un renommage emporte le sous-volume), puis le vidage le supprime.
    let Some(disque) = Disque::monter("btrfs") else {
        return;
    };
    let personnelle = TempDir::new().unwrap();
    let ctx = contexte(&personnelle);
    let dev = disque.point.join("dev");
    fs::create_dir(&dev).unwrap();
    lancer(
        "btrfs",
        &["-q", "subvolume", "create", texte(&dev.join("projets"))],
    );
    fs::write(dev.join("projets/notes.txt"), b"notes").unwrap();
    fs::write(dev.join("lisez-moi.txt"), b"bonjour").unwrap();

    let dans_la_corbeille = corbeille::mettre(&element(&dev), &ctx).unwrap();
    assert!(!dev.exists());
    let entrees = contenu::lister(&contenu::corbeilles_connues(&ctx));
    let entree = entrees
        .iter()
        .find(|e| e.origine.as_deref() == Some(&*dev))
        .expect("dev/ visible dans la vue Corbeille");
    let corbeille = emplacement::ouvrir_existante(&entree.corbeille, None).unwrap();
    let bilan = vidage::supprimer(&corbeille, &entree.nom, Some(entree.identite));
    assert!(bilan.is_ok(), "{bilan:?}");
    assert!(
        !dans_la_corbeille.exists(),
        "il reste {}",
        dans_la_corbeille.display()
    );
}

#[test]
#[ignore = "root : scripts/essai-root.sh"]
fn btrfs_un_instantane_rencontre_au_vidage_l_arrete_et_reste_intact() {
    // `dev/` contient un instantané (fait par un outil de sauvegarde) : il
    // part avec le dossier, mais le vidage s'arrête devant lui, sans y
    // toucher, avec un message qui dit quoi faire.
    let Some(disque) = Disque::monter("btrfs") else {
        return;
    };
    let personnelle = TempDir::new().unwrap();
    let ctx = contexte(&personnelle);
    let source = disque.point.join("source");
    lancer("btrfs", &["-q", "subvolume", "create", texte(&source)]);
    fs::write(source.join("notes.txt"), b"notes").unwrap();
    let dev = disque.point.join("dev");
    fs::create_dir(&dev).unwrap();
    let instantane = dev.join("instantane");
    lancer(
        "btrfs",
        &[
            "-q",
            "subvolume",
            "snapshot",
            texte(&source),
            texte(&instantane),
        ],
    );

    let dans_la_corbeille = corbeille::mettre(&element(&dev), &ctx).unwrap();
    let entrees = contenu::lister(&contenu::corbeilles_connues(&ctx));
    let entree = entrees
        .iter()
        .find(|e| e.origine.as_deref() == Some(&*dev))
        .expect("dev/ visible dans la vue Corbeille");
    let corbeille = emplacement::ouvrir_existante(&entree.corbeille, None).unwrap();
    let bilan = vidage::supprimer(&corbeille, &entree.nom, Some(entree.identite));

    let message = bilan.expect_err("le vidage doit s'arrêter devant l'instantané");
    // En français ou en anglais selon la langue du conteneur.
    assert!(
        message.contains("instantané") || message.contains("snapshot"),
        "{message}"
    );
    let garde = dans_la_corbeille.join("instantane/notes.txt");
    assert_eq!(fs::read(&garde).unwrap(), b"notes");
}

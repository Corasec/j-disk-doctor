//! Tests de l'historique des scans (E1-8) : rempli à partir de l'index, une
//! seule fois par scan, et la comparaison de deux scans.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use j_disk_doctor::historique::{Historique, NOM_HISTORIQUE};
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![0x5A_u8; taille as usize])
        .unwrap();
}

/// Scanne `arbre` dans `donnees/index.sqlite`, avec cette date de scan
/// (deux scans d'un test tombent dans la même seconde).
fn indexer(arbre: &Path, donnees: &Path, date: i64) -> Index {
    let rapport = scanner(arbre, &Options::default(), &Progression::default()).unwrap();
    let chemin = donnees.join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(5),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    rusqlite::Connection::open(&chemin)
        .unwrap()
        .execute(
            "UPDATE meta SET valeur = ?1 WHERE cle = 'date_scan'",
            [date.to_string()],
        )
        .unwrap();
    Index::ouvrir(&chemin).unwrap()
}

#[test]
fn un_scan_est_note_une_seule_fois_avec_sa_partition() {
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("Videos/film.mkv"), 3 * MO);
    let donnees = TempDir::new().unwrap();
    let index = indexer(arbre.path(), donnees.path(), 1_000);
    let mut historique = Historique::ouvrir(donnees.path()).unwrap();

    assert!(historique.importer(&index).unwrap());
    assert!(!historique.importer(&index).unwrap(), "déjà noté");

    let scans = historique.scans().unwrap();
    assert_eq!(scans.len(), 1);
    assert_eq!(scans[0].date, 1_000);
    assert!(!scans[0].privilegie);
    let partition = &scans[0].partitions[0];
    assert_eq!(partition.point, arbre.path());
    assert!(partition.indexe >= 3 * MO);
    // Un dossier seul : l'espace de tout le disque ne le décrit pas.
    assert_eq!((partition.occupe, partition.capacite), (0, 0));
    assert_eq!(partition.valeur(), partition.indexe);
}

#[test]
fn une_partition_entiere_est_mesuree_comme_df() {
    use j_disk_doctor::scan::montages::{Montage, Selection};
    // Préparer : le même dossier, présenté comme une partition d'un scan complet
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("a.bin"), 2 * MO);
    let rapport = scanner(arbre.path(), &Options::default(), &Progression::default()).unwrap();
    let selection = Selection {
        a_scanner: vec![Montage {
            peripherique: "8:1".into(),
            racine: "/".into(),
            point: arbre.path().to_path_buf(),
            type_fs: "ext4".into(),
            source: "/dev/sda1".into(),
            options: "rw,relatime".into(),
        }],
        ..Selection::default()
    };
    let donnees = TempDir::new().unwrap();
    let chemin = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: Some(&selection),
        duree: Duration::from_millis(5),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    let mut historique = Historique::ouvrir(donnees.path()).unwrap();

    historique
        .importer(&Index::ouvrir(&chemin).unwrap())
        .unwrap();

    let partition = historique.scans().unwrap()[0].partitions[0].clone();
    assert_eq!(partition.type_fs, "ext4");
    assert!(
        partition.capacite > 0 && partition.occupe > 0,
        "mesuré par statvfs"
    );
    assert!(partition.occupe <= partition.capacite);
    assert_eq!(partition.valeur(), partition.occupe);
}

#[test]
fn deux_scans_disent_ce_qui_a_grossi_et_diminue() {
    // Préparer : un premier scan, puis 20 Mo de plus dans vacances et 12 Mo
    // de moins dans Musique, puis un second scan
    let arbre = TempDir::new().unwrap();
    let vacances = arbre.path().join("Videos/vacances");
    fichier(&vacances.join("a.mkv"), 2 * MO);
    fichier(&arbre.path().join("Musique/album.flac"), 12 * MO);
    let donnees = TempDir::new().unwrap();
    let mut historique = Historique::ouvrir(donnees.path()).unwrap();
    historique
        .importer(&indexer(arbre.path(), donnees.path(), 1_000))
        .unwrap();
    fichier(&vacances.join("b.mkv"), 20 * MO);
    fs::remove_file(arbre.path().join("Musique/album.flac")).unwrap();
    historique
        .importer(&indexer(arbre.path(), donnees.path(), 2_000))
        .unwrap();

    // Agir
    let scans = historique.scans().unwrap();
    let comparaison = historique.comparer(scans[1].id, scans[0].id, 5).unwrap();

    // Vérifier : le plus récent d'abord ; vacances explique Videos
    assert_eq!(scans[0].date, 2_000);
    let chemins = |v: &[j_disk_doctor::historique::Ecart]| {
        v.iter().map(|e| e.chemin.clone()).collect::<Vec<PathBuf>>()
    };
    assert_eq!(chemins(&comparaison.grossi), vec![vacances]);
    assert_eq!(
        chemins(&comparaison.diminue),
        vec![arbre.path().join("Musique")]
    );
}

#[test]
fn l_historique_est_prive() {
    use std::os::unix::fs::PermissionsExt;
    let donnees = TempDir::new().unwrap();

    Historique::ouvrir(donnees.path()).unwrap();

    let mode = fs::metadata(donnees.path().join(NOM_HISTORIQUE))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn les_gros_dossiers_de_l_index_ont_leur_chemin_complet() {
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("a/b/c/d/e/profond.bin"), 2 * MO);
    fichier(&arbre.path().join("x/gros.bin"), 3 * MO);
    let donnees = TempDir::new().unwrap();
    let index = indexer(arbre.path(), donnees.path(), 1);

    let dossiers = index.gros_dossiers(4, 100).unwrap();

    let chemins: Vec<PathBuf> = dossiers.iter().map(|(c, _)| c.clone()).collect();
    assert_eq!(chemins[0], arbre.path().join("x"));
    assert!(chemins.contains(&arbre.path().join("a/b/c/d")), "4ᵉ niveau");
    assert!(
        !chemins.contains(&arbre.path().join("a/b/c/d/e")),
        "5ᵉ niveau"
    );
    assert!(
        !chemins.contains(&arbre.path().to_path_buf()),
        "pas la racine"
    );
}

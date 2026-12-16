//! Tests du parcours sur de vraies arborescences créées dans un dossier temporaire.
//!
//! Aucun test ne dépend de la machine qui l'exécute (D-23).

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use j_disk_doctor::scan::arbre::{Dossier, Totaux};
use j_disk_doctor::scan::parcours::{Options, Rapport, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;

// --- Outils de test ----------------------------------------------------------

/// Crée un fichier rempli de `taille` octets réels (pas un fichier creux).
fn fichier(chemin: &Path, taille: u64) {
    if let Some(parent) = chemin.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut f = File::create(chemin).unwrap();
    let bloc = vec![0xAB_u8; 64 * 1024];
    let mut reste = taille;
    while reste > 0 {
        let n = reste.min(bloc.len() as u64) as usize;
        f.write_all(&bloc[..n]).unwrap();
        reste -= n as u64;
    }
}

fn scanner_defaut(racine: &Path) -> Rapport {
    scanner(racine, &Options::default(), &Progression::default()).unwrap()
}

/// Totaux des seuls fichiers de tout l'arbre (sans la place des dossiers eux-mêmes).
fn totaux_fichiers(d: &Dossier) -> Totaux {
    let mut t = Totaux::default();
    d.visiter(&mut |d, _| {
        t += d.petits_fichiers;
        for f in &d.gros_fichiers {
            t += Totaux {
                fichiers: 1,
                dossiers: 0,
                taille_apparente: f.taille_apparente,
                taille_disque: f.taille_disque,
            };
        }
    });
    t
}

fn nb_gros_fichiers(d: &Dossier) -> usize {
    let mut n = 0;
    d.visiter(&mut |d, _| n += d.gros_fichiers.len());
    n
}

fn est_root() -> bool {
    rustix::process::geteuid().is_root()
}

// --- Comptage -----------------------------------------------------------------

#[test]
fn un_dossier_vide_ne_contient_rien() {
    let tmp = TempDir::new().unwrap();

    let rapport = scanner_defaut(tmp.path());

    assert_eq!(rapport.racine.totaux.fichiers, 0);
    assert_eq!(rapport.racine.totaux.dossiers, 0);
    assert!(rapport.illisibles.is_empty());
}

#[test]
fn les_fichiers_et_dossiers_imbriques_sont_tous_comptes() {
    // Préparer : racine/a.txt, racine/x/b.txt, racine/x/y/c.txt
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("a.txt"), 100);
    fichier(&tmp.path().join("x/b.txt"), 200);
    fichier(&tmp.path().join("x/y/c.txt"), 300);

    // Agir
    let rapport = scanner_defaut(tmp.path());

    // Vérifier
    let racine = &rapport.racine;
    assert_eq!(racine.totaux.fichiers, 3);
    assert_eq!(racine.totaux.dossiers, 2, "x et x/y");
    assert_eq!(totaux_fichiers(racine).taille_apparente, 600);
    let x = racine.sous_dossier("x").expect("sous-dossier x");
    assert_eq!(x.totaux.fichiers, 2);
}

#[test]
fn la_taille_apparente_ne_compte_que_les_fichiers_comme_du() {
    // Des dossiers vides ont une taille apparente nulle, quel que soit le
    // système de fichiers ; leur place sur le disque, elle, est comptée.
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("a/b/c")).unwrap();
    fichier(&tmp.path().join("a/f.txt"), 123);

    let rapport = scanner_defaut(tmp.path());

    assert_eq!(rapport.racine.totaux.taille_apparente, 123);
}

#[test]
fn les_sous_dossiers_sont_tries_du_plus_lourd_au_plus_leger() {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("petit/f"), 10_000);
    fichier(&tmp.path().join("gros/f"), 500_000);
    fichier(&tmp.path().join("moyen/f"), 100_000);

    let rapport = scanner_defaut(tmp.path());

    let noms: Vec<_> = rapport
        .racine
        .sous_dossiers
        .iter()
        .map(|d| d.nom.to_string_lossy().into_owned())
        .collect();
    assert_eq!(noms, ["gros", "moyen", "petit"]);
}

#[test]
fn la_progression_finale_correspond_aux_totaux() {
    let tmp = TempDir::new().unwrap();
    for i in 0..50 {
        fichier(&tmp.path().join(format!("d{}/f{i}", i % 7)), 1000);
    }
    let progression = Progression::default();

    let rapport = scanner(tmp.path(), &Options::default(), &progression).unwrap();

    let etat = progression.etat();
    assert_eq!(etat.fichiers, rapport.racine.totaux.fichiers);
    assert_eq!(etat.taille_disque, rapport.racine.totaux.taille_disque);
}

// --- Gros et petits fichiers ---------------------------------------------------

#[test]
fn un_fichier_au_dessus_du_seuil_est_enregistre_individuellement() {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("video.mp4"), 2 * MO);
    fichier(&tmp.path().join("note.txt"), 10_000);

    let rapport = scanner_defaut(tmp.path());

    let racine = &rapport.racine;
    assert_eq!(racine.gros_fichiers.len(), 1);
    assert_eq!(racine.gros_fichiers[0].nom, "video.mp4");
    assert_eq!(racine.petits_fichiers.fichiers, 1, "note.txt est résumé");
}

#[test]
fn un_fichier_creux_est_juge_sur_sa_place_reelle_sur_le_disque() {
    // Un fichier « creux » annonce 100 Mo mais n'occupe presque rien sur le disque.
    let tmp = TempDir::new().unwrap();
    File::create(tmp.path().join("creux.img"))
        .unwrap()
        .set_len(100 * MO)
        .unwrap();

    let rapport = scanner_defaut(tmp.path());

    let racine = &rapport.racine;
    assert!(
        racine.gros_fichiers.is_empty(),
        "un fichier creux n'est pas « gros »"
    );
    assert_eq!(racine.petits_fichiers.taille_apparente, 100 * MO);
    assert!(racine.petits_fichiers.taille_disque < SEUIL_GROS_FICHIER);
}

// --- Liens --------------------------------------------------------------------

#[test]
fn les_liens_symboliques_ne_sont_jamais_suivis() {
    // Préparer : un gros fichier hors de l'arbre, un lien vers lui, et un lien
    // vers le dossier parent (qui ferait boucler un parcours naïf).
    let dehors = TempDir::new().unwrap();
    fichier(&dehors.path().join("enorme.bin"), 3 * MO);
    let tmp = TempDir::new().unwrap();
    symlink(
        dehors.path().join("enorme.bin"),
        tmp.path().join("lien-fichier"),
    )
    .unwrap();
    symlink(tmp.path(), tmp.path().join("boucle")).unwrap();

    // Agir : le scan doit se terminer
    let rapport = scanner_defaut(tmp.path());

    // Vérifier : les liens ne sont ni suivis ni comptés comme des fichiers
    // (AUDIT C-4)
    let racine = &rapport.racine;
    assert_eq!(racine.totaux.fichiers, 0);
    assert_eq!(
        racine.totaux.dossiers, 0,
        "le lien vers un dossier n'est pas un dossier"
    );
    assert!(
        racine.gros_fichiers.is_empty(),
        "la cible du lien n'est pas comptée"
    );
}

#[test]
fn liens_et_tubes_nommes_ne_comptent_pas_comme_petits_fichiers() {
    // AUDIT C-4 : « (2 petits fichiers) 0 o » pour un lien et un tube nommé
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("vrai.txt"), 10);
    symlink("vrai.txt", tmp.path().join("lien")).unwrap();
    // `mkfifo` existe sous Linux et macOS (`mknodat` de rustix, non).
    let cree = std::process::Command::new("mkfifo")
        .arg(tmp.path().join("tube"))
        .status()
        .unwrap();
    assert!(cree.success());

    let rapport = scanner_defaut(tmp.path());

    assert_eq!(rapport.racine.totaux.fichiers, 1, "vrai.txt seulement");
    assert_eq!(rapport.racine.petits_fichiers.fichiers, 1);
}

#[test]
fn un_fichier_a_plusieurs_noms_n_est_compte_qu_une_fois() {
    // Préparer : un fichier de 2 Mo et un second nom (lien physique) ailleurs
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("a/original.bin"), 2 * MO);
    fs::create_dir(tmp.path().join("b")).unwrap();
    fs::hard_link(
        tmp.path().join("a/original.bin"),
        tmp.path().join("b/second-nom.bin"),
    )
    .unwrap();

    // Agir
    let rapport = scanner_defaut(tmp.path());

    // Vérifier : deux noms, mais une seule fois la place sur le disque
    let fichiers = totaux_fichiers(&rapport.racine);
    let place_reelle = fs::metadata(tmp.path().join("a/original.bin"))
        .unwrap()
        .blocks()
        * 512;
    assert_eq!(fichiers.fichiers, 2);
    assert_eq!(fichiers.taille_disque, place_reelle);
    assert_eq!(nb_gros_fichiers(&rapport.racine), 1);
}

// --- Droits et frontières -------------------------------------------------------

/// Remet les droits d'un dossier à la fin du test, même s'il échoue, pour que
/// le dossier temporaire puisse être supprimé.
struct RestaurerDroits(PathBuf);

impl Drop for RestaurerDroits {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn un_dossier_illisible_est_signale_et_le_scan_continue() {
    if est_root() {
        eprintln!("test ignoré : root peut tout lire");
        return;
    }
    // Préparer
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("prive/secret.txt"), 100);
    fichier(&tmp.path().join("public/visible.txt"), 100);
    let prive = tmp.path().join("prive");
    fs::set_permissions(&prive, fs::Permissions::from_mode(0o000)).unwrap();
    let _restaurer = RestaurerDroits(prive.clone());

    // Agir
    let rapport = scanner_defaut(tmp.path());

    // Vérifier
    assert_eq!(rapport.illisibles.len(), 1);
    assert_eq!(rapport.illisibles[0].chemin, prive);
    assert_eq!(rapport.illisibles[0].raison, "accès refusé");
    assert!(rapport.racine.sous_dossier("prive").unwrap().illisible);
    assert_eq!(
        rapport.racine.totaux.fichiers, 1,
        "le fichier public est compté"
    );
}

#[test]
fn un_point_de_montage_n_est_pas_franchi() {
    // On simule un point de montage en le déclarant dans les options.
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("local/a"), 100);
    fichier(&tmp.path().join("autre-disque/b"), 100);
    let options = Options {
        points_de_montage: [tmp.path().join("autre-disque")].into(),
        ..Options::default()
    };

    let rapport = scanner(tmp.path(), &options, &Progression::default()).unwrap();

    assert_eq!(
        rapport.montages_croises,
        vec![tmp.path().join("autre-disque")]
    );
    assert!(rapport.racine.sous_dossier("autre-disque").is_none());
    assert_eq!(rapport.racine.totaux.fichiers, 1);
}

#[test]
fn la_racine_n_est_pas_traitee_comme_un_point_de_montage_a_eviter() {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("a"), 100);
    let options = Options {
        points_de_montage: [tmp.path().to_path_buf()].into(),
        ..Options::default()
    };

    let rapport = scanner(tmp.path(), &options, &Progression::default()).unwrap();

    assert_eq!(rapport.racine.totaux.fichiers, 1);
}

// --- Cas particuliers -----------------------------------------------------------

#[test]
fn un_nom_de_fichier_non_utf8_est_conserve_tel_quel() {
    let tmp = TempDir::new().unwrap();
    let nom = OsStr::from_bytes(b"photo-\xFF\xFE.jpg");
    fichier(&tmp.path().join(nom), 2 * MO);

    let rapport = scanner_defaut(tmp.path());

    assert_eq!(
        rapport.racine.gros_fichiers[0].nom.as_bytes(),
        nom.as_bytes()
    );
}

#[test]
fn la_date_la_plus_recente_remonte_jusqu_a_la_racine() {
    // Préparer : un fichier profond daté de 2035
    let tmp = TempDir::new().unwrap();
    let chemin = tmp.path().join("a/b/c/futur.txt");
    fichier(&chemin, 10);
    let date = SystemTime::UNIX_EPOCH + Duration::from_secs(2_051_222_400);
    File::options()
        .write(true)
        .open(&chemin)
        .unwrap()
        .set_modified(date)
        .unwrap();

    // Agir
    let rapport = scanner_defaut(tmp.path());

    // Vérifier
    assert_eq!(rapport.racine.plus_recent, 2_051_222_400);
}

#[test]
fn une_arborescence_tres_profonde_est_parcourue_sans_plantage() {
    let tmp = TempDir::new().unwrap();
    let mut chemin = tmp.path().to_path_buf();
    for _ in 0..1000 {
        chemin.push("d");
    }
    fichier(&chemin.join("fond.txt"), 10);

    let rapport = scanner_defaut(tmp.path());

    assert_eq!(rapport.racine.totaux.dossiers, 1000);
    assert_eq!(rapport.racine.totaux.fichiers, 1);
}

#[test]
fn scanner_un_fichier_au_lieu_d_un_dossier_est_une_erreur() {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("f"), 10);

    let resultat = scanner(
        &tmp.path().join("f"),
        &Options::default(),
        &Progression::default(),
    );

    assert!(resultat.is_err());
}

#[test]
fn un_scan_annule_s_arrete_et_le_signale() {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("a/b"), 10);
    let progression = Progression::default();
    progression.annuler();

    let rapport = scanner(tmp.path(), &Options::default(), &progression).unwrap();

    assert!(rapport.interrompu);
    assert_eq!(rapport.racine.totaux.fichiers, 0);
}

// --- Lecture seule ----------------------------------------------------------------

/// Photographie de l'arborescence : pour chaque chemin, (taille, date de
/// modification, date de changement d'état). L'heure d'accès est exclue :
/// lister un dossier peut la mettre à jour, c'est une lecture.
fn photographier(racine: &Path) -> BTreeMap<PathBuf, (u64, i64, i64, i64, i64)> {
    let mut photo = BTreeMap::new();
    let mut a_voir = vec![racine.to_path_buf()];
    while let Some(chemin) = a_voir.pop() {
        let m = fs::symlink_metadata(&chemin).unwrap();
        photo.insert(
            chemin.clone(),
            (
                m.size(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            ),
        );
        if m.is_dir() {
            for e in fs::read_dir(&chemin).unwrap() {
                a_voir.push(e.unwrap().path());
            }
        }
    }
    photo
}

#[test]
fn le_scan_ne_modifie_rien_sur_le_disque() {
    // Préparer : une arborescence variée
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("a/gros.bin"), 2 * MO);
    fichier(&tmp.path().join("a/b/petit.txt"), 10);
    symlink("a/gros.bin", tmp.path().join("lien")).unwrap();
    fs::hard_link(tmp.path().join("a/gros.bin"), tmp.path().join("second-nom")).unwrap();
    let avant = photographier(tmp.path());

    // Agir
    scanner_defaut(tmp.path());

    // Vérifier : mêmes chemins, mêmes tailles, mêmes dates
    let apres = photographier(tmp.path());
    assert_eq!(avant, apres);
}

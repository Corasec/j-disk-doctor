//! Tests de l'index : enregistrement, relecture, remplacement d'un bloc.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use j_disk_doctor::index::ecriture::chemin_temporaire;
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, Rapport, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    let mut f = File::create(chemin).unwrap();
    f.write_all(&vec![0xCD_u8; taille as usize]).unwrap();
}

/// Une petite arborescence variée, scannée.
fn arbre_scanne() -> (TempDir, Rapport) {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("Videos/film.mkv"), 3 * MO);
    fichier(&tmp.path().join("Videos/bande-annonce.mp4"), 2 * MO);
    fichier(&tmp.path().join("Documents/note.txt"), 500);
    fichier(&tmp.path().join("Documents/projets/code.rs"), 2_000);
    fichier(
        &tmp.path().join(OsStr::from_bytes(b"\xFFbizarre/photo.jpg")),
        2 * MO,
    );
    let rapport = scanner(tmp.path(), &Options::default(), &Progression::default()).unwrap();
    (tmp, rapport)
}

/// Enregistre un rapport dans `dossier/index.sqlite`.
fn enregistrer_rapport(rapport: &Rapport, dossier: &Path) -> PathBuf {
    let chemin = dossier.join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(rapport),
        selection: None,
        duree: Duration::from_millis(1234),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    chemin
}

// --- Aller-retour ------------------------------------------------------------

#[test]
fn les_totaux_relus_sont_ceux_du_scan() {
    // Préparer
    let (arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();

    // Agir
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racines = index.racines().unwrap();

    // Vérifier
    assert_eq!(racines.len(), 1);
    assert_eq!(racines[0].chemin, arbre.path());
    assert_eq!(racines[0].dossier.totaux, rapport.racine.totaux);
}

#[test]
fn les_sous_dossiers_sont_relus_du_plus_lourd_au_plus_leger() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;

    let sous = index.sous_dossiers(racine.id).unwrap();

    let attendus: Vec<_> = rapport
        .racine
        .sous_dossiers
        .iter()
        .map(|d| d.nom.clone())
        .collect();
    let relus: Vec<_> = sous.iter().map(|d| d.nom.clone()).collect();
    assert_eq!(relus, attendus);
    assert!(
        sous.windows(2)
            .all(|p| p[0].totaux.taille_disque >= p[1].totaux.taille_disque)
    );
}

#[test]
fn les_gros_fichiers_sont_relus_avec_leur_dossier() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;
    let videos = index
        .sous_dossiers(racine.id)
        .unwrap()
        .into_iter()
        .find(|d| d.nom == "Videos")
        .unwrap();

    let fichiers = index.gros_fichiers(videos.id).unwrap();

    let noms: Vec<_> = fichiers
        .iter()
        .map(|f| f.nom.to_string_lossy().into_owned())
        .collect();
    assert_eq!(noms, ["film.mkv", "bande-annonce.mp4"]);
}

#[test]
fn la_date_de_naissance_des_dossiers_et_fichiers_est_relue_telle_quelle() {
    // Préparer : celle du disque, lue comme le fait le panier (E4-17)
    let (arbre, rapport) = arbre_scanne();
    let naissance =
        |chemin: &Path| j_disk_doctor::panier::naissance(&fs::symlink_metadata(chemin).unwrap());
    let attendue_dossier = naissance(&arbre.path().join("Videos"));
    let attendue_fichier = naissance(&arbre.path().join("Videos/film.mkv"));
    let donnees = TempDir::new().unwrap();

    // Agir
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;
    let videos = index
        .sous_dossiers(racine.id)
        .unwrap()
        .into_iter()
        .find(|d| d.nom == "Videos")
        .unwrap();
    let film = index.gros_fichiers(videos.id).unwrap().remove(0);

    // Vérifier : à la nanoseconde (ou absente des deux côtés)
    assert_eq!(videos.naissance, attendue_dossier);
    assert_eq!(film.nom, "film.mkv");
    assert_eq!(film.naissance, attendue_fichier);
}

#[test]
fn un_instantane_non_monte_est_relu_comme_tel_et_un_exclu_reste_exclu() {
    // Préparer : comme le parcours les marque (AUDIT P-3, E1-9), sans btrfs.
    let (_arbre, mut rapport) = arbre_scanne();
    for sous in &mut rapport.racine.sous_dossiers {
        if sous.nom == "Videos" {
            sous.exclu = true;
            sous.instantane = true;
        } else if sous.nom == "Documents" {
            sous.exclu = true;
        }
    }
    let donnees = TempDir::new().unwrap();

    // Agir
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;
    let sous = index.sous_dossiers(racine.id).unwrap();
    let relu = |nom: &str| sous.iter().find(|d| d.nom == nom).unwrap().clone();

    // Vérifier
    let (videos, documents) = (relu("Videos"), relu("Documents"));
    assert!(videos.exclu && videos.instantane, "{videos:?}");
    assert!(documents.exclu && !documents.instantane, "{documents:?}");
}

#[test]
fn le_chemin_complet_d_un_dossier_est_reconstitue() {
    let (arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;
    let documents = index
        .sous_dossiers(racine.id)
        .unwrap()
        .into_iter()
        .find(|d| d.nom == "Documents")
        .unwrap();
    let projets = &index.sous_dossiers(documents.id).unwrap()[0];

    let chemin = index.chemin(projets.id).unwrap();

    assert_eq!(chemin, arbre.path().join("Documents/projets"));
}

#[test]
fn un_nom_non_utf8_survit_a_l_aller_retour() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;

    let noms: Vec<_> = index
        .sous_dossiers(racine.id)
        .unwrap()
        .into_iter()
        .map(|d| d.nom)
        .collect();

    assert!(
        noms.iter().any(|n| n.as_bytes() == b"\xFFbizarre"),
        "noms relus : {noms:?}"
    );
}

#[test]
fn les_plus_gros_fichiers_de_tout_l_index_sont_tries() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();

    let top = index.plus_gros_fichiers(2).unwrap();

    assert_eq!(top.len(), 2);
    assert_eq!(top[0].1.nom, "film.mkv");
}

#[test]
fn les_metadonnees_du_scan_sont_enregistrees() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();

    assert_eq!(index.meta("duree_ms").unwrap().as_deref(), Some("1234"));
    assert_eq!(index.meta("privilegie").unwrap().as_deref(), Some("0"));
    assert!(index.meta("date_scan").unwrap().is_some());
}

// --- Remplacement d'un bloc ----------------------------------------------------

#[test]
fn un_nouvel_enregistrement_remplace_l_ancien_sans_laisser_de_temporaire() {
    // Préparer : un premier index
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let chemin = enregistrer_rapport(&rapport, donnees.path());

    // Agir : un second enregistrement au même endroit
    enregistrer_rapport(&rapport, donnees.path());

    // Vérifier : un seul fichier, l'index, toujours lisible
    let fichiers: Vec<_> = fs::read_dir(donnees.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(fichiers, ["index.sqlite"]);
    assert!(Index::ouvrir(&chemin).is_ok());
}

#[test]
fn un_echec_d_ecriture_laisse_l_ancien_index_intact() {
    // Préparer : un index existant, puis on bloque le fichier temporaire en
    // créant un dossier à sa place : l'écriture va échouer.
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let chemin = enregistrer_rapport(&rapport, donnees.path());
    let avant = fs::read(&chemin).unwrap();
    let temporaire = chemin_temporaire(&chemin);
    fs::create_dir(&temporaire).unwrap();
    fichier(&temporaire.join("bloque"), 1);

    // Agir
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::ZERO,
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    let resultat = enregistrer(&chemin, &scan, None);

    // Vérifier
    assert!(resultat.is_err(), "l'écriture aurait dû échouer");
    assert_eq!(
        fs::read(&chemin).unwrap(),
        avant,
        "l'ancien index a été modifié"
    );
}

// --- Ouverture -----------------------------------------------------------------

#[test]
fn ouvrir_un_index_absent_explique_qu_il_faut_scanner() {
    let donnees = TempDir::new().unwrap();

    let erreur = Index::ouvrir(&donnees.path().join("index.sqlite"))
        .err()
        .unwrap();

    assert!(
        erreur.to_string().contains("jdd scan"),
        "message : {erreur}"
    );
}

#[test]
fn un_fichier_qui_n_est_pas_un_index_est_refuse() {
    let donnees = TempDir::new().unwrap();
    let chemin = donnees.path().join("index.sqlite");
    rusqlite::Connection::open(&chemin)
        .unwrap()
        .execute_batch("CREATE TABLE autre (x INTEGER);")
        .unwrap();

    let erreur = Index::ouvrir(&chemin).err().unwrap();

    assert!(
        erreur.to_string().contains("relancez un scan"),
        "message : {erreur}"
    );
}

#[test]
fn un_index_d_une_autre_version_est_refuse() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let chemin = enregistrer_rapport(&rapport, donnees.path());
    rusqlite::Connection::open(&chemin)
        .unwrap()
        .execute(
            "UPDATE meta SET valeur = '999' WHERE cle = 'version_schema'",
            [],
        )
        .unwrap();

    assert!(Index::ouvrir(&chemin).is_err());
}

#[test]
fn ouvrir_et_lire_l_index_ne_le_modifie_pas() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let chemin = enregistrer_rapport(&rapport, donnees.path());
    let avant = fs::read(&chemin).unwrap();

    {
        let index = Index::ouvrir(&chemin).unwrap();
        let racine = index.racines().unwrap()[0].dossier.id;
        index.sous_dossiers(racine).unwrap();
        index.plus_gros_fichiers(10).unwrap();
    }

    assert_eq!(fs::read(&chemin).unwrap(), avant);
}

// --- Sécurité de l'écriture ------------------------------------------------------

use std::os::unix::fs::PermissionsExt;

fn mode(chemin: &Path) -> u32 {
    fs::symlink_metadata(chemin).unwrap().permissions().mode() & 0o777
}

#[test]
fn l_index_n_est_lisible_que_par_son_proprietaire() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    fs::set_permissions(donnees.path(), fs::Permissions::from_mode(0o755)).unwrap();

    let chemin = enregistrer_rapport(&rapport, donnees.path());

    assert_eq!(mode(&chemin), 0o600, "fichier");
    assert_eq!(mode(donnees.path()), 0o700, "dossier");
}

#[test]
fn un_lien_piege_a_la_place_de_l_index_n_est_pas_suivi() {
    // Préparer : `index.sqlite` est un lien vers un fichier « victime »
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let ailleurs = TempDir::new().unwrap();
    let victime = ailleurs.path().join("victime");
    fs::write(&victime, b"contenu precieux").unwrap();
    std::os::unix::fs::symlink(&victime, donnees.path().join("index.sqlite")).unwrap();

    // Agir
    let chemin = enregistrer_rapport(&rapport, donnees.path());

    // Vérifier : la victime est intacte, l'index est un vrai fichier
    assert_eq!(fs::read(&victime).unwrap(), b"contenu precieux");
    assert!(fs::symlink_metadata(&chemin).unwrap().is_file());
    assert!(Index::ouvrir(&chemin).is_ok());
}

#[test]
fn un_lien_piege_a_la_place_du_temporaire_n_est_pas_suivi() {
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let ailleurs = TempDir::new().unwrap();
    let victime = ailleurs.path().join("victime");
    fs::write(&victime, b"contenu precieux").unwrap();
    let index = donnees.path().join("index.sqlite");
    std::os::unix::fs::symlink(&victime, chemin_temporaire(&index)).unwrap();

    enregistrer_rapport(&rapport, donnees.path());

    assert_eq!(fs::read(&victime).unwrap(), b"contenu precieux");
    assert!(!chemin_temporaire(&index).exists(), "pas de déchet");
}

#[test]
fn un_dossier_d_index_qui_est_un_lien_est_refuse() {
    let (_arbre, rapport) = arbre_scanne();
    let racine = TempDir::new().unwrap();
    let ailleurs = racine.path().join("ailleurs");
    fs::create_dir(&ailleurs).unwrap();
    let lien = racine.path().join("donnees");
    std::os::unix::fs::symlink(&ailleurs, &lien).unwrap();
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::ZERO,
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };

    let resultat = enregistrer(&lien.join("index.sqlite"), &scan, None);

    assert!(resultat.is_err());
    assert!(
        fs::read_dir(&ailleurs).unwrap().next().is_none(),
        "rien écrit"
    );
}

// --- Dépôts git ----------------------------------------------------------------

#[test]
fn les_depots_git_d_un_dossier_sont_retrouves_dans_l_index() {
    // Préparer : deux dépôts (dont un imbriqué) et un dossier ordinaire
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("projets/app/.git/objects")).unwrap();
    fs::create_dir_all(tmp.path().join("projets/app/vendor/lib/.git")).unwrap();
    fs::create_dir_all(tmp.path().join("projets/notes")).unwrap();
    let rapport = scanner(tmp.path(), &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = index.racines().unwrap()[0].dossier.id;

    // Agir
    let mut depots = index.depots_git(racine).unwrap();
    depots.sort();

    // Vérifier
    assert_eq!(
        depots,
        [
            tmp.path().join("projets/app"),
            tmp.path().join("projets/app/vendor/lib")
        ]
    );
}

// --- Identité (schéma v2) ------------------------------------------------------

#[test]
fn l_identite_des_dossiers_et_fichiers_est_enregistree() {
    use std::os::unix::fs::MetadataExt;
    let (arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;
    let videos = index
        .sous_dossiers(racine.id)
        .unwrap()
        .into_iter()
        .find(|d| d.nom == "Videos")
        .unwrap();
    let film = &index.gros_fichiers(videos.id).unwrap()[0];

    let meta_videos = fs::symlink_metadata(arbre.path().join("Videos")).unwrap();
    let meta_film = fs::symlink_metadata(arbre.path().join("Videos/film.mkv")).unwrap();
    assert_eq!(
        (videos.peripherique, videos.inode),
        (meta_videos.dev(), meta_videos.ino())
    );
    assert_eq!(
        (film.peripherique, film.inode),
        (meta_film.dev(), meta_film.ino())
    );
}

// --- Repères (E5-1) ------------------------------------------------------------

#[test]
fn les_fichiers_reperes_d_un_dossier_sont_notes_au_scan_et_relus() {
    // Préparer : un projet Node et un dossier ordinaire ; un lien nommé
    // `Cargo.toml` ne compte pas.
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("site/package.json"), 10);
    fichier(&tmp.path().join("site/.nvmrc"), 3);
    fichier(&tmp.path().join("notes/liste.txt"), 10);
    std::os::unix::fs::symlink("/etc/hostname", tmp.path().join("notes/Cargo.toml")).unwrap();
    let rapport = scanner(tmp.path(), &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();

    // Agir
    let index = Index::ouvrir(&enregistrer_rapport(&rapport, donnees.path())).unwrap();
    let racine = &index.racines().unwrap()[0].dossier;
    let sous = index.sous_dossiers(racine.id).unwrap();

    // Vérifier
    let reperes = |nom: &str| {
        sous.iter()
            .find(|d| d.nom == nom)
            .unwrap()
            .reperes
            .noms()
            .collect::<Vec<_>>()
    };
    assert_eq!(reperes("site"), ["package.json", ".nvmrc"]);
    assert!(reperes("notes").is_empty(), "un lien n'est pas un repère");
}

#[test]
fn un_scan_retire_le_fichier_temporaire_laisse_par_un_kill_9() {
    // Préparer : le reste d'une écriture interrompue, d'un processus
    // disparu, vieux de deux heures (AUDIT L8-4)
    let (_arbre, rapport) = arbre_scanne();
    let donnees = TempDir::new().unwrap();
    let mut enfant = std::process::Command::new("true").spawn().unwrap();
    let mort = enfant.id();
    enfant.wait().unwrap();
    let reste = donnees.path().join(format!("index.sqlite.tmp-{mort}"));
    fichier(&reste, 4096);
    File::open(&reste)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(7200))
        .unwrap();

    // Agir
    let chemin = enregistrer_rapport(&rapport, donnees.path());

    // Vérifier : il ne reste que l'index
    let fichiers: Vec<_> = fs::read_dir(donnees.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(fichiers, [OsStr::new("index.sqlite")]);
    assert!(Index::ouvrir(&chemin).is_ok());
}

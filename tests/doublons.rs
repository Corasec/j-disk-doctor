//! Recherche de doublons de bout en bout : scan d'un dossier jetable, index,
//! puis entonnoir taille → identité → empreintes.

use std::fs;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::doublons::{self, Avancement, Preferences, Raison};
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

const MO: usize = 1024 * 1024;

fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

/// 2 Mo de contenu varié, dérivé de `graine`.
fn contenu(graine: u8) -> Vec<u8> {
    (0..2 * MO)
        .map(|i| ((i % 251) as u8).wrapping_add(graine))
        .collect()
}

#[test]
fn les_doublons_sont_trouves_dans_l_index_et_les_faux_ecartes() {
    // Nom visible : `TempDir::new()` donnerait `/tmp/.tmpXXXX`, un dossier
    // caché, que la recherche écarte (données d'application).
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    let photo = contenu(1);
    ecrire(&h.join("Images/vacances/photo.raw"), &photo);
    ecrire(&h.join("Downloads/photo.raw"), &photo);
    ecrire(&h.join("Downloads/photo (1).raw"), &photo);
    // Un lien physique : un second nom du même fichier, pas un doublon.
    fs::hard_link(h.join("Downloads/photo.raw"), h.join("lien.raw")).unwrap();
    // Même contenu, mais dans des endroits jamais examinés.
    ecrire(&h.join("projet/.git/objects/ab/cdef"), &photo);
    ecrire(&h.join("projet/node_modules/x/photo.raw"), &photo);
    ecrire(&h.join(".cache/vignettes/photo.raw"), &photo);
    // Copies internes d'un outil décrit par une règle (comme le NDK Android).
    ecrire(&h.join("Android/Sdk/ndk/21/libc.a"), &contenu(3));
    ecrire(&h.join("Android/Sdk/ndk/23/libc.a"), &contenu(3));
    // Fichiers suivis dans un dépôt git : ils appartiennent au projet, qui
    // peut les regénérer ou disparaître : ni proposés ni gardés.
    fs::create_dir_all(h.join("code/app/.git")).unwrap();
    ecrire(&h.join("code/app/static/photo.raw"), &photo);
    // Deux copies d'un site web (sans git) : leurs fichiers appartiennent
    // chacun à son site.
    ecrire(&h.join("Downloads/site/wp-settings.php"), b"<?php");
    ecrire(
        &h.join("Downloads/site/wp-includes/react-dom.js"),
        &contenu(4),
    );
    ecrire(&h.join("Downloads/ancien-site/wp-settings.php"), b"<?php");
    ecrire(
        &h.join("Downloads/ancien-site/wp-includes/react-dom.js"),
        &contenu(4),
    );
    // Même taille, autre contenu.
    ecrire(&h.join("Documents/autre.raw"), &contenu(2));

    let rapport = scanner(h, &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let fichier_index = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&fichier_index, &scan, None).unwrap();
    let index = Index::ouvrir(&fichier_index).unwrap();
    let env = Environnement::depuis(h, |_| None);
    let texte = r#"
[[regle]]
id = "cache-test"
nom = "Caches"
famille = "Bureau"
chemins = ["~/.cache"]
risque = "regenerable"
c_est_quoi = "x"

[[regle]]
id = "sdk-test"
nom = "SDK"
famille = "Android"
chemins = ["~/Android"]
risque = "a-verifier"
c_est_quoi = "x"
"#;
    let mut regles = Regles::default();
    regles.ajouter(analyser(texte, "test.toml", &env).unwrap());

    let candidats = doublons::candidats(&index, &regles).unwrap();
    let groupes = doublons::rechercher(candidats, &Preferences::pour(&env), &Avancement::default());

    // Un seul groupe : les fichiers des sites et du dépôt sont écartés.
    assert_eq!(groupes.len(), 1, "{groupes:#?}");
    let groupe = &groupes[0];
    // Trois copies réelles : le lien physique compte pour un seul fichier
    // (il est l'une des deux copies de Downloads, sous l'un de ses noms).
    assert_eq!(groupe.copies.len(), 3, "{groupe:#?}");
    assert_eq!(
        groupe.exemplaire_garde().chemin,
        h.join("Images/vacances/photo.raw")
    );
    assert_eq!(groupe.raison, Raison::Reference);
    assert!(groupe.gain() >= 2 * 2 * MO as u64 - 1);
    for c in &groupe.copies {
        let texte = c.chemin.to_string_lossy();
        assert!(
            !texte.contains(".git")
                && !texte.contains("node_modules")
                && !texte.contains(".cache")
                && !texte.contains("Android")
                && !texte.contains("code/app")
                && !texte.contains("site/")
        );
    }
}

// --- Dossiers identiques (E7-4) ---------------------------------------------------------

/// Scanne `h` dans un index jetable.
fn indexer(h: &Path) -> (TempDir, Index) {
    let rapport = scanner(h, &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let fichier_index = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&fichier_index, &scan, None).unwrap();
    let index = Index::ouvrir(&fichier_index).unwrap();
    (donnees, index)
}

/// Un dossier de plus de 10 Mo : cinq gros fichiers (contenus dérivés de
/// `graine`), des petits fichiers et un sous-dossier.
fn remplir(dossier: &Path, graine: u8) {
    for i in 0..5 {
        ecrire(
            &dossier.join(format!("gros-{i}.bin")),
            &contenu(graine.wrapping_add(i)),
        );
    }
    ecrire(&dossier.join("notes.txt"), b"petit fichier");
    ecrire(&dossier.join("2024/legende.txt"), b"un autre petit");
}

#[test]
fn les_dossiers_identiques_sont_proposes_entiers_et_seulement_eux() {
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    // Un album et sa copie dans Téléchargements.
    remplir(&h.join("Photos/album"), 10);
    remplir(&h.join("Downloads/album"), 10);
    // Deux projets différents qui partagent un dossier identique : le
    // retirer de l'un casserait ce projet.
    for projet in ["code/site-a", "code/site-b"] {
        ecrire(&h.join(projet).join("package.json"), projet.as_bytes());
        remplir(&h.join(projet).join("static/plugins"), 40);
    }
    // Un projet copié en entier : là, la copie complète peut partir.
    for projet in ["Documents/appli", "Downloads/appli-copie"] {
        ecrire(&h.join(projet).join("package.json"), b"{}");
        remplir(&h.join(projet).join("src"), 70);
    }
    let (_donnees, index) = indexer(h);
    let env = Environnement::depuis(h, |_| None);

    let groupes = doublons::tout_rechercher(
        &index,
        &Regles::default(),
        &Preferences::pour(&env),
        &Avancement::default(),
    )
    .unwrap()
    .groupes;

    let resume: Vec<(bool, Vec<std::path::PathBuf>)> = groupes
        .iter()
        .map(|g| {
            let mut chemins: Vec<_> = g.copies.iter().map(|c| c.chemin.clone()).collect();
            chemins.sort();
            (g.est_dossier(), chemins)
        })
        .collect();
    assert_eq!(
        resume.len(),
        2,
        "les fichiers des dossiers copiés ne sont pas proposés à part : {resume:#?}"
    );
    assert!(resume.contains(&(
        true,
        vec![h.join("Downloads/album"), h.join("Photos/album")]
    )));
    assert!(resume.contains(&(
        true,
        vec![h.join("Documents/appli"), h.join("Downloads/appli-copie")]
    )));
    let album = groupes
        .iter()
        .find(|g| g.exemplaire_garde().chemin.ends_with("album"))
        .unwrap();
    assert_eq!(album.exemplaire_garde().chemin, h.join("Photos/album"));
    assert_eq!(album.raison, Raison::Reference);
    assert!(album.gain() >= 5 * 2 * MO as u64);
}

// --- Dossiers presque identiques (E7-9) -------------------------------------------------

/// Deux versions d'un site, rangées à des profondeurs différentes : cinq gros
/// fichiers communs, un modifié, un propre à l'ancienne version.
fn deux_versions_de_site(h: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let (ancien, nouveau) = (h.join("Downloads/old/site_old"), h.join("Downloads/site"));
    for (d, graine) in [(&ancien, 50), (&nouveau, 60)] {
        ecrire(&d.join("wp-settings.php"), b"<?php");
        for i in 0..5 {
            ecrire(
                &d.join(format!("wp-content/uploads/image-{i}.png")),
                &contenu(20 + i),
            );
        }
        ecrire(&d.join("wp-content/themes/style.css"), &contenu(graine));
    }
    ecrire(&ancien.join("sauvegarde/base.sql"), &contenu(70));
    (ancien, nouveau)
}

fn rechercher_tout(h: &Path) -> doublons::Resultats {
    let (_donnees, index) = indexer(h);
    let env = Environnement::depuis(h, |_| None);
    doublons::tout_rechercher(
        &index,
        &Regles::default(),
        &Preferences::pour(&env),
        &Avancement::default(),
    )
    .unwrap()
}

#[test]
fn deux_versions_d_un_site_sont_proposees_avec_ce_que_chacune_perdrait() {
    // Préparer
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    let (ancien, nouveau) = deux_versions_de_site(h);

    // Agir
    let resultats = rechercher_tout(h);

    // Vérifier
    assert_eq!(resultats.presque.len(), 1, "{:#?}", resultats.presque);
    let r = &resultats.presque[0];
    let mut paire = [r.a.chemin.clone(), r.b.chemin.clone()];
    paire.sort();
    assert_eq!(paire, [ancien.clone(), nouveau]);
    let cote_ancien = if r.a.chemin == ancien { &r.a } else { &r.b };
    let mut perdus: Vec<_> = cote_ancien
        .a_perdre()
        .map(|f| f.relatif.to_string_lossy().into_owned())
        .collect();
    perdus.sort();
    assert_eq!(
        perdus,
        ["sauvegarde/base.sql", "wp-content/themes/style.css"]
    );
    assert!(r.recouvrement() >= 60, "{} %", r.recouvrement());
}

#[test]
fn un_dossier_dans_un_projet_n_est_jamais_propose() {
    // Préparer : deux projets différents dont les sous-dossiers `vendor` se
    // ressemblent ; les projets eux-mêmes diffèrent trop (gros fichiers
    // propres à chacun).
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    for (projet, graine) in [("code/a", 100), ("code/b", 110)] {
        let p = h.join(projet);
        ecrire(&p.join("package.json"), projet.as_bytes());
        for i in 0..5 {
            ecrire(&p.join(format!("vendor/lib-{i}.js")), &contenu(80 + i));
            ecrire(&p.join(format!("donnees/d-{i}.bin")), &contenu(graine + i));
        }
        ecrire(&p.join("vendor/version.js"), &contenu(graine + 9));
    }

    // Agir
    let resultats = rechercher_tout(h);

    // Vérifier
    assert!(
        resultats.presque.is_empty(),
        "un sous-dossier de projet a été proposé : {:#?}",
        resultats.presque
    );
}

#[test]
fn un_album_copie_dans_un_fourre_tout_n_est_propose_qu_une_fois_comme_identique() {
    // Préparer : l'album est copié dans Téléchargements, qui contient bien
    // d'autres choses.
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    remplir(&h.join("Photos/album"), 10);
    remplir(&h.join("Downloads/album"), 10);
    for i in 0..10 {
        ecrire(
            &h.join(format!("Downloads/divers/f{i}.bin")),
            &contenu(200 + i),
        );
    }

    // Agir
    let resultats = rechercher_tout(h);

    // Vérifier : le groupe identique (E7-4), et ni `Photos ↔ Downloads` ni
    // `album ↔ album` en double parmi les presque identiques.
    assert!(resultats.groupes.iter().any(|g| g.est_dossier()));
    assert!(
        resultats.presque.is_empty(),
        "{:#?}",
        resultats
            .presque
            .iter()
            .map(|r| (&r.a.chemin, &r.b.chemin))
            .collect::<Vec<_>>()
    );
}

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

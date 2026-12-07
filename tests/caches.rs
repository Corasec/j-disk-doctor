//! Tests de la détection des caches dans l'index (onglet Caches).

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::caches;
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

const KO: usize = 1024;

fn fichier(chemin: &Path, taille: usize) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![1; taille])
        .unwrap();
}

/// Un faux dossier personnel, scanné et indexé, avec des règles de test
/// dont le `~` désigne ce dossier.
fn preparer() -> (TempDir, TempDir, Index, Regles) {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fichier(&h.join(".cache/pip/wheel.whl"), 300 * KO);
    fichier(&h.join(".cache/divers/x"), 100 * KO);
    fichier(&h.join(".config/Code/Cache/a"), 200 * KO);
    fichier(&h.join(".config/Slack/Cache/b"), 50 * KO);
    fichier(&h.join(".config/coffre/Cache/c"), 10 * KO);
    fichier(&h.join("Documents/notes.txt"), 10 * KO);

    let rapport = scanner(h, &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let chemin_index = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin_index, &scan, None).unwrap();

    let env = Environnement::depuis(h, |_| None);
    let texte = r#"
[[regle]]
id = "cache-test"
nom = "Caches des applications"
famille = "Bureau"
chemins = ["~/.cache"]
risque = "regenerable"
c_est_quoi = "x"

[[regle]]
id = "pip-test"
nom = "pip"
famille = "Développement"
chemins = ["~/.cache/pip"]
risque = "regenerable"
c_est_quoi = "x"

[[regle]]
id = "electron-test"
nom = "Caches Electron"
famille = "Bureau"
chemins = ["~/.config/*/Cache"]
risque = "regenerable"
c_est_quoi = "x"

[[regle]]
id = "coffre-test"
nom = "Coffre"
famille = "Protégé"
chemins = ["~/.config/coffre"]
risque = "protege"
c_est_quoi = "x"
"#;
    let mut regles = Regles::default();
    regles.ajouter(analyser(texte, "test.toml", &env).unwrap());
    let index = Index::ouvrir(&chemin_index).unwrap();
    (home, donnees, index, regles)
}

#[test]
fn un_motif_avec_etoile_trouve_un_dossier_par_application() {
    let (home, _donnees, index, regles) = preparer();

    let trouves = caches::detecter(&index, &regles).unwrap();

    let electron = trouves
        .iter()
        .find(|c| c.regle.id == "electron-test")
        .unwrap();
    let chemins: Vec<_> = electron
        .emplacements
        .iter()
        .map(|e| e.chemin.clone())
        .collect();
    assert_eq!(
        chemins,
        vec![
            home.path().join(".config/Code/Cache"),
            home.path().join(".config/Slack/Cache")
        ],
        "du plus gros au plus petit, sans le cache du dossier protégé"
    );
}

#[test]
fn les_familles_sont_rangees_de_la_plus_lourde_a_la_plus_legere() {
    let (_home, _donnees, index, regles) = preparer();

    let trouves = caches::detecter(&index, &regles).unwrap();

    let familles: Vec<&str> = trouves.iter().map(|c| c.regle.famille.as_str()).collect();
    // Bureau : ~/.cache (≈ 400 Ko) + Electron (≈ 250 Ko) ; Développement : pip (≈ 300 Ko).
    assert_eq!(familles, vec!["Bureau", "Bureau", "Développement"]);
    assert_eq!(trouves[0].regle.id, "cache-test");
}

#[test]
fn le_total_ne_compte_pas_deux_fois_un_cache_dans_un_autre() {
    let (_home, _donnees, index, regles) = preparer();
    let trouves = caches::detecter(&index, &regles).unwrap();

    let total = caches::total(&trouves);

    let somme: u64 = trouves.iter().map(caches::Cache::taille).sum();
    let pip = trouves.iter().find(|c| c.regle.id == "pip-test").unwrap();
    assert_eq!(total, somme - pip.taille(), "pip est déjà dans ~/.cache");
}

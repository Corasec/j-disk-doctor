//! Module Dev : projets trouvés dans l'index, dossiers régénérables, état git.
//!
//! Un faux dossier personnel jetable, scanné ; rien d'autre n'est touché.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use j_disk_doctor::dev::projets::{self, Projet, Sorte};
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

/// Un dossier personnel jetable au nom visible (`/tmp/.tmpXXX` serait un
/// dossier caché, écarté comme les données d'application).
fn maison() -> TempDir {
    tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap()
}

/// Scanne `h` et liste ses projets (avec `h` pour dossier personnel).
fn projets_de(h: &Path) -> Vec<Projet> {
    let rapport = scanner(h, &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let fichier = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&fichier, &scan, None).unwrap();
    let index = Index::ouvrir(&fichier).unwrap();
    projets::lister(&index, Some(h)).unwrap()
}

fn noms(projets: &[Projet]) -> Vec<String> {
    let mut noms: Vec<String> = projets.iter().map(Projet::nom).collect();
    noms.sort();
    noms
}

fn git(dossier: &Path, arguments: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dossier)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

// --- Projets (E5-1) --------------------------------------------------------------------

#[test]
fn les_projets_sont_trouves_partout_avec_git_ou_un_repere() {
    // Préparer : un dépôt git sans repère, un site sans git, rangés loin
    // l'un de l'autre.
    let home = maison();
    let h = home.path();
    fs::create_dir_all(h.join("travail/outil/.git")).unwrap();
    ecrire(&h.join("travail/outil/main.c"), "int main;");
    ecrire(&h.join("Downloads/site/wp-settings.php"), "<?php");

    // Agir
    let projets = projets_de(h);

    // Vérifier
    assert_eq!(noms(&projets), ["outil", "site"]);
    let outil = projets.iter().find(|p| p.nom() == "outil").unwrap();
    assert!(outil.git);
}

#[test]
fn un_projet_dans_un_projet_est_rattache_au_plus_haut() {
    // Préparer : un monorepo et ses paquets.
    let home = maison();
    let h = home.path();
    ecrire(&h.join("mono/package.json"), "{}");
    ecrire(&h.join("mono/paquets/a/package.json"), "{}");
    ecrire(&h.join("mono/paquets/b/Cargo.toml"), "");

    // Agir
    let projets = projets_de(h);

    // Vérifier
    assert_eq!(noms(&projets), ["mono"]);
}

#[test]
fn ni_le_dossier_personnel_ni_les_zones_exclues_ne_sont_des_projets() {
    // Préparer : un Makefile dans le dossier personnel, des paquets dans un
    // cache caché et dans un node_modules.
    let home = maison();
    let h = home.path();
    ecrire(&h.join("Makefile"), "all:");
    ecrire(&h.join(".cache/outil/paquet/package.json"), "{}");
    ecrire(&h.join("app/package.json"), "{}");
    ecrire(&h.join("app/node_modules/lodash/package.json"), "{}");

    // Agir
    let projets = projets_de(h);

    // Vérifier
    assert_eq!(noms(&projets), ["app"]);
}

// --- Dossiers régénérables (E5-2) ------------------------------------------------------

#[test]
fn les_dossiers_regenerables_sont_reconnus_selon_le_projet() {
    // Préparer : chaque dossier n'est régénérable que dans le bon projet.
    let home = maison();
    let h = home.path();
    ecrire(&h.join("web/package.json"), "{}");
    ecrire(&h.join("web/node_modules/x/index.js"), "x");
    ecrire(&h.join("web/.next/cache/a"), "a");
    ecrire(&h.join("web/build/notes.txt"), "pas Gradle : à garder");
    ecrire(&h.join("rust/Cargo.toml"), "");
    ecrire(&h.join("rust/target/debug/app"), "binaire");
    ecrire(&h.join("py/pyproject.toml"), "");
    ecrire(&h.join("py/.venv/pyvenv.cfg"), "home = /usr");
    ecrire(&h.join("andro/settings.gradle"), "");
    ecrire(&h.join("andro/app/build.gradle"), "");
    ecrire(&h.join("andro/app/build/outputs/apk"), "apk");

    // Agir
    let projets = projets_de(h);

    // Vérifier
    let sortes = |nom: &str| {
        let mut s: Vec<(String, Sorte)> = projets
            .iter()
            .find(|p| p.nom() == nom)
            .unwrap()
            .regenerables
            .iter()
            .map(|r| {
                (
                    r.chemin.file_name().unwrap().to_string_lossy().into(),
                    r.sorte,
                )
            })
            .collect();
        s.sort_by(|a, b| a.0.cmp(&b.0));
        s
    };
    assert_eq!(
        sortes("web"),
        [
            (".next".to_string(), Sorte::CacheWeb),
            ("node_modules".to_string(), Sorte::ModulesNode)
        ],
        "build/ d'un projet Node n'est pas pris"
    );
    assert_eq!(sortes("rust"), [("target".to_string(), Sorte::CibleCargo)]);
    assert_eq!(
        sortes("py"),
        [(".venv".to_string(), Sorte::EnvironnementPython)]
    );
    assert_eq!(
        sortes("andro"),
        [("build".to_string(), Sorte::Gradle)],
        "le build/ du module app (qui a son build.gradle)"
    );
}

#[test]
fn un_monorepo_a_un_regenerable_par_paquet_sans_descendre_dedans() {
    // Préparer
    let home = maison();
    let h = home.path();
    ecrire(&h.join("mono/package.json"), "{}");
    for paquet in ["a", "b"] {
        ecrire(&h.join(format!("mono/paquets/{paquet}/package.json")), "{}");
        ecrire(
            &h.join(format!(
                "mono/paquets/{paquet}/node_modules/dep/node_modules/x/i.js"
            )),
            "x",
        );
    }

    // Agir
    let projets = projets_de(h);

    // Vérifier : deux node_modules, pas ceux qu'ils contiennent.
    let chemins: Vec<String> = projets[0]
        .regenerables
        .iter()
        .map(|r| r.chemin.strip_prefix(h).unwrap().display().to_string())
        .collect();
    let mut chemins = chemins;
    chemins.sort();
    assert_eq!(
        chemins,
        ["mono/paquets/a/node_modules", "mono/paquets/b/node_modules"]
    );
}

// --- État git (E5-2) -------------------------------------------------------------------

#[test]
fn l_etat_git_donne_le_dernier_commit_et_le_travail_en_danger() {
    // Préparer : un dépôt avec un commit, jamais poussé.
    let tmp = TempDir::new().unwrap();
    let depot = tmp.path().join("app");
    ecrire(&depot.join("main.rs"), "fn main() {}");
    if !git(&depot, &["init", "-b", "main"])
        || !git(&depot, &["add", "."])
        || !git(&depot, &["commit", "-m", "premier"])
    {
        return; // git absent : rien à tester
    }

    // Agir
    let etat = projets::etat_git(&depot);
    ecrire(&depot.join("brouillon.rs"), "travail en cours");
    let apres = projets::etat_git(&depot);

    // Vérifier
    assert!(etat.dernier_commit.is_some_and(|d| d > 0));
    assert!(
        etat.probleme.as_deref().unwrap().contains("jamais poussée"),
        "{etat:?}"
    );
    assert!(
        apres.probleme.as_deref().unwrap().contains("non commité"),
        "{apres:?}"
    );
}

#[test]
fn un_dossier_suivi_par_git_est_reconnu() {
    // Préparer : `vendor/` commité, `node_modules/` ignoré.
    let tmp = TempDir::new().unwrap();
    let depot = tmp.path().join("app");
    ecrire(&depot.join("vendor/lib.php"), "<?php");
    ecrire(&depot.join("node_modules/x/i.js"), "x");
    ecrire(&depot.join(".gitignore"), "node_modules/\n");
    if !git(&depot, &["init", "-b", "main"])
        || !git(&depot, &["add", "."])
        || !git(&depot, &["commit", "-m", "premier"])
    {
        return; // git absent : rien à tester
    }

    // Agir / vérifier
    assert!(projets::suivi_par_git(&depot, &depot.join("vendor")));
    assert!(!projets::suivi_par_git(&depot, &depot.join("node_modules")));
}

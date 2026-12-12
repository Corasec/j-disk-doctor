//! Module Dev : projets trouvés dans l'index, dossiers régénérables, état git.
//!
//! Un faux dossier personnel jetable, scanné ; rien d'autre n'est touché.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use j_disk_doctor::dev::besoins::{self, Besoin};
use j_disk_doctor::dev::outils::{self, Groupe};
use j_disk_doctor::dev::projets::{self, Projet, Sorte};
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::regles::Environnement;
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

/// Scanne `h` et ouvre l'index (gardé dans le `TempDir` renvoyé).
fn indexer(h: &Path) -> (Index, TempDir) {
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
    (Index::ouvrir(&fichier).unwrap(), donnees)
}

/// Scanne `h` et liste ses projets (avec `h` pour dossier personnel).
fn projets_de(h: &Path) -> Vec<Projet> {
    let (index, _donnees) = indexer(h);
    projets::lister(&index, Some(h)).unwrap()
}

/// Scanne `h` et fait l'inventaire des outils (sans variable d'environnement).
fn outils_de(h: &Path) -> Vec<Groupe> {
    let (index, _donnees) = indexer(h);
    let env = Environnement::depuis(h, |_| None);
    let projets = projets::lister(&index, Some(h)).unwrap();
    let android = outils::racines_android(&env, |_| None);
    outils::inventorier(&index, &env, &android, &projets).unwrap()
}

/// Les versions d'un groupe « outil (gestionnaire) », dans l'ordre.
fn versions(groupes: &[Groupe], titre: &str) -> Vec<String> {
    groupes
        .iter()
        .find(|g| g.titre() == titre)
        .unwrap_or_else(|| panic!("pas de groupe {titre} : {groupes:#?}"))
        .versions
        .iter()
        .map(|v| v.libelle.clone())
        .collect()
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
        etat.probleme
            .as_ref()
            .unwrap()
            .explication()
            .contains("jamais poussée"),
        "{etat:?}"
    );
    assert!(
        apres
            .probleme
            .as_ref()
            .unwrap()
            .explication()
            .contains("non commité"),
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

// --- Outils installés (E5-3 à E5-7) ----------------------------------------------------

#[test]
fn les_versions_de_node_sont_inventoriees_avec_le_defaut_et_les_paquets_globaux() {
    // Préparer : trois versions nvm (alias par défaut « 18 »), une fnm.
    let home = maison();
    let h = home.path();
    for v in ["v9.11.2", "v18.3.0", "v18.20.5"] {
        ecrire(&h.join(format!(".nvm/versions/node/{v}/bin/node")), "elf");
    }
    ecrire(
        &h.join(".nvm/versions/node/v18.20.5/lib/node_modules/npm/package.json"),
        "{}",
    );
    ecrire(
        &h.join(".nvm/versions/node/v18.20.5/lib/node_modules/typescript/package.json"),
        "{}",
    );
    ecrire(
        &h.join(".nvm/versions/node/v18.20.5/lib/node_modules/@vue/cli/package.json"),
        "{}",
    );
    ecrire(&h.join(".nvm/alias/default"), "18\n");
    ecrire(
        &h.join(".local/share/fnm/node-versions/v20.1.0/installation/bin/node"),
        "elf",
    );

    // Agir
    let groupes = outils_de(h);

    // Vérifier
    assert_eq!(
        versions(&groupes, "Node (nvm)"),
        ["v9.11.2", "v18.3.0", "v18.20.5"]
    );
    assert_eq!(versions(&groupes, "Node (fnm)"), ["v20.1.0"]);
    let nvm = groupes.iter().find(|g| g.titre() == "Node (nvm)").unwrap();
    let defauts: Vec<&str> = nvm
        .versions
        .iter()
        .filter(|v| v.defaut)
        .map(|v| v.version.as_str())
        .collect();
    assert_eq!(
        defauts,
        ["v18.20.5"],
        "« 18 » désigne la plus récente des 18"
    );
    assert_eq!(
        nvm.versions[2].globaux,
        ["@vue/cli", "typescript"],
        "npm, livré avec Node, n'est pas compté"
    );
    assert_eq!(
        nvm.versions[0].desinstaller,
        ["nvm", "uninstall", "v9.11.2"]
    );
}

#[test]
fn le_sdk_android_est_inventorie_avec_les_noms_de_sdkmanager() {
    // Préparer
    let home = maison();
    let h = home.path();
    ecrire(
        &h.join("Android/Sdk/platforms/android-34/android.jar"),
        "jar",
    );
    ecrire(
        &h.join("Android/Sdk/platforms/android-9/android.jar"),
        "jar",
    );
    ecrire(&h.join("Android/Sdk/build-tools/34.0.0/aapt"), "elf");
    ecrire(
        &h.join("Android/Sdk/system-images/android-34/google_apis/x86_64/system.img"),
        "img",
    );
    ecrire(
        &h.join("Android/Sdk/ndk/26.1.10909125/source.properties"),
        "",
    );
    ecrire(&h.join(".android/avd/Pixel_7.avd/config.ini"), "");
    ecrire(&h.join(".android/avd/Pixel_7.ini"), "");

    // Agir
    let groupes = outils_de(h);

    // Vérifier
    assert_eq!(
        versions(&groupes, "Android SDK (sdkmanager)"),
        [
            "build-tools;34.0.0",
            "ndk;26.1.10909125",
            "platforms;android-9",
            "platforms;android-34",
            "system-images;android-34;google_apis;x86_64",
        ]
    );
    let image = groupes
        .iter()
        .flat_map(|g| &g.versions)
        .find(|v| v.libelle.starts_with("system-images"))
        .unwrap();
    assert_eq!(
        image.desinstaller,
        [
            "sdkmanager",
            "--uninstall",
            "system-images;android-34;google_apis;x86_64"
        ]
    );
    let avd = groupes
        .iter()
        .find(|g| g.titre() == "Android (AVD)")
        .unwrap();
    assert_eq!(avd.versions[0].version, "Pixel_7");
    assert_eq!(
        avd.versions[0].desinstaller,
        ["avdmanager", "delete", "avd", "-n", "Pixel_7"]
    );
}

#[test]
fn gradle_python_rust_et_les_gestionnaires_multi_langages_sont_inventories() {
    // Préparer
    let home = maison();
    let h = home.path();
    ecrire(
        &h.join(".gradle/wrapper/dists/gradle-8.5-bin/abc/gradle-8.5/lib/a.jar"),
        "jar",
    );
    ecrire(&h.join(".gradle/caches/8.5/fichier"), "x");
    ecrire(
        &h.join(".gradle/caches/modules-2/fichier"),
        "pas une version",
    );
    ecrire(&h.join(".pyenv/versions/3.11.4/bin/python"), "elf");
    ecrire(&h.join(".pyenv/version"), "3.11.4\n");
    ecrire(
        &h.join(".rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc"),
        "elf",
    );
    ecrire(&h.join(".asdf/installs/nodejs/20.11.0/bin/node"), "elf");
    ecrire(&h.join(".asdf/installs/golang/1.22.0/go/bin/go"), "elf");
    ecrire(
        &h.join(".sdkman/candidates/java/21.0.2-tem/bin/java"),
        "elf",
    );

    // Agir
    let groupes = outils_de(h);

    // Vérifier
    assert_eq!(versions(&groupes, "Gradle (wrapper)"), ["gradle-8.5-bin"]);
    assert_eq!(
        versions(&groupes, "Gradle (caches)"),
        ["8.5"],
        "modules-2 n'est pas une version"
    );
    let pyenv = groupes
        .iter()
        .find(|g| g.titre() == "Python (pyenv)")
        .unwrap();
    assert!(pyenv.versions[0].defaut);
    assert_eq!(
        versions(&groupes, "Rust (rustup)"),
        ["stable-x86_64-unknown-linux-gnu"]
    );
    assert_eq!(versions(&groupes, "Node (asdf)"), ["20.11.0"]);
    assert_eq!(versions(&groupes, "Go (asdf)"), ["1.22.0"]);
    let go = groupes.iter().find(|g| g.titre() == "Go (asdf)").unwrap();
    assert_eq!(
        go.versions[0].desinstaller,
        ["asdf", "uninstall", "golang", "1.22.0"]
    );
    let java = groupes
        .iter()
        .find(|g| g.titre() == "Java (SDKMAN)")
        .unwrap();
    assert_eq!(
        java.versions[0].desinstaller,
        ["sdk", "uninstall", "java", "21.0.2-tem"]
    );
}

#[test]
fn seuls_les_venv_hors_projet_et_hors_gestionnaire_sont_isoles() {
    // Préparer : un venv perdu, un dans un projet, un de pipx, un en cache.
    let home = maison();
    let h = home.path();
    ecrire(&h.join("essais/env-ml/pyvenv.cfg"), "home = /usr/bin");
    ecrire(&h.join("api/requirements.txt"), "django");
    ecrire(&h.join("api/.venv/pyvenv.cfg"), "home = /usr/bin");
    ecrire(
        &h.join(".local/share/pipx/venvs/black/pyvenv.cfg"),
        "home = /usr/bin",
    );
    ecrire(
        &h.join(".cache/pre-commit/repo1/py_env-python3/pyvenv.cfg"),
        "home = /usr/bin",
    );

    // Agir
    let groupes = outils_de(h);

    // Vérifier
    assert_eq!(
        versions(&groupes, "Python (venv isolés)"),
        ["~/essais/env-ml"]
    );
    assert_eq!(versions(&groupes, "Python (pipx)"), ["black"]);
}

// --- Besoins des projets et croisement (E5-8, E5-9) ------------------------------------

/// Scanne `h`, liste les projets, leurs besoins, l'inventaire croisé.
fn croiser_de(h: &Path) -> (Vec<Projet>, Vec<Vec<Besoin>>, Vec<Groupe>) {
    let (index, _donnees) = indexer(h);
    let env = Environnement::depuis(h, |_| None);
    let projets = projets::lister(&index, Some(h)).unwrap();
    let besoins: Vec<Vec<Besoin>> = projets
        .iter()
        .map(|p| besoins::besoins(&index, p).unwrap())
        .collect();
    let android = outils::racines_android(&env, |_| None);
    let mut groupes = outils::inventorier(&index, &env, &android, &projets).unwrap();
    besoins::croiser(&mut groupes, &besoins);
    (projets, besoins, groupes)
}

/// Les noms des projets qui utilisent la version `libelle` du groupe `titre`.
fn utilisateurs(projets: &[Projet], groupes: &[Groupe], titre: &str, libelle: &str) -> Vec<String> {
    let version = groupes
        .iter()
        .find(|g| g.titre() == titre)
        .and_then(|g| g.versions.iter().find(|v| v.libelle == libelle))
        .unwrap_or_else(|| panic!("pas de {titre} {libelle}"));
    let mut noms: Vec<String> = version
        .utilisateurs
        .iter()
        .map(|&p| projets[p].nom())
        .collect();
    noms.sort();
    noms
}

#[test]
fn chaque_version_installee_connait_les_projets_qui_la_demandent() {
    // Préparer : trois Node, deux Gradle, deux plateformes Android ; un site
    // en Node 16, une API en Node >=18, une appli Android.
    let home = maison();
    let h = home.path();
    for v in ["v16.20.2", "v18.20.5", "v22.1.0"] {
        ecrire(&h.join(format!(".nvm/versions/node/{v}/bin/node")), "elf");
    }
    for d in ["gradle-7.6-bin", "gradle-8.5-bin"] {
        ecrire(&h.join(format!(".gradle/wrapper/dists/{d}/x/g.zip")), "zip");
    }
    for p in ["android-33", "android-34"] {
        ecrire(
            &h.join(format!("Android/Sdk/platforms/{p}/android.jar")),
            "jar",
        );
    }
    ecrire(&h.join("site/package.json"), "{}");
    ecrire(&h.join("site/.nvmrc"), "16\n");
    ecrire(
        &h.join("api/package.json"),
        r#"{ "engines": { "node": ">=18" } }"#,
    );
    ecrire(&h.join("appli/settings.gradle"), "");
    ecrire(
        &h.join("appli/gradle/wrapper/gradle-wrapper.properties"),
        "distributionUrl=https\\://services.gradle.org/distributions/gradle-8.5-bin.zip\n",
    );
    ecrire(
        &h.join("appli/app/build.gradle"),
        "android {\n    compileSdk 34\n}\n",
    );

    // Agir
    let (projets, besoins, groupes) = croiser_de(h);

    // Vérifier
    let node = |v| utilisateurs(&projets, &groupes, "Node (nvm)", v);
    assert_eq!(node("v16.20.2"), ["site"]);
    assert_eq!(node("v18.20.5"), ["api"]);
    assert_eq!(
        node("v22.1.0"),
        ["api"],
        ">=18 : la 22 peut servir, prudence"
    );
    let gradle = |v| utilisateurs(&projets, &groupes, "Gradle (wrapper)", v);
    assert_eq!(gradle("gradle-8.5-bin"), ["appli"]);
    assert!(gradle("gradle-7.6-bin").is_empty());
    let sdk = |v| utilisateurs(&projets, &groupes, "Android SDK (sdkmanager)", v);
    assert_eq!(sdk("platforms;android-34"), ["appli"]);
    assert!(sdk("platforms;android-33").is_empty());
    let appli = projets.iter().position(|p| p.nom() == "appli").unwrap();
    let sources: Vec<&str> = besoins[appli].iter().map(|b| b.source.as_str()).collect();
    assert_eq!(
        sources,
        [
            "gradle/wrapper/gradle-wrapper.properties",
            "app/build.gradle"
        ]
    );
}

#[test]
fn les_besoins_python_rust_java_et_asdf_sont_lus() {
    // Préparer
    let home = maison();
    let h = home.path();
    ecrire(
        &h.join("py/pyproject.toml"),
        "[project]\nrequires-python = \">=3.10\"\n",
    );
    ecrire(&h.join("py/.python-version"), "3.11.4\n");
    ecrire(&h.join("rs/Cargo.toml"), "");
    ecrire(
        &h.join("rs/rust-toolchain.toml"),
        "[toolchain]\nchannel = \"nightly-2024-01-01\"\n",
    );
    ecrire(
        &h.join("jv/pom.xml"),
        "<project><properties><java.version>17</java.version></properties></project>",
    );
    ecrire(&h.join("multi/Makefile"), "all:");
    ecrire(
        &h.join("multi/.tool-versions"),
        "nodejs 20.11.0\n# commentaire\ngolang 1.22.0\n",
    );
    ecrire(&h.join(".pyenv/versions/3.11.4/bin/python"), "elf");
    ecrire(&h.join(".pyenv/versions/3.9.18/bin/python"), "elf");
    ecrire(
        &h.join(".rustup/toolchains/nightly-2024-01-01-x86_64-unknown-linux-gnu/bin/rustc"),
        "elf",
    );
    ecrire(
        &h.join(".rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/rustc"),
        "elf",
    );
    ecrire(
        &h.join(".sdkman/candidates/java/17.0.9-tem/bin/java"),
        "elf",
    );
    ecrire(
        &h.join(".sdkman/candidates/java/21.0.2-tem/bin/java"),
        "elf",
    );
    ecrire(&h.join(".asdf/installs/golang/1.22.0/go/bin/go"), "elf");

    // Agir
    let (projets, _besoins, groupes) = croiser_de(h);

    // Vérifier
    assert_eq!(
        utilisateurs(&projets, &groupes, "Python (pyenv)", "3.11.4"),
        ["py"]
    );
    assert!(
        utilisateurs(&projets, &groupes, "Python (pyenv)", "3.9.18").is_empty(),
        ">=3.10"
    );
    assert_eq!(
        utilisateurs(
            &projets,
            &groupes,
            "Rust (rustup)",
            "nightly-2024-01-01-x86_64-unknown-linux-gnu"
        ),
        ["rs"]
    );
    assert!(
        utilisateurs(
            &projets,
            &groupes,
            "Rust (rustup)",
            "stable-x86_64-unknown-linux-gnu"
        )
        .is_empty()
    );
    assert_eq!(
        utilisateurs(&projets, &groupes, "Java (SDKMAN)", "17.0.9-tem"),
        ["jv"]
    );
    assert!(utilisateurs(&projets, &groupes, "Java (SDKMAN)", "21.0.2-tem").is_empty());
    assert_eq!(
        utilisateurs(&projets, &groupes, "Go (asdf)", "1.22.0"),
        ["multi"]
    );
}

#[test]
fn une_image_systeme_connait_les_emulateurs_qui_l_utilisent() {
    // Préparer : deux images, un émulateur sur la 34.
    let home = maison();
    let h = home.path();
    for image in ["android-34/google_apis/x86_64", "android-30/default/x86_64"] {
        ecrire(
            &h.join(format!("Android/Sdk/system-images/{image}/system.img")),
            "img",
        );
    }
    ecrire(
        &h.join(".android/avd/Pixel_7.avd/config.ini"),
        "hw.ramSize=2048\nimage.sysdir.1=system-images/android-34/google_apis/x86_64/\n",
    );

    // Agir
    let groupes = outils_de(h);

    // Vérifier
    let sdk = groupes.iter().find(|g| g.outil == "Android SDK").unwrap();
    let emulateurs = |libelle: &str| {
        sdk.versions
            .iter()
            .find(|v| v.libelle == libelle)
            .unwrap()
            .emulateurs
            .clone()
    };
    assert_eq!(
        emulateurs("system-images;android-34;google_apis;x86_64"),
        ["Pixel_7"]
    );
    assert!(emulateurs("system-images;android-30;default;x86_64").is_empty());
}

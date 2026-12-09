//! Tests de la détection des caches dans l'index (onglet Caches).

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::caches;
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::risque::Risque;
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
    // Bureau : ~/.cache sans pip (≈ 100 Ko) + Electron (≈ 250 Ko) ;
    // Développement : pip (≈ 300 Ko). Dans une famille, la plus grosse
    // taille propre d'abord (AUDIT A-7).
    assert_eq!(familles, vec!["Bureau", "Bureau", "Développement"]);
    assert_eq!(trouves[0].regle.id, "electron-test");
    assert_eq!(trouves[1].regle.id, "cache-test");
}

#[test]
fn la_taille_propre_d_un_cache_ne_compte_pas_ceux_listes_a_part() {
    let (_home, _donnees, index, regles) = preparer();
    let trouves = caches::detecter(&index, &regles).unwrap();
    let cache = |id: &str| trouves.iter().find(|c| c.regle.id == id).unwrap();

    let propre = cache("cache-test").taille_propre(&trouves);

    // ~/.cache sans ~/.cache/pip, qui a sa propre ligne
    assert_eq!(
        propre,
        cache("cache-test").taille() - cache("pip-test").taille()
    );
    assert_eq!(
        cache("cache-test").liste_a_part(&trouves),
        cache("pip-test").taille()
    );
    assert_eq!(cache("pip-test").liste_a_part(&trouves), 0);
}

#[test]
fn les_tailles_propres_s_additionnent_pour_donner_le_total() {
    // AUDIT A-7 : sous-totaux des familles et total de l'en-tête d'accord
    let (_home, _donnees, index, regles) = preparer();
    let trouves = caches::detecter(&index, &regles).unwrap();

    let somme: u64 = trouves.iter().map(|c| c.taille_propre(&trouves)).sum();

    assert_eq!(somme, caches::total(&trouves));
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

// --- Caches rangés dans ~/.config, à toute profondeur (E3-6) ---------------------

/// Un faux dossier personnel avec des applis inventées : installées
/// normalement, en flatpak et en snap. Règles intégrées, `~` = ce dossier.
fn preparer_config() -> (TempDir, TempDir, Index, Regles) {
    let home = TempDir::new().unwrap();
    let h = home.path();
    for chemin in [
        // Appli Electron : caches au premier niveau, dans une partition de
        // compte (3 niveaux), journaux, rapports de plantage.
        ".config/appli-a/GPUCache/data_0",
        ".config/appli-a/Cache/Cache_Data/f_0001",
        ".config/appli-a/Partitions/compte-1/Cache/Cache_Data/f_0002",
        ".config/appli-a/Partitions/compte-1/Service Worker/CacheStorage/x/y",
        ".config/appli-a/Crashpad/completed/r.dmp",
        ".config/appli-a/IndexedDB/base.leveldb/000001.log",
        ".config/appli-a/settings.json",
        // Même appli en flatpak, et en snap.
        ".var/app/org.exemple.AppliB/config/appli-b/Code Cache/js/index",
        "snap/appli-c/42/.config/appli-c/GPUCache/data_0",
        // Éditeur : VS Code version libre (nom d'Arch Linux).
        ".config/Code - OSS/CachedData/abc/x",
        ".config/Code - OSS/User/settings.json",
        // Journaux d'une appli Electron connue, et d'une appli quelconque.
        ".config/Signal/logs/app.log",
        ".config/outil-z/logs/important.log",
        // Un dossier « Cache » trop profond pour le nom générique.
        ".config/outil-z/donnees/a/b/Cache/precieux",
    ] {
        fichier(&h.join(chemin), 20 * KO);
    }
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
    let index = Index::ouvrir(&chemin_index).unwrap();
    (home, donnees, index, Regles::integrees(&env))
}

#[test]
fn les_caches_d_applis_sont_trouves_a_toute_profondeur_et_hors_de_config() {
    // Préparer
    let (home, _donnees, index, regles) = preparer_config();

    // Agir
    let caches = caches::detecter(&index, &regles).unwrap();

    // Vérifier : chaque cache attendu est trouvé, par la bonne règle
    let trouves: Vec<(String, String)> = caches
        .iter()
        .flat_map(|c| {
            c.emplacements.iter().map(|e| {
                (
                    e.chemin
                        .strip_prefix(home.path())
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    c.regle.id.clone(),
                )
            })
        })
        .collect();
    let attendus = [
        (".config/appli-a/GPUCache", "electron-caches"),
        (".config/appli-a/Cache", "electron-caches"),
        (
            ".config/appli-a/Partitions/compte-1/Cache",
            "electron-caches",
        ),
        (
            ".config/appli-a/Partitions/compte-1/Service Worker/CacheStorage",
            "electron-caches",
        ),
        (".config/appli-a/Crashpad", "electron-plantages"),
        (
            ".var/app/org.exemple.AppliB/config/appli-b/Code Cache",
            "electron-caches",
        ),
        (
            "snap/appli-c/42/.config/appli-c/GPUCache",
            "electron-caches",
        ),
        (".config/Code - OSS/CachedData", "vscode-caches"),
        (".config/Signal/logs", "electron-journaux"),
    ];
    for (chemin, regle) in attendus {
        assert!(
            trouves.iter().any(|(c, r)| c == chemin && r == regle),
            "{chemin} ({regle}) absent de {trouves:#?}"
        );
    }
}

#[test]
fn les_donnees_les_reglages_et_les_noms_ambigus_ne_sont_pas_des_caches() {
    let (home, _donnees, index, regles) = preparer_config();

    let caches = caches::detecter(&index, &regles).unwrap();

    let h = home.path();
    for chemin in [
        ".config/appli-a/IndexedDB",
        ".config/appli-a/settings.json",
        ".config/Code - OSS/User",
        ".config/outil-z/logs",
        ".config/outil-z/donnees/a/b/Cache",
    ] {
        assert!(
            !caches
                .iter()
                .flat_map(|c| &c.emplacements)
                .any(|e| e.chemin == h.join(chemin)),
            "{chemin} pris pour un cache"
        );
        let regle = regles
            .pour(&h.join(chemin))
            .expect("une règle couvre ~/.config");
        assert_eq!(regle.regle.risque, Risque::AVerifier, "{chemin}");
    }
}

#[test]
fn dans_l_onglet_les_sous_totaux_des_familles_font_le_total() {
    use j_disk_doctor::ui::onglet_caches::{LigneCaches, OngletCaches};
    let (_home, _donnees, index, regles) = preparer();
    let mut onglet = OngletCaches::default();
    onglet.charger(&index, &regles);

    let familles: u64 = onglet
        .lignes()
        .iter()
        .map(|l| match l {
            LigneCaches::Famille { taille, .. } => *taille,
            LigneCaches::Cache(_) => 0,
        })
        .sum();

    assert_eq!(familles, onglet.total());
}

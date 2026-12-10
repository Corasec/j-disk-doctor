//! Le risque que montrent l'Explorateur et le panier quand aucune règle écrite
//! ne connaît un dossier (AUDIT A-2, A-3, A-4) : dossiers régénérables des
//! projets, historique git, élément protégé qui n'existe pas.
//!
//! Un faux dossier personnel jetable, scanné ; rien d'autre n'est touché.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::risque::Risque;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::Ligne;
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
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
            "-c",
            "commit.gpgsign=false",
        ])
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
}

/// Un dossier personnel jetable : un site Node, un outil Rust, une analyse
/// Python, et ce que `preparer` ajoute ; scanné, avec les règles intégrées
/// pour ce dossier personnel.
fn banc(preparer: impl FnOnce(&Path)) -> Banc {
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    ecrire(&h.join("site/package.json"), "{}");
    ecrire(&h.join("site/node_modules/lodash/index.js"), "x");
    ecrire(&h.join("outil/Cargo.toml"), "[package]");
    ecrire(&h.join("outil/target/debug/outil"), "binaire");
    ecrire(&h.join("analyse/requirements.txt"), "numpy");
    ecrire(&h.join("analyse/.venv/pyvenv.cfg"), "home = /usr/bin");
    preparer(h);

    let rapport = scanner(h, &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&donnees.path().join("index.sqlite"), &scan, None).unwrap();
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: None,
    });
    let env = Environnement::depuis(h, |_| None);
    app.regles = Regles::integrees(&env);
    app.environnement = Some(env);
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    app.charger_index();
    Banc {
        app,
        _home: home,
        _donnees: donnees,
    }
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Choisit la ligne `nom` du dossier affiché.
fn choisir(app: &mut App, nom: &str) {
    let i = app
        .explorateur
        .lignes
        .iter()
        .position(|l: &Ligne| l.nom() == nom)
        .unwrap_or_else(|| panic!("{nom} absent"));
    app.explorateur.selectionner(i);
}

/// Ouvre les dossiers `noms`, l'un dans l'autre, depuis le premier niveau.
fn ouvrir(app: &mut App, noms: &[&str]) {
    for nom in noms {
        choisir(app, nom);
        touche(app, KeyCode::Enter);
    }
}

/// L'écran entier, assez large pour que la fiche tienne sur peu de lignes.
fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(200, 50)).unwrap();
    terminal.draw(|frame| dessiner(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// La partie liste (à gauche de la fiche) de la ligne d'écran où figure `nom`.
fn ligne_de(texte: &str, nom: &str) -> String {
    texte
        .lines()
        .map(|l| l.chars().take(130).collect::<String>())
        .find(|l| l.contains(&format!("▸ {nom} ")) || l.contains(&format!("  {nom} ")))
        .unwrap_or_else(|| panic!("{nom} absent :\n{texte}"))
}

// --- A-3 : dossiers régénérables des projets ------------------------------------------

#[test]
fn le_node_modules_d_un_projet_est_regenerable_dans_l_explorateur() {
    // Préparer
    let mut banc = banc(|_| {});
    ouvrir(&mut banc.app, &["site"]);
    choisir(&mut banc.app, "node_modules");

    // Agir
    let texte = rendu(&mut banc.app);

    // Vérifier : le risque dans la colonne, ce que c'est dans la fiche
    assert!(
        ligne_de(&texte, "node_modules").contains("● régén."),
        "{texte}"
    );
    assert!(
        texte.contains("dépendances Node du projet « site »"),
        "{texte}"
    );
    assert!(texte.contains("Se recrée : ↻ npm install"), "{texte}");
}

#[test]
fn dans_la_treemap_le_node_modules_prend_aussi_la_couleur_regenerable() {
    // AUDIT : couleur par risque de la Treemap, ce que sait l'onglet Dev
    let mut banc = banc(|_| {});
    ouvrir(&mut banc.app, &["site"]);
    choisir(&mut banc.app, "node_modules");

    touche(&mut banc.app, KeyCode::Char('2'));
    let texte = rendu(&mut banc.app);

    let bloc = texte
        .lines()
        .find(|l| l.contains("node_modules/"))
        .unwrap_or_else(|| panic!("{texte}"));
    assert!(
        bloc.contains("node_modules/") && bloc.contains('●'),
        "{bloc}"
    );
    assert!(texte.contains("● régén. · dépendances Node"), "{texte}");
}

#[test]
fn target_rust_et_environnement_python_sont_regenerables_aussi() {
    let mut banc = banc(|_| {});

    ouvrir(&mut banc.app, &["outil"]);
    let outil = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Backspace);
    ouvrir(&mut banc.app, &["analyse"]);
    let analyse = rendu(&mut banc.app);

    assert!(ligne_de(&outil, "target").contains("● régén."), "{outil}");
    assert!(
        ligne_de(&analyse, ".venv").contains("● régén."),
        "{analyse}"
    );
}

#[test]
fn ce_qui_est_dans_un_node_modules_en_herite() {
    let mut banc = banc(|_| {});
    ouvrir(&mut banc.app, &["site", "node_modules"]);
    choisir(&mut banc.app, "lodash");

    let texte = rendu(&mut banc.app);

    assert!(ligne_de(&texte, "lodash").contains("● régén."), "{texte}");
    assert!(
        texte.contains("fait partie de « node_modules » (dépendances Node"),
        "{texte}"
    );
}

#[test]
fn un_dossier_ordinaire_d_un_projet_reste_sans_risque() {
    // `src/` n'est pas régénérable : la colonne reste vide
    let mut banc = banc(|h| ecrire(&h.join("outil/src/main.rs"), "fn main() {}"));
    ouvrir(&mut banc.app, &["outil"]);

    let texte = rendu(&mut banc.app);

    let ligne = ligne_de(&texte, "src");
    assert!(
        !ligne.contains("régén.") && !ligne.contains("vérif."),
        "{ligne}"
    );
}

#[test]
fn ajoute_depuis_l_explorateur_le_dossier_regenerable_garde_son_risque_au_panier() {
    // Préparer
    let mut banc = banc(|_| {});
    ouvrir(&mut banc.app, &["site"]);
    choisir(&mut banc.app, "node_modules");

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));
    touche(&mut banc.app, KeyCode::Char('p'));
    let texte = rendu(&mut banc.app);

    // Vérifier : dans l'élément du panier et dans sa fenêtre
    let elements = banc.app.panier.elements();
    assert_eq!(elements.len(), 1, "{:?}", banc.app.message);
    assert_eq!(elements[0].risque, Some(Risque::Regenerable));
    assert_eq!(elements[0].regle.as_deref(), Some("dépendances Node"));
    let ligne = texte
        .lines()
        .find(|l| l.contains("site/node_modules"))
        .unwrap_or_else(|| panic!("{texte}"));
    assert!(ligne.contains("● régén."), "{ligne}");
}

// --- A-2 : l'historique git ------------------------------------------------------------

/// `site` devient un dépôt git avec un commit ; `false` si git manque.
fn depot(h: &Path) -> bool {
    let site = h.join("site");
    git(&site, &["init", "-q"])
        && git(&site, &["add", "package.json"])
        && git(&site, &["commit", "-q", "-m", "premier"])
}

#[test]
fn le_dossier_git_est_a_verifier_et_sa_fiche_dit_ce_qu_on_perd() {
    // Préparer
    let mut avec_git = false;
    let mut banc = banc(|h| avec_git = depot(h));
    if !avec_git {
        return; // git absent : rien à tester
    }
    ouvrir(&mut banc.app, &["site"]);
    choisir(&mut banc.app, ".git");

    // Agir
    let texte = rendu(&mut banc.app);

    // Vérifier
    assert!(ligne_de(&texte, ".git").contains("▲ vérif."), "{texte}");
    assert!(
        texte.contains("historique git du projet « site »"),
        "{texte}"
    );
    assert!(texte.contains("n'est plus un dépôt git"), "{texte}");
}

#[test]
fn une_partie_du_dossier_git_n_a_pas_de_case_et_reste_hors_du_panier() {
    // Préparer
    let mut avec_git = false;
    let mut banc = banc(|h| avec_git = depot(h));
    if !avec_git {
        return;
    }
    ouvrir(&mut banc.app, &["site", ".git"]);
    choisir(&mut banc.app, "objects");

    // Agir
    let texte = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    assert!(!ligne_de(&texte, "objects").contains("[ ]"), "{texte}");
    assert!(banc.app.panier.is_empty());
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(message.contains("historique d'un dépôt git"), "{message}");
}

// --- A-4 : élément protégé qui n'existe pas ----------------------------------------------

#[test]
fn le_dossier_var_sans_firefox_peut_aller_au_panier() {
    // Préparer : un cache flatpak, aucun profil Firefox
    let mut banc = banc(|h| ecrire(&h.join(".var/app/org.exemple.Lecteur/cache/a"), "cache"));
    choisir(&mut banc.app, ".var");

    // Agir
    let texte = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    assert!(ligne_de(&texte, ".var").contains("[ ]"), "{texte}");
    assert!(!texte.contains("Contient un élément protégé"), "{texte}");
    assert_eq!(
        banc.app.panier.elements().len(),
        1,
        "{:?}",
        banc.app.message
    );
}

#[test]
fn le_dossier_var_avec_un_profil_firefox_reste_refuse() {
    let mut banc = banc(|h| {
        ecrire(
            &h.join(".var/app/org.mozilla.firefox/.mozilla/firefox/profil/places.sqlite"),
            "marque-pages",
        )
    });
    choisir(&mut banc.app, ".var");

    let texte = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char(' '));

    assert!(!ligne_de(&texte, ".var").contains("[ ]"), "{texte}");
    assert!(texte.contains("Contient un élément protégé"), "{texte}");
    assert!(banc.app.panier.is_empty());
}

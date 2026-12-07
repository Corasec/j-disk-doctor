//! Tests du scan lancé depuis l'interface, sur des dossiers temporaires.
//!
//! L'application est configurée pour scanner un petit dossier jetable et
//! écrire son index dans un autre : jamais le vrai disque ni le vrai index.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

/// Un dossier à scanner (quelques fichiers) et un dossier pour l'index.
struct Bac {
    a_scanner: TempDir,
    donnees: TempDir,
}

fn bac() -> Bac {
    let a_scanner = TempDir::new().unwrap();
    for i in 0..20 {
        let dossier = a_scanner.path().join(format!("d{}", i % 4));
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join(format!("f{i}.txt")), vec![b'x'; 1000]).unwrap();
    }
    Bac {
        a_scanner,
        donnees: TempDir::new().unwrap(),
    }
}

fn app_sur(bac: &Bac) -> App {
    App::avec_config(Config {
        destination: Destination {
            dossier: bac.donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: Some(bac.a_scanner.path().to_path_buf()),
    })
}

fn appui(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// Fait tourner la boucle de l'application (sans terminal) jusqu'à la fin du scan.
fn attendre_fin_du_scan(app: &mut App) {
    let limite = Instant::now() + Duration::from_secs(20);
    while app.scan.is_some() {
        assert!(
            Instant::now() < limite,
            "le scan ne s'est pas terminé à temps"
        );
        app.verifier_scan();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn rendu_texte(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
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

fn index_existe(bac: &Bac) -> bool {
    Path::new(&bac.donnees.path().join("index.sqlite")).exists()
}

// --- Tests ---------------------------------------------------------------------

#[test]
fn sans_index_l_accueil_propose_de_lancer_un_scan() {
    let bac = bac();
    let mut app = app_sur(&bac);

    let texte = rendu_texte(&mut app);

    assert!(app.resume.is_none());
    assert!(texte.contains("Aucun scan pour l'instant"), "{texte}");
    assert!(texte.contains("[Lancer un scan]"));
}

#[test]
fn la_touche_r_lance_un_scan_qui_enregistre_l_index() {
    // Préparer
    let bac = bac();
    let mut app = app_sur(&bac);

    // Agir
    app.gerer_touche(appui(KeyCode::Char('r')));
    assert!(app.scan.is_some(), "le scan aurait dû démarrer");
    attendre_fin_du_scan(&mut app);

    // Vérifier
    assert!(index_existe(&bac), "l'index n'a pas été écrit");
    let resume = app.resume.as_ref().expect("résumé rechargé après le scan");
    assert_eq!(resume.total.fichiers, 20);
    let message = app.message.as_deref().unwrap_or_default();
    assert!(message.starts_with("Scan terminé"), "message : {message}");
}

#[test]
fn apres_le_scan_l_explorateur_affiche_le_dossier_scanne() {
    let bac = bac();
    let mut app = app_sur(&bac);
    app.lancer_scan();
    attendre_fin_du_scan(&mut app);

    let texte = rendu_texte(&mut app);

    assert!(app.explorateur.est_charge());
    for dossier in ["d0", "d1", "d2", "d3"] {
        assert!(texte.contains(dossier), "{dossier} absent de :\n{texte}");
    }
    assert!(texte.contains("Scan terminé"), "message de fin absent");
}

#[test]
fn l_index_existant_est_charge_au_demarrage() {
    // Préparer : un premier scan, puis une nouvelle application
    let bac = bac();
    let mut premiere = app_sur(&bac);
    premiere.lancer_scan();
    attendre_fin_du_scan(&mut premiere);

    // Agir
    let seconde = app_sur(&bac);

    // Vérifier
    assert_eq!(seconde.resume.as_ref().unwrap().total.fichiers, 20);
}

#[test]
fn pendant_le_scan_le_panneau_de_progression_est_affiche() {
    let bac = bac();
    let mut app = app_sur(&bac);
    app.lancer_scan();

    // Le panneau s'affiche tant que le résultat n'a pas été récupéré.
    let texte = rendu_texte(&mut app);
    attendre_fin_du_scan(&mut app);

    assert!(texte.contains("Scan en cours"), "{texte}");
    assert!(texte.contains("[Annuler le scan]"));
}

#[test]
fn relancer_pendant_un_scan_ne_demarre_pas_un_second_scan() {
    let bac = bac();
    let mut app = app_sur(&bac);
    app.lancer_scan();
    let debut = app.scan.as_ref().unwrap().debut;

    app.gerer_touche(appui(KeyCode::Char('r')));

    assert_eq!(
        app.scan.as_ref().unwrap().debut,
        debut,
        "un nouveau scan a été lancé"
    );
    attendre_fin_du_scan(&mut app);
}

#[test]
fn echap_demande_l_arret_du_scan() {
    let bac = bac();
    let mut app = app_sur(&bac);
    app.lancer_scan();

    app.gerer_touche(appui(KeyCode::Esc));

    assert!(app.scan.as_ref().unwrap().progression.est_annule());
    attendre_fin_du_scan(&mut app);
}

#[test]
fn une_application_sans_configuration_ne_scanne_jamais() {
    // Garde-fou : `App::default()` (utilisée dans les tests unitaires) ne doit
    // jamais lancer de scan du vrai disque.
    let mut app = App::default();

    app.gerer_touche(appui(KeyCode::Char('r')));

    assert!(app.scan.is_none());
    assert_eq!(app.message.as_deref(), Some("Scan indisponible."));
}

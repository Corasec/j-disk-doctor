//! Tests du rescan ciblé dans l'interface (E1-7) : la touche `R`, et la mise
//! à jour automatique après la corbeille. Tout se passe dans des dossiers
//! jetables : arborescence, index et corbeille.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::Ligne;
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![0x5A_u8; taille as usize])
        .unwrap();
}

struct Banc {
    app: App,
    arbre: TempDir,
    _donnees: TempDir,
}

/// `Videos/` (5 Mo, dont `vacances/`), `Musique/` (2 Mo), scannés et
/// indexés ; l'application ouverte dessus, avec une corbeille jetable.
fn banc() -> Banc {
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("Videos/film.mkv"), 3 * MO);
    fichier(&arbre.path().join("Videos/vacances/clip.mp4"), 2 * MO);
    fichier(&arbre.path().join("Musique/titre.flac"), 2 * MO);
    let rapport = scanner(arbre.path(), &Options::default(), &Progression::default()).unwrap();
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
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    Banc {
        app,
        arbre,
        _donnees: donnees,
    }
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn selectionner(app: &mut App, nom: &str) {
    let i = app
        .explorateur
        .lignes
        .iter()
        .position(|l: &Ligne| l.nom() == nom)
        .unwrap_or_else(|| panic!("{nom} absent"));
    app.explorateur.selectionner(i);
}

fn taille_de(app: &App, nom: &str) -> u64 {
    app.explorateur
        .lignes
        .iter()
        .find(|l| l.nom() == nom)
        .unwrap_or_else(|| panic!("{nom} absent"))
        .taille()
}

/// Fait tourner la boucle (sans terminal) jusqu'à la fin des rescans.
fn attendre_les_rescans(app: &mut App) {
    let limite = Instant::now() + Duration::from_secs(20);
    while app.rescan.is_some() {
        assert!(
            Instant::now() < limite,
            "le rescan ne s'est pas terminé à temps"
        );
        app.verifier_scan();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(120, 32)).unwrap();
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

#[test]
fn r_rescanne_le_dossier_choisi_et_garde_la_place() {
    // Préparer : dans Videos, vacances choisi ; puis 4 Mo de plus sur le disque
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Enter);
    selectionner(&mut banc.app, "vacances");
    let fil_avant = banc.app.explorateur.fil();
    fichier(&banc.arbre.path().join("Videos/vacances/photo.jpg"), 4 * MO);
    assert!(taille_de(&banc.app, "vacances") < 3 * MO);

    // Agir
    touche(&mut banc.app, KeyCode::Char('R'));
    assert!(
        banc.app.rescan.is_some(),
        "le rescan tourne en arrière-plan"
    );
    attendre_les_rescans(&mut banc.app);

    // Vérifier : même place, nouvelle taille, la fiche le dit
    assert_eq!(banc.app.explorateur.fil(), fil_avant);
    assert_eq!(
        banc.app.explorateur.ligne_selectionnee().unwrap().nom(),
        "vacances"
    );
    assert!(taille_de(&banc.app, "vacances") >= 6 * MO);
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(
        message.contains("rescanné") && message.contains("de plus"),
        "{message}"
    );
    let texte = rendu(&mut banc.app);
    assert!(texte.contains("↻ Rescanné à l'instant"), "{texte}");
    // Les parents aussi sont à jour.
    touche(&mut banc.app, KeyCode::Left);
    assert!(taille_de(&banc.app, "Videos") >= 9 * MO);
}

#[test]
fn r_sur_un_fichier_rescanne_son_dossier() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Enter);
    selectionner(&mut banc.app, "film.mkv");
    fs::remove_file(banc.arbre.path().join("Videos/film.mkv")).unwrap();

    touche(&mut banc.app, KeyCode::Char('R'));
    attendre_les_rescans(&mut banc.app);

    assert!(
        !banc
            .app
            .explorateur
            .lignes
            .iter()
            .any(|l| l.nom() == "film.mkv"),
        "le fichier parti n'est plus listé"
    );
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(message.contains("de moins"), "{message}");
}

#[test]
fn un_dossier_exclu_n_est_pas_rescanne() {
    let mut banc = banc();
    let musique = banc.arbre.path().join("Musique");
    banc.app
        .regler_exclusions(vec![musique.display().to_string()]);
    selectionner(&mut banc.app, "Musique");

    touche(&mut banc.app, KeyCode::Char('R'));

    assert!(banc.app.rescan.is_none());
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(message.contains("exclu"), "{message}");
}

#[test]
fn apres_la_corbeille_les_tailles_se_mettent_a_jour_seules() {
    // Préparer : film.mkv au panier, puis exécution confirmée
    let mut banc = banc();
    let racine_avant = banc.app.explorateur.taille_totale();
    selectionner(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Enter);
    selectionner(&mut banc.app, "film.mkv");
    touche(&mut banc.app, KeyCode::Char(' '));
    banc.app.confirmer();
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(
        message.contains("Tailles en cours de mise à jour"),
        "{message}"
    );

    // Agir
    attendre_les_rescans(&mut banc.app);

    // Vérifier : Videos a perdu 3 Mo dans l'index ; on est resté dedans
    assert_eq!(banc.app.explorateur.fil().last().unwrap(), "Videos");
    assert!(
        !banc
            .app
            .explorateur
            .lignes
            .iter()
            .any(|l| l.nom() == "film.mkv")
    );
    banc.app.fenetre = None; // le compte rendu de l'exécution
    touche(&mut banc.app, KeyCode::Left);
    assert!(taille_de(&banc.app, "Videos") < 3 * MO);
    assert!(banc.app.explorateur.taille_totale() + 3 * MO <= racine_avant + 64 * 1024);
}

#[test]
fn deux_demandes_rapprochees_sont_toutes_les_deux_faites() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Musique");
    fichier(&banc.arbre.path().join("Musique/album/piste.flac"), 3 * MO);
    fichier(&banc.arbre.path().join("Videos/serie/episode.mkv"), 3 * MO);

    touche(&mut banc.app, KeyCode::Char('R'));
    selectionner(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Char('R'));
    attendre_les_rescans(&mut banc.app);

    assert!(taille_de(&banc.app, "Musique") >= 5 * MO);
    assert!(taille_de(&banc.app, "Videos") >= 8 * MO);
}

// --- Après une restauration (AUDIT A-5) et contenu des corbeilles (A-11) ------------

#[test]
fn un_element_restaure_reapparait_partout_sans_relancer() {
    // Préparer : film.mkv mis à la corbeille, tailles mises à jour
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Enter);
    selectionner(&mut banc.app, "film.mkv");
    touche(&mut banc.app, KeyCode::Char(' '));
    banc.app.confirmer();
    attendre_les_rescans(&mut banc.app);
    banc.app.fenetre = None; // le compte rendu
    assert!(!dans_gros_fichiers(&banc.app, "film.mkv"));

    // Agir : le restaurer depuis la vue corbeille
    banc.app.ouvrir_corbeille();
    touche(&mut banc.app, KeyCode::Char('r'));
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(message.contains("restauré"), "{message}");
    attendre_les_rescans(&mut banc.app);
    banc.app.fenetre = None;

    // Vérifier : de retour sur le disque, dans l'Explorateur et dans Gros fichiers
    assert!(banc.arbre.path().join("Videos/film.mkv").exists());
    assert!(
        banc.app
            .explorateur
            .lignes
            .iter()
            .any(|l| l.nom() == "film.mkv"),
        "film.mkv toujours masqué dans l'Explorateur"
    );
    assert!(
        dans_gros_fichiers(&banc.app, "film.mkv"),
        "film.mkv toujours masqué dans Gros fichiers"
    );
}

/// Un fichier de ce nom est-il dans la liste visible de Gros fichiers ?
fn dans_gros_fichiers(app: &App, nom: &str) -> bool {
    (0..app.gros.visibles.len())
        .filter_map(|i| app.gros.ligne(i))
        .any(|g| g.chemin.file_name().is_some_and(|n| n == nom))
}

#[test]
fn gros_fichiers_ne_liste_pas_le_contenu_de_la_corbeille() {
    // Préparer : une corbeille personnelle dans l'arborescence scannée, avec
    // un gros fichier dedans
    let arbre = TempDir::new().unwrap();
    let corbeille = arbre.path().join(".local/share/Trash");
    fichier(&corbeille.join("files/vieille-image.iso"), 3 * MO);
    fichier(&arbre.path().join("Videos/film.mkv"), 2 * MO);
    let rapport = scanner(arbre.path(), &Options::default(), &Progression::default()).unwrap();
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
    app.contexte_corbeille = Some(Contexte {
        personnelle: corbeille.clone(),
        regles: Default::default(),
        montages: Vec::new(),
    });
    app.charger_index();

    // Vérifier : le film oui, l'image de la corbeille non ; l'Explorateur,
    // lui, montre toujours le dossier caché qui la contient
    assert!(dans_gros_fichiers(&app, "film.mkv"));
    assert!(!dans_gros_fichiers(&app, "vieille-image.iso"));
    assert!(app.explorateur.lignes.iter().any(|l| l.nom() == ".local"));
}

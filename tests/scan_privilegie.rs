//! E1-11 : `r` ne remplace pas sans prévenir l'index d'un scan privilégié
//! (`sudo jdd scan --privileged`), qui voit les zones réservées à root.
//!
//! Dossiers temporaires seulement : un petit dossier à scanner, un autre
//! pour l'index. Le caractère « privilégié » est posé sur le résumé lu,
//! comme s'il venait de `sudo` (aucun essai en root ici).

use std::fs;
use std::time::{Duration, Instant};

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::{App, Config, Fenetre, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

struct Bac {
    a_scanner: TempDir,
    donnees: TempDir,
}

/// Une application dont l'index vient d'être écrit, puis marqué
/// « privilégié » comme s'il venait de `sudo jdd scan --privileged`.
fn app_apres_scan_privilegie() -> (Bac, App) {
    let bac = Bac {
        a_scanner: TempDir::new().unwrap(),
        donnees: TempDir::new().unwrap(),
    };
    fs::write(bac.a_scanner.path().join("note.txt"), "x").unwrap();
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: bac.donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: Some(bac.a_scanner.path().to_path_buf()),
    });
    app.lancer_scan();
    let limite = Instant::now() + Duration::from_secs(20);
    while app.scan.is_some() {
        assert!(
            Instant::now() < limite,
            "le scan ne s'est pas terminé à temps"
        );
        app.verifier_scan();
        std::thread::sleep(Duration::from_millis(10));
    }
    app.resume.as_mut().expect("index relu").privilegie = true;
    (bac, app)
}

fn appui(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn rendu(app: &mut App, largeur: u16, hauteur: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(largeur, hauteur)).unwrap();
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
fn r_sur_un_index_privilegie_demande_avant_de_scanner() {
    // Préparer
    let (_bac, mut app) = app_apres_scan_privilegie();

    // Agir
    app.gerer_touche(appui(KeyCode::Char('r')));

    // Vérifier : la question, « Annuler » choisi, aucun scan lancé
    assert!(
        matches!(
            app.fenetre,
            Some(Fenetre::RemplacerPrivilegie {
                lancer_choisi: false
            })
        ),
        "{:?}",
        app.fenetre
    );
    assert!(app.scan.is_none());
}

#[test]
fn entree_sur_annuler_garde_l_index_privilegie() {
    let (_bac, mut app) = app_apres_scan_privilegie();
    app.gerer_touche(appui(KeyCode::Char('r')));

    app.gerer_touche(appui(KeyCode::Enter));

    assert!(app.fenetre.is_none());
    assert!(app.scan.is_none());
    assert!(app.resume.as_ref().unwrap().privilegie);
}

#[test]
fn scanner_quand_meme_lance_le_scan() {
    let (_bac, mut app) = app_apres_scan_privilegie();
    app.gerer_touche(appui(KeyCode::Char('r')));

    app.gerer_touche(appui(KeyCode::Tab));
    app.gerer_touche(appui(KeyCode::Enter));

    assert!(app.fenetre.is_none());
    assert!(app.scan.is_some());
}

#[test]
fn sans_scan_privilegie_r_scanne_aussitot() {
    let (_bac, mut app) = app_apres_scan_privilegie();
    app.resume.as_mut().unwrap().privilegie = false;

    app.gerer_touche(appui(KeyCode::Char('r')));

    assert!(app.fenetre.is_none());
    assert!(app.scan.is_some());
}

#[test]
fn a_80_colonnes_la_fenetre_dit_ce_qu_on_perd_et_comment_le_garder() {
    let (_bac, mut app) = app_apres_scan_privilegie();
    app.gerer_touche(appui(KeyCode::Char('r')));

    let ecran = rendu(&mut app, 80, 24);

    assert!(ecran.contains("Remplacer le scan privilégié ?"), "{ecran}");
    assert!(ecran.contains("redeviendront illisibles"), "{ecran}");
    assert!(ecran.contains("sudo jdd scan --privileged"), "{ecran}");
    assert!(ecran.contains("Scanner quand même"), "{ecran}");
}

#[test]
fn la_fenetre_est_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (_bac, mut app) = app_apres_scan_privilegie();
    app.gerer_touche(appui(KeyCode::Char('r')));

    let ecran = rendu(&mut app, 80, 24);

    assert!(ecran.contains("Replace the privileged scan?"), "{ecran}");
    assert!(ecran.contains("Scan anyway"), "{ecran}");
    assert!(ecran.contains("sudo jdd scan --privileged"), "{ecran}");
}

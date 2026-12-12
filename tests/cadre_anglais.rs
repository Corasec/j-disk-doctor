//! Le cadre de l'interface en anglais (E9-7) : barres, onglets, accueil,
//! aide et réglages, aux trois tailles d'écran de référence.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::{App, Config, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

/// Une application sans index (dossier de données vide).
fn app_vide(donnees: &TempDir) -> App {
    App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: None,
    })
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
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

/// Les tailles où l'utilisateur travaille : portable, moyen, grand écran.
const TAILLES: [(u16, u16); 3] = [(80, 24), (120, 32), (200, 50)];

#[test]
fn l_accueil_et_les_barres_sont_en_anglais_a_toutes_les_tailles() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let donnees = TempDir::new().unwrap();
    let mut app = app_vide(&donnees);

    for (largeur, hauteur) in TAILLES {
        let ecran = rendu(&mut app, largeur, hauteur);
        for attendu in ["No scan yet", "Start a scan", "Basket empty", "quit"] {
            assert!(
                ecran.contains(attendu),
                "{largeur}×{hauteur} : « {attendu} » absent\n{ecran}"
            );
        }
        for francais in ["Aucun scan", "Panier", "quitter", "Lancer un scan"] {
            assert!(
                !ecran.contains(francais),
                "{largeur}×{hauteur} : « {francais} » encore en français\n{ecran}"
            );
        }
    }
}

#[test]
fn les_onglets_portent_leur_nom_anglais_sur_un_grand_ecran() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let donnees = TempDir::new().unwrap();
    let mut app = app_vide(&donnees);

    let ecran = rendu(&mut app, 200, 50);

    for nom in ["Large files", "Duplicates", "Log", "Apps", "Help"] {
        assert!(ecran.contains(nom), "onglet « {nom} » absent\n{ecran}");
    }
    assert_eq!(Onglet::GrosFichiers.titre(), "Large files");
}

#[test]
fn l_aide_en_anglais_donne_les_raccourcis_la_legende_et_la_securite() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let donnees = TempDir::new().unwrap();
    let mut app = app_vide(&donnees);

    touche(&mut app, KeyCode::Char('?'));
    let mut texte = String::new();
    // L'aide défile : on la parcourt page par page.
    for _ in 0..30 {
        texte.push_str(&rendu(&mut app, 120, 32));
        touche(&mut app, KeyCode::PageDown);
    }

    for attendu in [
        "open this help",
        "Risk legend",
        "● regen.",
        "Safety",
        "Nothing is deleted without going through the basket",
        "Good to know",
    ] {
        assert!(texte.contains(attendu), "« {attendu} » absent de l'aide");
    }
}

#[test]
fn les_reglages_en_anglais_nomment_chaque_reglage_et_sa_valeur() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let donnees = TempDir::new().unwrap();
    let mut app = app_vide(&donnees);

    touche(&mut app, KeyCode::Char(','));
    let ecran = rendu(&mut app, 120, 32);

    for attendu in [
        " Settings ",
        "Display · theme",
        "Display · language",
        "Scan exclusions",
        "Close",
        "next value",
    ] {
        assert!(ecran.contains(attendu), "« {attendu} » absent\n{ecran}");
    }
}

#[test]
fn le_meme_ecran_reste_en_francais_sur_un_autre_fil() {
    // Pas de `pour_ce_test` : la langue par défaut des tests, le français.
    let donnees = TempDir::new().unwrap();
    let mut app = app_vide(&donnees);

    let ecran = rendu(&mut app, 120, 32);

    assert!(ecran.contains("Aucun scan pour l'instant"), "{ecran}");
    assert!(ecran.contains("Panier vide"), "{ecran}");
}

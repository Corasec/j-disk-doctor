//! L'Explorateur, Gros fichiers, la Treemap et la Répartition en anglais
//! (E9-7), sur un faux dossier personnel scanné.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const MO: usize = 1024 * 1024;

fn fichier(chemin: &Path, taille: usize) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![0x5A; taille])
        .unwrap();
}

/// L'application et les dossiers jetables qu'elle lit (gardés en vie).
struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
}

/// Un faux dossier personnel scanné, avec une règle : `~/.cache`
/// régénérable.
fn banc() -> Banc {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fichier(&h.join("Videos/film.mkv"), 4 * MO);
    fichier(&h.join("Downloads/distribution.iso"), 3 * MO);
    fichier(&h.join(".cache/pip/paquet.whl"), 2 * MO);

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
    let texte = r#"
[[regle]]
id = "cache-test"
nom = "Application caches"
famille = "Desktop"
chemins = ["~/.cache"]
risque = "regenerable"
c_est_quoi = "Temporary files of applications."
"#;
    let mut regles = Regles::default();
    regles.ajouter(analyser(texte, "test.toml", &env).unwrap());
    app.regles = regles;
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

/// Sélectionne la ligne qui porte ce nom.
fn choisir(app: &mut App, nom: &str) {
    let i = app
        .explorateur
        .lignes
        .iter()
        .position(|l| l.nom() == nom)
        .unwrap_or_else(|| {
            let noms: Vec<String> = app.explorateur.lignes.iter().map(|l| l.nom()).collect();
            panic!("ligne « {nom} » introuvable parmi {noms:?}")
        });
    app.explorateur.selectionner(i);
}

#[test]
fn la_liste_et_la_fiche_de_l_explorateur_sont_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    choisir(&mut banc.app, "Videos");

    // Agir
    let epure = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Char('d'));
    let detaille = rendu(&mut banc.app, 120, 32);

    // Vérifier
    for attendu in [
        "Name",
        "Size",
        "Risk",
        "Card",
        "Folder of 1 file",
        "[Details]",
    ] {
        assert!(epure.contains(attendu), "« {attendu} » absent\n{epure}");
    }
    for attendu in ["Path", "Share", "Apparent", "Most recent", "[Simple]"] {
        assert!(
            detaille.contains(attendu),
            "« {attendu} » absent\n{detaille}"
        );
    }
    for francais in ["Taille", "Fiche", "Dossier de", "Chemin", "Risque"] {
        assert!(
            !detaille.contains(francais),
            "« {francais} » encore en français\n{detaille}"
        );
    }
}

#[test]
fn la_fiche_d_une_regle_nomme_ses_champs_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    choisir(&mut banc.app, ".cache");
    touche(&mut banc.app, KeyCode::Char('d'));

    // Agir
    let ecran = rendu(&mut banc.app, 160, 40);

    // Vérifier
    for attendu in ["● regen.", "Family: Desktop", "What it is: Temporary files"] {
        assert!(ecran.contains(attendu), "« {attendu} » absent\n{ecran}");
    }
}

#[test]
fn gros_fichiers_est_en_anglais_avec_ses_filtres_et_ses_types() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    touche(&mut banc.app, KeyCode::Char('3'));
    let ecran = rendu(&mut banc.app, 160, 40);

    // Vérifier
    for attendu in [
        "Large files · 3 · ",
        "Size ≥",
        "[all]",
        "Sort",
        "[size]",
        "File",
        "Folder",
        "Disk image",
        "Video",
    ] {
        assert!(ecran.contains(attendu), "« {attendu} » absent\n{ecran}");
    }
}

#[test]
fn la_treemap_et_la_repartition_sont_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    touche(&mut banc.app, KeyCode::Char('2'));
    let treemap = rendu(&mut banc.app, 160, 40);
    touche(&mut banc.app, KeyCode::Char('1'));
    choisir(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Char('g'));
    let repartition = rendu(&mut banc.app, 160, 40);

    // Vérifier
    assert!(treemap.contains("Colour: [by risk]"), "{treemap}");
    for attendu in [" Space breakdown ", "Videos", "Close", "Esc close"] {
        assert!(
            repartition.contains(attendu),
            "« {attendu} » absent\n{repartition}"
        );
    }
}

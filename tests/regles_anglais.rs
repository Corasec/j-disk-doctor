//! Les règles fournies en anglais (E9-7, D-97) : la sous-table
//! `[regle.en]` donne les textes de la fiche de l'Explorateur, de l'onglet
//! Caches et de la fenêtre de la commande officielle ; la famille est
//! traduite à l'affichage.
//!
//! Faux dossier personnel scanné, règles **fournies** (`Regles::integrees`),
//! faux programme `go` dans un dossier jetable (jamais lancé ici).
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles};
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
    _bin: TempDir,
}

/// Trois caches reconnus par les règles fournies : modules Go (3 Mo, famille
/// Dev, commande `go clean -modcache`), pip (2 Mo, Dev), miniatures (1 Mo,
/// Bureau).
fn banc() -> Banc {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fichier(&h.join("go/pkg/mod/exemple.com/module/a.go"), 3 * MO);
    fichier(&h.join(".cache/pip/paquet.whl"), 2 * MO);
    fichier(&h.join(".cache/thumbnails/normal/a.png"), MO);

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

    // Un faux `go`, pour que la commande officielle soit proposée.
    let bin = TempDir::new().unwrap();
    let go = bin.path().join("go");
    fs::write(&go, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&go, fs::Permissions::from_mode(0o755)).unwrap();

    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: Some(h.to_path_buf()),
    });
    let env = Environnement::depuis(h, |_| None);
    app.regles = Regles::integrees(&env);
    app.environnement = Some(env);
    app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    app.charger_index();
    Banc {
        app,
        _home: home,
        _donnees: donnees,
        _bin: bin,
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

fn contient_tout(ecran: &str, attendus: &[&str]) {
    for attendu in attendus {
        assert!(ecran.contains(attendu), "« {attendu} » absent\n{ecran}");
    }
}

fn sans_francais(ecran: &str, mots: &[&str]) {
    for mot in mots {
        assert!(
            !ecran.contains(mot),
            "« {mot} » encore en français\n{ecran}"
        );
    }
}

/// Sélectionne la ligne de l'Explorateur qui porte ce nom.
fn choisir(app: &mut App, nom: &str) {
    let i = app
        .explorateur
        .lignes
        .iter()
        .position(|l| l.nom() == nom)
        .unwrap_or_else(|| panic!("ligne « {nom} » introuvable"));
    app.explorateur.selectionner(i);
}

#[test]
fn la_fiche_d_une_regle_fournie_est_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    choisir(&mut banc.app, ".cache");

    // Agir
    let epure = rendu(&mut banc.app, 160, 40);
    touche(&mut banc.app, KeyCode::Char('d'));
    let detaille = rendu(&mut banc.app, 160, 40);

    // Vérifier : règle « cache-utilisateur », famille Bureau.
    contient_tout(&epure, &["Application caches", "Nothing essential."]);
    contient_tout(
        &detaille,
        &[
            "Family: Desktop",
            "What it is: Non-essential data kept by",
            "You lose: Nothing essential.",
            "Method: trash",
        ],
    );
    sans_francais(
        &detaille,
        &[
            "Caches des applications",
            "Bureau",
            "Rien d'essentiel",
            "corbeille",
        ],
    );
}

#[test]
fn l_onglet_caches_affiche_familles_et_noms_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    touche(&mut banc.app, KeyCode::Char('4'));
    let ecran = rendu(&mut banc.app, 160, 40);

    // Vérifier
    contient_tout(
        &ecran,
        &[
            "▾ Dev",
            "▾ Desktop",
            "Go modules",
            "pip cache",
            "Thumbnails",
        ],
    );
    sans_francais(
        &ecran,
        &["Bureau", "Modules Go", "Cache de pip", "Miniatures"],
    );
}

#[test]
fn la_fenetre_de_la_commande_dit_ce_qu_on_perd_en_anglais() {
    // Préparer : le premier cache de l'onglet est celui des modules Go, le
    // plus gros de la famille la plus lourde.
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('4'));

    // Agir
    touche(&mut banc.app, KeyCode::Char('x'));
    let ecran = rendu(&mut banc.app, 160, 40);

    // Vérifier
    contient_tout(
        &ecran,
        &[
            "go clean -modcache",
            "You lose: Nothing, downloaded again on the next build.",
        ],
    );
    sans_francais(&ecran, &["Rien,", "retéléchargés"]);
}

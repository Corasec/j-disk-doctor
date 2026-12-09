//! Tests de la date d'ouverture des fichiers (E1-10) : les fiches disent ce
//! qu'elle vaut selon le montage de la partition (à un jour près avec
//! `relatime`, inconnue avec `noatime`), à 80×24, 120×32 et 200×50 ; et la
//! recherche de doublons ne la change pas. Tout se passe dans des dossiers
//! jetables.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::atime::Montages;
use j_disk_doctor::doublons::{self, Avancement, Preferences};
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::Regles;
use j_disk_doctor::scan::montages::Montage;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const MO: usize = 1024 * 1024;
/// Le 9 septembre 2001 : une date d'ouverture ancienne et reconnaissable.
const ANCIENNE: i64 = 1_000_000_000;

struct Banc {
    app: App,
    arbre: TempDir,
    _donnees: TempDir,
}

/// Un seul gros fichier, `film.mkv`, ouvert pour la dernière fois en 2001,
/// sur une partition montée avec ces `options`.
fn banc(options: &str) -> Banc {
    // Nom visible : la recherche de doublons écarte les dossiers cachés
    // comme `/tmp/.tmpXXXX`.
    let arbre = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let film = arbre.path().join("film.mkv");
    fs::write(&film, vec![7_u8; 2 * MO]).unwrap();
    vieillir(&film);
    let rapport = scanner(arbre.path(), &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(5),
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
    app.charger_index();
    app.atime = Montages::depuis(&[Montage {
        peripherique: "8:1".into(),
        racine: "/".into(),
        point: arbre.path().to_path_buf(),
        type_fs: "ext4".into(),
        source: "/dev/sda1".into(),
        options: options.into(),
    }]);
    Banc {
        app,
        arbre,
        _donnees: donnees,
    }
}

/// Date d'ouverture et de modification au 9 septembre 2001.
fn vieillir(chemin: &Path) {
    let date = rustix::fs::Timespec {
        tv_sec: ANCIENNE,
        tv_nsec: 0,
    };
    let dates = rustix::fs::Timestamps {
        last_access: date,
        last_modification: date,
    };
    rustix::fs::utimensat(
        rustix::fs::CWD,
        chemin,
        &dates,
        rustix::fs::AtFlags::empty(),
    )
    .unwrap();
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

const TAILLES: [(u16, u16); 3] = [(80, 24), (120, 32), (200, 50)];

#[test]
fn avec_noatime_la_fiche_gros_fichiers_ne_montre_pas_de_date_fausse() {
    let mut banc = banc("rw,noatime");
    touche(&mut banc.app, KeyCode::Char('3'));
    for (largeur, hauteur) in TAILLES {
        let texte = rendu(&mut banc.app, largeur, hauteur);
        assert!(texte.contains("film.mkv"), "{texte}");
        assert!(
            texte.contains("Ouvert inconnu"),
            "{largeur}×{hauteur}\n{texte}"
        );
        assert!(texte.contains("noatime"), "{largeur}×{hauteur}\n{texte}");
        assert!(!texte.contains("Ouvert il y a"), "{texte}");
    }
}

#[test]
fn avec_relatime_la_date_est_donnee_a_un_jour_pres() {
    let mut banc = banc("rw,relatime");
    touche(&mut banc.app, KeyCode::Char('3'));
    for (largeur, hauteur) in TAILLES {
        let texte = rendu(&mut banc.app, largeur, hauteur);
        assert!(
            texte.contains("Ouvert il y a"),
            "{largeur}×{hauteur}\n{texte}"
        );
        // À 80 colonnes, la ligne se coupe après « à un ».
        assert!(texte.contains("(à un"), "{largeur}×{hauteur}\n{texte}");
        assert!(texte.contains("près)"), "{largeur}×{hauteur}\n{texte}");
    }
}

#[test]
fn la_fiche_de_l_explorateur_suit_aussi_le_montage() {
    for (options, attendu) in [("rw,noatime", "inconnu"), ("rw,relatime", "(à un")] {
        let mut banc = banc(options);
        // Les dates détaillées sont dans le mode Détails (d).
        touche(&mut banc.app, KeyCode::End);
        touche(&mut banc.app, KeyCode::Char('d'));
        for (largeur, hauteur) in TAILLES {
            let texte = rendu(&mut banc.app, largeur, hauteur);
            assert!(texte.contains("film.mkv"), "{texte}");
            assert!(texte.contains("Ouvert"), "{largeur}×{hauteur}\n{texte}");
            assert!(texte.contains(attendu), "{largeur}×{hauteur}\n{texte}");
            assert!(!texte.contains("peu fiable"), "{texte}");
        }
    }
}

#[test]
fn chercher_les_doublons_ne_change_pas_la_date_d_ouverture() {
    // Préparer : deux copies identiques, ouvertes pour la dernière fois en 2001
    let banc = banc("rw,relatime");
    let copie = banc.arbre.path().join("copie.mkv");
    fs::copy(banc.arbre.path().join("film.mkv"), &copie).unwrap();
    // La copie a lu l'original : il faut le vieillir lui aussi. Date
    // d'ouverture égale à la date de modification : une lecture ordinaire
    // la mettrait à jour même avec `relatime`.
    vieillir(&copie);
    vieillir(&banc.arbre.path().join("film.mkv"));
    let rapport = scanner(
        banc.arbre.path(),
        &Options::default(),
        &Progression::default(),
    )
    .unwrap();
    let donnees = TempDir::new().unwrap();
    let chemin = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(5),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    let index = j_disk_doctor::index::Index::ouvrir(&chemin).unwrap();

    // Agir : chercher les doublons (jdd lit les deux fichiers en entier)
    let candidats = doublons::candidats(&index, &Regles::default()).unwrap();
    let groupes = doublons::rechercher(candidats, &Preferences::default(), &Avancement::default());

    // Vérifier : ils sont trouvés, et leur date d'ouverture n'a pas bougé
    assert_eq!(groupes.len(), 1);
    for nom in ["film.mkv", "copie.mkv"] {
        let atime = fs::metadata(banc.arbre.path().join(nom)).unwrap().atime();
        assert_eq!(atime, ANCIENNE, "{nom}");
    }
}

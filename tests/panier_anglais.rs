//! Le panier et la corbeille en anglais (E9-7) : fenêtre du panier,
//! simulation, confirmation, compte rendu, libération, vue Corbeille,
//! restauration, raisons d'un blocage. Tout se passe dans des dossiers
//! jetables : arborescence, index et corbeille.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::textes::{self, Langue};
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

/// `Videos/film.mkv` (3 Mo), scanné et indexé ; une corbeille jetable.
fn banc() -> Banc {
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("Videos/film.mkv"), 3 * MO);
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

/// `film.mkv` au panier, depuis l'Explorateur.
fn film_au_panier(app: &mut App) {
    selectionner(app, "Videos");
    touche(app, KeyCode::Enter);
    selectionner(app, "film.mkv");
    touche(app, KeyCode::Char(' '));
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

fn message(app: &App) -> String {
    app.message.clone().unwrap_or_default()
}

#[test]
fn la_fenetre_du_panier_est_en_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    film_au_panier(&mut banc.app);
    let ajout = message(&banc.app);
    banc.app.ouvrir_panier();
    let ecran = rendu(&mut banc.app, 120, 32);

    // Vérifier
    assert_eq!(ajout, "\"film.mkv\" added to the basket.");
    contient_tout(
        &ecran,
        &[
            "1 item · 3.0 MB",
            "Item",
            "Size",
            "Risk",
            "Action",
            "trash",
            "⚠ The trash is on the same disk",
            "[Remove]",
            "[Empty the basket]",
            "[Simulate]",
            "[Run…]",
            "[Close]",
            "Space remove · s simulate · Esc close",
        ],
    );
    sans_francais(
        &ecran,
        &["Taille", "Risque", "Retirer", "corbeille", "Fermer"],
    );
}

#[test]
fn le_panier_vide_explique_en_anglais_comment_le_remplir() {
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    banc.app.ouvrir_panier();
    let ecran = rendu(&mut banc.app, 120, 32);

    contient_tout(&ecran, &["The basket is empty.", "0 items · 0 B"]);
}

#[test]
fn la_simulation_est_en_anglais() {
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    film_au_panier(&mut banc.app);

    banc.app.simuler();
    let ecran = rendu(&mut banc.app, 120, 32);

    assert_eq!(
        message(&banc.app),
        "Simulation: 1 would go, 0 would stay in place. Nothing was touched."
    );
    contient_tout(
        &ecran,
        &[
            "1 would go to the trash (3.0 MB) · 0 would stay in place",
            "nothing was moved, created or written to the log",
            "(would be created)",
            "[Run…]",
            "[Back to the basket]",
        ],
    );
}

#[test]
fn un_element_disparu_dit_en_anglais_pourquoi_il_reste() {
    // Préparer : le fichier disparaît après sa mise au panier.
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    film_au_panier(&mut banc.app);
    fs::remove_file(banc.arbre.path().join("Videos/film.mkv")).unwrap();

    // Agir
    banc.app.simuler();
    let ecran = rendu(&mut banc.app, 120, 32);

    // Vérifier
    contient_tout(
        &ecran,
        &[
            "0 would go to the trash",
            "✗ ",
            "film.mkv: it no longer exists",
        ],
    );
}

#[test]
fn confirmation_compte_rendu_et_liberation_sont_en_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    film_au_panier(&mut banc.app);

    // Agir : panier, Entrée (confirmation), mise à la corbeille, puis
    // l (libérer) et sa confirmation, choisie par Tab.
    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    let confirmation = rendu(&mut banc.app, 120, 32);
    banc.app.confirmer();
    let fait = message(&banc.app);
    let compte_rendu = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Char('l'));
    let liberation = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);
    let libere = message(&banc.app);
    let bilan = rendu(&mut banc.app, 120, 32);

    // Vérifier
    contient_tout(
        &confirmation,
        &[
            "Move 1 item (3.0 MB) to the trash?",
            "Recoverable from the file manager's trash.",
            "[Cancel]",
            "[Move to the trash]",
            "Tab switch · Enter confirm",
        ],
    );
    sans_francais(&confirmation, &["Mettre", "Annuler"]);
    assert_eq!(
        fait,
        "1 item moved to the trash (3.0 MB). Sizes being updated."
    );
    contient_tout(
        &compte_rendu,
        &[
            "1 moved to the trash (3.0 MB) · 0 left in place",
            "The folders concerned are rescanned",
            "[Free the space now…]",
        ],
    );
    contient_tout(
        &liberation,
        &[
            "Permanently delete 1 item (3.0 MB) from the trash?",
            "They will no longer be recoverable.",
            "[Delete permanently]",
        ],
    );
    assert!(libere.starts_with("Space freed: "), "{libere}");
    contient_tout(&bilan, &["Space given back to the disk: "]);
}

#[test]
fn la_vue_corbeille_et_la_restauration_sont_en_anglais() {
    // Préparer : film.mkv mis à la corbeille.
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    film_au_panier(&mut banc.app);
    banc.app.confirmer();
    banc.app.fenetre = None;

    // Agir : la corbeille, la confirmation de son vidage (Échap), puis la
    // restauration.
    banc.app.ouvrir_corbeille();
    let vue = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Char('v'));
    let vidage = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Esc);
    banc.app.ouvrir_corbeille();
    touche(&mut banc.app, KeyCode::Char('r'));
    let restaure = message(&banc.app);
    let apres = rendu(&mut banc.app, 120, 32);

    // Vérifier
    contient_tout(
        &vue,
        &[
            "1 item · 3.0 MB",
            "Item (origin)",
            "Date",
            "Size",
            "[Restore]",
            "[Delete…]",
            "[Empty the trash…]",
            "[Close]",
        ],
    );
    sans_francais(&vue, &["Restaurer", "Taille", "origine"]);
    contient_tout(
        &vidage,
        &[
            "Empty the trash: 1 item (3.0 MB)?",
            "including what other programs put there",
            "[Empty the trash]",
        ],
    );
    assert!(
        restaure.starts_with("\"film.mkv\" restored to "),
        "{restaure}"
    );
    contient_tout(&apres, &["The trash is empty.", "0 items · 0 B"]);
}

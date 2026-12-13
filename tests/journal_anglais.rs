//! Le Journal en anglais (E9-7) : sous-onglets Actions et Évolution, et
//! les fenêtres de la commande officielle (confirmation, compte rendu).
//! Un faux programme dans un dossier jetable ; aucune vraie commande.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::commande;
use j_disk_doctor::historique::Historique;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;
/// Le 1er juin 2026 à midi : des dates fixes.
const DEBUT: i64 = 1_780_315_200;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![1; taille as usize])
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

/// Les dossiers jetables, gardés en vie avec l'application.
struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
    _bin: TempDir,
}

/// Un cache `~/.cache/outil` qu'une règle intégrée nettoie par la commande
/// `outil-nettoie --tout` ; `script` : le faux programme. Onglet Caches.
fn banc_commande(script: &str) -> Banc {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fichier(&h.join(".cache/outil/donnees"), 2 * MO);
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
    let bin = TempDir::new().unwrap();
    let programme = bin.path().join("outil-nettoie");
    fs::write(&programme, script).unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();

    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: Some(h.to_path_buf()),
    });
    let texte = r#"
[[regle]]
id = "outil-cache"
nom = "Tool cache"
famille = "Dev"
chemins = ["~/.cache/outil"]
risque = "regenerable"
c_est_quoi = "Files downloaded by the tool."
on_perd = "Nothing."
methode = "commande"
commande = ["outil-nettoie", "--tout"]
"#;
    let mut regles = analyser(texte, "test.toml", &Environnement::depuis(h, |_| None)).unwrap();
    regles[0].integree = true;
    let mut toutes = Regles::default();
    toutes.ajouter(regles);
    app.regles = toutes;
    app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    app.charger_index();
    touche(&mut app, KeyCode::Char('4'));
    Banc {
        app,
        _home: home,
        _donnees: donnees,
        _bin: bin,
    }
}

/// `x`, Tab vers « Run the command », Entrée, puis ce que fait la boucle.
fn lancer(app: &mut App) {
    touche(app, KeyCode::Char('x'));
    touche(app, KeyCode::Tab);
    touche(app, KeyCode::Enter);
    let demande = app.commande_a_lancer.take().expect("commande confirmée");
    let bilan = commande::executer(&demande);
    app.commande_terminee(bilan);
}

#[test]
fn la_confirmation_de_la_commande_officielle_est_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc_commande("#!/bin/sh\nexit 0\n");

    touche(&mut banc.app, KeyCode::Char('x'));
    let ecran = rendu(&mut banc.app, 120, 32);

    contient_tout(
        &ecran,
        &[
            "Run the official command? · Tool cache",
            "$ outil-nettoie --tout",
            "Folder concerned: 2.0 MB at the last scan.",
            "You lose: Nothing.",
            "This is final: nothing goes through the trash.",
            "The interface pauses during the command, then comes back.",
            "[Cancel]",
            "[Run the command]",
            "[Copy]",
        ],
    );
    sans_francais(&ecran, &["Lancer", "Annuler", "définitif", "On perd"]);
}

#[test]
fn le_compte_rendu_et_le_journal_sont_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc_commande("#!/bin/sh\nexit 0\n");

    lancer(&mut banc.app);
    let bilan = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Esc);
    touche(&mut banc.app, KeyCode::Char('8'));
    let journal = rendu(&mut banc.app, 120, 32);

    contient_tout(
        &bilan,
        &[
            "Command finished.",
            "Space gained on the partition",
            "The sizes shown come from the last scan",
            "[Close]",
            "[Rescan]",
        ],
    );
    sans_francais(&bilan, &["Commande terminée", "Fermer", "Rescanner"]);
    // La clé notée reste « commande » ; seul l'affichage est traduit.
    assert_eq!(banc.app.journal[0].action, "commande");
    contient_tout(
        &journal,
        &[
            "[Actions (1)]",
            "History (1 scan)",
            "Date",
            "Action",
            "Item",
            "Size",
            "Result",
            " command ",
            "done",
            "$ outil-nettoie --tout",
            "[See the trash]",
            "[Empty the trash…]",
            "c trash",
        ],
    );
    sans_francais(&journal, &["Évolution", "Élément", "fait", "corbeille"]);
}

#[test]
fn un_echec_est_dit_en_anglais_et_note_refuse() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc_commande("#!/bin/sh\nexit 3\n");

    lancer(&mut banc.app);
    let bilan = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Esc);
    touche(&mut banc.app, KeyCode::Char('8'));
    let journal = rendu(&mut banc.app, 200, 50);

    contient_tout(&bilan, &["« outil-nettoie --tout » failed (code 3)."]);
    contient_tout(&journal, &["refused: « outil-nettoie --tout » failed"]);
    sans_francais(&journal, &["refusé", "a échoué"]);
}

#[test]
fn un_programme_absent_est_signale_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc_commande("#!/bin/sh\nexit 0\n");
    banc.app.chemins_programmes = Some("/chemin-inexistant-jdd".into());

    touche(&mut banc.app, KeyCode::Char('x'));

    assert_eq!(
        banc.app.message.as_deref(),
        Some("« outil-nettoie » is not installed on this system: the command cannot be run.")
    );
}

/// Scanne `arbre` dans `donnees/index.sqlite` avec cette date de scan.
fn indexer(arbre: &Path, donnees: &Path, date: i64) -> Index {
    let rapport = scanner(arbre, &Options::default(), &Progression::default()).unwrap();
    let chemin = donnees.join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(5),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    rusqlite::Connection::open(&chemin)
        .unwrap()
        .execute(
            "UPDATE meta SET valeur = ?1 WHERE cle = 'date_scan'",
            [date.to_string()],
        )
        .unwrap();
    Index::ouvrir(&chemin).unwrap()
}

#[test]
fn l_evolution_et_sa_fiche_sont_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    // Deux scans à un jour d'écart ; 12 Mo de plus dans Videos/serie.
    let arbre = TempDir::new().unwrap();
    let donnees = TempDir::new().unwrap();
    let mut historique = Historique::ouvrir(donnees.path()).unwrap();
    for i in 0..2_i64 {
        fichier(
            &arbre.path().join(format!("Videos/serie/episode-{i}.mkv")),
            12 * MO,
        );
        let index = indexer(arbre.path(), donnees.path(), DEBUT + i * 86_400);
        historique.importer(&index).unwrap();
    }
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: None,
    });
    app.charger_index();
    touche(&mut app, KeyCode::Char('8'));
    touche(&mut app, KeyCode::Tab);

    let ecran = rendu(&mut app, 200, 50);

    contient_tout(
        &ecran,
        &[
            "[History (2 scans)]",
            "Space used · ",
            "Used",
            "Change",
            "Counted",
            "Scan",
            "user",
            "Card",
            "Counted: ",
            "Since 2026-06-0",
            "Grew:",
            "+12.0 MB",
        ],
    );
    sans_francais(
        &ecran,
        &["Évolution", "Occupé", "Écart", "Compté", "Depuis", "grossi"],
    );
}

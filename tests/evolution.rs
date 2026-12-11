//! Tests du sous-onglet Évolution du Journal (E1-8) : graphique, liste des
//! scans, fiche de comparaison ; mise en page à 80×24, 120×32 et 200×50 ;
//! clavier, molette et clic. Tout se passe dans des dossiers jetables.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::historique::Historique;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::onglet_journal::SousOngletJournal;
use j_disk_doctor::ui::{App, Cible, Config, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;
const JOUR: i64 = 86_400;
/// Le 1er juin 2026 à midi : des dates fixes pour des tests stables.
const DEBUT: i64 = 1_780_315_200;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![0x5A_u8; taille as usize])
        .unwrap();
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

struct Banc {
    app: App,
    _arbre: TempDir,
    _donnees: TempDir,
}

/// `scans` scans notés, un par jour ; à chacun, 12 Mo de plus dans
/// `Videos/serie` ; le dernier index reste celui de l'application.
fn banc(scans: usize) -> Banc {
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("Musique/album.flac"), 2 * MO);
    let donnees = TempDir::new().unwrap();
    let mut historique = Historique::ouvrir(donnees.path()).unwrap();
    for i in 0..scans {
        fichier(
            &arbre.path().join(format!("Videos/serie/episode-{i}.mkv")),
            12 * MO,
        );
        let index = indexer(arbre.path(), donnees.path(), DEBUT + i as i64 * JOUR);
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
    Banc {
        app,
        _arbre: arbre,
        _donnees: donnees,
    }
}

/// La date et l'heure telles qu'affichées (heure locale de la machine).
fn affichee(secondes: i64) -> String {
    jiff::Timestamp::from_second(secondes)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .strftime("%d/%m/%Y %H:%M")
        .to_string()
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

fn souris(app: &mut App, kind: MouseEventKind, cible: Cible) {
    let rect = app.zones.rect_de(cible).expect("cible à l'écran");
    app.gerer_souris(MouseEvent {
        kind,
        column: rect.x + 2,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn tab_ouvre_l_evolution_avec_le_graphique_la_liste_et_la_fiche() {
    let mut banc = banc(3);

    let texte = rendu(&mut banc.app, 120, 32);

    assert_eq!(banc.app.onglet_actif, Onglet::Journal);
    assert_eq!(banc.app.sous_onglet_journal, SousOngletJournal::Evolution);
    assert!(texte.contains("[Évolution (3 scans)]"), "{texte}");
    assert!(texte.contains("Espace occupé"), "{texte}");
    assert!(
        texte.contains("03/06/2026"),
        "le plus récent en tête : {texte}"
    );
    assert!(texte.contains("Depuis le 02/06/2026"), "{texte}");
    assert!(texte.contains("A grossi"), "{texte}");
    assert!(texte.contains("serie"), "le dossier qui a grossi : {texte}");
    assert!(texte.contains("Tab sous-onglet"), "barre du bas : {texte}");
}

#[test]
fn la_mise_en_page_tient_a_chaque_taille_d_ecran() {
    for (largeur, hauteur) in [(80, 24), (120, 32), (200, 50)] {
        let mut banc = banc(3);

        let texte = rendu(&mut banc.app, largeur, hauteur);

        assert!(
            texte.contains("[Évolution (3 scans)]"),
            "{largeur}×{hauteur} : {texte}"
        );
        assert!(
            texte.contains("Espace occupé"),
            "{largeur}×{hauteur} : {texte}"
        );
        assert!(
            texte.contains(&affichee(DEBUT + 2 * JOUR)),
            "date entière, {largeur}×{hauteur} : {texte}"
        );
        assert!(
            texte.contains("A grossi"),
            "fiche, {largeur}×{hauteur} : {texte}"
        );
        assert!(texte.contains("q quitter"), "{largeur}×{hauteur} : {texte}");
        // La colonne « Scan » n'apparaît que s'il y a la place.
        assert_eq!(
            texte.contains("utilisateur"),
            largeur >= 120,
            "{largeur}×{hauteur} : {texte}"
        );
    }
}

#[test]
fn le_clavier_la_molette_et_le_clic_choisissent_un_scan() {
    let mut banc = banc(3);
    rendu(&mut banc.app, 120, 32);

    touche(&mut banc.app, KeyCode::Down);
    assert_eq!(banc.app.evolution.curseur.selection, 1);
    let texte = rendu(&mut banc.app, 120, 32);
    assert!(texte.contains("Depuis le 01/06/2026"), "{texte}");

    souris(&mut banc.app, MouseEventKind::ScrollUp, Cible::Ligne(1));
    assert_eq!(banc.app.evolution.curseur.selection, 0);

    souris(
        &mut banc.app,
        MouseEventKind::Down(MouseButton::Left),
        Cible::Ligne(2),
    );
    assert_eq!(banc.app.evolution.curseur.selection, 2);
    let texte = rendu(&mut banc.app, 120, 32);
    assert!(texte.contains("Premier scan noté"), "{texte}");
}

#[test]
fn une_longue_liste_defile_et_garde_la_selection_visible() {
    let mut banc = banc(30);
    rendu(&mut banc.app, 80, 24);

    touche(&mut banc.app, KeyCode::End);
    let texte = rendu(&mut banc.app, 80, 24);
    assert_eq!(banc.app.evolution.curseur.selection, 29);
    assert!(
        texte.contains(&affichee(DEBUT)),
        "le plus ancien est visible : {texte}"
    );
    assert!(
        !texte.contains(&affichee(DEBUT + 29 * JOUR)),
        "le plus récent est sorti : {texte}"
    );

    souris(&mut banc.app, MouseEventKind::ScrollUp, Cible::Ligne(29));
    assert_eq!(banc.app.evolution.curseur.selection, 26);
    touche(&mut banc.app, KeyCode::Home);
    let texte = rendu(&mut banc.app, 80, 24);
    assert!(texte.contains(&affichee(DEBUT + 29 * JOUR)), "{texte}");
}

#[test]
fn avec_un_seul_scan_la_vue_explique_la_suite() {
    let mut banc = banc(1);

    let texte = rendu(&mut banc.app, 120, 32);

    assert!(texte.contains("[Évolution (1 scan)]"), "{texte}");
    assert!(
        texte.contains("L'évolution apparaîtra après le prochain scan complet"),
        "{texte}"
    );
    assert!(texte.contains("Premier scan noté"), "{texte}");
}

#[test]
fn maj_tab_revient_aux_actions_et_un_clic_rouvre_l_evolution() {
    let mut banc = banc(2);

    touche(&mut banc.app, KeyCode::BackTab);
    assert_eq!(banc.app.sous_onglet_journal, SousOngletJournal::Actions);
    assert_eq!(banc.app.onglet_actif, Onglet::Journal);
    let texte = rendu(&mut banc.app, 120, 32);
    assert!(texte.contains("[Actions (0)]"), "{texte}");

    souris(
        &mut banc.app,
        MouseEventKind::Down(MouseButton::Left),
        Cible::SousOngletJournal(SousOngletJournal::Evolution),
    );
    assert_eq!(banc.app.sous_onglet_journal, SousOngletJournal::Evolution);
}

#[test]
fn ouvrir_un_index_le_note_dans_l_historique() {
    // Un index jamais noté (un scan fait avec sudo, par exemple).
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("a.bin"), 2 * MO);
    let donnees = TempDir::new().unwrap();
    indexer(arbre.path(), donnees.path(), DEBUT);
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: None,
    });

    app.charger_index();
    app.charger_index();

    let scans = Historique::ouvrir(donnees.path()).unwrap().scans().unwrap();
    assert_eq!(scans.len(), 1, "noté une seule fois");
    assert_eq!(scans[0].date, DEBUT);
}

#[test]
fn la_barre_du_bas_ne_propose_tab_qu_une_fois() {
    let mut banc = banc(2);
    for (largeur, hauteur) in [(120, 32), (200, 50)] {
        let texte = rendu(&mut banc.app, largeur, hauteur);
        let barre = texte.lines().last().unwrap();
        assert_eq!(barre.matches("Tab ").count(), 1, "{barre}");
    }
}

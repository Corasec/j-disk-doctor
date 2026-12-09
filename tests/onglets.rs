//! Tests des onglets Gros fichiers et Caches.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::types::TypeFichier;
use j_disk_doctor::ui::{Action, App, Cible, Config, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

const MO: usize = 1024 * 1024;

fn fichier(chemin: &Path, taille: usize) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![0x5A; taille])
        .unwrap();
}

struct Banc {
    app: App,
    home: TempDir,
    _donnees: TempDir,
}

impl Banc {
    fn chemin(&self, relatif: &str) -> PathBuf {
        self.home.path().join(relatif)
    }
}

/// Un faux dossier personnel, scanné, avec des règles de test : `~/.cache`
/// régénérable, `~/Documents/secret` protégé.
fn banc() -> Banc {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fichier(&h.join("Videos/film.mkv"), 4 * MO);
    fichier(&h.join("Downloads/ubuntu.iso"), 3 * MO);
    fichier(&h.join("Downloads/sources.tar.gz"), 2 * MO);
    fichier(&h.join(".cache/pip/wheel.whl"), 2 * MO);
    fichier(&h.join("Documents/secret/coffre.db"), 2 * MO);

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
nom = "Caches des applications"
famille = "Bureau"
chemins = ["~/.cache"]
risque = "regenerable"
c_est_quoi = "Fichiers temporaires des applications."

[[regle]]
id = "secret-test"
nom = "Coffre"
famille = "Protégé"
chemins = ["~/Documents/secret"]
risque = "protege"
c_est_quoi = "À ne jamais toucher."
"#;
    let mut regles = Regles::default();
    regles.ajouter(analyser(texte, "test.toml", &env).unwrap());
    app.regles = regles;
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    // Recharger pour que l'onglet Caches utilise ces règles.
    app.charger_index();
    Banc {
        app,
        home,
        _donnees: donnees,
    }
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    rendu_de_taille(app, 110, 24)
}

fn rendu_de_taille(app: &mut App, largeur: u16, hauteur: u16) -> String {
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

fn clic(app: &mut App, cible: Cible) {
    let rect = app.zones.rect_de(cible).expect("cible à l'écran");
    app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + rect.width / 2,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
}

/// La position de `a` dans le texte est-elle avant celle de `b` ?
fn avant(texte: &str, a: &str, b: &str) -> bool {
    texte.find(a).unwrap_or(usize::MAX) < texte.find(b).unwrap_or(usize::MAX)
}

// --- Gros fichiers --------------------------------------------------------------------

#[test]
fn les_gros_fichiers_sont_listes_du_plus_gros_au_plus_petit() {
    let mut banc = banc();

    touche(&mut banc.app, KeyCode::Char('3'));
    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.onglet_actif, Onglet::GrosFichiers);
    assert!(avant(&texte, "film.mkv", "ubuntu.iso"), "{texte}");
    assert!(avant(&texte, "ubuntu.iso", "sources.tar.gz"), "{texte}");
    assert!(texte.contains("Image disque"), "{texte}");
    assert!(texte.contains("Gros fichiers · 5 ·"), "{texte}");
}

#[test]
fn a_80_colonnes_les_filtres_des_gros_fichiers_tiennent_sur_la_ligne() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));

    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    // Les quatre valeurs entières, libellés abrégés.
    let ligne = texte.lines().find(|l| l.contains("[Tous]")).unwrap();
    assert!(ligne.contains("[taille]"), "{ligne}");
    assert!(ligne.contains("Âge [tous]"), "{ligne}");
}

#[test]
fn le_filtre_de_type_ne_garde_que_ce_type() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));
    rendu(&mut banc.app);

    // Premier clic : le premier type de la liste, les vidéos.
    clic(&mut banc.app, Cible::Action(Action::FiltreType));
    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.gros.type_choisi, Some(TypeFichier::Video));
    assert!(
        texte.contains("film.mkv") && !texte.contains("ubuntu.iso"),
        "{texte}"
    );
    assert!(texte.contains("[Vidéo]"));
}

#[test]
fn un_seuil_de_taille_trop_haut_ne_laisse_rien() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));

    touche(&mut banc.app, KeyCode::Char('f'));
    let texte = rendu(&mut banc.app);

    assert!(texte.contains("[100 Mo]"));
    assert!(
        texte.contains("Aucun fichier ne passe ces filtres"),
        "{texte}"
    );
}

#[test]
fn espace_met_le_gros_fichier_au_panier() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));

    touche(&mut banc.app, KeyCode::Char(' '));

    assert_eq!(
        banc.app.panier.elements()[0].chemin,
        banc.chemin("Videos/film.mkv")
    );
    assert!(!banc.app.panier.elements()[0].est_dossier);
}

#[test]
fn un_fichier_protege_n_a_pas_de_case_et_reste_hors_du_panier() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));
    let i = (0..banc.app.gros.visibles.len())
        .find(|&i| {
            banc.app
                .gros
                .ligne(i)
                .unwrap()
                .chemin
                .ends_with("coffre.db")
        })
        .unwrap();
    banc.app.gros.aller(i);

    touche(&mut banc.app, KeyCode::Char(' '));

    assert!(banc.app.panier.is_empty());
    assert!(banc.app.message.as_deref().unwrap().contains("protégé"));
}

#[test]
fn un_fichier_parti_a_la_corbeille_disparait_de_la_liste() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));
    touche(&mut banc.app, KeyCode::Char(' '));

    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();

    assert!(!banc.chemin("Videos/film.mkv").exists());
    assert_eq!(banc.app.gros.visibles.len(), 4);
}

#[test]
fn un_double_clic_dans_les_gros_fichiers_n_ouvre_rien_dans_l_explorateur() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('3'));
    rendu(&mut banc.app);
    let profondeur = banc.app.explorateur.profondeur();

    clic(&mut banc.app, Cible::Ligne(1));
    clic(&mut banc.app, Cible::Ligne(1));

    assert_eq!(banc.app.gros.curseur.selection, 1);
    assert_eq!(banc.app.explorateur.profondeur(), profondeur);
}

// --- Caches ---------------------------------------------------------------------------

#[test]
fn l_onglet_caches_montre_les_caches_par_famille_avec_le_total() {
    let mut banc = banc();

    touche(&mut banc.app, KeyCode::Char('4'));
    let texte = rendu(&mut banc.app);

    assert!(
        texte.contains("1 cache régénérable · 2,0 Mo récupérables"),
        "{texte}"
    );
    assert!(texte.contains("▾ Bureau"), "{texte}");
    assert!(texte.contains("Caches des applications"), "{texte}");
    assert!(
        !texte.contains("Coffre"),
        "un élément protégé n'est pas un cache"
    );
}

#[test]
fn espace_met_le_cache_au_panier_et_le_coche() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('4'));

    touche(&mut banc.app, KeyCode::Char(' '));
    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.panier.elements()[0].chemin, banc.chemin(".cache"));
    assert!(texte.contains("[x]"), "{texte}");
    assert!(texte.contains("Dans le panier"), "{texte}");
}

#[test]
fn un_clic_sur_la_case_d_un_cache_le_retire_s_il_y_est() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('4'));
    touche(&mut banc.app, KeyCode::Char(' '));
    rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Case(0));

    assert!(banc.app.panier.is_empty());
}

#[test]
fn o_ouvre_le_gros_fichier_choisi() {
    use std::os::unix::fs::PermissionsExt;
    let mut banc = banc();
    let bin = TempDir::new().unwrap();
    let trace = bin.path().join("trace");
    let faux = bin.path().join("xdg-open");
    fs::write(
        &faux,
        format!("#!/bin/sh\nprintf '%s\\n' \"$1\" > '{}'\n", trace.display()),
    )
    .unwrap();
    fs::set_permissions(&faux, fs::Permissions::from_mode(0o755)).unwrap();
    banc.app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    banc.app.session_graphique = true;
    touche(&mut banc.app, KeyCode::Char('3'));

    touche(&mut banc.app, KeyCode::Char('o'));

    let debut = std::time::Instant::now();
    while !fs::read_to_string(&trace).is_ok_and(|t| t.ends_with('\n')) {
        assert!(debut.elapsed().as_secs() < 10, "xdg-open n'a pas été lancé");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        fs::read_to_string(&trace).unwrap().trim_end(),
        banc.chemin("Videos/film.mkv").to_string_lossy()
    );
}

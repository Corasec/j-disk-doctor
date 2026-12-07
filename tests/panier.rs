//! Tests du panier dans l'interface : ajout, retrait, refus, fenêtre.
//!
//! Tout se passe sur une arborescence temporaire. Le panier ne touche jamais
//! au disque : un test le vérifie.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::Ligne;
use j_disk_doctor::ui::{Action, App, Cible, Config, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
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

impl Banc {
    fn chemin(&self, relatif: &str) -> PathBuf {
        self.arbre.path().join(relatif)
    }
}

/// Scanne `arbre`, enregistre l'index et ouvre l'application dessus, avec des
/// règles de test : `Documents/secret` protégé.
fn banc_sur(arbre: TempDir) -> Banc {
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
    let regles = format!(
        r#"
[[regle]]
id = "secret-test"
nom = "Secret de test"
famille = "Test"
chemins = ["{}/Documents/secret"]
risque = "protege"
c_est_quoi = "À ne jamais toucher."
"#,
        arbre.path().display()
    );
    let env = Environnement::depuis(Path::new("/home/test"), |_| None);
    let mut r = Regles::default();
    r.ajouter(analyser(&regles, "test.toml", &env).unwrap());
    app.regles = r;

    Banc {
        app,
        arbre,
        _donnees: donnees,
    }
}

/// `Videos/` (5 Mo), `Musique/` (2 Mo), `Documents/secret/` (protégé).
fn banc() -> Banc {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("Videos/film.mkv"), 3 * MO);
    fichier(&tmp.path().join("Videos/bande-annonce.mp4"), 2 * MO);
    fichier(&tmp.path().join("Musique/titre.flac"), 2 * MO);
    fichier(&tmp.path().join("Documents/secret/cle.txt"), 100);
    banc_sur(tmp)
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

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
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

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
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

/// La partie tableau de la ligne d'écran qui contient ce texte.
fn ligne_du_tableau(texte: &str, contenu: &str) -> String {
    texte
        .lines()
        .map(|l| l.chars().take(62).collect::<String>())
        .find(|l| l.contains(contenu))
        .unwrap_or_else(|| panic!("{contenu} absent :\n{texte}"))
}

// --- Ajout et retrait -------------------------------------------------------------

#[test]
fn espace_ajoute_au_panier_et_le_titre_affiche_le_total() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");

    touche(&mut banc.app, KeyCode::Char(' '));
    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.panier.len(), 1);
    assert_eq!(banc.app.panier.elements()[0].chemin, banc.chemin("Videos"));
    assert!(
        texte
            .lines()
            .next()
            .unwrap()
            .contains("Panier : 5,0 Mo (1)"),
        "{texte}"
    );
    assert!(ligne_du_tableau(&texte, "Videos").contains("[x]"));
}

#[test]
fn espace_une_seconde_fois_retire_du_panier() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");

    touche(&mut banc.app, KeyCode::Char(' '));
    touche(&mut banc.app, KeyCode::Char(' '));

    assert!(banc.app.panier.is_empty());
    assert!(rendu(&mut banc.app).contains("Panier vide"));
}

#[test]
fn un_clic_sur_la_case_ajoute_la_ligne() {
    let mut banc = banc();
    rendu(&mut banc.app);
    let musique = banc
        .app
        .explorateur
        .lignes
        .iter()
        .position(|l| l.nom() == "Musique")
        .unwrap();

    clic(&mut banc.app, Cible::Case(musique));

    assert_eq!(banc.app.panier.elements()[0].chemin, banc.chemin("Musique"));
}

#[test]
fn un_dossier_ajoute_remplace_son_contenu_deja_dans_le_panier() {
    // Préparer : un fichier de Videos dans le panier
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    banc.app.explorateur.ouvrir_selection();
    selectionner(&mut banc.app, "film.mkv");
    touche(&mut banc.app, KeyCode::Char(' '));
    banc.app.explorateur.remonter();

    // Agir : tout le dossier
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier : un seul élément, le dossier, et rien de compté deux fois
    assert_eq!(banc.app.panier.len(), 1);
    assert_eq!(banc.app.panier.elements()[0].chemin, banc.chemin("Videos"));
    assert!(banc.app.message.as_deref().unwrap().contains("remplace 1"));
}

#[test]
fn le_contenu_d_un_dossier_du_panier_apparait_coche() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Char(' '));

    banc.app.explorateur.ouvrir_selection();
    let texte = rendu(&mut banc.app);

    assert!(
        ligne_du_tableau(&texte, "film.mkv").contains("[x]"),
        "{texte}"
    );
    assert!(texte.contains("Partira avec"));
}

// --- Refus ----------------------------------------------------------------------------

#[test]
fn un_dossier_qui_contient_un_protege_n_a_pas_de_case_et_reste_hors_du_panier() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Documents");

    let texte = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char(' '));

    assert!(
        !ligne_du_tableau(&texte, "Documents").contains("[ ]"),
        "{texte}"
    );
    assert!(banc.app.panier.is_empty());
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("élément protégé")
    );
}

fn git(dossier: &Path, arguments: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dossier)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn un_dossier_contenant_un_depot_git_non_pousse_est_refuse() {
    // Préparer : Projets/app est un dépôt avec un commit jamais poussé
    let tmp = TempDir::new().unwrap();
    let depot = tmp.path().join("Projets/app");
    fichier(&depot.join("main.rs"), 100);
    if !git(&depot, &["init"])
        || !git(&depot, &["add", "."])
        || !git(&depot, &["commit", "-m", "premier"])
    {
        return; // git absent : rien à tester
    }
    let mut banc = banc_sur(tmp);
    selectionner(&mut banc.app, "Projets");

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    assert!(banc.app.panier.is_empty());
    let message = banc.app.message.clone().unwrap();
    assert!(message.contains("dépôt git"), "{message}");
    assert!(message.contains("jamais poussée"), "{message}");
}

// --- Fenêtre du panier ---------------------------------------------------------------

fn banc_avec_deux_elements() -> Banc {
    let mut banc = banc();
    for nom in ["Videos", "Musique"] {
        selectionner(&mut banc.app, nom);
        touche(&mut banc.app, KeyCode::Char(' '));
    }
    banc
}

#[test]
fn p_ouvre_la_fenetre_qui_liste_les_elements_et_echap_la_ferme() {
    let mut banc = banc_avec_deux_elements();

    touche(&mut banc.app, KeyCode::Char('p'));
    let texte = rendu(&mut banc.app);

    assert!(texte.contains("2 éléments · 7,0 Mo"), "{texte}");
    assert!(texte.contains("Videos") && texte.contains("Musique"));
    assert!(texte.contains("corbeille"));
    assert!(texte.contains("l'espace n'est libéré qu'une fois"));

    touche(&mut banc.app, KeyCode::Esc);
    assert!(!banc.app.panier_ouvert);
}

#[test]
fn cliquer_sur_le_panier_du_titre_ouvre_la_fenetre() {
    let mut banc = banc_avec_deux_elements();
    rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Action(Action::OuvrirPanier));

    assert!(banc.app.panier_ouvert);
}

#[test]
fn dans_la_fenetre_espace_retire_l_element_selectionne() {
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));

    touche(&mut banc.app, KeyCode::Char(' '));

    assert_eq!(banc.app.panier.len(), 1);
    assert_eq!(banc.app.panier.elements()[0].chemin, banc.chemin("Musique"));
}

#[test]
fn vider_le_panier() {
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));
    rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Action(Action::ViderPanier));

    assert!(banc.app.panier.is_empty());
}

#[test]
fn la_fenetre_ouverte_bloque_l_ecran_derriere() {
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));
    // L'onglet Docker est dessiné derrière, mais caché par la fenêtre.
    banc.app.panier_ouvert = false;
    rendu(&mut banc.app);
    let docker = banc
        .app
        .zones
        .rect_de(Cible::Onglet(Onglet::Docker))
        .unwrap();
    banc.app.panier_ouvert = true;
    rendu(&mut banc.app);

    banc.app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: docker.x + 1,
        row: docker.y,
        modifiers: KeyModifiers::NONE,
    });
    touche(&mut banc.app, KeyCode::Char('3'));

    assert_eq!(banc.app.onglet_actif, Onglet::Explorer);
    assert!(banc.app.panier_ouvert);
}

#[test]
fn executer_ne_touche_encore_a_rien_sur_le_disque() {
    // L'exécution arrive avec la corbeille : pour l'instant, rien ne bouge.
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));

    touche(&mut banc.app, KeyCode::Enter);

    assert!(banc.chemin("Videos/film.mkv").exists());
    assert!(banc.chemin("Musique/titre.flac").exists());
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("rien n'a été touché")
    );
}

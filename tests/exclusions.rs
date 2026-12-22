//! Dossiers exclus des scans (E1-9) : jamais parcourus, visibles comme
//! « ⊘ exclu » dans l'Explorateur, réglables par `e` et dans la fenêtre
//! Réglages. Dossiers jetables uniquement : ni le vrai disque, ni les vraies
//! préférences.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::preferences;
use j_disk_doctor::regles::Environnement;
use j_disk_doctor::scan::exclusions::Exclusions;
use j_disk_doctor::scan::montages::Selection;
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::scan::{self, Plan};
use j_disk_doctor::ui::{App, Cible, Config, Fenetre, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

const MO: usize = 1024 * 1024;

/// Un dossier personnel factice : des archives (2 Mo) à exclure, des
/// photos, des projets. Et des dossiers pour l'index et les préférences.
struct Bac {
    home: TempDir,
    donnees: TempDir,
    config: TempDir,
}

fn bac() -> Bac {
    let home = TempDir::new().unwrap();
    let h = home.path();
    for (chemin, taille) in [
        ("archives/2019/sauvegarde.tar", 2 * MO),
        ("photos/plage.jpg", 1000),
        ("VMs/debian/disques/disque.qcow2", MO),
        ("VMs/debian/notes.txt", 10),
    ] {
        let p = h.join(chemin);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![b'x'; taille]).unwrap();
    }
    Bac {
        home,
        donnees: TempDir::new().unwrap(),
        config: TempDir::new().unwrap(),
    }
}

fn env(bac: &Bac) -> Environnement {
    Environnement::depuis(bac.home.path(), |_| None)
}

fn exclusions(bac: &Bac, textes: &[&str]) -> Exclusions {
    let textes: Vec<String> = textes.iter().map(|t| t.to_string()).collect();
    Exclusions::depuis(&textes, &env(bac))
}

/// L'application sur ce dossier personnel : elle le scanne lui seul, écrit
/// son index et ses préférences dans les dossiers jetables.
fn app_sur(bac: &Bac, liste: &[&str]) -> App {
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: bac.donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: Some(bac.home.path().to_path_buf()),
    });
    app.environnement = Some(env(bac));
    app.charger_preferences(preferences::chemin(bac.config.path()));
    app.regler_exclusions(liste.iter().map(|t| t.to_string()).collect());
    app
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Lance un scan depuis l'interface et attend sa fin, puis ouvre la
/// racine scannée dans l'Explorateur.
fn scanner_et_ouvrir(app: &mut App) {
    touche(app, KeyCode::Char('r'));
    let limite = Instant::now() + Duration::from_secs(20);
    while app.scan.is_some() {
        assert!(Instant::now() < limite, "scan trop long");
        app.verifier_scan();
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Sélectionne la ligne de ce nom dans l'Explorateur.
fn choisir(app: &mut App, nom: &str) {
    let i = app
        .explorateur
        .lignes
        .iter()
        .position(|l| l.nom() == nom)
        .unwrap_or_else(|| {
            panic!(
                "{nom} absent : {:?}",
                app.explorateur
                    .lignes
                    .iter()
                    .map(|l| l.nom())
                    .collect::<Vec<_>>()
            )
        });
    app.explorateur.selection = i;
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(140, 30)).unwrap();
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

fn ligne_de<'a>(texte: &'a str, nom: &str) -> &'a str {
    texte
        .lines()
        .find(|l| l.contains(&format!("▸ {nom} ")))
        .unwrap_or_else(|| panic!("ligne {nom} absente :\n{texte}"))
}

// --- Le parcours -------------------------------------------------------------

#[test]
fn un_dossier_exclu_n_est_pas_parcouru_ni_compte() {
    // Préparer
    let bac = bac();
    let plan = scan::planifier(Some(bac.home.path()))
        .unwrap()
        .avec_exclusions(exclusions(&bac, &["~/archives"]));

    // Agir
    let rapports = scan::executer(&plan, &Progression::default()).unwrap();

    // Vérifier : noté, présent comme dossier vide marqué exclu, et ses
    // 2 Mo ne sont pas comptés.
    let r = &rapports[0];
    assert_eq!(r.exclus, [bac.home.path().join("archives")]);
    let archives = r.racine.sous_dossier("archives").unwrap();
    assert!(archives.exclu);
    assert!(archives.sous_dossiers.is_empty());
    assert_eq!(archives.totaux.fichiers, 0);
    // Restent la photo, les notes et le disque de VM (1 Mo) : moins de 2 Mo.
    assert!(
        r.racine.totaux.taille_apparente < 2 * MO as u64,
        "{:?}",
        r.racine.totaux
    );
}

#[test]
fn un_motif_avec_etoile_exclut_chaque_dossier_qui_correspond() {
    // Préparer
    let bac = bac();
    let plan = scan::planifier(Some(bac.home.path()))
        .unwrap()
        .avec_exclusions(exclusions(&bac, &["~/VMs/*/disques"]));

    // Agir
    let rapports = scan::executer(&plan, &Progression::default()).unwrap();

    // Vérifier : le disque est exclu, les notes à côté sont lues.
    let r = &rapports[0];
    assert_eq!(r.exclus, [bac.home.path().join("VMs/debian/disques")]);
    let debian = r
        .racine
        .sous_dossier("VMs")
        .and_then(|v| v.sous_dossier("debian"))
        .unwrap();
    assert_eq!(debian.petits_fichiers.fichiers, 1, "notes.txt est compté");
}

#[test]
fn une_partition_exclue_n_est_pas_parcourue_du_tout() {
    // Préparer : un scan complet factice de deux « partitions ».
    let bac = bac();
    let a = bac.home.path().join("photos");
    let b = bac.home.path().join("archives");
    let plan = Plan {
        racines: vec![a.clone(), b.clone()],
        selection: Some(Selection {
            a_scanner: Vec::new(),
            ignores: Vec::new(),
            doublons: Vec::new(),
            scannes_ailleurs: Vec::new(),
        }),
        points_de_montage: Default::default(),
        exclusions: Exclusions::default(),
        racines_exclues: Vec::new(),
    };

    // Agir
    let plan = plan.avec_exclusions(exclusions(&bac, &["~/archives"]));

    // Vérifier
    assert_eq!(plan.racines, [a]);
    assert_eq!(plan.racines_exclues, [b]);
}

// --- L'Explorateur -----------------------------------------------------------

#[test]
fn l_explorateur_montre_le_dossier_exclu_sans_taille() {
    // Préparer
    let bac = bac();
    let mut app = app_sur(&bac, &["~/archives"]);

    // Agir
    scanner_et_ouvrir(&mut app);
    let fin_du_scan = app.message.clone().unwrap_or_default();
    choisir(&mut app, "archives");
    let texte = rendu(&mut app);

    // Vérifier
    assert!(
        fin_du_scan.contains("1 dossier exclu (Réglages)"),
        "{fin_du_scan}"
    );
    let ligne = ligne_de(&texte, "archives");
    assert!(ligne.contains("⊘ exclu"), "{ligne}");
    assert!(ligne.contains('—'), "taille inconnue : {ligne}");
    assert!(
        texte.contains("Exclu des scans (Réglages)"),
        "fiche :\n{texte}"
    );
    assert!(texte.contains("Taille inconnue"), "fiche :\n{texte}");
    assert!(!texte.contains("Dossier de 0 fichier"), "fiche :\n{texte}");
}

#[test]
fn un_dossier_exclu_ne_va_pas_au_panier() {
    // Préparer
    let bac = bac();
    let mut app = app_sur(&bac, &["~/archives"]);
    scanner_et_ouvrir(&mut app);
    choisir(&mut app, "archives");

    // Agir
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier
    assert!(app.panier.is_empty());
    let message = app.message.clone().unwrap();
    assert!(message.contains("contenu est inconnu"), "{message}");
}

#[test]
fn e_exclut_le_dossier_choisi_puis_annule_et_l_enregistre() {
    // Préparer
    let bac = bac();
    let mut app = app_sur(&bac, &[]);
    scanner_et_ouvrir(&mut app);
    choisir(&mut app, "photos");

    // Agir
    touche(&mut app, KeyCode::Char('e'));
    let apres_e = app.exclusions.clone();
    let message = app.message.clone().unwrap();
    let texte = rendu(&mut app);
    let fichier = fs::read_to_string(preferences::chemin(bac.config.path())).unwrap();
    touche(&mut app, KeyCode::Char('e'));

    // Vérifier : écrit avec `~`, annoncé pour le prochain scan, enregistré ;
    // le second `e` annule.
    assert_eq!(apres_e, ["~/photos"]);
    assert!(
        message.contains("sera exclu des prochains scans"),
        "{message}"
    );
    assert!(
        ligne_de(&texte, "photos").contains("⊘ à exclure"),
        "{texte}"
    );
    assert!(fichier.contains("exclusions = [\"~/photos\"]"), "{fichier}");
    assert!(app.exclusions.is_empty());
    assert!(app.message.clone().unwrap().contains("n'est plus exclu"));
}

#[test]
fn un_dossier_qui_n_est_plus_exclu_sera_scanne_au_prochain_scan() {
    // Préparer : exclu au scan, puis retiré.
    let bac = bac();
    let mut app = app_sur(&bac, &["~/archives"]);
    scanner_et_ouvrir(&mut app);
    choisir(&mut app, "archives");

    // Agir
    touche(&mut app, KeyCode::Char('e'));
    let texte = rendu(&mut app);

    // Vérifier
    assert!(
        ligne_de(&texte, "archives").contains("⊘ à scanner"),
        "{texte}"
    );
}

#[test]
fn un_dossier_exclu_par_un_motif_se_retire_dans_les_reglages() {
    // Préparer : `e` sur un dossier d'un motif.
    let bac = bac();
    let mut app = app_sur(&bac, &["~/VMs/*/disques"]);
    scanner_et_ouvrir(&mut app);
    choisir(&mut app, "VMs");
    touche(&mut app, KeyCode::Enter);
    choisir(&mut app, "debian");
    touche(&mut app, KeyCode::Enter);
    choisir(&mut app, "disques");

    // Agir
    touche(&mut app, KeyCode::Char('e'));

    // Vérifier
    assert_eq!(app.exclusions, ["~/VMs/*/disques"], "rien n'est ajouté");
    let message = app.message.clone().unwrap();
    assert!(message.contains("motif « ~/VMs/*/disques »"), "{message}");
}

// --- La fenêtre Réglages -----------------------------------------------------

#[test]
fn la_fenetre_reglages_liste_les_exclusions_et_suppr_en_retire_une() {
    // Préparer
    let bac = bac();
    let mut app = app_sur(&bac, &["~/archives", "/mnt/sauvegardes", "relatif"]);
    touche(&mut app, KeyCode::Char(','));
    let texte = rendu(&mut app);

    // Agir : fin de la liste (dernière exclusion), deux lignes plus haut.
    touche(&mut app, KeyCode::End);
    touche(&mut app, KeyCode::Up);
    touche(&mut app, KeyCode::Up);
    touche(&mut app, KeyCode::Delete);

    // Vérifier
    assert!(texte.contains("Exclusions des scans"), "{texte}");
    assert!(texte.contains("~/archives"), "{texte}");
    assert!(texte.contains("[✕]"), "{texte}");
    assert!(texte.contains("⚠ exclusion refusée"), "{texte}");
    assert_eq!(app.exclusions, ["/mnt/sauvegardes", "relatif"]);
    assert!(matches!(app.fenetre, Some(Fenetre::Reglages { .. })));
}

#[test]
fn un_clic_sur_la_croix_retire_l_exclusion() {
    // Préparer
    let bac = bac();
    let mut app = app_sur(&bac, &["~/archives", "~/photos"]);
    touche(&mut app, KeyCode::Char(','));
    rendu(&mut app);
    let rect = app
        .zones
        .rect_de(Cible::RetirerExclusion(1))
        .expect("bouton ✕ de la seconde exclusion");

    // Agir
    app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });

    // Vérifier
    assert_eq!(app.exclusions, ["~/archives"]);
    let fichier = fs::read_to_string(preferences::chemin(bac.config.path())).unwrap();
    assert!(
        fichier.contains("exclusions = [\"~/archives\"]"),
        "{fichier}"
    );
}

// --- La ligne de commande ----------------------------------------------------

/// `jdd scan <dossier>` avec un dossier personnel factice : `HOME` et les
/// variables XDG pointent vers les dossiers jetables.
fn jdd_scan(bac: &Bac, dossier: &Path) -> String {
    let sortie = Command::new(env!("CARGO_BIN_EXE_jdd"))
        .arg("scan")
        .arg(dossier)
        .env("HOME", bac.home.path())
        .env("XDG_CONFIG_HOME", bac.config.path())
        .env("XDG_DATA_HOME", bac.donnees.path())
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_STATE_HOME")
        // Textes en français, quelle que soit la langue de la machine (E9-7).
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "fr_FR.UTF-8")
        .output()
        .unwrap();
    assert!(sortie.status.success(), "{sortie:?}");
    String::from_utf8_lossy(&sortie.stdout).into_owned()
}

#[test]
fn jdd_scan_applique_les_exclusions_des_preferences() {
    // Préparer
    let bac = bac();
    let chemin: PathBuf = preferences::chemin(bac.config.path());
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(&chemin, "[scan]\nexclusions = [\"~/archives\"]\n").unwrap();

    // Agir
    let texte = jdd_scan(&bac, bac.home.path());

    // Vérifier
    assert!(
        texte.contains("Dossiers exclus (Réglages) : 1, non parcourus"),
        "{texte}"
    );
    assert!(texte.contains("archives"), "{texte}");
}

#[test]
fn jdd_scan_sans_dossier_respecte_jdd_racine_scan_et_ecrit_l_index() {
    // Préparer : le dossier personnel factice, et 3 fichiers de plus (AUDIT L5-1 :
    // sans cela, `jdd scan` parcourait tout le disque).
    let bac = bac();
    let home = bac.home.path();
    fs::create_dir_all(home.join("photos")).unwrap();
    for nom in ["photos/plage.jpg", "photos/montagne.jpg", "notes.txt"] {
        fs::write(home.join(nom), b"x").unwrap();
    }

    // Agir
    let sortie = Command::new(env!("CARGO_BIN_EXE_jdd"))
        .arg("scan")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", bac.config.path())
        .env("XDG_DATA_HOME", bac.donnees.path())
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_STATE_HOME")
        // Textes en français, quelle que soit la langue de la machine (E9-7).
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "fr_FR.UTF-8")
        .env("JDD_RACINE_SCAN", home)
        .output()
        .unwrap();

    // Vérifier : seul le dossier factice est lu, et l'index est écrit.
    assert!(sortie.status.success(), "{sortie:?}");
    let texte = String::from_utf8_lossy(&sortie.stdout);
    assert!(texte.contains("(JDD_RACINE_SCAN, essais)"), "{texte}");
    fn compter(dossier: &Path) -> usize {
        fs::read_dir(dossier)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| if p.is_dir() { compter(&p) } else { 1 })
            .sum()
    }
    let attendu = format!("Total : {} fichiers", compter(home));
    let total = texte.lines().find(|l| l.starts_with("Total")).unwrap();
    assert!(total.starts_with(&attendu), "{total} ; attendu : {attendu}");
    assert!(texte.contains("Index enregistré"), "{texte}");
    assert!(
        bac.donnees
            .path()
            .join("j-disk-doctor/index.sqlite")
            .exists()
    );
}

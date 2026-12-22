//! Robustesse de l'interface (AUDIT E11-2, lot 2, D-L2) : aucun plantage,
//! quelle que soit la taille du terminal, quelles que soient les touches.
//!
//! Les tests sont compilés avec la vérification des débordements : un calcul
//! de mise en page faux (soustraction sous zéro, produit trop grand) y plante
//! aussitôt, alors qu'il passerait inaperçu en version optimisée.
//!
//! Tout est jetable : un petit dossier personnel factice (quelques Mo) fait
//! dans le test, son index, sa corbeille, des préférences dans un fichier
//! temporaire, Docker et Applis sur les faux systèmes des autres tests. Rien
//! de la vraie machine n'est lu ni écrit, aucune commande n'est lancée,
//! aucun fichier n'est ouvert (`session_graphique` faux).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::{Duration, Instant};

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::Regles;
use j_disk_doctor::regles::motif::Environnement;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

mod commun;

const MO: usize = 1024 * 1024;

fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

/// Un petit dossier personnel varié : gros fichiers, doublons, noms
/// difficiles, caches, projet git, corbeille non vide, lien, arborescence
/// profonde.
fn dossier_personnel(h: &Path) {
    let photo: Vec<u8> = (0..MO + 100_000).map(|i| (i % 251) as u8).collect();
    for copie in [
        "Images/plage.raw",
        "Téléchargements/plage.raw",
        "Sauvegardes/2019/plage (1).raw",
    ] {
        ecrire(&h.join(copie), &photo);
    }
    ecrire(&h.join("Vidéos/film.mkv"), &vec![3; 2 * MO]);
    ecrire(&h.join("Documents/facture été 2024 🧾.pdf"), &[1; 40_000]);
    ecrire(&h.join("Documents/retour\nà la ligne.txt"), b"x");
    ecrire(
        &h.join(format!("Documents/{}.txt", "nom-très-long-".repeat(14))),
        b"x",
    );
    ecrire(&h.join(".cache/vignettes/a.png"), &vec![5; 300_000]);
    ecrire(&h.join(".cache/pip/http/b"), &vec![6; MO + 1]);
    ecrire(
        &h.join("Projets/site/package.json"),
        b"{\"engines\": {\"node\": \">=18\"}}",
    );
    ecrire(
        &h.join("Projets/site/node_modules/paquet/index.js"),
        &vec![7; 1_200_000],
    );
    ecrire(
        &h.join("Projets/outil/Cargo.toml"),
        b"[package]\nname = \"outil\"\n",
    );
    ecrire(
        &h.join("Projets/outil/target/debug/outil"),
        &vec![8; 1_500_000],
    );
    let _ = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(h.join("Projets/outil"))
        .status();
    ecrire(
        &h.join(".local/share/Trash/files/vieux.iso"),
        &vec![9; MO + 2],
    );
    ecrire(
        &h.join(".local/share/Trash/info/vieux.iso.trashinfo"),
        b"[Trash Info]\nPath=/home/ana/vieux.iso\nDeletionDate=2026-01-02T03:04:05\n",
    );
    std::os::unix::fs::symlink(h.join("Vidéos"), h.join("raccourci-videos")).unwrap();
    let mut profond = h.join("profond");
    for _ in 0..30 {
        profond.push("niveau");
    }
    ecrire(&profond.join("fond.txt"), b"x");
}

/// L'application sur ce dossier, l'index chargé, Docker et Applis branchés
/// sur les faux systèmes, la recherche de doublons faite.
struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
    _bin: TempDir,
    _systeme: commun::systeme_factice::Systeme,
}

fn banc() -> Banc {
    // Nom visible : un dossier caché serait écarté par la recherche de doublons.
    let home = tempfile::Builder::new()
        .prefix("jdd-robustesse")
        .tempdir()
        .unwrap();
    let h = home.path().to_path_buf();
    dossier_personnel(&h);
    let rapport = scanner(&h, &Options::default(), &Progression::default()).unwrap();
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
        racine_scan: Some(h.clone()),
    });
    let env = Environnement {
        home: h.clone(),
        cache: h.join(".cache"),
        config: h.join(".config"),
        donnees: h.join(".local/share"),
        etat: h.join(".local/state"),
        systeme: j_disk_doctor::plateforme::ICI,
        outils: Default::default(),
    };
    app.regles = Regles::integrees(&env);
    app.contexte_corbeille = Some(Contexte {
        personnelle: h.join(".local/share/Trash"),
        regles: Regles::integrees(&env),
        montages: Vec::new(),
    });
    app.charger_preferences(donnees.path().join("preferences.toml"));
    app.session_graphique = false;
    // Docker : un faux `docker` qui répond l'inventaire des autres tests ;
    // Applis : le faux système (paquets, jeux, lanceurs).
    let systeme = commun::systeme_factice::construire();
    let sources = systeme.sources();
    let bin = TempDir::new().unwrap();
    fs::write(
        bin.path().join("reponse.json"),
        include_str!("donnees/docker-system-df.json"),
    )
    .unwrap();
    let docker = bin.path().join("docker");
    fs::write(
        &docker,
        format!(
            "#!/bin/sh\nif [ \"$1\" = system ]; then cat '{}'; fi\n",
            bin.path().join("reponse.json").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&docker, fs::Permissions::from_mode(0o755)).unwrap();
    let mut chemins = bin.path().as_os_str().to_os_string();
    chemins.push(":");
    chemins.push(&sources.path);
    app.environnement = Some(sources.env.clone());
    app.racine_systeme = sources.racine.clone();
    app.chemins_programmes = Some(chemins);
    app.charger_index();
    let mut banc = Banc {
        app,
        _home: home,
        _donnees: donnees,
        _bin: bin,
        _systeme: systeme,
    };
    touche(&mut banc.app, KeyCode::Char('7'));
    touche(&mut banc.app, KeyCode::Enter);
    attendre(&mut banc.app);
    banc
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Relève ce que les fils d'arrière-plan ont fini, comme la boucle de
/// l'interface ; sans commande lancée ni copie vers le terminal.
fn relever(app: &mut App) {
    app.doit_quitter = false;
    app.commande_a_lancer = None;
    app.lot_a_lancer = None;
    app.a_copier = None;
    app.verifier_scan();
    app.verifier_doublons();
    app.verifier_images();
    app.verifier_petits();
    app.dev.relever();
    app.docker.relever();
    app.applis.relever();
    app.relever_paquets();
}

/// Attend la fin des lectures en cours (doublons, Dev, Docker, Applis).
fn attendre(app: &mut App) {
    let debut = Instant::now();
    loop {
        relever(app);
        let occupe = app.doublons.recherche.is_some()
            || app.dev.analyse_en_cours()
            || app.docker.en_cours()
            || app.applis.en_cours();
        if !occupe || debut.elapsed() > Duration::from_secs(30) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn dessiner_a(app: &mut App, largeur: u16, hauteur: u16) {
    let mut terminal = Terminal::new(TestBackend::new(largeur, hauteur)).unwrap();
    terminal.draw(|frame| dessiner(frame, app)).unwrap();
}

/// Du minuscule (1×1) au très grand écran à petite police (700 colonnes).
const LARGEURS: [u16; 13] = [1, 2, 3, 5, 8, 12, 20, 40, 79, 80, 120, 200, 700];
const HAUTEURS: [u16; 8] = [1, 2, 3, 4, 6, 10, 24, 50];

/// Dessine l'écran actuel à toutes les tailles ; note chaque plantage.
fn balayer(app: &mut App, ecran: &str, plantages: &mut Vec<String>) {
    for largeur in LARGEURS {
        for hauteur in HAUTEURS {
            // `catch_unwind` : un plantage est noté, le balayage continue,
            // pour tous les voir d'un coup.
            if catch_unwind(AssertUnwindSafe(|| dessiner_a(app, largeur, hauteur))).is_err() {
                plantages.push(format!("{ecran} à {largeur}×{hauteur}"));
            }
        }
    }
}

#[test]
fn chaque_ecran_se_dessine_a_toutes_les_tailles() {
    let mut banc = banc();
    let app = &mut banc.app;
    let mut plantages = Vec::new();

    for (n, onglet) in [
        ('1', "Explorateur"),
        ('2', "Treemap"),
        ('3', "Gros fichiers"),
        ('4', "Caches"),
        ('5', "Dev"),
        ('6', "Docker"),
        ('7', "Doublons"),
        ('8', "Journal"),
        ('9', "Applis"),
        ('?', "Aide"),
    ] {
        touche(app, KeyCode::Char(n));
        attendre(app);
        balayer(app, onglet, &mut plantages);
        for _ in 0..3 {
            touche(app, KeyCode::Down);
        }
        balayer(app, &format!("{onglet}, 4e ligne"), &mut plantages);
        // Un élément au panier depuis chaque onglet qui le permet.
        touche(app, KeyCode::Char(' '));
    }
    touche(app, KeyCode::Char('8'));
    touche(app, KeyCode::Tab);
    balayer(app, "Évolution", &mut plantages);
    touche(app, KeyCode::Char('1'));
    for (k, fenetre) in [('g', "Répartition"), (',', "Réglages"), ('c', "Corbeille")] {
        touche(app, KeyCode::Char(k));
        balayer(app, fenetre, &mut plantages);
        touche(app, KeyCode::Esc);
    }
    touche(app, KeyCode::Char('p'));
    balayer(app, "Panier", &mut plantages);
    touche(app, KeyCode::Char('s'));
    balayer(app, "Simulation", &mut plantages);
    touche(app, KeyCode::Esc);
    touche(app, KeyCode::Enter);
    balayer(app, "Confirmation du panier", &mut plantages);
    touche(app, KeyCode::Esc);
    touche(app, KeyCode::Esc);
    touche(app, KeyCode::Char('7'));
    touche(app, KeyCode::Char('f'));
    balayer(app, "Petits fichiers", &mut plantages);

    assert!(
        app.panier.len() >= 2,
        "le panier doit être rempli pour que ses fenêtres soient dessinées pleines"
    );
    assert!(
        plantages.is_empty(),
        "plantages :\n{}",
        plantages.join("\n")
    );
}

/// Un générateur pseudo-aléatoire minimal (congruentiel linéaire) : la même
/// graine donne toujours la même suite, un échec se rejoue à l'identique.
struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

#[test]
fn des_touches_et_des_clics_au_hasard_ne_font_jamais_planter() {
    let mut touches = vec![
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::Enter,
        KeyCode::Esc,
        KeyCode::Tab,
        KeyCode::BackTab,
        KeyCode::Backspace,
        KeyCode::Delete,
    ];
    // Tout sauf `q` (quitter : sans effet ici, mais inutile à répéter).
    touches.extend(
        " 1234567890abcdefghijklmnoprstuvwxyzABCDEFGHIJKLMNOPRSTUVWXYZ,?/"
            .chars()
            .map(KeyCode::Char),
    );
    let tailles = [(80, 24), (20, 6), (120, 32), (40, 10), (200, 50)];

    for graine in [1, 2, 3] {
        let mut banc = banc();
        let app = &mut banc.app;
        let mut hasard = Hasard(graine);
        let mut derniers: Vec<String> = Vec::new();
        let (mut largeur, mut hauteur) = (80, 24);
        for pas in 0..1500 {
            if hasard.sous(150) == 0 {
                (largeur, hauteur) = tailles[hasard.sous(tailles.len())];
            }
            // L'événement est tiré d'avance : le plantage éventuel est
            // rattrapé avec la description de ce qui l'a provoqué.
            let souris = (hasard.sous(4) == 0).then(|| MouseEvent {
                kind: [
                    MouseEventKind::Down(MouseButton::Left),
                    MouseEventKind::ScrollDown,
                    MouseEventKind::ScrollUp,
                ][hasard.sous(3)],
                column: hasard.sous(usize::from(largeur)) as u16,
                row: hasard.sous(usize::from(hauteur)) as u16,
                modifiers: KeyModifiers::NONE,
            });
            let code = touches[hasard.sous(touches.len())];
            derniers.push(match souris {
                Some(s) => format!("{:?} en {},{}", s.kind, s.column, s.row),
                None => format!("{code:?}"),
            });
            let resultat = catch_unwind(AssertUnwindSafe(|| {
                match souris {
                    Some(s) => app.gerer_souris(s),
                    None => touche(app, code),
                }
                relever(app);
                dessiner_a(app, largeur, hauteur);
            }));
            let debut = derniers.len().saturating_sub(10);
            assert!(
                resultat.is_ok(),
                "graine {graine}, pas {pas}, {largeur}×{hauteur}, derniers événements : {}",
                derniers[debut..].join(" · ")
            );
        }
    }
}

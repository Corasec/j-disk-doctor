//! Les onglets Caches et Dev en anglais (E9-7), sur un faux dossier
//! personnel scanné : un cache, un projet Node jamais poussé, trois Node
//! posés par nvm.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::panier::admissibilite::{Refus, TravailGit};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::textes::{self, ColonneGit, Langue};
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;
use unicode_width::UnicodeWidthStr;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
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
            "-c",
            "commit.gpgsign=false",
        ])
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// L'application et les dossiers jetables qu'elle lit (gardés en vie).
struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
}

/// Le faux dossier personnel, scanné ; `None` si git manque.
fn banc() -> Option<Banc> {
    // Pas de point en tête du nom : un projet rangé dans un dossier caché
    // n'est pas listé.
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    ecrire(&h.join(".cache/pip/paquet.whl"), &"x".repeat(4096));
    let appli = h.join("appli");
    ecrire(&appli.join("package.json"), "{}");
    ecrire(&appli.join(".nvmrc"), "16");
    ecrire(
        &appli.join("node_modules/lodash/index.js"),
        &"x".repeat(5000),
    );
    ecrire(&appli.join(".gitignore"), "node_modules\n");
    if !git(&appli, &["init", "-b", "main"])
        || !git(&appli, &["add", "."])
        || !git(&appli, &["commit", "-m", "premier"])
    {
        return None;
    }
    for v in ["v14.21.3", "v16.20.2", "v18.20.5"] {
        ecrire(&h.join(format!(".nvm/versions/node/{v}/bin/node")), "elf");
    }
    ecrire(&h.join(".nvm/alias/default"), "18");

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
    app.environnement = Some(env);
    app.charger_index();
    Some(Banc {
        app,
        _home: home,
        _donnees: donnees,
    })
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Ouvre l'onglet Dev et attend la réponse de git.
fn ouvrir_dev(app: &mut App) {
    touche(app, KeyCode::Char('5'));
    let debut = Instant::now();
    while app.dev.analyse_en_cours() {
        assert!(debut.elapsed() < Duration::from_secs(20), "git trop long");
        std::thread::sleep(Duration::from_millis(5));
        app.dev.relever();
    }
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

#[test]
fn l_onglet_caches_et_sa_fiche_sont_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let Some(mut banc) = banc() else { return };

    // Agir
    touche(&mut banc.app, KeyCode::Char('4'));
    let ecran = rendu(&mut banc.app, 160, 40);
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    contient_tout(
        &ecran,
        &[
            "1 regenerable cache · ",
            " reclaimable",
            "Cache",
            "Size",
            "Risk",
            "Folders",
            "Card",
            "1 folder",
            "Space: add to the basket.",
        ],
    );
    sans_francais(&ecran, &["récupérables", "Dossiers", "Fiche", "Espace"]);
    assert_eq!(
        banc.app.message.as_deref(),
        Some("« Application caches » added to the basket.")
    );
}

#[test]
fn les_projets_et_leur_fiche_sont_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let Some(mut banc) = banc() else { return };

    // Agir
    ouvrir_dev(&mut banc.app);
    let ecran = rendu(&mut banc.app, 160, 40);

    // Vérifier : le projet n'a jamais été poussé.
    contient_tout(
        &ecran,
        &[
            "[Projects (1 · ",
            " regen.)]",
            "Installed tools (",
            "Unused (1 · ",
            "sort: regenerable",
            "Project",
            "Activity",
            "Regen.",
            "⚠ not pushed",
            "in total",
            "Last commit",
            "git repository",
            "branch « main »",
            "never pushed",
            "Required tools:",
            "v16.20.2 (nvm)",
            "Regenerable folders (",
            "Node dependencies",
            "only the folders",
        ],
    );
    sans_francais(
        &ecran,
        &["Projets", "Activité", "dépôt", "jamais poussée", "Espace"],
    );
}

#[test]
fn les_outils_installes_et_les_inutilises_sont_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let Some(mut banc) = banc() else { return };
    ouvrir_dev(&mut banc.app);

    // Agir : Outils installés, sur la version 16 ; puis Inutilisés.
    touche(&mut banc.app, KeyCode::BackTab);
    touche(&mut banc.app, KeyCode::Down);
    touche(&mut banc.app, KeyCode::Down);
    let outils = rendu(&mut banc.app, 160, 40);
    touche(&mut banc.app, KeyCode::Char(' '));
    let message = banc.app.message.clone();
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Tab);
    let inutilises = rendu(&mut banc.app, 160, 40);

    // Vérifier
    contient_tout(
        &outils,
        &[
            "[Installed tools (",
            "Node (nvm) · 3 versions",
            "Tool / version",
            "Modified",
            "Projects",
            "(default)",
            "none",
            "via nvm",
            "Uninstall cleanly:",
            "nvm uninstall v16.20.2",
            "Used by 1 project:",
            "16 in .nvmrc",
        ],
    );
    sans_francais(
        &outils,
        &["Outil", "Modifié", "aucun", "défaut", "Utilisée"],
    );
    assert!(
        message.is_some_and(|m| m.starts_with("Installed tools: read only.")),
        "Espace dans Outils"
    );
    contient_tout(
        &inutilises,
        &[
            "[Unused (1 · ",
            "Version",
            "Tool",
            "v14.21.3",
            "No project can use it.",
            "appli 16 (.nvmrc)",
            "Space: to the basket, then to the",
        ],
    );
}

#[test]
fn les_colonnes_tiennent_dans_leur_largeur_dans_les_deux_langues() {
    for langue in [Langue::Francais, Langue::Anglais] {
        let _langue = textes::pour_ce_test(langue);
        let t = textes::t();
        for colonne in [
            ColonneGit::Propre,
            ColonneGit::NonCommite,
            ColonneGit::NonPousse,
            ColonneGit::AVerifier,
        ] {
            assert!(
                t.colonne_git(colonne).width() < 15,
                "{langue:?} {colonne:?}"
            );
        }
        let [_, activite, _, regen] = t.colonnes_projets();
        assert!(activite.width() < 9 && regen.width() <= 10, "{langue:?}");
        let [_, taille, modifie, projets] = t.colonnes_outils();
        assert!(taille.width() <= 10 && modifie.width() < 9, "{langue:?}");
        assert!(projets.width() <= 8 && t.aucun_projet_court().width() <= 8);
        assert!(t.colonne_dossiers().width() <= 9, "{langue:?}");
    }
}

#[test]
fn le_travail_git_en_danger_se_dit_dans_les_deux_langues() {
    // Préparer
    let refus = Refus::DepotGit {
        depot: "/tmp/projet-a".into(),
        raison: TravailGit::NonCommite(2),
    };

    // Agir
    let francais = {
        let _f = textes::pour_ce_test(Langue::Francais);
        refus.explication()
    };
    let anglais = {
        let _a = textes::pour_ce_test(Langue::Anglais);
        refus.explication()
    };

    // Vérifier
    assert_eq!(
        francais,
        "dépôt git /tmp/projet-a : 2 fichiers modifiés ou non suivis, non commités"
    );
    assert_eq!(
        anglais,
        "git repository /tmp/projet-a: 2 modified or untracked files, not committed"
    );
}

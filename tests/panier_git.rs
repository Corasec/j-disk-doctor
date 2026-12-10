//! La règle git du panier (AUDIT D-1), la même dans tous les onglets :
//! - un élément ignoré par git, sans fichier suivi dedans, part quel que soit
//!   l'état de son dépôt, avec un avertissement si le dépôt a du travail non
//!   poussé ;
//! - sinon, le dépôt qui le contient doit être propre et poussé.
//!
//! Tout se passe sur des dépôts temporaires ; un « distant » est un dépôt nu
//! local. Sans git sur la machine, les tests ne vérifient rien.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::Regles;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::Ligne;
use j_disk_doctor::ui::{App, Config};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(contenu.as_bytes())
        .unwrap();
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

struct Banc {
    app: App,
    arbre: TempDir,
    _donnees: TempDir,
}

impl Banc {
    fn chemin(&self, relatif: &str) -> PathBuf {
        self.arbre.path().join(relatif)
    }

    /// Ouvre dans l'Explorateur le dossier `relatif` (chaque étape par
    /// Entrée), puis sélectionne `nom` dedans.
    fn aller(&mut self, relatif: &str, nom: &str) {
        for etape in relatif.split('/').filter(|e| !e.is_empty()) {
            self.selectionner(etape);
            touche(&mut self.app, KeyCode::Enter);
        }
        self.selectionner(nom);
    }

    fn selectionner(&mut self, nom: &str) {
        let i = self
            .app
            .explorateur
            .lignes
            .iter()
            .position(|l: &Ligne| l.nom() == nom)
            .unwrap_or_else(|| panic!("{nom} absent"));
        self.app.explorateur.selectionner(i);
    }

    /// Espace sur `nom` du dossier `relatif` ; renvoie le message affiché.
    fn au_panier(&mut self, relatif: &str, nom: &str) -> String {
        self.aller(relatif, nom);
        touche(&mut self.app, KeyCode::Char(' '));
        self.app.message.clone().unwrap_or_default()
    }

    fn dans_le_panier(&self, relatif: &str) -> bool {
        let chemin = self.chemin(relatif);
        self.app
            .panier
            .elements()
            .iter()
            .any(|e| e.chemin == chemin)
    }
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Scanne `arbre` et ouvre l'application dessus, sans règle.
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
    app.regles = Regles::default();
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

/// `projet-a` : un dépôt avec `src/main.rs`, `README.md` et `.gitignore`
/// (`target/`), commité ; `target/debug/app` ignoré. Poussé vers
/// `distant.git` si `pousse`. `None` si git manque.
fn projet(pousse: bool) -> Option<TempDir> {
    let tmp = TempDir::new().unwrap();
    let h = tmp.path();
    let depot = h.join("projet-a");
    ecrire(&depot.join("src/main.rs"), "fn main() {}");
    ecrire(&depot.join("README.md"), "# Projet A");
    ecrire(&depot.join(".gitignore"), "target/\n");
    ecrire(&depot.join("target/debug/app"), "binaire");
    let mut ok = git(&depot, &["init", "-b", "main"])
        && git(&depot, &["add", "."])
        && git(&depot, &["commit", "-m", "premier"]);
    if pousse {
        ok = ok
            && git(h, &["init", "--bare", "distant.git"])
            && git(
                &depot,
                &["remote", "add", "origin", h.join("distant.git").to_str()?],
            )
            && git(&depot, &["push", "-u", "origin", "main"]);
    }
    ok.then_some(tmp)
}

// --- Le dépôt qui contient l'élément ------------------------------------------------

#[test]
fn un_sous_dossier_d_un_depot_avec_des_modifications_non_commitees_est_refuse() {
    // Préparer : projet poussé, puis main.rs modifié sans commit.
    let Some(tmp) = projet(true) else { return };
    ecrire(
        &tmp.path().join("projet-a/src/main.rs"),
        "fn main() { todo!() }",
    );
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "src");

    // Vérifier
    assert!(!banc.dans_le_panier("projet-a/src"), "{message}");
    assert!(message.contains("non commité"), "{message}");
}

#[test]
fn dans_un_depot_propre_et_pousse_un_sous_dossier_suivi_part_sans_avertissement() {
    // Préparer
    let Some(tmp) = projet(true) else { return };
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "src");

    // Vérifier : le dépôt sera revérifié avant la corbeille.
    assert!(banc.dans_le_panier("projet-a/src"), "{message}");
    assert!(!message.contains('⚠'), "{message}");
    let element = &banc.app.panier.elements()[0];
    assert_eq!(element.depots, [banc.chemin("projet-a")]);
    assert_eq!(element.avertissement, None);
}

#[test]
fn un_fichier_ni_suivi_ni_ignore_dans_un_depot_pousse_est_refuse() {
    // Préparer : une capture jamais commitée, que git ne connaît pas (2 Mo :
    // l'Explorateur regroupe les fichiers plus petits).
    let Some(tmp) = projet(true) else { return };
    ecrire(
        &tmp.path().join("projet-a/capture.mkv"),
        &"x".repeat(2 << 20),
    );
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "capture.mkv");

    // Vérifier
    assert!(!banc.dans_le_panier("projet-a/capture.mkv"), "{message}");
    assert!(message.contains("non suivi"), "{message}");
}

// --- Ignoré par git -----------------------------------------------------------------

#[test]
fn un_dossier_ignore_d_un_projet_jamais_pousse_part_avec_un_avertissement() {
    // Préparer
    let Some(tmp) = projet(false) else { return };
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "target");

    // Vérifier
    assert!(banc.dans_le_panier("projet-a/target"), "{message}");
    assert!(
        message.contains("⚠ Ignoré par git dans projet-a"),
        "{message}"
    );
    assert!(message.contains("jamais poussée"), "{message}");
    assert!(message.contains("le code reste"), "{message}");
    let element = &banc.app.panier.elements()[0];
    assert_eq!(element.ignore_dans, Some(banc.chemin("projet-a")));
    assert!(element.depots.is_empty(), "{:?}", element.depots);
}

#[test]
fn ce_qui_est_dans_un_dossier_ignore_l_est_aussi() {
    // Préparer : modifications non commitées en plus.
    let Some(tmp) = projet(true) else { return };
    ecrire(
        &tmp.path().join("projet-a/src/main.rs"),
        "fn main() { todo!() }",
    );
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a/target", "debug");

    // Vérifier
    assert!(banc.dans_le_panier("projet-a/target/debug"), "{message}");
    assert!(message.contains("non commité"), "{message}");
}

#[test]
fn un_dossier_ignore_d_un_depot_propre_part_sans_avertissement() {
    // Préparer
    let Some(tmp) = projet(true) else { return };
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "target");

    // Vérifier
    assert!(banc.dans_le_panier("projet-a/target"), "{message}");
    assert!(!message.contains('⚠'), "{message}");
}

#[test]
fn le_code_d_un_projet_jamais_pousse_reste_refuse() {
    // Préparer
    let Some(tmp) = projet(false) else { return };
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "src");

    // Vérifier
    assert!(!banc.dans_le_panier("projet-a/src"), "{message}");
    assert!(message.contains("jamais poussée"), "{message}");
}

#[test]
fn un_dossier_ignore_qui_contient_un_fichier_suivi_suit_la_regle_ordinaire() {
    // Préparer : `vendor/` est ignoré, mais `lib.php` y a été commité de force.
    let Some(tmp) = projet(false) else { return };
    let depot = tmp.path().join("projet-a");
    ecrire(&depot.join(".gitignore"), "target/\nvendor/\n");
    ecrire(&depot.join("vendor/lib.php"), "<?php");
    if !(git(&depot, &["add", "-f", "vendor", ".gitignore"])
        && git(&depot, &["commit", "-m", "vendor"]))
    {
        return;
    }
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "vendor");

    // Vérifier
    assert!(!banc.dans_le_panier("projet-a/vendor"), "{message}");
    assert!(message.contains("jamais poussée"), "{message}");
}

#[test]
fn un_depot_illisible_par_git_bloque_tout_ce_qu_il_contient() {
    // Préparer : un `.git` qui pointe vers un dépôt disparu (worktree supprimé).
    let tmp = TempDir::new().unwrap();
    let depot = tmp.path().join("projet-a");
    ecrire(
        &depot.join(".git"),
        "gitdir: /nulle-part/worktrees/projet-a\n",
    );
    ecrire(&depot.join("target/app"), "binaire");
    if !git(tmp.path(), &["--version"]) {
        return;
    }
    let mut banc = banc_sur(tmp);

    // Agir
    let message = banc.au_panier("projet-a", "target");

    // Vérifier
    assert!(!banc.dans_le_panier("projet-a/target"), "{message}");
    assert!(message.contains("vérification impossible"), "{message}");
}

// --- Revérification avant la corbeille ----------------------------------------------

/// `s` dans le panier : le message de la simulation.
fn simuler(banc: &mut Banc) -> String {
    banc.app.simuler();
    banc.app.message.clone().unwrap_or_default()
}

#[test]
fn un_dossier_ignore_part_a_la_simulation() {
    // Préparer
    let Some(tmp) = projet(false) else { return };
    let mut banc = banc_sur(tmp);
    banc.au_panier("projet-a", "target");

    // Agir
    let message = simuler(&mut banc);

    // Vérifier
    assert!(message.contains("1 partirait, 0 resterait"), "{message}");
}

#[test]
fn un_dossier_ignore_puis_commite_dans_un_depot_non_pousse_reste_en_place() {
    // Préparer : au panier, puis un fichier de target/ commité de force.
    let Some(tmp) = projet(false) else { return };
    let mut banc = banc_sur(tmp);
    banc.au_panier("projet-a", "target");
    let depot = banc.chemin("projet-a");
    if !(git(&depot, &["add", "-f", "target/debug/app"])
        && git(&depot, &["commit", "-m", "binaire"]))
    {
        return;
    }

    // Agir
    let message = simuler(&mut banc);

    // Vérifier
    assert!(message.contains("0 partirait, 1 resterait"), "{message}");
}

#[test]
fn un_depot_salis_apres_l_ajout_bloque_son_sous_dossier() {
    // Préparer : src au panier dans un dépôt propre, puis une modification.
    let Some(tmp) = projet(true) else { return };
    let mut banc = banc_sur(tmp);
    banc.au_panier("projet-a", "src");
    ecrire(&banc.chemin("projet-a/README.md"), "# Projet A, en cours");

    // Agir
    let message = simuler(&mut banc);

    // Vérifier
    assert!(message.contains("0 partirait, 1 resterait"), "{message}");
}

// --- Fenêtre du panier --------------------------------------------------------------

#[test]
fn la_ligne_du_panier_garde_l_avertissement() {
    use j_disk_doctor::ui::dessiner;
    use ratatui::{Terminal, backend::TestBackend};

    // Préparer
    let Some(tmp) = projet(false) else { return };
    let mut banc = banc_sur(tmp);
    banc.au_panier("projet-a", "target");

    // Agir : le panier ouvert, à 80 colonnes.
    touche(&mut banc.app, KeyCode::Char('p'));
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| dessiner(frame, &mut banc.app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let texte: String = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                + "\n"
        })
        .collect();

    // Vérifier : « ⚠ » sur la ligne, la phrase sous la liste.
    let ligne = texte
        .lines()
        .find(|l| l.contains("target") && l.contains("corbeille"))
        .unwrap_or_else(|| panic!("ligne absente :\n{texte}"));
    assert!(ligne.contains('⚠'), "{ligne}");
    assert!(texte.contains("⚠ target : Ignoré par git"), "{texte}");
}

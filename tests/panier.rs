//! Tests du panier dans l'interface : ajout, retrait, refus, fenêtre.
//!
//! Tout se passe sur une arborescence temporaire. Le panier ne touche jamais
//! au disque : un test le vérifie.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::journal::{Journal, Resultat};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::Ligne;
use j_disk_doctor::ui::{Action, App, Cible, Config, Fenetre, Onglet, dessiner};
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

    fn corbeille(&self, relatif: &str) -> PathBuf {
        self._donnees.path().join("Trash").join(relatif)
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
    // Une fausse corbeille personnelle, jetable : la vraie n'est jamais touchée.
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
    assert_eq!(banc.app.fenetre, None);
}

/// L'écran dessiné à la taille voulue, avec les styles.
fn ecran(app: &mut App, largeur: u16, hauteur: u16) -> ratatui::buffer::Buffer {
    let mut terminal = Terminal::new(TestBackend::new(largeur, hauteur)).unwrap();
    terminal.draw(|frame| dessiner(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

fn lignes_de(buffer: &ratatui::buffer::Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect()
}

#[test]
fn autour_d_une_fenetre_une_colonne_vide_et_l_arriere_plan_attenue() {
    // AUDIT C-7 : plus de lettres de la fiche collées au bord de la fenêtre
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));

    let buffer = ecran(&mut banc.app, 120, 32);

    let lignes = lignes_de(&buffer);
    let titre = lignes.iter().position(|l| l.contains("┌ Panier")).unwrap();
    let ligne: Vec<char> = lignes[titre + 2].chars().collect();
    // Le coin gauche de la fenêtre, puis son coin droit
    let bord: Vec<char> = lignes[titre].chars().collect();
    let gauche = bord.iter().position(|&c| c == '┌').unwrap();
    let droite = gauche + bord[gauche..].iter().position(|&c| c == '┐').unwrap();
    assert_eq!(ligne[gauche - 1], ' ', "{}", lignes[titre + 2]);
    assert_eq!(ligne[droite + 1], ' ', "{}", lignes[titre + 2]);
    // L'en-tête de jdd, derrière la fenêtre, est atténué
    let derriere = &buffer[(1, 0)];
    assert!(
        derriere.modifier.contains(ratatui::style::Modifier::DIM),
        "{derriere:?}"
    );
}

#[test]
fn a_80_colonnes_l_avertissement_du_panier_garde_sa_marge_et_tient_en_entier() {
    // AUDIT C-6
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));

    let lignes = lignes_de(&ecran(&mut banc.app, 80, 24));

    let debut = lignes
        .iter()
        .position(|l| l.contains("⚠ La corbeille"))
        .unwrap_or_else(|| panic!("{}", lignes.join("\n")));
    assert!(
        lignes[debut].contains("│ ⚠ La corbeille"),
        "{}",
        lignes[debut]
    );
    let suite = &lignes[debut + 1];
    assert!(
        suite.contains("│ ") && !suite.contains("││"),
        "la suite garde la marge : {suite}"
    );
    let texte = lignes[debut..debut + 3].join(" ");
    assert!(texte.contains("après"), "{texte}");
}

#[test]
fn le_panier_vide_reste_une_petite_fenetre_qui_dit_comment_le_remplir() {
    // AUDIT C-10 : à 200×50, plus de grande fenêtre vide
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('p'));

    let lignes = lignes_de(&ecran(&mut banc.app, 200, 50));

    let haut = lignes.iter().position(|l| l.contains("┌ Panier")).unwrap();
    let bas = haut
        + lignes[haut..]
            .iter()
            .position(|l| l.contains('┘') && l.contains("└"))
            .unwrap();
    assert!(bas - haut < 14, "{}", lignes.join("\n"));
    let texte = lignes[haut..=bas].join(" ");
    let mots = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(mots.contains("Dans chaque onglet"), "{mots}");
    assert!(
        !mots.contains("même disque"),
        "pas d'avertissement : {mots}"
    );
}

#[test]
fn cliquer_sur_le_panier_du_titre_ouvre_la_fenetre() {
    let mut banc = banc_avec_deux_elements();
    rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Action(Action::OuvrirPanier));

    assert_eq!(banc.app.fenetre, Some(Fenetre::Panier));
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
    banc.app.fenetre = None;
    rendu(&mut banc.app);
    let docker = banc
        .app
        .zones
        .rect_de(Cible::Onglet(Onglet::Docker))
        .unwrap();
    banc.app.fenetre = Some(Fenetre::Panier);
    rendu(&mut banc.app);

    banc.app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: docker.x + 1,
        row: docker.y,
        modifiers: KeyModifiers::NONE,
    });
    touche(&mut banc.app, KeyCode::Char('3'));

    assert_eq!(banc.app.onglet_actif, Onglet::Explorer);
    assert_eq!(banc.app.fenetre, Some(Fenetre::Panier));
}

// --- Confirmation et exécution --------------------------------------------------------

/// Panier avec deux éléments, fenêtre ouverte, puis Entrée : la confirmation.
fn banc_en_confirmation() -> Banc {
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));
    touche(&mut banc.app, KeyCode::Enter);
    banc
}

#[test]
fn executer_demande_confirmation_sans_rien_toucher() {
    let mut banc = banc_en_confirmation();

    let texte = rendu(&mut banc.app);

    assert_eq!(
        banc.app.fenetre,
        Some(Fenetre::Confirmation {
            confirmer_choisi: false
        })
    );
    assert!(
        texte.contains("Mettre à la corbeille 2 éléments (7,0 Mo) ?"),
        "{texte}"
    );
    assert!(banc.chemin("Videos/film.mkv").exists());
}

#[test]
fn entree_dans_la_confirmation_annule_par_defaut() {
    // « Annuler » est choisi au départ : deux Entrée de suite ne suffisent pas.
    let mut banc = banc_en_confirmation();

    touche(&mut banc.app, KeyCode::Enter);

    assert_eq!(banc.app.fenetre, Some(Fenetre::Panier));
    assert!(banc.chemin("Videos/film.mkv").exists());
    assert_eq!(banc.app.panier.len(), 2);
}

#[test]
fn tab_puis_entree_met_le_panier_a_la_corbeille() {
    // Préparer
    let mut banc = banc_en_confirmation();

    // Agir
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    // Vérifier : partis de leur place, dans la fausse corbeille, panier vidé
    assert!(!banc.chemin("Videos").exists());
    assert!(!banc.chemin("Musique").exists());
    assert!(banc.corbeille("files/Videos/film.mkv").exists());
    assert!(banc.corbeille("info/Musique.trashinfo").exists());
    assert!(banc.app.panier.is_empty());
    let texte = rendu(&mut banc.app);
    assert!(
        texte.contains("2 mis à la corbeille (7,0 Mo) · 0 laissé en place"),
        "{texte}"
    );
}

#[test]
fn cliquer_sur_confirmer_execute_aussi() {
    let mut banc = banc_en_confirmation();
    rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Action(Action::Confirmer));

    assert!(!banc.chemin("Videos").exists());
}

#[test]
fn les_elements_partis_disparaissent_de_l_explorateur() {
    let mut banc = banc_en_confirmation();

    banc.app.confirmer();

    let noms: Vec<String> = banc.app.explorateur.lignes.iter().map(Ligne::nom).collect();
    assert!(!noms.contains(&"Videos".to_string()), "{noms:?}");
    assert!(noms.contains(&"Documents".to_string()));
}

#[test]
fn chaque_element_est_note_dans_le_journal() {
    let mut banc = banc_en_confirmation();

    banc.app.confirmer();

    let journal = Journal::ouvrir(banc._donnees.path()).unwrap();
    let entrees = journal.dernieres(10).unwrap();
    assert_eq!(entrees.len(), 2);
    assert!(
        entrees
            .iter()
            .all(|e| matches!(e.resultat, Resultat::Fait { .. }))
    );
}

#[test]
fn un_element_bloque_reste_dans_le_panier_avec_sa_raison() {
    // Préparer : Musique a disparu entre l'ajout et l'exécution
    let mut banc = banc_en_confirmation();
    fs::remove_dir_all(banc.chemin("Musique")).unwrap();

    // Agir
    banc.app.confirmer();

    // Vérifier : Videos est parti, Musique reste au panier, la raison est dite
    assert!(!banc.chemin("Videos").exists());
    assert_eq!(banc.app.panier.len(), 1);
    let texte = rendu(&mut banc.app);
    assert!(texte.contains("1 laissé en place"), "{texte}");
    assert!(texte.contains("il n'existe plus"), "{texte}");
}

#[test]
fn echap_ferme_le_compte_rendu() {
    let mut banc = banc_en_confirmation();
    banc.app.confirmer();

    touche(&mut banc.app, KeyCode::Esc);

    assert_eq!(banc.app.fenetre, None);
}

// --- Libérer l'espace maintenant (D-12) -------------------------------------------------

/// Exécution faite (deux éléments à la corbeille), compte rendu affiché.
fn banc_apres_execution() -> Banc {
    let mut banc = banc_en_confirmation();
    banc.app.confirmer();
    banc
}

#[test]
fn liberer_demande_une_confirmation_separee() {
    let mut banc = banc_apres_execution();

    touche(&mut banc.app, KeyCode::Char('l'));
    let texte = rendu(&mut banc.app);

    assert!(
        matches!(
            banc.app.fenetre,
            Some(Fenetre::ConfirmerLiberation {
                confirmer_choisi: false,
                ..
            })
        ),
        "{:?}",
        banc.app.fenetre
    );
    assert!(
        texte.contains("Supprimer définitivement 2 éléments"),
        "{texte}"
    );
    assert!(banc.corbeille("files/Videos").exists());
}

#[test]
fn entree_annule_la_liberation_et_revient_au_compte_rendu() {
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Char('l'));

    touche(&mut banc.app, KeyCode::Enter);

    assert!(matches!(banc.app.fenetre, Some(Fenetre::CompteRendu(_))));
    assert!(banc.corbeille("files/Videos/film.mkv").exists());
}

#[test]
fn liberer_supprime_seulement_ce_que_l_execution_a_mis_a_la_corbeille() {
    // Préparer : la corbeille contenait déjà autre chose
    let mut banc = banc_apres_execution();
    fs::write(banc.corbeille("files/ancien.txt"), "à garder").unwrap();
    fs::write(
        banc.corbeille("info/ancien.txt.trashinfo"),
        "[Trash Info]\n",
    )
    .unwrap();
    touche(&mut banc.app, KeyCode::Char('l'));

    // Agir
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    // Vérifier : nos deux éléments sont supprimés, l'ancien est resté
    assert!(!banc.corbeille("files/Videos").exists());
    assert!(!banc.corbeille("info/Videos.trashinfo").exists());
    assert!(!banc.corbeille("files/Musique").exists());
    assert!(banc.corbeille("files/ancien.txt").exists());
    assert!(banc.corbeille("info/ancien.txt.trashinfo").exists());
    let texte = rendu(&mut banc.app);
    assert!(texte.contains("Espace rendu au disque : 7,"), "{texte}");
}

#[test]
fn un_element_remplace_dans_la_corbeille_n_est_pas_supprime() {
    // Préparer : entre-temps, « Videos » a été remplacé dans la corbeille
    let mut banc = banc_apres_execution();
    fs::rename(banc.corbeille("files/Videos"), banc.corbeille("files/vrai")).unwrap();
    fs::create_dir(banc.corbeille("files/Videos")).unwrap();
    fs::write(banc.corbeille("files/Videos/autre.txt"), "autre").unwrap();
    touche(&mut banc.app, KeyCode::Char('l'));

    // Agir
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    // Vérifier
    assert!(banc.corbeille("files/Videos/autre.txt").exists());
    let texte = rendu(&mut banc.app);
    assert!(texte.contains("plus le même élément"), "{texte}");
}

#[test]
fn la_suppression_est_notee_dans_le_journal() {
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Char('l'));

    clic_apres_rendu(&mut banc, Cible::Action(Action::ConfirmerLiberation));

    let journal = Journal::ouvrir(banc._donnees.path()).unwrap();
    let suppressions = journal
        .dernieres(10)
        .unwrap()
        .into_iter()
        .filter(|e| e.action == "suppression")
        .count();
    assert_eq!(suppressions, 2);
}

fn clic_apres_rendu(banc: &mut Banc, cible: Cible) {
    rendu(&mut banc.app);
    clic(&mut banc.app, cible);
}

// --- Onglet Journal et vue corbeille (E4-7) ---------------------------------------------

#[test]
fn l_onglet_journal_liste_les_actions() {
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Esc);

    touche(&mut banc.app, KeyCode::Char('8'));
    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.journal.len(), 2);
    assert!(texte.contains("corbeille"), "{texte}");
    assert!(
        texte.contains("Videos") && texte.contains("fait"),
        "{texte}"
    );
    assert!(texte.contains("[Voir la corbeille]"));
    // L'action et l'élément sont séparés, même pour le mot le plus long.
    assert!(!texte.contains("corbeille~"), "{texte}");
    // La date complète, comme dans la vue corbeille.
    let annee = jiff::ZonedDateTime::now().strftime("/%Y ").to_string();
    assert!(texte.contains(&annee), "{texte}");
}

#[test]
fn a_80_colonnes_le_journal_montre_la_date_courte_et_l_element_entier() {
    // AUDIT A-8 : sur un petit écran, la date perd l'année en cours et
    // l'élément gagne la place
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Esc);
    touche(&mut banc.app, KeyCode::Char('8'));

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

    let courte = jiff::ZonedDateTime::now().strftime("%d/%m ").to_string();
    let annee = jiff::ZonedDateTime::now().strftime("/%Y ").to_string();
    let ligne = texte
        .lines()
        .find(|l| l.contains("Videos"))
        .unwrap_or_else(|| panic!("{texte}"));
    assert!(ligne.contains(&courte), "{ligne}");
    assert!(!ligne.contains(&annee), "{ligne}");
    assert!(ligne.contains("fait"), "{ligne}");
}

#[test]
fn c_ouvre_la_corbeille_depuis_tous_les_onglets() {
    // AUDIT D-4 : plus besoin de passer par le Journal.
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Esc);
    for onglet in Onglet::TOUS {
        // Posé directement : ouvrir Docker ou Applis interrogerait le système.
        banc.app.onglet_actif = onglet;

        touche(&mut banc.app, KeyCode::Char('c'));

        assert!(
            matches!(banc.app.fenetre, Some(Fenetre::Corbeille(_))),
            "{onglet:?} : {:?}",
            banc.app.fenetre
        );
        touche(&mut banc.app, KeyCode::Esc);
        assert!(banc.app.fenetre.is_none(), "{onglet:?}");
    }
}

#[test]
fn la_barre_du_bas_propose_la_corbeille_et_la_lache_en_premier() {
    let mut banc = banc();

    let large = lignes_de(&ecran(&mut banc.app, 200, 24));
    let etroit = lignes_de(&ecran(&mut banc.app, 80, 24));

    let bas = |lignes: &[String]| lignes.last().cloned().unwrap_or_default();
    assert!(bas(&large).contains("c corbeille"), "{}", bas(&large));
    // À 80 colonnes, l'Explorateur a trop de touches : la corbeille part la
    // première, l'aide et quitter restent.
    assert!(!bas(&etroit).contains("c corbeille"), "{}", bas(&etroit));
    assert!(bas(&etroit).contains("? aide"), "{}", bas(&etroit));
}

#[test]
fn un_clic_sur_corbeille_dans_la_barre_du_bas_l_ouvre() {
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Esc);
    ecran(&mut banc.app, 200, 24);

    clic(&mut banc.app, Cible::Action(Action::OuvrirCorbeille));

    assert!(matches!(banc.app.fenetre, Some(Fenetre::Corbeille(_))));
}

/// Exécution faite, compte rendu fermé, onglet Journal, vue corbeille ouverte.
fn banc_en_corbeille() -> Banc {
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Esc);
    touche(&mut banc.app, KeyCode::Char('8'));
    touche(&mut banc.app, KeyCode::Char('c'));
    banc
}

fn vue_corbeille(app: &App) -> &j_disk_doctor::ui::VueCorbeille {
    match &app.fenetre {
        Some(Fenetre::Corbeille(vue)) => vue,
        autre => panic!("vue corbeille attendue : {autre:?}"),
    }
}

#[test]
fn la_vue_corbeille_liste_le_contenu_avec_l_origine() {
    let mut banc = banc_en_corbeille();

    let texte = rendu(&mut banc.app);

    assert_eq!(vue_corbeille(&banc.app).entrees.len(), 2);
    assert!(texte.contains("2 éléments · 7,"), "{texte}");
    assert!(
        texte.contains("/Videos") && texte.contains("/Musique"),
        "{texte}"
    );
}

#[test]
fn dans_la_corbeille_la_taille_ne_touche_pas_le_bord() {
    // AUDIT C-11
    let mut banc = banc_en_corbeille();

    let lignes = lignes_de(&ecran(&mut banc.app, 100, 24));

    let ligne = lignes
        .iter()
        .find(|l| l.contains("/Videos"))
        .unwrap_or_else(|| panic!("{}", lignes.join("\n")));
    assert!(
        ligne.contains("Mo │"),
        "une colonne avant le bord : {ligne}"
    );
}

#[test]
fn r_restaure_l_element_choisi() {
    let mut banc = banc_en_corbeille();
    let choisi = vue_corbeille(&banc.app).entrees[0].origine.clone().unwrap();

    touche(&mut banc.app, KeyCode::Char('r'));

    assert!(choisi.exists(), "{}", choisi.display());
    assert_eq!(vue_corbeille(&banc.app).entrees.len(), 1);
    assert!(banc.app.journal.iter().any(|e| e.action == "restauration"));
    // AUDIT C-13 : la confirmation s'écrit dans la fenêtre, qui cache la
    // barre d'état
    let message = vue_corbeille(&banc.app).message.clone().unwrap_or_default();
    assert!(message.contains("restauré dans"), "{message}");
    let texte = rendu(&mut banc.app);
    let fenetre_ligne = texte
        .lines()
        .find(|l| l.contains("restauré dans"))
        .unwrap_or_else(|| panic!("{texte}"));
    assert!(
        fenetre_ligne.contains('│'),
        "dans la fenêtre : {fenetre_ligne}"
    );
}

#[test]
fn supprimer_un_element_demande_confirmation_puis_ne_supprime_que_lui() {
    let mut banc = banc_en_corbeille();
    let choisi = vue_corbeille(&banc.app).entrees[0].nom.clone();

    touche(&mut banc.app, KeyCode::Delete);
    touche(&mut banc.app, KeyCode::Enter); // « Annuler » est choisi : rien
    assert_eq!(vue_corbeille(&banc.app).entrees.len(), 2);
    touche(&mut banc.app, KeyCode::Delete);
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    let restants = &vue_corbeille(&banc.app).entrees;
    assert_eq!(restants.len(), 1);
    assert_ne!(restants[0].nom, choisi);
    assert!(!banc.corbeille("files").join(&choisi).exists());
}

#[test]
fn vider_la_corbeille_depuis_le_journal() {
    let mut banc = banc_apres_execution();
    touche(&mut banc.app, KeyCode::Esc);
    touche(&mut banc.app, KeyCode::Char('8'));
    rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Action(Action::ViderLaCorbeille));
    let texte = rendu(&mut banc.app);
    assert!(texte.contains("Vider la corbeille : 2 éléments"), "{texte}");
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    assert!(vue_corbeille(&banc.app).entrees.is_empty());
    assert!(
        fs::read_dir(banc.corbeille("files"))
            .unwrap()
            .next()
            .is_none()
    );
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("Espace rendu au disque")
    );
}

// --- Mode simulation (E4-8) -------------------------------------------------------

#[test]
fn s_simule_l_execution_sans_rien_toucher() {
    // Préparer : deux éléments, le panier ouvert ; Musique a disparu
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));
    fs::remove_dir_all(banc.chemin("Musique")).unwrap();

    // Agir
    touche(&mut banc.app, KeyCode::Char('s'));
    let texte = rendu(&mut banc.app);

    // Vérifier : ce qui partirait, ce qui resterait ; rien n'a bougé
    assert!(
        matches!(banc.app.fenetre, Some(Fenetre::Simulation(_))),
        "{:?}",
        banc.app.fenetre
    );
    assert!(
        texte.contains("Simulation · rien n'a été touché"),
        "{texte}"
    );
    assert!(texte.contains("1 partirait"), "{texte}");
    assert!(texte.contains("1 resterait en place"), "{texte}");
    assert!(texte.contains("il n'existe plus"), "{texte}");
    assert!(texte.contains("(serait créée)"), "{texte}");
    assert!(banc.chemin("Videos/film.mkv").exists());
    assert!(!banc.corbeille("files").exists(), "aucune corbeille créée");
    assert_eq!(banc.app.panier.len(), 2, "le panier ne change pas");
    let journal = Journal::ouvrir(banc._donnees.path()).unwrap();
    assert!(journal.dernieres(10).unwrap().is_empty(), "rien au journal");
}

#[test]
fn depuis_la_simulation_entree_mene_a_la_confirmation_et_echap_au_panier() {
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));
    touche(&mut banc.app, KeyCode::Char('s'));

    touche(&mut banc.app, KeyCode::Esc);
    assert_eq!(banc.app.fenetre, Some(Fenetre::Panier));

    touche(&mut banc.app, KeyCode::Char('s'));
    touche(&mut banc.app, KeyCode::Enter);
    assert_eq!(
        banc.app.fenetre,
        Some(Fenetre::Confirmation {
            confirmer_choisi: false
        }),
        "la confirmation habituelle, Annuler choisi"
    );
    assert!(banc.chemin("Videos/film.mkv").exists());
}

#[test]
fn le_bouton_simuler_du_panier_ouvre_la_simulation() {
    let mut banc = banc_avec_deux_elements();
    touche(&mut banc.app, KeyCode::Char('p'));
    let texte = rendu(&mut banc.app);

    clic(&mut banc.app, Cible::Action(Action::Simuler));

    assert!(texte.contains("[Simuler]"), "{texte}");
    assert!(matches!(banc.app.fenetre, Some(Fenetre::Simulation(_))));
}

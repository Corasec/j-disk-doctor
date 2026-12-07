//! Tests de l'Explorateur : navigation dans un index, clavier, souris, affichage.
//!
//! Chaque test fabrique une petite arborescence dans un dossier temporaire, la
//! scanne et enregistre l'index dans un autre dossier temporaire.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, Rapport, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::{Ligne, Tri};
use j_disk_doctor::ui::{App, Cible, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    let mut f = File::create(chemin).unwrap();
    f.write_all(&vec![0xAB_u8; taille as usize]).unwrap();
}

/// L'arborescence de test :
///
/// ```text
/// Videos/     film.mkv (3 Mo), bande-annonce.mp4 (2 Mo)
/// Documents/  note.txt, projets/code.rs (petits fichiers)
/// Musique/    titre.flac (1,5 Mo)
/// ```
fn arbre() -> TempDir {
    let tmp = TempDir::new().unwrap();
    fichier(&tmp.path().join("Videos/film.mkv"), 3 * MO);
    fichier(&tmp.path().join("Videos/bande-annonce.mp4"), 2 * MO);
    fichier(&tmp.path().join("Documents/note.txt"), 500);
    fichier(&tmp.path().join("Documents/projets/code.rs"), 2_000);
    fichier(&tmp.path().join("Musique/titre.flac"), 3 * MO / 2);
    tmp
}

fn scanner_arbre(racine: &Path) -> Rapport {
    scanner(racine, &Options::default(), &Progression::default()).unwrap()
}

/// Un index enregistré, et l'application qui l'ouvre. Les dossiers
/// temporaires sont rendus pour rester en vie pendant le test.
struct Banc {
    app: App,
    _arbres: Vec<TempDir>,
    _donnees: TempDir,
}

fn banc_avec(arbres: Vec<TempDir>) -> Banc {
    let rapports: Vec<Rapport> = arbres.iter().map(|a| scanner_arbre(a.path())).collect();
    let donnees = TempDir::new().unwrap();
    let scan = Scan {
        rapports: &rapports,
        selection: None,
        duree: Duration::from_millis(10),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&donnees.path().join("index.sqlite"), &scan, None).unwrap();

    let app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: None,
    });
    Banc {
        app,
        _arbres: arbres,
        _donnees: donnees,
    }
}

/// Un dossier contenant `n` sous-dossiers.
fn longue_liste(n: usize) -> TempDir {
    let tmp = TempDir::new().unwrap();
    for i in 0..n {
        fichier(&tmp.path().join(format!("d{i:02}/f")), 10);
    }
    tmp
}

fn banc() -> Banc {
    banc_avec(vec![arbre()])
}

fn noms(app: &App) -> Vec<String> {
    app.explorateur.lignes.iter().map(Ligne::nom).collect()
}

/// Sélectionne la ligne qui porte ce nom.
fn selectionner(app: &mut App, nom: &str) {
    let i = noms(app).iter().position(|n| n == nom).expect(nom);
    app.explorateur.selectionner(i);
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn souris(app: &mut App, kind: MouseEventKind, rect: Rect) {
    app.gerer_souris(MouseEvent {
        kind,
        column: rect.x + rect.width / 2,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
}

fn clic(app: &mut App, cible: Cible) {
    let rect = app.zones.rect_de(cible).expect("cible à l'écran");
    souris(app, MouseEventKind::Down(MouseButton::Left), rect);
}

fn rendu(app: &mut App) -> String {
    rendu_en(app, 24)
}

/// La partie tableau d'une ligne d'écran (sans la fiche, à droite).
fn tableau(ligne: &str) -> String {
    ligne.chars().take(60).collect()
}

/// La ligne du tableau qui contient ce texte.
fn ligne_du_tableau(texte: &str, contenu: &str) -> String {
    texte
        .lines()
        .map(tableau)
        .find(|l| l.contains(contenu))
        .unwrap_or_else(|| panic!("{contenu} absent du tableau :\n{texte}"))
}

fn rendu_en(app: &mut App, hauteur: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, hauteur)).unwrap();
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

// --- Navigation ----------------------------------------------------------------

#[test]
fn une_seule_partition_est_ouverte_directement() {
    let banc = banc();
    let ex = &banc.app.explorateur;

    assert_eq!(ex.profondeur(), 1);
    assert_eq!(ex.fil().len(), 2, "Partitions › <dossier scanné>");
    assert_eq!(ex.fil()[0], "Partitions");
    assert_eq!(noms(&banc.app)[..3], ["Videos", "Musique", "Documents"]);
}

#[test]
fn plusieurs_partitions_sont_listees_d_abord() {
    let banc = banc_avec(vec![arbre(), arbre()]);
    let ex = &banc.app.explorateur;

    assert_eq!(ex.profondeur(), 0);
    assert_eq!(ex.lignes.len(), 2);
    assert!(
        ex.lignes
            .iter()
            .all(|l| matches!(l, Ligne::Partition { .. }))
    );
}

#[test]
fn un_dossier_montre_ses_gros_fichiers_un_par_un() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");

    banc.app.explorateur.ouvrir_selection();

    assert_eq!(noms(&banc.app), ["film.mkv", "bande-annonce.mp4"]);
}

#[test]
fn les_petits_fichiers_sont_resumes_en_une_ligne_a_la_fin() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Documents");

    banc.app.explorateur.ouvrir_selection();

    assert_eq!(noms(&banc.app), ["projets", "(1 petit fichier)"]);
}

#[test]
fn remonter_reselectionne_le_dossier_d_ou_l_on_vient() {
    // Préparer : entrer dans Documents
    let mut banc = banc();
    selectionner(&mut banc.app, "Documents");
    banc.app.explorateur.ouvrir_selection();

    // Agir
    banc.app.explorateur.remonter();

    // Vérifier
    let ex = &banc.app.explorateur;
    assert_eq!(ex.profondeur(), 1);
    assert_eq!(ex.ligne_selectionnee().unwrap().nom(), "Documents");
}

#[test]
fn le_fil_d_ariane_permet_de_remonter_de_plusieurs_niveaux() {
    // Préparer : Documents › projets
    let mut banc = banc();
    selectionner(&mut banc.app, "Documents");
    banc.app.explorateur.ouvrir_selection();
    selectionner(&mut banc.app, "projets");
    banc.app.explorateur.ouvrir_selection();
    assert_eq!(banc.app.explorateur.fil().last().unwrap(), "projets");

    // Agir : retour au dossier scanné (2e élément du fil)
    banc.app.explorateur.aller_a(1);

    // Vérifier
    let ex = &banc.app.explorateur;
    assert_eq!(ex.profondeur(), 1);
    assert_eq!(ex.ligne_selectionnee().unwrap().nom(), "Documents");
}

#[test]
fn ouvrir_un_fichier_ne_fait_rien() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    banc.app.explorateur.ouvrir_selection();

    banc.app.explorateur.ouvrir_selection();

    assert_eq!(banc.app.explorateur.profondeur(), 2);
}

#[test]
fn le_chemin_de_la_selection_est_le_vrai_chemin_sur_le_disque() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Videos");
    banc.app.explorateur.ouvrir_selection();

    let chemin = banc.app.explorateur.chemin_selection().unwrap();

    assert_eq!(chemin, banc._arbres[0].path().join("Videos/film.mkv"));
    assert!(chemin.exists());
}

#[test]
fn changer_le_tri_garde_la_meme_ligne_selectionnee() {
    let mut banc = banc();
    selectionner(&mut banc.app, "Musique");

    banc.app.explorateur.trier_par(Tri::Nom);

    assert_eq!(noms(&banc.app)[..3], ["Documents", "Musique", "Videos"]);
    assert_eq!(
        banc.app.explorateur.ligne_selectionnee().unwrap().nom(),
        "Musique"
    );
}

// --- Clavier -------------------------------------------------------------------

#[test]
fn fleches_entree_et_retour_arriere() {
    let mut banc = banc();
    let app = &mut banc.app;

    touche(app, KeyCode::Down); // Musique
    touche(app, KeyCode::Enter);
    assert_eq!(app.explorateur.fil().last().unwrap(), "Musique");
    assert_eq!(noms(app), ["titre.flac"]);

    touche(app, KeyCode::Backspace);
    assert_eq!(
        app.explorateur.ligne_selectionnee().unwrap().nom(),
        "Musique"
    );
}

#[test]
fn s_change_le_tri_et_d_le_mode() {
    let mut banc = banc();
    let app = &mut banc.app;

    touche(app, KeyCode::Char('s'));
    touche(app, KeyCode::Char('d'));

    assert_eq!(app.explorateur.tri, Tri::Nom);
    assert!(app.explorateur.detaille);
}

#[test]
fn les_chiffres_changent_toujours_d_onglet_depuis_l_explorateur() {
    let mut banc = banc();

    touche(&mut banc.app, KeyCode::Char('3'));

    assert_eq!(banc.app.onglet_actif.titre(), "Gros fichiers");
}

// --- Souris --------------------------------------------------------------------

#[test]
fn un_clic_selectionne_sans_ouvrir() {
    let mut banc = banc();
    let app = &mut banc.app;
    rendu(app);

    clic(app, Cible::Ligne(2));

    assert_eq!(app.explorateur.selection, 2);
    assert_eq!(
        app.explorateur.profondeur(),
        1,
        "un simple clic n'ouvre pas"
    );
}

#[test]
fn un_double_clic_ouvre_le_dossier() {
    let mut banc = banc();
    let app = &mut banc.app;
    rendu(app);
    let videos = noms(app).iter().position(|n| n == "Videos").unwrap();

    clic(app, Cible::Ligne(videos));
    clic(app, Cible::Ligne(videos));

    assert_eq!(app.explorateur.fil().last().unwrap(), "Videos");
}

#[test]
fn deux_clics_sur_des_lignes_differentes_ne_font_pas_un_double_clic() {
    let mut banc = banc();
    let app = &mut banc.app;
    rendu(app);

    clic(app, Cible::Ligne(0));
    clic(app, Cible::Ligne(1));

    assert_eq!(app.explorateur.profondeur(), 1);
    assert_eq!(app.explorateur.selection, 1);
}

#[test]
fn le_clic_droit_remonte() {
    let mut banc = banc();
    let app = &mut banc.app;
    touche(app, KeyCode::Enter);
    rendu(app);
    let rect = app.zones.rect_de(Cible::Ligne(0)).unwrap();

    souris(app, MouseEventKind::Down(MouseButton::Right), rect);

    assert_eq!(app.explorateur.profondeur(), 1);
}

#[test]
fn cliquer_sur_le_fil_d_ariane_remonte() {
    let mut banc = banc();
    let app = &mut banc.app;
    touche(app, KeyCode::Enter); // Videos
    rendu(app);

    clic(app, Cible::Fil(1));

    assert_eq!(app.explorateur.profondeur(), 1);
}

#[test]
fn cliquer_sur_un_en_tete_trie_par_cette_colonne() {
    let mut banc = banc();
    let app = &mut banc.app;
    rendu(app);

    clic(app, Cible::Colonne(Tri::Nom));

    assert_eq!(app.explorateur.tri, Tri::Nom);
}

#[test]
fn la_molette_deplace_la_selection_de_trois_lignes() {
    let mut banc = banc_avec(vec![longue_liste(10)]);
    let app = &mut banc.app;
    rendu(app);
    let rect = app.zones.rect_de(Cible::Ligne(0)).unwrap();

    souris(app, MouseEventKind::ScrollDown, rect);
    assert_eq!(app.explorateur.selection, 3);

    souris(app, MouseEventKind::ScrollUp, rect);
    assert_eq!(app.explorateur.selection, 0);
}

// --- Affichage -----------------------------------------------------------------

#[test]
fn l_ecran_montre_le_fil_les_dossiers_leur_taille_et_la_fiche() {
    let mut banc = banc();

    let texte = rendu(&mut banc.app);

    assert!(texte.contains("Partitions ›"), "{texte}");
    assert!(texte.contains("▸ Videos"));
    assert!(texte.contains("5,0 Mo"), "taille de Videos");
    assert!(texte.contains("Fiche"));
    assert!(texte.contains("[Détails]"));
    assert!(
        texte.contains("Entrée ouvrir"),
        "barre du bas de l'Explorateur"
    );
}

#[test]
fn le_mode_detaille_ajoute_les_colonnes_et_le_chemin() {
    let mut banc = banc();
    banc.app.explorateur.basculer_details();

    let texte = rendu(&mut banc.app);

    assert!(texte.contains("Fich."), "{texte}");
    assert!(texte.contains("Récent"));
    assert!(texte.contains("Chemin"));
    assert!(texte.contains("[Épuré]"));
}

#[test]
fn un_nom_de_fichier_piege_ne_s_affiche_pas_tel_quel() {
    // Un nom contenant une séquence d'échappement du terminal (effacer l'écran)
    // et un octet invalide en UTF-8.
    let tmp = TempDir::new().unwrap();
    fichier(
        &tmp.path().join(OsStr::from_bytes(b"piege\x1b[2J\xFF.bin")),
        2 * MO,
    );
    let mut banc = banc_avec(vec![tmp]);

    let texte = rendu(&mut banc.app);

    assert!(!texte.contains('\x1b'), "séquence d'échappement affichée");
    assert!(texte.contains("piege"), "{texte}");
}

#[test]
fn une_longue_liste_defile_pour_garder_la_selection_visible() {
    let mut banc = banc_avec(vec![longue_liste(60)]);
    let app = &mut banc.app;
    rendu(app);

    touche(app, KeyCode::End);
    let texte = rendu(app);

    assert!(app.explorateur.defilement > 0);
    assert!(texte.contains("/ 60"), "indicateur de position : {texte}");
}

// --- Règles : colonne Risque et fiche --------------------------------------------

use j_disk_doctor::regles::{Environnement, Regles, analyser};

/// Des règles qui visent l'arborescence de test : Videos régénérable,
/// Documents/projets protégé.
fn avec_regles(banc: &mut Banc) {
    let racine = banc._arbres[0].path().display().to_string();
    let texte = format!(
        r#"
[[regle]]
id = "videos-test"
nom = "Vidéos de test"
famille = "Test"
chemins = ["{racine}/Videos"]
risque = "regenerable"
c_est_quoi = "Des vidéos jetables."
on_perd = "Rien, elles se régénèrent."
recuperer = "Relancer le test."

[[regle]]
id = "projets-test"
nom = "Projets de test"
famille = "Test"
chemins = ["{racine}/Documents/projets"]
risque = "protege"
c_est_quoi = "Du code précieux."
"#
    );
    let env = Environnement::depuis(Path::new("/home/test"), |_| None);
    let mut regles = Regles::default();
    regles.ajouter(analyser(&texte, "test.toml", &env).unwrap());
    banc.app.regles = regles;
}

#[test]
fn la_colonne_risque_affiche_la_regle_du_dossier() {
    let mut banc = banc();
    avec_regles(&mut banc);

    let texte = rendu(&mut banc.app);

    let ligne_videos = ligne_du_tableau(&texte, "▸ Videos");
    assert!(ligne_videos.contains("● régén."), "{ligne_videos}");
    let ligne_musique = ligne_du_tableau(&texte, "▸ Musique");
    assert!(!ligne_musique.contains("régén."), "{ligne_musique}");
}

#[test]
fn le_contenu_d_un_dossier_herite_de_sa_regle() {
    let mut banc = banc();
    avec_regles(&mut banc);
    selectionner(&mut banc.app, "Videos");
    banc.app.explorateur.ouvrir_selection();

    let texte = rendu(&mut banc.app);

    let ligne = ligne_du_tableau(&texte, "  film.mkv");
    assert!(ligne.contains("● régén."), "{ligne}");
    assert!(texte.contains("fait partie de"), "fiche : {texte}");
}

#[test]
fn la_fiche_epuree_donne_la_regle_en_une_phrase() {
    let mut banc = banc();
    avec_regles(&mut banc);
    selectionner(&mut banc.app, "Videos");

    let texte = rendu(&mut banc.app);

    assert!(texte.contains("Vidéos de test"), "{texte}");
    assert!(texte.contains("Rien, elles se"));
    assert!(
        !texte.contains("C'est quoi"),
        "le détail est réservé au mode détaillé"
    );
}

#[test]
fn la_fiche_detaillee_explique_quoi_ce_qu_on_perd_et_comment_recuperer() {
    let mut banc = banc();
    avec_regles(&mut banc);
    selectionner(&mut banc.app, "Videos");
    banc.app.explorateur.basculer_details();

    let texte = rendu_en(&mut banc.app, 50);

    assert!(texte.contains("C'est quoi"), "{texte}");
    assert!(texte.contains("On perd"));
    assert!(texte.contains("Récupérer"));
    assert!(texte.contains("Méthode"));
}

#[test]
fn un_dossier_qui_contient_un_protege_est_signale_dans_la_fiche() {
    let mut banc = banc();
    avec_regles(&mut banc);
    selectionner(&mut banc.app, "Documents");

    let texte = rendu(&mut banc.app);

    assert!(texte.contains("Contient un élément"), "{texte}");
    assert!(texte.contains("Projets de test"));
}

//! Tests de l'onglet Treemap (E2-2, maquette 3).

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::risque::Risque;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::explorateur::Tri;
use j_disk_doctor::ui::theme::Theme;
use j_disk_doctor::ui::treemap::Coloration;
use j_disk_doctor::ui::{Action, App, Cible, Config, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::style::Color;
use tempfile::TempDir;

const MO: usize = 1024 * 1024;

fn fichier(chemin: &Path, taille: usize) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    File::create(chemin)
        .unwrap()
        .write_all(&vec![7; taille])
        .unwrap();
}

struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
}

/// Un dossier scanné : `Videos` (6 Mo), `Downloads` (3 Mo), `.cache`
/// (2 Mo, régénérable) et 30 petits dossiers de 1 Mo, ouvert dans
/// l'Explorateur puis montré dans l'onglet Treemap.
fn banc() -> Banc {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fichier(&h.join("Videos/film.mkv"), 6 * MO);
    fichier(&h.join("Downloads/ubuntu.iso"), 3 * MO);
    fichier(&h.join(".cache/pip/roue.whl"), 2 * MO);
    for n in 0..30 {
        fichier(&h.join(format!("projets-{n:02}/a.bin")), MO);
    }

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
    let texte = r#"
[[regle]]
id = "cache-test"
nom = "Caches des applications"
famille = "Bureau"
chemins = ["~/.cache"]
risque = "regenerable"
c_est_quoi = "Fichiers temporaires."
"#;
    let mut regles = Regles::default();
    regles.ajouter(analyser(texte, "test.toml", &Environnement::depuis(h, |_| None)).unwrap());
    app.regles = regles;
    // Une seule racine scannée : l'Explorateur l'ouvre de lui-même.
    touche(&mut app, KeyCode::Char('2'));
    Banc {
        app,
        _home: home,
        _donnees: donnees,
    }
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(110, 30)).unwrap();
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

fn souris(app: &mut App, cible: Cible, bouton: MouseButton) {
    let rect = app.zones.rect_de(cible).expect("cible à l'écran");
    app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(bouton),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
}

fn rang(app: &App, nom: &str) -> usize {
    app.explorateur
        .lignes
        .iter()
        .position(|l| l.nom() == nom)
        .unwrap_or_else(|| panic!("{nom} absent"))
}

#[test]
fn chaque_dossier_est_un_bloc_et_le_plus_gros_est_en_haut_a_gauche() {
    let mut banc = banc();

    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.onglet_actif, Onglet::Treemap);
    for nom in ["Videos/", "Downloads/", ".cache/"] {
        assert!(texte.contains(nom), "{nom} absent :\n{texte}");
    }
    let videos = banc
        .app
        .zones
        .rect_de(Cible::Bloc(rang(&banc.app, "Videos")))
        .unwrap();
    let downloads = banc
        .app
        .zones
        .rect_de(Cible::Bloc(rang(&banc.app, "Downloads")))
        .unwrap();
    assert!(videos.x <= downloads.x && videos.y <= downloads.y);
    assert!(
        u32::from(videos.width) * u32::from(videos.height)
            > u32::from(downloads.width) * u32::from(downloads.height)
    );
}

#[test]
fn les_blocs_trop_petits_sont_regroupes_en_autres() {
    let mut banc = banc();

    // Un terminal étroit : les petits dossiers n'ont plus la place d'être lus.
    let mut terminal = Terminal::new(TestBackend::new(50, 14)).unwrap();
    terminal
        .draw(|frame| dessiner(frame, &mut banc.app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let texte: String = buffer.content().iter().map(|c| c.symbol()).collect();

    assert!(texte.contains("autres"), "{texte}");
}

#[test]
fn un_clic_sur_un_bloc_entre_dans_le_dossier_comme_dans_l_explorateur() {
    let mut banc = banc();
    rendu(&mut banc.app);
    let profondeur = banc.app.explorateur.profondeur();

    let videos = Cible::Bloc(rang(&banc.app, "Videos"));

    souris(&mut banc.app, videos, MouseButton::Left);

    assert_eq!(banc.app.explorateur.profondeur(), profondeur + 1);
    assert_eq!(banc.app.explorateur.fil().last().unwrap(), "Videos");
    // Le même dossier est ouvert dans l'Explorateur.
    touche(&mut banc.app, KeyCode::Char('1'));
    assert!(rendu(&mut banc.app).contains("film.mkv"));
}

#[test]
fn un_clic_droit_remonte() {
    let mut banc = banc();
    rendu(&mut banc.app);
    let videos = Cible::Bloc(rang(&banc.app, "Videos"));
    souris(&mut banc.app, videos, MouseButton::Left);
    rendu(&mut banc.app);
    let profondeur = banc.app.explorateur.profondeur();
    let bloc = (0..banc.app.explorateur.lignes.len())
        .map(Cible::Bloc)
        .find(|c| banc.app.zones.rect_de(*c).is_some())
        .unwrap();

    souris(&mut banc.app, bloc, MouseButton::Right);

    assert_eq!(banc.app.explorateur.profondeur(), profondeur - 1);
}

#[test]
fn les_fleches_vont_du_plus_gros_au_plus_petit_quel_que_soit_le_tri() {
    let mut banc = banc();
    // Explorateur trié par nom : la treemap garde l'ordre des tailles.
    banc.app.explorateur.trier_par(Tri::Nom);
    banc.app.explorateur.selectionner(rang(&banc.app, "Videos"));

    touche(&mut banc.app, KeyCode::Right);
    assert_eq!(banc.app.explorateur.selection, rang(&banc.app, "Downloads"));
    touche(&mut banc.app, KeyCode::Down);
    assert_eq!(banc.app.explorateur.selection, rang(&banc.app, ".cache"));
    touche(&mut banc.app, KeyCode::Up);
    assert_eq!(banc.app.explorateur.selection, rang(&banc.app, "Downloads"));
}

#[test]
fn la_ligne_du_bas_decrit_l_element_choisi_avec_son_risque() {
    let mut banc = banc();
    banc.app.explorateur.selectionner(rang(&banc.app, ".cache"));

    let texte = rendu(&mut banc.app);

    assert!(texte.contains(".cache · 2,0 Mo"), "{texte}");
    assert!(
        texte.contains("● régén. · Caches des applications"),
        "{texte}"
    );
}

#[test]
fn m_et_le_bouton_changent_la_couleur() {
    let mut banc = banc();
    rendu(&mut banc.app);

    touche(&mut banc.app, KeyCode::Char('m'));
    let texte = rendu(&mut banc.app);
    assert_eq!(banc.app.couleur_treemap, Coloration::Contenu);
    assert!(texte.contains("Couleur : [par contenu]"), "{texte}");

    touche(&mut banc.app, KeyCode::Char('m'));
    let texte = rendu(&mut banc.app);
    assert_eq!(banc.app.couleur_treemap, Coloration::Age);
    assert!(texte.contains("Couleur : [par ancienneté]"), "{texte}");

    souris(
        &mut banc.app,
        Cible::Action(Action::CouleurTreemap),
        MouseButton::Left,
    );
    assert_eq!(banc.app.couleur_treemap, Coloration::Risque);
}

#[test]
fn le_mode_detaille_ajoute_les_pourcentages() {
    let mut banc = banc();
    let epure = rendu(&mut banc.app);

    touche(&mut banc.app, KeyCode::Char('d'));
    let detaille = rendu(&mut banc.app);

    // Videos (choisi) : 6 Mo sur 41 Mo, soit 15 %. En épuré, seule la ligne
    // du bas le dit ; en détaillé, le bloc aussi.
    assert_eq!(epure.matches("15 %").count(), 1, "{epure}");
    assert_eq!(detaille.matches("15 %").count(), 2, "{detaille}");
}

#[test]
fn espace_met_le_bloc_choisi_au_panier() {
    let mut banc = banc();
    banc.app
        .explorateur
        .selectionner(rang(&banc.app, "Downloads"));

    touche(&mut banc.app, KeyCode::Char(' '));

    assert!(banc.app.panier.elements()[0].chemin.ends_with("Downloads"));
}

// --- Bande en bas de l'Explorateur -------------------------------------------------------

#[test]
fn l_explorateur_montre_la_bande_et_un_clic_sur_un_bloc_ouvre_le_dossier() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('1'));
    rendu(&mut banc.app);
    let videos = Cible::Bloc(rang(&banc.app, "Videos"));
    let bloc = banc.app.zones.rect_de(videos).expect("bloc dans la bande");
    let profondeur = banc.app.explorateur.profondeur();

    souris(&mut banc.app, videos, MouseButton::Left);

    assert_eq!(bloc.height, 2, "une bande de deux lignes");
    assert_eq!(banc.app.explorateur.profondeur(), profondeur + 1);
}

#[test]
fn t_masque_la_bande_et_rend_ses_lignes_au_tableau() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('1'));
    rendu(&mut banc.app);
    let hauteur_avec = banc.app.explorateur.hauteur;

    touche(&mut banc.app, KeyCode::Char('t'));
    rendu(&mut banc.app);

    assert!(!banc.app.bande_treemap);
    assert_eq!(banc.app.explorateur.hauteur, hauteur_avec + 2);
    let videos = Cible::Bloc(rang(&banc.app, "Videos"));
    assert!(banc.app.zones.rect_de(videos).is_none());
}

#[test]
fn sur_un_petit_ecran_la_bande_laisse_la_place_au_tableau() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('1'));

    let mut terminal = Terminal::new(TestBackend::new(100, 14)).unwrap();
    terminal
        .draw(|frame| dessiner(frame, &mut banc.app))
        .unwrap();

    let videos = Cible::Bloc(rang(&banc.app, "Videos"));
    assert!(banc.app.zones.rect_de(videos).is_none());
}

#[test]
fn la_molette_passe_au_bloc_suivant_ou_precedent() {
    let mut banc = banc();
    banc.app.explorateur.selectionner(rang(&banc.app, "Videos"));
    rendu(&mut banc.app);
    let rect = banc.app.zones.rect_de(Cible::Bloc(0)).expect("un bloc");
    let molette = |app: &mut App, kind| {
        app.gerer_souris(MouseEvent {
            kind,
            column: rect.x + 1,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        })
    };

    molette(&mut banc.app, MouseEventKind::ScrollDown);
    assert_eq!(banc.app.explorateur.selection, rang(&banc.app, "Downloads"));
    molette(&mut banc.app, MouseEventKind::ScrollUp);
    assert_eq!(banc.app.explorateur.selection, rang(&banc.app, "Videos"));
}

/// Les couleurs (texte, fond) de chaque case de l'écran.
fn couleurs(app: &mut App) -> Vec<(Color, Color)> {
    let mut terminal = Terminal::new(TestBackend::new(110, 30)).unwrap();
    terminal.draw(|frame| dessiner(frame, app)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| (c.fg, c.bg))
        .collect()
}

#[test]
fn sans_couleur_la_treemap_n_a_aucune_couleur_et_garde_ses_blocs() {
    // Préparer
    let mut b = banc();
    b.app.palette = b.app.palette.avec_theme(Theme::SansCouleur);

    // Agir
    let cases = couleurs(&mut b.app);
    let texte = rendu(&mut b.app);

    // Vérifier : ni texte ni fond colorés ; les noms et le symbole du risque
    // restent.
    assert!(
        cases
            .iter()
            .all(|&(t, f)| t == Color::Reset && f == Color::Reset)
    );
    assert!(texte.contains("Videos/") && texte.contains("●"), "{texte}");
}

#[test]
fn en_theme_clair_le_texte_des_blocs_de_risque_est_blanc() {
    // Préparer : le bloc du cache régénérable, en vert foncé.
    let mut b = banc();
    b.app.palette = b.app.palette.avec_theme(Theme::Clair);
    let vert = b.app.palette.couleur_risque(Risque::Regenerable);

    // Agir
    let cases = couleurs(&mut b.app);

    // Vérifier
    assert!(
        cases.contains(&(Color::White, vert)),
        "aucun texte blanc sur {vert:?}"
    );
    assert!(!cases.contains(&(Color::Black, vert)));
}

// --- Mode détaillé : un niveau de sous-dossiers (E2-2) ------------------------------------

/// La couleur de fond de la première case d'une cible (son coin haut gauche).
fn fond_de(app: &mut App, cible: Cible) -> Color {
    let mut terminal = Terminal::new(TestBackend::new(110, 30)).unwrap();
    terminal.draw(|frame| dessiner(frame, app)).unwrap();
    let rect = app.zones.rect_de(cible).expect("cible à l'écran");
    terminal.backend().buffer()[(rect.x, rect.y)].bg
}

#[test]
fn en_mode_detaille_un_grand_bloc_montre_son_contenu() {
    // Préparer
    let mut banc = banc();
    let videos = rang(&banc.app, "Videos");
    let epure = rendu(&mut banc.app);

    // Agir
    touche(&mut banc.app, KeyCode::Char('d'));
    let detaille = rendu(&mut banc.app);

    // Vérifier : le fichier de Videos n'apparaît qu'en mode détaillé, avec
    // sa zone ; le titre du bloc garde sa taille et sa part.
    assert!(!epure.contains("film.mkv"), "{epure}");
    assert!(detaille.contains("film.mkv"), "{detaille}");
    assert!(detaille.contains("Videos/  6,0 Mo · 15 %"), "{detaille}");
    assert!(banc.app.zones.rect_de(Cible::SousBloc(videos, 0)).is_some());
}

#[test]
fn un_clic_sur_un_sous_bloc_entre_dans_son_dossier_et_le_choisit() {
    // Préparer : `.cache` contient `pip/`.
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('d'));
    rendu(&mut banc.app);
    let cache = rang(&banc.app, ".cache");
    let profondeur = banc.app.explorateur.profondeur();

    // Agir
    souris(&mut banc.app, Cible::SousBloc(cache, 0), MouseButton::Left);

    // Vérifier
    assert_eq!(banc.app.explorateur.profondeur(), profondeur + 1);
    let choisie = banc.app.explorateur.ligne_selectionnee().unwrap();
    assert_eq!(choisie.nom(), "pip");
}

#[test]
fn le_survol_d_un_sous_bloc_le_decrit_dans_son_dossier() {
    // Préparer
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('d'));
    rendu(&mut banc.app);
    let videos = rang(&banc.app, "Videos");
    let rect = banc.app.zones.rect_de(Cible::SousBloc(videos, 0)).unwrap();

    // Agir
    banc.app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Moved,
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
    let texte = rendu(&mut banc.app);

    // Vérifier : sa part est comptée sur son dossier.
    assert!(
        texte.contains("Videos/film.mkv · 6,0 Mo · 100 %"),
        "{texte}"
    );
}

#[test]
fn un_element_mis_a_la_corbeille_disparait_aussi_des_sous_blocs() {
    // Préparer
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('d'));
    rendu(&mut banc.app);
    let videos = rang(&banc.app, "Videos");
    let chemin = banc
        .app
        .explorateur
        .chemin_de(&banc.app.explorateur.lignes[videos])
        .unwrap();

    // Agir
    banc.app.explorateur.masquer(vec![chemin.join("film.mkv")]);
    let texte = rendu(&mut banc.app);

    // Vérifier
    assert!(!texte.contains("film.mkv"), "{texte}");
}

// --- Couleur par contenu (E2-2) -----------------------------------------------------------

#[test]
fn par_contenu_chaque_bloc_prend_la_couleur_de_ce_qu_il_contient_surtout() {
    use j_disk_doctor::ui::treemap::Contenu;
    // Préparer
    let mut banc = banc();
    let palette = banc.app.palette;
    touche(&mut banc.app, KeyCode::Char('m'));
    let videos = Cible::Bloc(rang(&banc.app, "Videos"));
    let downloads = Cible::Bloc(rang(&banc.app, "Downloads"));

    // Agir
    let texte = rendu(&mut banc.app);

    // Vérifier : une vidéo, une image ISO ; la légende et la ligne du bas.
    assert_eq!(
        fond_de(&mut banc.app, videos),
        palette.couleur_contenu(Contenu::Medias)
    );
    assert_eq!(
        fond_de(&mut banc.app, downloads),
        palette.couleur_contenu(Contenu::Archives)
    );
    assert!(texte.contains("■ Médias"), "{texte}");
    // 99 % ou 100 % : le dossier lui-même occupe quelques Ko.
    assert!(
        texte.contains("Vidéos, audio, images : 99 %")
            || texte.contains("Vidéos, audio, images : 100 %"),
        "{texte}"
    );
}

#[test]
fn par_contenu_sans_couleur_la_categorie_s_ecrit_dans_le_bloc_et_pas_de_legende() {
    // Préparer
    let mut banc = banc();
    banc.app.palette = banc.app.palette.avec_theme(Theme::SansCouleur);
    touche(&mut banc.app, KeyCode::Char('m'));

    // Agir
    let texte = rendu(&mut banc.app);

    // Vérifier
    assert!(
        texte.contains("Médias 99 %") || texte.contains("Médias 100 %"),
        "{texte}"
    );
    assert!(!texte.contains("■"), "{texte}");
}

#[test]
fn a_80_colonnes_la_legende_tient_sur_deux_lignes_et_l_info_ne_colle_pas_au_bouton() {
    // Préparer
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('m'));
    touche(&mut banc.app, KeyCode::Char('d'));

    // Agir
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| dessiner(frame, &mut banc.app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let lignes: Vec<String> = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect();
    let texte = lignes.join("\n");

    // Vérifier : la légende sur deux lignes, la carte garde ses blocs, et
    // un espace sépare la ligne du bas du bouton.
    let premiere = lignes
        .iter()
        .position(|l| l.contains("■ Vidéos, audio, images"))
        .expect(&texte);
    assert!(lignes[premiere + 1].contains("■ Mélangé"), "{texte}");
    assert!(texte.contains("Videos/"), "{texte}");
    assert!(texte.contains(" Couleur : [par contenu]"), "{texte}");
    assert!(!texte.contains("%Couleur"), "{texte}");
    // Trop long pour la ligne : le libellé court plutôt qu'un pourcentage coupé.
    assert!(
        texte.contains("· Médias : 99 %") || texte.contains("· Médias : 100 %"),
        "{texte}"
    );
}

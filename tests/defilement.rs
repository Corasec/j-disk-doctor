//! Défilement horizontal des noms coupés (E9-4) et chemins coupés au
//! milieu : sur un écran étroit, dans l'onglet Applications du faux
//! système (ses traces ont de longs chemins). Rien n'est modifié.

mod commun;

use std::time::{Duration, Instant};

use commun::systeme_factice::{Systeme, construire};
use j_disk_doctor::ui::onglet_applis::SousOngletApplis;
use j_disk_doctor::ui::{Action, App, Cible, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

/// Largeur d'écran étroit : la fiche disparaît, les chemins sont coupés.
const ETROIT: u16 = 60;

fn touche(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    app.gerer_touche(KeyEvent::new(code, modifiers));
}

fn maj(app: &mut App, code: KeyCode) {
    touche(app, code, KeyModifiers::SHIFT);
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(ETROIT, 24)).unwrap();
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

fn souris(app: &mut App, kind: MouseEventKind, modifiers: KeyModifiers) {
    app.gerer_souris(MouseEvent {
        kind,
        column: 5,
        row: 5,
        modifiers,
    });
}

/// L'onglet Applis, sous-onglet À la main, Android Studio déplié sur ses
/// traces ; un premier dessin mesure ce qui dépasse.
fn banc() -> (App, Systeme) {
    let systeme = construire();
    let sources = systeme.sources();
    let mut app = App::default();
    app.environnement = Some(sources.env.clone());
    app.racine_systeme = sources.racine.clone();
    app.chemins_programmes = Some(sources.path.clone());
    touche(&mut app, KeyCode::Char('9'), KeyModifiers::NONE);
    let debut = Instant::now();
    while app.applis.en_cours() {
        assert!(debut.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
        app.applis.relever();
    }
    app.applis.sous_onglet = SousOngletApplis::Manuelles;
    touche(&mut app, KeyCode::Right, KeyModifiers::NONE);
    rendu(&mut app);
    (app, systeme)
}

/// La ligne de la trace de configuration d'Android Studio : la seconde
/// trace ▲ (après le lanceur du menu).
fn ligne_configuration(texte: &str) -> String {
    texte
        .lines()
        .filter(|l| l.contains("▲"))
        .nth(1)
        .unwrap_or_else(|| panic!("trace de configuration absente :\n{texte}"))
        .to_string()
}

#[test]
fn un_chemin_trop_long_est_coupe_au_milieu_et_la_barre_propose_de_defiler() {
    // Agir
    let (mut app, _s) = banc();
    let texte = rendu(&mut app);

    // Vérifier : le début (~/.config) et la fin du chemin sont visibles.
    let ligne = ligne_configuration(&texte);
    assert!(ligne.contains("~/.con"), "{ligne}");
    assert!(ligne.contains("…"), "{ligne}");
    assert!(ligne.contains("figuration)"), "{ligne}");
    assert!(app.depassement > 0);
    assert!(texte.contains("▸ noms coupés"), "{texte}");
    assert!(!texte.contains("◂"), "pas encore décalé");
}

#[test]
fn maj_fleche_decale_toutes_les_lignes_puis_maj_debut_revient() {
    // Préparer
    let (mut app, _s) = banc();

    // Agir
    maj(&mut app, KeyCode::Right);
    let decale = rendu(&mut app);
    let apres_un_pas = app.decalage;
    maj(&mut app, KeyCode::Home);
    let revenu = rendu(&mut app);

    // Vérifier : le chemin décalé commence par « … » et a perdu son début.
    assert_eq!(apres_un_pas, 8);
    let ligne = ligne_configuration(&decale);
    assert!(!ligne.contains("~/.con"), "{ligne}");
    assert!(decale.contains("◂"), "{decale}");
    assert_eq!(app.decalage, 0);
    assert!(ligne_configuration(&revenu).contains("~/.con"));
}

#[test]
fn le_decalage_s_arrete_quand_tout_est_lisible() {
    // Préparer
    let (mut app, _s) = banc();
    let maximum = app.depassement + 1;

    // Agir : bien plus de pas qu'il n'en faut.
    for _ in 0..50 {
        maj(&mut app, KeyCode::Right);
        rendu(&mut app);
    }
    let texte = rendu(&mut app);

    // Vérifier
    assert_eq!(app.decalage, maximum);
    assert!(!texte.contains("▸ noms coupés"), "{texte}");
    assert!(texte.contains("◂"), "{texte}");
}

#[test]
fn la_molette_horizontale_et_maj_molette_defilent() {
    // Préparer
    let (mut app, _s) = banc();

    // Agir
    souris(&mut app, MouseEventKind::ScrollRight, KeyModifiers::NONE);
    let par_molette_horizontale = app.decalage;
    souris(&mut app, MouseEventKind::ScrollDown, KeyModifiers::SHIFT);
    let par_maj_molette = app.decalage;
    souris(&mut app, MouseEventKind::ScrollLeft, KeyModifiers::NONE);

    // Vérifier
    assert_eq!(par_molette_horizontale, 8);
    assert_eq!(par_maj_molette, 16.min(app.depassement + 1));
    assert_eq!(app.decalage, par_maj_molette - 8);
}

#[test]
fn un_clic_sur_le_repere_de_la_barre_defile() {
    // Préparer
    let (mut app, _s) = banc();
    let rect = app
        .zones
        .rect_de(Cible::Action(Action::DefilerDroite))
        .expect("repère ▸ cliquable");

    // Agir
    souris(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        KeyModifiers::NONE,
    );
    app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });

    // Vérifier
    assert_eq!(app.decalage, 8);
}

#[test]
fn changer_de_sous_onglet_remet_le_decalage_a_zero() {
    // Préparer
    let (mut app, _s) = banc();
    maj(&mut app, KeyCode::Right);
    rendu(&mut app);
    assert_eq!(app.decalage, 8);

    // Agir : Paquets.
    app.applis.sous_onglet = SousOngletApplis::Paquets;
    rendu(&mut app);

    // Vérifier
    assert_eq!(app.decalage, 0);
}

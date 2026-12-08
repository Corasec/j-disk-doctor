//! Onglet Applications : lu à la première ouverture (touche 9), trois
//! sous-onglets, une fiche qui dit comment l'appli a été reconnue et
//! comment l'enlever. Faux système jetable ; rien n'est lancé.

mod commun;

use std::time::{Duration, Instant};

use commun::systeme_factice::{Systeme, construire};
use j_disk_doctor::ui::onglet_applis::SousOngletApplis;
use j_disk_doctor::ui::{App, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(130, 30)).unwrap();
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

/// L'application sur le faux système, onglet 9 ouvert et lu.
fn banc() -> (App, Systeme) {
    let systeme = construire();
    let sources = systeme.sources();
    let mut app = App::default();
    app.environnement = Some(sources.env.clone());
    app.racine_systeme = sources.racine.clone();
    app.chemins_programmes = Some(sources.path.clone());
    touche(&mut app, KeyCode::Char('9'));
    let debut = Instant::now();
    while app.applis.en_cours() {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "lecture trop lente"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.applis.relever();
    }
    (app, systeme)
}

#[test]
fn la_touche_9_ouvre_les_paquets_du_menu_avec_leur_fiche() {
    // Agir : GIMP (2 Mo) est le premier, devant Discord (3 Ko) ; la fiche
    // le décrit.
    let (mut app, _s) = banc();
    let texte = rendu(&mut app);

    // Vérifier
    assert_eq!(app.onglet_actif, Onglet::Applis);
    assert!(texte.contains("[Paquets (2)]"), "{texte}");
    assert!(texte.contains("GIMP"), "{texte}");
    assert!(texte.contains("Discord"), "{texte}");
    assert!(
        !texte.contains(" vlc "),
        "VLC n'a pas de lanceur visible : {texte}"
    );
    assert!(texte.contains("Reconnue : paquet de la base"), "{texte}");
    assert!(texte.contains("~/.config/GIMP"), "{texte}");
    assert!(texte.contains("sudo dpkg --remove gimp"), "{texte}");
    assert!(texte.contains("rien n'est lancé"), "{texte}");
}

#[test]
fn t_montre_aussi_les_paquets_sans_lanceur() {
    // Préparer
    let (mut app, _s) = banc();

    // Agir
    touche(&mut app, KeyCode::Char('t'));
    let texte = rendu(&mut app);

    // Vérifier
    assert!(app.applis.tous_les_paquets);
    assert!(texte.contains("[Paquets (3)]"), "{texte}");
    assert!(texte.contains("vlc"), "{texte}");
}

#[test]
fn tab_parcourt_jeux_et_installations_a_la_main_puis_quitte_l_onglet() {
    // Préparer
    let (mut app, _s) = banc();

    // Agir : Jeux.
    touche(&mut app, KeyCode::Tab);
    let jeux = rendu(&mut app);
    // À la main.
    touche(&mut app, KeyCode::Tab);
    let manuelles = rendu(&mut app);
    touche(&mut app, KeyCode::Tab);

    // Vérifier
    assert!(jeux.contains("Jeu Test"), "{jeux}");
    assert!(jeux.contains("Dernière partie"), "{jeux}");
    assert!(manuelles.contains("Android Studio"), "{manuelles}");
    assert!(
        manuelles.contains("lanceur « Android Studio »"),
        "{manuelles}"
    );
    assert!(
        manuelles.contains("à la corbeille par le panier"),
        "{manuelles}"
    );
    assert_ne!(app.onglet_actif, Onglet::Applis);
}

#[test]
fn un_clic_sur_un_sous_onglet_l_ouvre() {
    // Préparer
    let (mut app, _s) = banc();
    rendu(&mut app);
    let rect = app
        .zones
        .rect_de(j_disk_doctor::ui::Cible::SousOngletApplis(
            SousOngletApplis::Manuelles,
        ))
        .expect("titre cliquable");

    // Agir
    app.gerer_souris(ratatui::crossterm::event::MouseEvent {
        kind: ratatui::crossterm::event::MouseEventKind::Down(
            ratatui::crossterm::event::MouseButton::Left,
        ),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });

    // Vérifier
    assert_eq!(app.applis.sous_onglet, SousOngletApplis::Manuelles);
}

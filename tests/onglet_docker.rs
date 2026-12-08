//! Onglet Docker : interrogé à la première ouverture, quatre sous-onglets,
//! une fiche qui dit pourquoi. Un faux `docker` dans un `PATH` jetable ;
//! aucun vrai moteur n'est touché.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use j_disk_doctor::ui::{App, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const REPONSE: &str = include_str!("donnees/docker-system-df.json");

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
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

/// Une application dont le `PATH` ne contient qu'un faux `docker` qui
/// répond `REPONSE` ; l'onglet 6 est ouvert et la lecture attendue.
fn banc() -> (App, TempDir) {
    let bin = TempDir::new().unwrap();
    fs::write(bin.path().join("reponse.json"), REPONSE).unwrap();
    let programme = bin.path().join("docker");
    fs::write(
        &programme,
        format!(
            "#!/bin/sh\ncat '{}'\n",
            bin.path().join("reponse.json").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();
    let mut app = App::default();
    app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    touche(&mut app, KeyCode::Char('6'));
    let debut = Instant::now();
    while app.docker.en_cours() {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "faux moteur trop lent"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.docker.relever();
    }
    (app, bin)
}

#[test]
fn les_images_sont_groupees_par_depot_avec_le_dernier_tag_garde() {
    // Préparer
    let (mut app, _bin) = banc();

    // Agir : la troisième ligne est postgres:14 (dépôt, 16, 15, 14).
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Down);
    let texte = rendu(&mut app);

    // Vérifier
    assert_eq!(app.onglet_actif, Onglet::Docker);
    assert!(texte.contains("Docker · docker"), "{texte}");
    assert!(texte.contains("▾ postgres"), "{texte}");
    let ligne = |tag: &str| {
        texte
            .lines()
            .find(|l| l.contains(&format!("    {tag} ")))
            .unwrap()
            .to_string()
    };
    assert!(ligne("16").contains("★ gardée"), "{texte}");
    assert!(ligne("15").contains("gardé"), "{texte}");
    assert!(ligne("14").contains("proposée"), "{texte}");
    assert!(texte.contains("Proposée : ancienne"), "fiche : {texte}");
}

#[test]
fn les_volumes_orphelins_sont_a_verifier_avec_un_avertissement() {
    // Préparer
    let (mut app, _bin) = banc();

    // Agir : Volumes, puis le volume anonyme orphelin.
    touche(&mut app, KeyCode::Tab);
    touche(&mut app, KeyCode::Tab);
    touche(&mut app, KeyCode::Down);
    let texte = rendu(&mut app);

    // Vérifier
    assert!(texte.contains("[Volumes "), "{texte}");
    assert!(texte.contains("0f3c9e… (anonyme)"), "{texte}");
    assert!(texte.contains("▲ à vérifier"), "{texte}");
    assert!(texte.contains("▲ Orphelin"), "fiche : {texte}");
}

#[test]
fn le_cache_montre_ce_que_libere_la_retention_choisie() {
    // Préparer
    let (mut app, _bin) = banc();

    // Agir : Build cache, puis 30 jours.
    for _ in 0..3 {
        touche(&mut app, KeyCode::Tab);
    }
    touche(&mut app, KeyCode::Char('j'));
    let texte = rendu(&mut app);

    // Vérifier
    assert_eq!(app.docker.jours_cache, 30);
    assert!(texte.contains("moins de 30 jour(s)"), "{texte}");
    assert!(texte.contains("until=720h"), "{texte}");
    // Tab après le dernier sous-onglet : l'onglet suivant.
    touche(&mut app, KeyCode::Tab);
    assert_ne!(app.onglet_actif, Onglet::Docker);
}

//! Onglet Docker : interrogé à la première ouverture, quatre sous-onglets,
//! une fiche qui dit pourquoi. Un faux `docker` dans un `PATH` jetable ;
//! aucun vrai moteur n'est touché.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use j_disk_doctor::commande;
use j_disk_doctor::docker::Choix;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::journal::Resultat;
use j_disk_doctor::ui::{App, Config, Fenetre, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const REPONSE: &str = include_str!("donnees/docker-system-df.json");

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    rendu_de_taille(app, 120, 30)
}

fn rendu_de_taille(app: &mut App, largeur: u16, hauteur: u16) -> String {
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

/// Une application dont le `PATH` ne contient qu'un faux `docker` qui
/// répond `REPONSE` ; l'onglet 6 est ouvert et la lecture attendue.
fn banc() -> (App, TempDir) {
    let bin = TempDir::new().unwrap();
    fs::write(bin.path().join("reponse.json"), REPONSE).unwrap();
    let programme = bin.path().join("docker");
    fs::write(
        &programme,
        // L'inventaire est répondu ; toute autre commande est seulement notée.
        format!(
            "#!/bin/sh\nif [ \"$1\" = system ]; then cat '{}'; else echo \"$@\" >> '{}'; fi\n",
            bin.path().join("reponse.json").display(),
            bin.path().join("appels.log").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();
    // Le journal s'écrit dans le dossier jetable.
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: bin.path().join("donnees"),
            proprietaire: None,
        },
        racine_scan: Some(bin.path().to_path_buf()),
    });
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
            .find(|l| l.contains(&format!("] {tag} ")) || l.contains(&format!("     {tag} ")))
            .unwrap()
            .to_string()
    };
    assert!(ligne("16").contains("★ gardée"), "{texte}");
    assert!(ligne("15").contains("gardé"), "{texte}");
    assert!(ligne("14").contains("proposée"), "{texte}");
    assert!(texte.contains("Proposée : ancienne"), "fiche : {texte}");
}

#[test]
fn a_80_colonnes_les_images_gardent_leur_taille_et_leur_statut() {
    let (mut app, _bin) = banc();

    let texte = rendu_de_taille(&mut app, 80, 24);

    // Les quatre sous-onglets sur la ligne, la colonne Créée effacée.
    let titres = texte.lines().find(|l| l.contains("[Images")).unwrap();
    assert!(titres.contains(" Cache "), "{titres}");
    let entete = texte.lines().find(|l| l.contains("Taille")).unwrap();
    assert!(
        entete.contains("Statut") && !entete.contains("Créée"),
        "{entete}"
    );
    let ligne = texte.lines().find(|l| l.contains("] 14 ")).unwrap();
    assert!(ligne.contains("proposée"), "{ligne}");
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
    assert!(texte.contains("moins de 30 jours"), "{texte}");
    assert!(texte.contains("until=720h"), "{texte}");
    // Tab après le dernier sous-onglet : l'onglet suivant.
    touche(&mut app, KeyCode::Tab);
    assert_ne!(app.onglet_actif, Onglet::Docker);
}

/// Les commandes reçues par le faux moteur (hors inventaire).
fn appels(bin: &TempDir) -> String {
    fs::read_to_string(bin.path().join("appels.log")).unwrap_or_default()
}

/// Ce que fait la boucle principale avec un nettoyage confirmé (sans
/// terminal) : chaque commande, puis le bilan.
fn lancer_le_lot(app: &mut App) {
    let lot = app.lot_a_lancer.take().expect("nettoyage confirmé");
    let bilans = lot.iter().map(commande::executer).collect();
    app.lot_docker_termine(bilans);
}

/// Tab puis Entrée : choisir le bouton de droite et valider.
fn valider(app: &mut App) {
    touche(app, KeyCode::Tab);
    touche(app, KeyCode::Enter);
}

#[test]
fn une_image_gardee_ne_se_selectionne_pas() {
    // Préparer : la ligne 1 est postgres:16, la plus récente.
    let (mut app, _bin) = banc();
    touche(&mut app, KeyCode::Down);

    // Agir
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier
    assert!(app.docker.choisis.is_empty());
    assert!(app.message.clone().unwrap().contains("gardée"));
}

#[test]
fn une_ancienne_image_est_retiree_par_la_commande_du_moteur_apres_confirmation() {
    // Préparer : postgres:14 (ligne 3).
    let (mut app, bin) = banc();
    for _ in 0..3 {
        touche(&mut app, KeyCode::Down);
    }
    touche(&mut app, KeyCode::Char(' '));
    assert_eq!(app.docker.choisis, [Choix::Image("postgres:14".into())]);

    // Agir : x, puis confirmer.
    touche(&mut app, KeyCode::Char('x'));
    let texte = rendu(&mut app);
    valider(&mut app);
    lancer_le_lot(&mut app);

    // Vérifier
    assert!(
        texte.contains("$ docker image rm -- postgres:14"),
        "{texte}"
    );
    assert!(texte.contains("rien ne passe par la corbeille"), "{texte}");
    assert_eq!(appels(&bin), "image rm -- postgres:14\n");
    assert!(app.docker.choisis.is_empty(), "sélection vidée");
    assert!(matches!(app.fenetre, Some(Fenetre::BilanDocker(_))));
    let entree = &app.journal[0];
    assert_eq!(entree.action, "docker");
    assert_eq!(
        entree.chemin.to_string_lossy(),
        "docker image rm -- postgres:14"
    );
    assert_eq!(
        entree.commande.as_deref(),
        Some("docker image rm -- postgres:14")
    );
    assert!(matches!(entree.resultat, Resultat::Fait { .. }));
}

#[test]
fn un_volume_demande_une_seconde_confirmation_qui_le_nomme() {
    // Préparer : le volume orphelin.
    let (mut app, bin) = banc();
    touche(&mut app, KeyCode::Tab);
    touche(&mut app, KeyCode::Tab);
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Char(' '));

    // Agir : première confirmation, puis Entrée sur « Annuler » (choisi
    // d'office à la seconde étape).
    touche(&mut app, KeyCode::Char('x'));
    valider(&mut app);
    let seconde = rendu(&mut app);
    touche(&mut app, KeyCode::Enter);

    // Vérifier : rien n'est lancé.
    assert!(
        seconde.contains("Supprimer définitivement 1 volume ?"),
        "{seconde}"
    );
    assert!(seconde.contains("• 0f3c9e · 73,4 Mo"), "{seconde}");
    assert!(app.lot_a_lancer.is_none());
    assert!(app.fenetre.is_none());
    assert_eq!(appels(&bin), "");

    // Et avec les deux confirmations : le volume part.
    touche(&mut app, KeyCode::Char('x'));
    valider(&mut app);
    valider(&mut app);
    lancer_le_lot(&mut app);
    assert_eq!(appels(&bin), "volume rm -- 0f3c9e\n");
}

#[test]
fn un_conteneur_en_marche_et_un_volume_monte_ne_se_selectionnent_pas() {
    // Préparer
    let (mut app, _bin) = banc();

    // Agir : le conteneur « cache » (en marche), puis le volume monté.
    touche(&mut app, KeyCode::Tab);
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Char(' '));
    let refus_conteneur = app.message.clone().unwrap();
    touche(&mut app, KeyCode::Tab);
    touche(&mut app, KeyCode::Char(' '));
    let refus_volume = app.message.clone().unwrap();

    // Vérifier
    assert!(app.docker.choisis.is_empty());
    assert!(refus_conteneur.contains("en marche"), "{refus_conteneur}");
    assert!(refus_volume.contains("monté"), "{refus_volume}");
}

#[test]
fn le_cache_se_nettoie_avec_la_retention_choisie() {
    // Préparer : Build cache, sélectionné, puis 30 jours.
    let (mut app, bin) = banc();
    for _ in 0..3 {
        touche(&mut app, KeyCode::Tab);
    }
    touche(&mut app, KeyCode::Char(' '));
    touche(&mut app, KeyCode::Char('j'));

    // Agir
    touche(&mut app, KeyCode::Char('x'));
    valider(&mut app);
    lancer_le_lot(&mut app);

    // Vérifier : la sélection a suivi la nouvelle durée.
    assert_eq!(
        appels(&bin),
        "builder prune --all --force --filter until=720h\n"
    );
}

#[test]
fn garder_deux_tags_par_depot_protege_l_avant_derniere_et_la_retire_de_la_selection() {
    // Préparer : postgres:14 sélectionnée. postgres:15 est déjà gardée par
    // son conteneur : avec 2 tags, la 14 devient la seconde ★ du dépôt.
    let (mut app, _bin) = banc();
    for _ in 0..3 {
        touche(&mut app, KeyCode::Down);
    }
    touche(&mut app, KeyCode::Char(' '));

    // Agir
    touche(&mut app, KeyCode::Char('g'));
    let texte = rendu(&mut app);

    // Vérifier
    assert_eq!(app.docker.garder, 2);
    assert!(
        app.docker.choisis.is_empty(),
        "devenue gardée : désélectionnée"
    );
    let ligne_14 = texte.lines().find(|l| l.contains("     14 ")).unwrap();
    assert!(ligne_14.contains("★ gardée"), "{texte}");
    assert!(texte.contains("★ : 2 plus récentes par dépôt"), "{texte}");
    assert!(
        texte.contains("Gardée : parmi les 2 plus"),
        "fiche : {texte}"
    );
}

#[test]
fn le_nombre_de_tags_gardes_revient_a_un_apres_cinq() {
    // Préparer
    let (mut app, _bin) = banc();

    // Agir : 1 → 2 → 3 → 5 → 1.
    let mut vus = Vec::new();
    for _ in 0..4 {
        touche(&mut app, KeyCode::Char('g'));
        vus.push(app.docker.garder);
    }

    // Vérifier : et postgres:14 est de nouveau proposée.
    assert_eq!(vus, [2, 3, 5, 1]);
    let texte = rendu(&mut app);
    let ligne_14 = texte.lines().find(|l| l.contains("] 14 ")).unwrap();
    assert!(ligne_14.contains("proposée"), "{texte}");
}

#[test]
fn c_majuscule_copie_les_commandes_de_la_selection_une_par_ligne() {
    // Préparer : postgres:14 (ligne 3) et le build cache, sélectionnés.
    let (mut app, bin) = banc();
    for _ in 0..3 {
        touche(&mut app, KeyCode::Down);
    }
    touche(&mut app, KeyCode::Char(' '));
    for _ in 0..3 {
        touche(&mut app, KeyCode::Tab);
    }
    touche(&mut app, KeyCode::Char(' '));
    app.message = None; // la barre du bas a toute la place
    let texte = rendu(&mut app);

    // Agir
    touche(&mut app, KeyCode::Char('C'));

    // Vérifier : les deux commandes, rien de lancé
    assert_eq!(
        app.a_copier,
        Some(vec![
            "docker image rm -- postgres:14".to_string(),
            "docker builder prune --all --force --filter until=168h".into(),
        ])
    );
    assert!(texte.contains("C copier les commandes"), "{texte}");
    assert!(app.fenetre.is_none());
    assert_eq!(appels(&bin), "", "copier n'exécute rien");
}

#[test]
fn la_molette_deplace_la_selection_dans_la_liste() {
    use j_disk_doctor::ui::Cible;
    use ratatui::crossterm::event::{MouseEvent, MouseEventKind};
    let (mut app, _bin) = banc();
    rendu(&mut app);
    let rect = app.zones.rect_de(Cible::Ligne(0)).expect("une ligne");
    let molette = |app: &mut App, kind| {
        app.gerer_souris(MouseEvent {
            kind,
            column: rect.x + 2,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        })
    };

    molette(&mut app, MouseEventKind::ScrollDown);
    assert_eq!(app.docker.selection(), 3);
    molette(&mut app, MouseEventKind::ScrollUp);
    assert_eq!(app.docker.selection(), 0);
}

// --- Docker et Podman ensemble (AUDIT P-19) ----------------------------------------

/// Attend la fin de la lecture du moteur.
fn attendre_lecture(app: &mut App) {
    let debut = Instant::now();
    while app.docker.en_cours() {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "faux moteur trop lent"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.docker.relever();
    }
}

#[test]
fn avec_docker_et_podman_m_passe_a_l_autre_et_vide_la_selection() {
    // Préparer : un faux podman à côté du faux docker du banc ; une image
    // de Docker choisie.
    let (mut app, bin) = banc();
    let donnees = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/donnees/podman");
    let podman = bin.path().join("podman");
    fs::write(
        &podman,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n\
             images) cat '{donnees}/images.json' ;;\nps) cat '{donnees}/ps.json' ;;\n\
             container) cat '{donnees}/inspect.json' ;;\nvolume) cat '{donnees}/volumes.json' ;;\n\
             system) cat '{donnees}/system-df.txt' ;;\nesac\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&podman, fs::Permissions::from_mode(0o755)).unwrap();
    touche(&mut app, KeyCode::Char('a'));
    attendre_lecture(&mut app);
    app.docker.choisis.push(Choix::Image("redis:6".into()));
    let ecran = rendu(&mut app);
    assert!(ecran.contains("Docker · docker (m : podman)"), "{ecran}");
    assert!(ecran.contains("m voir podman"), "{ecran}");

    // Agir
    touche(&mut app, KeyCode::Char('m'));
    attendre_lecture(&mut app);

    // Vérifier : Podman montré, sélection de Docker oubliée.
    assert_eq!(app.docker.moteur.as_ref().unwrap().nom, "podman");
    assert!(app.docker.choisis.is_empty());
    let ecran = rendu(&mut app);
    assert!(ecran.contains("Docker · podman (m : docker)"), "{ecran}");
    assert!(ecran.contains("localhost/appli"), "{ecran}");
    assert!(ecran.contains("m voir docker"), "{ecran}");

    // Et retour à Docker.
    touche(&mut app, KeyCode::Char('m'));
    attendre_lecture(&mut app);
    assert_eq!(app.docker.moteur.as_ref().unwrap().nom, "docker");
}

#[test]
fn avec_un_seul_moteur_m_ne_fait_rien() {
    // Préparer
    let (mut app, _bin) = banc();

    // Agir
    touche(&mut app, KeyCode::Char('m'));

    // Vérifier
    assert_eq!(app.docker.moteur.as_ref().unwrap().nom, "docker");
    assert!(!rendu(&mut app).contains("m voir"));
}

// --- Moteur distant (AUDIT P-20) ---------------------------------------------------

/// Le banc, avec un moteur dit distant (comme si `DOCKER_HOST` désignait
/// `serveur` : la variable n'est pas posée, elle toucherait les autres tests).
fn banc_distant() -> (App, TempDir) {
    let (mut app, bin) = banc();
    if let j_disk_doctor::ui::onglet_docker::Lecture::Prete(inventaire) = &mut app.docker.lecture {
        inventaire.distant = Some("serveur".into());
    }
    (app, bin)
}

#[test]
fn un_moteur_distant_est_annonce_en_tete_de_l_onglet() {
    // Préparer
    let (mut app, _bin) = banc_distant();

    // Agir
    let ecran = rendu(&mut app);

    // Vérifier : l'avertissement, et la liste toujours là.
    assert!(ecran.contains("Moteur distant « serveur »"), "{ecran}");
    assert!(ecran.contains("postgres"), "{ecran}");
    // À 80 colonnes, replié sur deux lignes, entier.
    let petit = rendu_de_taille(&mut app, 80, 24);
    assert!(petit.contains("Moteur distant « serveur »"), "{petit}");
    assert!(petit.contains("ce disque"), "{petit}");
    // La seconde ligne garde sa marge : pas de texte collé au cadre.
    assert!(
        !petit.contains("│n'est") && !petit.contains("│ce disque"),
        "{petit}"
    );
}

#[test]
fn la_confirmation_d_un_nettoyage_distant_dit_ou_la_place_se_libere() {
    // Préparer : postgres:14 choisie.
    let (mut app, _bin) = banc_distant();
    for _ in 0..3 {
        touche(&mut app, KeyCode::Down);
    }
    touche(&mut app, KeyCode::Char(' '));

    // Agir
    touche(&mut app, KeyCode::Char('x'));
    let ecran = rendu(&mut app);

    // Vérifier
    assert!(ecran.contains("la machine « serveur »"), "{ecran}");
    assert!(
        ecran.contains("$ docker image rm -- postgres:14"),
        "{ecran}"
    );
}

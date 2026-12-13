//! Les onglets Docker et Applications en anglais (E9-7) : un faux
//! `docker` qui répond un inventaire enregistré, et le faux système des
//! tests d'Applis (dpkg, snap, Steam, `/opt`).
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) ; la
//! lecture, faite dans un autre fil, prend la langue de celui qui la
//! lance. Les autres tests, qui tournent en même temps, restent en
//! français.

mod commun;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use commun::systeme_factice::{Systeme, construire};
use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::onglet_applis::{LigneApplis, SousOngletApplis};
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const REPONSE: &str = include_str!("donnees/docker-system-df.json");

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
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

/// L'onglet Docker ouvert sur un faux `docker`, lecture attendue.
fn banc_docker() -> (App, TempDir) {
    let bin = TempDir::new().unwrap();
    fs::write(bin.path().join("reponse.json"), REPONSE).unwrap();
    let programme = bin.path().join("docker");
    fs::write(
        &programme,
        format!(
            "#!/bin/sh\nif [ \"$1\" = system ]; then cat '{}'; fi\n",
            bin.path().join("reponse.json").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();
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
            "faux moteur lent"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.docker.relever();
    }
    (app, bin)
}

/// L'onglet Applications ouvert sur le faux système, lecture et mesure
/// attendues.
fn banc_applis() -> (App, Systeme) {
    let systeme = construire();
    let sources = systeme.sources();
    let donnees = systeme.racine().join("donnees-jdd");
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.clone(),
            proprietaire: None,
        },
        racine_scan: Some(systeme.home()),
    });
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    app.session_graphique = false;
    app.environnement = Some(sources.env.clone());
    app.racine_systeme = sources.racine.clone();
    app.chemins_programmes = Some(sources.path.clone());
    touche(&mut app, KeyCode::Char('9'));
    let debut = Instant::now();
    while app.applis.en_cours() || app.applis.mesure_en_cours().is_some() {
        assert!(debut.elapsed() < Duration::from_secs(20), "lecture lente");
        std::thread::sleep(Duration::from_millis(5));
        app.applis.relever();
    }
    (app, systeme)
}

fn choisir(app: &mut App, nom: &str) {
    let lignes = app.applis.lignes(app.applis.sous_onglet);
    let liste = app.applis.liste(app.applis.sous_onglet);
    let i = lignes
        .iter()
        .position(|l| matches!(l, LigneApplis::Appli(a) if liste[*a].nom == nom))
        .unwrap_or_else(|| panic!("{nom} absent"));
    app.applis.aller(i);
}

#[test]
fn les_images_docker_et_leur_fiche_sont_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (mut app, _bin) = banc_docker();

    // La troisième ligne : postgres:14, une ancienne version proposée.
    for _ in 0..3 {
        touche(&mut app, KeyCode::Down);
    }
    let ecran = rendu(&mut app, 160, 40);

    contient_tout(
        &ecran,
        &[
            "Docker · docker",
            "[Images",
            "Containers",
            "Image",
            "Created",
            "Status",
            "★ kept",
            "suggested",
            "Card",
            "Suggested: old version of the repository",
        ],
    );
    sans_francais(&ecran, &["gardée", "proposée", "Conteneurs", "Fiche"]);
}

#[test]
fn les_conteneurs_et_les_volumes_disent_pourquoi_ils_sont_gardes_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (mut app, _bin) = banc_docker();

    touche(&mut app, KeyCode::Tab);
    let conteneurs = rendu(&mut app, 160, 40);
    touche(&mut app, KeyCode::Tab);
    let volumes = rendu(&mut app, 160, 40);

    contient_tout(&conteneurs, &["[Containers (", "Container", "Status"]);
    sans_francais(&conteneurs, &["Conteneur", "gardé", "à vérifier"]);
    contient_tout(&volumes, &["[Volumes", "Volume", "▲ check"]);
    sans_francais(&volumes, &["gardé", "à vérifier", "anonyme"]);
}

#[test]
fn les_paquets_et_leur_fiche_sont_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (mut app, _s) = banc_applis();
    choisir(&mut app, "GIMP");

    let ecran = rendu(&mut app, 160, 40);

    contient_tout(
        &ecran,
        &[
            "[Packages (2)]",
            "Games",
            "By hand",
            "Leftovers",
            "Name",
            "Origin",
            "Size",
            "Traces",
            "Card",
            "Recognised: package of the dpkg database",
            "To remove it:",
            "sudo dpkg --remove gimp",
            "x: run, after confirmation",
            "(configuration)",
        ],
    );
    sans_francais(
        &ecran,
        &["Paquets", "Reconnue", "Pour l'enlever", "Fiche", "Origine"],
    );
}

#[test]
fn les_jeux_disent_comment_les_enlever_avec_les_menus_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (mut app, _s) = banc_applis();
    app.applis.sous_onglet = SousOngletApplis::Jeux;
    choisir(&mut app, "Jeu Test");

    let jeu = rendu(&mut app, 160, 40);
    choisir(&mut app, "Leftovers of the Steam game 99");
    let reste = rendu(&mut app, 160, 40);

    contient_tout(
        &jeu,
        &[
            "[Games (",
            "Last played",
            "Steam manifest",
            "in Steam: Manage › Uninstall (or",
            "steam://uninstall/10",
            "x: open its uninstallation in Steam",
        ],
    );
    sans_francais(&jeu, &["Dernière partie", "Gérer", "Désinstaller"]);
    contient_tout(&reste, &["Steam rest", "Proton prefix: may hold saves"]);
    sans_francais(&reste, &["reste Steam", "sauvegardes"]);
}

#[test]
fn espace_sur_un_reste_steam_le_dit_en_anglais() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (mut app, _s) = banc_applis();
    app.applis.sous_onglet = SousOngletApplis::Jeux;
    choisir(&mut app, "Leftovers of the Steam game 99");

    touche(&mut app, KeyCode::Char(' '));

    let message = app.message.clone().unwrap_or_default();
    assert!(
        message.starts_with("\"Leftovers of the Steam game 99\": 2 items in the basket ("),
        "{message}"
    );
    // Le libellé du panier : la nature traduite.
    assert!(
        app.panier.elements().iter().any(|e| e
            .regle
            .as_deref()
            .is_some_and(|m| m.starts_with("shader cache of "))),
        "{:?}",
        app.panier.elements()
    );
}

#[test]
fn a_80_colonnes_les_sous_onglets_anglais_tiennent() {
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let (mut app, _s) = banc_applis();

    let ecran = rendu(&mut app, 80, 24);

    let titres = ecran.lines().find(|l| l.contains("[Packages")).unwrap();
    contient_tout(titres, &["Games", "By hand", "Leftovers"]);
}

#[test]
fn changer_de_langue_dans_les_reglages_relit_les_applications() {
    // Préparer : lues en français (aucun fichier de préférences chargé :
    // rien n'est écrit).
    let _francais = textes::pour_ce_test(Langue::Francais);
    let (mut app, _s) = banc_applis();
    app.langue_environnement = Langue::Francais;

    // Agir : Réglages, deuxième ligne (langue) : automatique → français
    // → anglais, puis la relecture.
    touche(&mut app, KeyCode::Char(','));
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Enter);
    touche(&mut app, KeyCode::Enter);
    touche(&mut app, KeyCode::Esc);
    let debut = Instant::now();
    while app.applis.en_cours() || app.applis.mesure_en_cours().is_some() {
        assert!(debut.elapsed() < Duration::from_secs(20), "lecture lente");
        std::thread::sleep(Duration::from_millis(5));
        app.applis.relever();
    }
    choisir(&mut app, "GIMP");
    let ecran = rendu(&mut app, 160, 40);

    // Vérifier : la raison, écrite à la lecture, est en anglais.
    assert_eq!(textes::langue(), Langue::Anglais);
    contient_tout(&ecran, &["Recognised: package of the dpkg database"]);
    sans_francais(&ecran, &["paquet de la base"]);
}

#[test]
fn les_boutons_du_nettoyage_docker_ont_leur_majuscule_dans_les_deux_langues() {
    for (langue, attendus) in [
        (
            Langue::Francais,
            ["[Annuler]", "[Lancer le nettoyage]", "[Copier]"],
        ),
        (
            Langue::Anglais,
            ["[Cancel]", "[Run the cleaning]", "[Copy]"],
        ),
    ] {
        let _langue = textes::pour_ce_test(langue);
        let (mut app, _bin) = banc_docker();
        // postgres:14, une ancienne version proposée : Espace, puis x.
        for _ in 0..3 {
            touche(&mut app, KeyCode::Down);
        }
        touche(&mut app, KeyCode::Char(' '));
        touche(&mut app, KeyCode::Char('x'));

        let ecran = rendu(&mut app, 120, 32);

        contient_tout(&ecran, &attendus);
    }
}

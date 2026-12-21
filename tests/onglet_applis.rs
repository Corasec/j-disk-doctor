//! Onglet Applications : lu à la première ouverture (touche 9), trois
//! sous-onglets, une fiche qui dit comment l'appli a été reconnue et
//! comment l'enlever ; désinstallation (D-35) : traces au panier,
//! commande officielle, Steam. Faux système jetable ; les seuls
//! programmes lancés sont de faux programmes de ce système.

mod commun;

use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use commun::systeme_factice::{Systeme, construire, ecrire, executable};
use j_disk_doctor::applis;
use j_disk_doctor::commande;
use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::regles::Regles;
use j_disk_doctor::risque::Risque;
use j_disk_doctor::ui::onglet_applis::{LigneApplis, MessageApplis, SousOngletApplis};
use j_disk_doctor::ui::{App, Config, Fenetre, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    rendu_de_taille(app, 130, 30)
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

/// L'application sur le faux système, onglet 9 ouvert et lu.
fn banc() -> (App, Systeme) {
    banc_avec(|_| {})
}

/// Comme [`banc`], le faux système complété par `completer` avant la lecture.
fn banc_avec(completer: impl FnOnce(&Systeme)) -> (App, Systeme) {
    let systeme = construire();
    completer(&systeme);
    let mut app = app_sur(&systeme);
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
    while app.applis.mesure_en_cours().is_some() {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "mesure trop lente"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.applis.relever();
    }
    (app, systeme)
}

/// L'application sur le faux système, avant toute lecture des applis.
fn app_sur(systeme: &Systeme) -> App {
    let sources = systeme.sources();
    // Journal et corbeille dans le faux système, jamais ceux de l'utilisateur.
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
    app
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
    assert!(texte.contains("x : lancer, après"), "{texte}");
}

#[test]
fn a_80_colonnes_le_nom_des_paquets_reste_lisible() {
    let (mut app, _s) = banc();

    let texte = rendu_de_taille(&mut app, 80, 24);

    // Les sous-onglets tiennent ; la colonne Traces s'efface, le nom passe.
    let titres = texte.lines().find(|l| l.contains("[Paquets")).unwrap();
    assert!(titres.contains("À la main"), "{titres}");
    assert!(titres.contains("Restes"), "{titres}");
    let entete = texte.lines().find(|l| l.contains("Taille")).unwrap();
    assert!(!entete.contains("Traces"), "{entete}");
    assert!(texte.contains("GIMP "), "{texte}");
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
fn tab_parcourt_jeux_installations_a_la_main_et_restes_puis_quitte_l_onglet() {
    // Préparer
    let (mut app, _s) = banc();

    // Agir : Jeux.
    touche(&mut app, KeyCode::Tab);
    let jeux = rendu(&mut app);
    // À la main.
    touche(&mut app, KeyCode::Tab);
    let manuelles = rendu(&mut app);
    // Restes.
    touche(&mut app, KeyCode::Tab);
    let restes = rendu(&mut app);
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
    assert!(restes.contains("[Restes (0)]"), "{restes}");
    assert!(restes.contains("Aucun reste"), "{restes}");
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

/// Choisit la ligne de l'appli `nom` dans le sous-onglet affiché.
fn choisir(app: &mut App, nom: &str) {
    let lignes = app.applis.lignes(app.applis.sous_onglet);
    let liste = app.applis.liste(app.applis.sous_onglet);
    let i = lignes
        .iter()
        .position(|l| matches!(l, LigneApplis::Appli(a) if liste[*a].nom == nom))
        .unwrap_or_else(|| panic!("{nom} absent"));
    app.applis.aller(i);
}

/// Les chemins du panier, relatifs au dossier personnel ou à la racine.
fn panier(app: &App, s: &Systeme) -> Vec<String> {
    let mut chemins: Vec<String> = app
        .panier
        .elements()
        .iter()
        .map(|e| {
            e.chemin
                .strip_prefix(s.home())
                .map(|c| format!("~/{}", c.display()))
                .unwrap_or_else(|_| {
                    e.chemin
                        .strip_prefix(s.racine())
                        .unwrap()
                        .display()
                        .to_string()
                })
        })
        .collect();
    chemins.sort();
    chemins
}

#[test]
fn la_fleche_deplie_les_traces_et_espace_en_coche_une() {
    // Préparer : GIMP, premier paquet.
    let (mut app, s) = banc();
    choisir(&mut app, "GIMP");

    // Agir : déplier, descendre sur la première trace, la cocher.
    touche(&mut app, KeyCode::Right);
    let deplie = rendu(&mut app);
    touche(&mut app, KeyCode::Down);
    let trace = app.applis.trace_choisie().cloned().expect("une trace");
    touche(&mut app, KeyCode::Char(' '));
    let coche = rendu(&mut app);

    // Vérifier
    assert!(deplie.contains("▾"), "{deplie}");
    assert!(
        deplie.contains("[ ] ▲ ~/.config/GIMP (configuration)"),
        "{deplie}"
    );
    assert!(deplie.contains("[ ] ● ~/.cache/gimp (cache)"), "{deplie}");
    assert_eq!(app.panier.len(), 1);
    let element = &app.panier.elements()[0];
    assert_eq!(element.chemin, trace.chemin);
    assert_eq!(
        element.risque,
        Some(trace.risque),
        "le risque de la trace suit"
    );
    assert!(element.regle.as_deref().unwrap().ends_with("de GIMP"));
    assert!(coche.contains("[x]"), "{coche}");
    // Une trace d'un paquet installé, et rien d'autre : pas le paquet.
    assert!(!panier(&app, &s).iter().any(|c| c.contains("usr")));
}

#[test]
fn espace_sur_une_appli_a_la_main_prend_dossier_lanceur_et_caches_pas_la_configuration() {
    // Préparer
    let (mut app, s) = banc();
    app.applis.sous_onglet = SousOngletApplis::Manuelles;
    choisir(&mut app, "Android Studio");

    // Agir
    touche(&mut app, KeyCode::Char(' '));
    let texte = rendu(&mut app);
    let message = app.message.clone().unwrap();
    let apres_ajout = panier(&app, &s);
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier : le dossier, son lanceur et le cache ● ; la configuration
    // ▲ reste à cocher.
    assert_eq!(
        apres_ajout,
        [
            "opt/android-studio",
            "~/.cache/Google/AndroidStudio2024.2",
            "~/.local/share/applications/studio.desktop"
        ]
    );
    assert!(texte.contains("[x] ▾ Android Studio"), "{texte}");
    assert!(
        texte.contains("[ ] ▲ ~/.config/Google/AndroidStudio2024.2"),
        "{texte}"
    );
    assert!(message.contains("1 trace de configuration"), "{message}");
    // Une seconde fois : tout ressort.
    assert!(app.panier.is_empty());
}

#[test]
fn espace_sur_un_paquet_ne_met_rien_au_panier_et_dit_d_utiliser_x() {
    // Préparer
    let (mut app, _s) = banc();
    choisir(&mut app, "GIMP");

    // Agir
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier
    assert!(app.panier.is_empty());
    assert!(app.message.as_deref().unwrap().contains("par x"));
}

/// Le faux système avec `sudo` et `apt` : `sudo` répond `code` sans rien
/// lancer (jamais la vraie commande).
fn avec_sudo(s: &Systeme, code: u8) {
    executable(&s.racine().join("bin/apt"), "#!/bin/sh\nexit 0\n");
    executable(
        &s.racine().join("bin/sudo"),
        &format!("#!/bin/sh\nexit {code}\n"),
    );
}

/// Ce que fait la boucle principale : lancer la commande confirmée, puis
/// rendre le bilan à l'application.
fn lancer_comme_la_boucle(app: &mut App) {
    let demande = app.commande_a_lancer.take().expect("commande confirmée");
    let bilan = commande::executer(&demande);
    app.commande_terminee(bilan);
}

#[test]
fn x_desinstalle_un_paquet_apres_confirmation_puis_propose_ses_traces_non_cochees() {
    // Préparer
    let (mut app, s) = banc();
    avec_sudo(&s, 0);
    choisir(&mut app, "GIMP");

    // Agir : x, la fenêtre de confirmation, Confirmer, la commande.
    touche(&mut app, KeyCode::Char('x'));
    let confirmation = rendu(&mut app);
    let Some(Fenetre::ConfirmerCommande { demande, .. }) = app.fenetre.clone() else {
        panic!("confirmation attendue");
    };
    app.confirmer_commande();
    lancer_comme_la_boucle(&mut app);
    app.fenetre = None;
    let apres = rendu(&mut app);

    // Vérifier
    assert_eq!(demande.arguments, ["sudo", "apt", "remove", "gimp"]);
    assert!(
        confirmation.contains("sudo apt remove gimp"),
        "{confirmation}"
    );
    assert!(app.panier.is_empty(), "les traces ne sont pas cochées");
    assert!(apres.contains("GIMP (désinstallé)"), "{apres}");
    assert!(apres.contains("[ ] ▲ ~/.config/GIMP"), "{apres}");
    assert!(apres.contains("[ ] ● ~/.cache/gimp"), "{apres}");
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .contains("sans être cochées"),
        "{:?}",
        app.message
    );
    // Et x de nouveau ne relance rien.
    touche(&mut app, KeyCode::Char('x'));
    assert!(app.fenetre.is_none());
    assert!(app.message.as_deref().unwrap().contains("déjà désinstallé"));
}

#[test]
fn un_paquet_dont_la_commande_echoue_n_est_pas_marque_desinstalle() {
    // Préparer : sudo refuse (mot de passe faux, ou « n » à apt).
    let (mut app, s) = banc();
    avec_sudo(&s, 1);
    choisir(&mut app, "GIMP");

    // Agir
    touche(&mut app, KeyCode::Char('x'));
    app.confirmer_commande();
    lancer_comme_la_boucle(&mut app);
    app.fenetre = None;
    let apres = rendu(&mut app);

    // Vérifier
    assert!(app.applis.desinstalles.is_empty());
    assert!(!apres.contains("désinstallé"), "{apres}");
}

#[test]
fn annuler_puis_une_autre_commande_ne_marque_pas_le_paquet() {
    // Préparer : x sur GIMP, puis Annuler.
    let (mut app, s) = banc();
    avec_sudo(&s, 0);
    choisir(&mut app, "GIMP");
    touche(&mut app, KeyCode::Char('x'));
    touche(&mut app, KeyCode::Esc);
    assert!(app.fenetre.is_none());

    // Agir : une autre commande réussie se termine.
    let autre = commande::Demande {
        nom: "Autre".into(),
        programme: s.racine().join("bin/apt"),
        arguments: vec!["apt".into(), "clean".into()],
        on_perd: String::new(),
        chemin: s.racine().to_path_buf(),
        taille_estimee: 0,
        reinstaller: None,
    };
    app.commande_terminee(commande::executer(&autre));

    // Vérifier
    assert!(app.applis.desinstalles.is_empty());
}

#[test]
fn x_sur_un_jeu_steam_ouvre_sa_desinstallation_dans_steam() {
    // Préparer : un faux xdg-open qui note ce qu'on lui demande.
    let (mut app, s) = banc();
    let note = s.racine().join("xdg-open.txt");
    executable(
        &s.racine().join("bin/xdg-open"),
        &format!("#!/bin/sh\necho \"$@\" > '{}'\n", note.display()),
    );
    app.session_graphique = true;
    app.applis.sous_onglet = SousOngletApplis::Jeux;
    choisir(&mut app, "Jeu Test");

    // Agir
    touche(&mut app, KeyCode::Char('x'));

    // Vérifier : pas de fenêtre (Steam demande lui-même), le lien ouvert.
    assert!(app.fenetre.is_none());
    assert!(app.message.as_deref().unwrap().contains("Steam s'ouvre"));
    let debut = Instant::now();
    while !note.exists() {
        assert!(
            debut.elapsed() < Duration::from_secs(5),
            "xdg-open pas lancé"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(
        std::fs::read_to_string(&note).unwrap().trim(),
        "steam://uninstall/10"
    );
}

#[test]
fn les_restes_steam_apparaissent_dans_les_jeux_et_vont_au_panier() {
    // Préparer
    let (mut app, s) = banc();
    app.applis.sous_onglet = SousOngletApplis::Jeux;
    choisir(&mut app, "Restes du jeu Steam 99");

    // Agir
    let texte = rendu(&mut app);
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier : le préfixe Proton (▲) et son cache de shaders (●).
    assert!(texte.contains("reste Steam"), "{texte}");
    assert!(texte.contains("sauvegardes"), "{texte}");
    let chemins = panier(&app, &s);
    assert_eq!(chemins.len(), 2, "{chemins:?}");
    assert!(chemins.iter().any(|c| c.ends_with("compatdata/99")));
    assert!(chemins.iter().any(|c| c.ends_with("shadercache/99")));
    let prefixe = app
        .panier
        .elements()
        .iter()
        .find(|e| e.chemin.ends_with("compatdata/99"))
        .unwrap();
    assert_eq!(prefixe.risque, Some(Risque::AVerifier));
}

#[test]
fn c_majuscule_copie_la_commande_de_desinstallation() {
    let (mut app, s) = banc();
    avec_sudo(&s, 0);
    choisir(&mut app, "GIMP");

    touche(&mut app, KeyCode::Char('C'));

    assert_eq!(app.a_copier, Some(vec!["sudo apt remove gimp".to_string()]));
    assert!(app.fenetre.is_none() && app.commande_a_lancer.is_none());
}

#[test]
fn les_restes_se_cochent_dossier_par_dossier_jamais_d_office() {
    // Préparer : un reste inventé, en configuration et en cache.
    let (mut app, s) = banc_avec(|s| {
        let h = s.home();
        ecrire(
            &h.join(".config/appli-z/reglages"),
            &vec![1u8; 2 * 1024 * 1024],
        );
        ecrire(&h.join(".cache/appli-z/x"), &vec![1u8; 1024 * 1024]);
    });
    app.applis.sous_onglet = SousOngletApplis::Restes;
    choisir(&mut app, "appli-z");
    let texte = rendu(&mut app);

    // Agir : Espace sur le reste, puis sur son premier dossier.
    touche(&mut app, KeyCode::Char(' '));
    let message = app.message.clone().unwrap();
    let vide = app.panier.is_empty();
    touche(&mut app, KeyCode::Right);
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier
    assert!(texte.contains("[Restes (1)]"), "{texte}");
    assert!(texte.contains("Modifié"), "{texte}");
    assert!(texte.contains("Supposé :"), "{texte}");
    assert!(texte.contains("aujourd'hui"), "{texte}");
    assert!(vide, "rien d'office");
    assert!(message.contains("un à un"), "{message}");
    let au_panier = panier(&app, &s);
    assert_eq!(au_panier.len(), 1, "{au_panier:?}");
    assert!(au_panier[0].contains("appli-z"), "{au_panier:?}");
    let element = &app.panier.elements()[0];
    assert_eq!(element.risque, Some(Risque::AVerifier));
}

#[test]
fn la_molette_deplace_la_selection_dans_la_liste() {
    use j_disk_doctor::ui::Cible;
    use ratatui::crossterm::event::{MouseEvent, MouseEventKind};
    let (mut app, _s) = banc();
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

    // Deux paquets : la molette s'arrête au dernier.
    molette(&mut app, MouseEventKind::ScrollDown);
    assert_eq!(app.applis.curseur().selection, 1);
    molette(&mut app, MouseEventKind::ScrollUp);
    assert_eq!(app.applis.curseur().selection, 0);
}

#[test]
fn un_message_de_liste_vide_coupe_garde_sa_marge_sur_chaque_ligne() {
    // Faux système sans paquet apportant de lanceur : le sous-onglet
    // Paquets (« ceux du menu ») est vide et son message, long, est coupé.
    let (mut app, _s) = banc_avec(|s| {
        for lanceurs in [
            "usr/share/applications",
            "var/lib/snapd/desktop/applications",
        ] {
            let _ = std::fs::remove_dir_all(s.racine().join(lanceurs));
        }
    });

    let ecran = rendu_de_taille(&mut app, 80, 24);

    let lignes: Vec<&str> = ecran
        .lines()
        .skip_while(|l| !l.contains("Aucun paquet n'apporte"))
        .take_while(|l| !l.trim_matches(|c| c == '│' || c == ' ').is_empty())
        .collect();
    assert!(
        lignes.len() >= 2,
        "le message devrait être coupé :\n{ecran}"
    );
    for ligne in lignes {
        assert!(
            ligne.starts_with("│ "),
            "ligne sans marge : « {ligne} »\n{ecran}"
        );
        assert!(
            !ligne.starts_with("│  "),
            "marge doublée : « {ligne} »\n{ecran}"
        );
    }
}

// --- Lecture en deux temps (AUDIT L6-7) -------------------------------------
// Le test tient le canal : il envoie l'inventaire sans mesure, puis les
// tailles quand il veut, comme le ferait un gros /opt lent à mesurer.

/// L'onglet ouvert, l'inventaire reçu sans la taille des installations à la
/// main ; trois applis à la main : Android Studio, editeur-b et l'AppImage
/// « outil » du faux système. Le canal reste au test pour envoyer les
/// tailles.
fn banc_en_deux_temps() -> (App, Systeme, Sender<MessageApplis>) {
    let systeme = construire();
    executable(
        &systeme.racine().join("opt/editeur-b/bin/editeur-b"),
        "#!/bin/sh\n",
    );
    let mut app = app_sur(&systeme);
    touche(&mut app, KeyCode::Char('9'));
    // Le canal du test remplace celui de la vraie lecture, qui s'arrête.
    let (envoi, reception) = channel();
    app.applis.recevoir(reception);
    let sources = systeme.sources();
    let inventaire = applis::inventorier_sans_mesure(&sources, &Regles::integrees(&sources.env));
    envoi.send(MessageApplis::Inventaire(inventaire)).unwrap();
    app.applis.relever();
    app.applis.sous_onglet = SousOngletApplis::Manuelles;
    (app, systeme, envoi)
}

/// Le rang de l'appli `nom` dans la liste « À la main ».
fn rang_manuelle(app: &App, nom: &str) -> usize {
    app.applis
        .liste(SousOngletApplis::Manuelles)
        .iter()
        .position(|a| a.nom == nom)
        .unwrap_or_else(|| panic!("{nom} absent"))
}

#[test]
fn l_inventaire_s_affiche_avant_la_mesure_des_installations_a_la_main() {
    // Préparer et agir : l'inventaire seul, aucune taille envoyée.
    let (mut app, _s, _envoi) = banc_en_deux_temps();
    let texte = rendu(&mut app);
    let petit = rendu_de_taille(&mut app, 80, 24);
    app.applis.sous_onglet = SousOngletApplis::Paquets;
    let paquets = rendu(&mut app);

    // Vérifier : les applis à la main sont là, leur taille annoncée à venir ;
    // les paquets sont déjà utilisables.
    assert_eq!(app.applis.mesure_en_cours(), Some((0, 3)));
    assert!(texte.contains("Applications · mesure : 0 sur 3"), "{texte}");
    assert!(texte.contains("Android Studio"), "{texte}");
    assert!(texte.contains("mesure…"), "{texte}");
    // Dans la fiche (la ligne peut se couper avant « mesure »).
    assert!(texte.contains("à la main · taille en cours de"), "{texte}");
    assert!(paquets.contains("GIMP"), "{paquets}");
    // Petit écran : l'avancement et « mesure… » restent lisibles.
    assert!(petit.contains("mesure : 0 sur 3"), "{petit}");
    assert!(petit.contains("mesure…"), "{petit}");
}

#[test]
fn espace_et_x_sur_une_appli_a_la_main_pas_encore_mesuree_sont_refuses() {
    // Préparer
    let (mut app, s, _envoi) = banc_en_deux_temps();
    choisir(&mut app, "Android Studio");

    // Agir : Espace et x sur l'appli, puis Espace sur sa première trace.
    touche(&mut app, KeyCode::Char(' '));
    let refus_espace = app.message.clone().unwrap();
    let panier_apres_espace = app.panier.len();
    touche(&mut app, KeyCode::Char('x'));
    let refus_x = app.message.clone().unwrap();
    touche(&mut app, KeyCode::Right);
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier : rien au panier pour l'appli, pas de fenêtre ; la trace,
    // elle, se coche déjà.
    assert_eq!(panier_apres_espace, 0, "{refus_espace}");
    assert!(
        refus_espace.contains("taille en cours de mesure (0 sur 3)"),
        "{refus_espace}"
    );
    assert!(refus_x.contains("taille en cours de mesure"), "{refus_x}");
    assert!(app.fenetre.is_none(), "x n'ouvre rien");
    let panier = panier(&app, &s);
    assert_eq!(panier.len(), 1, "{panier:?}");
    assert!(!panier[0].starts_with("opt/"), "{panier:?}");
}

#[test]
fn a_la_fin_de_la_mesure_la_liste_est_triee_et_la_selection_suit_son_appli() {
    // Préparer : Android Studio choisi et déplié, devant editeur-b (même
    // taille inconnue, tri par nom).
    let (mut app, _s, envoi) = banc_en_deux_temps();
    choisir(&mut app, "Android Studio");
    touche(&mut app, KeyCode::Right);
    let android = rang_manuelle(&app, "Android Studio");
    let editeur = rang_manuelle(&app, "editeur-b");
    assert!(android < editeur, "avant la mesure : par nom");

    // Agir : editeur-b mesure 5 Go, outil 4 Ko, Android Studio 1 Mo ; une
    // taille, puis les autres.
    let outil = rang_manuelle(&app, "outil");
    envoi
        .send(MessageApplis::Taille(
            SousOngletApplis::Manuelles,
            editeur,
            5_000_000_000,
        ))
        .unwrap();
    app.applis.relever();
    let en_cours = (
        app.applis.mesure_en_cours(),
        rang_manuelle(&app, "editeur-b"),
    );
    envoi
        .send(MessageApplis::Taille(
            SousOngletApplis::Manuelles,
            outil,
            4096,
        ))
        .unwrap();
    envoi
        .send(MessageApplis::Taille(
            SousOngletApplis::Manuelles,
            android,
            1_000_000,
        ))
        .unwrap();
    app.applis.relever();
    let texte = rendu(&mut app);

    // Vérifier : pas de tri pendant la mesure ; à la fin, le plus gros
    // d'abord, et Android Studio toujours choisi et déplié.
    assert_eq!(
        en_cours,
        (Some((1, 3)), editeur),
        "liste stable pendant la mesure"
    );
    assert_eq!(app.applis.mesure_en_cours(), None);
    assert_eq!(rang_manuelle(&app, "editeur-b"), 0);
    assert_eq!(rang_manuelle(&app, "Android Studio"), 1);
    assert_eq!(app.applis.selection().unwrap().nom, "Android Studio");
    assert!(
        app.applis.deplies[SousOngletApplis::Manuelles.rang()].contains(&1),
        "Android Studio reste déplié"
    );
    assert!(!texte.contains("mesure…"), "{texte}");
    assert!(!texte.contains("Applications · mesure"), "{texte}");
}

#[test]
fn une_mesure_interrompue_est_annoncee_et_l_appli_reste_hors_du_panier() {
    // Préparer
    let (mut app, _s, envoi) = banc_en_deux_temps();
    choisir(&mut app, "Android Studio");

    // Agir : le fil s'arrête sans avoir rien mesuré.
    drop(envoi);
    app.applis.relever();
    touche(&mut app, KeyCode::Char(' '));

    // Vérifier
    let message = app.message.clone().unwrap();
    assert_eq!(app.applis.mesure_en_cours(), None);
    assert_eq!(app.panier.len(), 0, "{message}");
    assert!(message.contains("mesure interrompue"), "{message}");
    assert!(message.contains("a : relire"), "{message}");
}

/// Paquets mesurés après coup (logiciels Homebrew, applis macOS, D-112) :
/// triés à la fin de la mesure, le marquage « désinstallé » suivant son
/// paquet.
#[test]
fn les_paquets_mesures_apres_coup_sont_tries_et_restent_marques() {
    // Préparer : une formule Homebrew (Linux), à mesurer ; gimp marqué
    // désinstallé pendant la mesure.
    let systeme = construire();
    ecrire(
        &systeme
            .racine()
            .join("home/linuxbrew/.linuxbrew/Cellar/outil-h/1.0/INSTALL_RECEIPT.json"),
        b"{\"installed_on_request\":true}",
    );
    let mut app = app_sur(&systeme);
    touche(&mut app, KeyCode::Char('9'));
    let (envoi, reception) = channel();
    app.applis.recevoir(reception);
    let sources = systeme.sources();
    let inventaire = applis::inventorier_sans_mesure(&sources, &Regles::integrees(&sources.env));
    envoi.send(MessageApplis::Inventaire(inventaire)).unwrap();
    app.applis.relever();
    let rang = |app: &App, id: &str| {
        app.applis
            .liste(SousOngletApplis::Paquets)
            .iter()
            .position(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id} absent"))
    };
    let outil = rang(&app, "outil-h");
    let a_la_main = app.applis.liste(SousOngletApplis::Manuelles).len();
    let avant = app.applis.mesure_en_cours();
    app.applis.desinstalles.insert(rang(&app, "gimp"));

    // Agir : la formule mesure 9 Go, les installations à la main ensuite.
    envoi
        .send(MessageApplis::Taille(
            SousOngletApplis::Paquets,
            outil,
            9_000_000_000,
        ))
        .unwrap();
    for (i, _) in app
        .applis
        .liste(SousOngletApplis::Manuelles)
        .iter()
        .enumerate()
    {
        envoi
            .send(MessageApplis::Taille(SousOngletApplis::Manuelles, i, 10))
            .unwrap();
    }
    app.applis.relever();

    // Vérifier : la formule comptait dans la mesure, passe en tête, et
    // gimp reste marqué.
    assert_eq!(avant, Some((0, a_la_main + 1)), "à la main et la formule");
    assert_eq!(app.applis.mesure_en_cours(), None);
    assert_eq!(rang(&app, "outil-h"), 0);
    assert!(
        app.applis.desinstalles.contains(&rang(&app, "gimp")),
        "{:?}",
        app.applis.desinstalles
    );
    assert_eq!(app.applis.desinstalles.len(), 1);
}

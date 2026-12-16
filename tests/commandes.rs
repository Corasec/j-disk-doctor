//! Tests de la commande officielle lancée depuis l'outil (E3-7, D-13).
//!
//! Aucune vraie commande système : un faux programme dans un dossier jetable.

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use j_disk_doctor::commande;
use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::journal::Resultat;
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::{App, Config, Fenetre, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

struct Banc {
    app: App,
    _home: TempDir,
    _donnees: TempDir,
    _bin: TempDir,
}

/// Un dossier personnel scanné avec un cache `~/.cache/outil` que la règle
/// nettoie par la commande `outil-nettoie --tout`. `integree` : la règle
/// est-elle « fournie » ? `script` : le contenu du faux programme.
fn banc(integree: bool, script: &str) -> Banc {
    let home = TempDir::new().unwrap();
    let h = home.path();
    fs::create_dir_all(h.join(".cache/outil")).unwrap();
    File::create(h.join(".cache/outil/donnees"))
        .unwrap()
        .write_all(&vec![1; 2 * 1024 * 1024])
        .unwrap();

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

    let bin = TempDir::new().unwrap();
    let programme = bin.path().join("outil-nettoie");
    fs::write(&programme, script).unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();

    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        // Un rescan éventuel ne lit que le dossier jetable.
        racine_scan: Some(h.to_path_buf()),
    });
    let texte = r#"
[[regle]]
id = "outil-cache"
nom = "Cache de l'outil"
famille = "Dev"
chemins = ["~/.cache/outil"]
risque = "regenerable"
c_est_quoi = "Fichiers téléchargés par l'outil."
on_perd = "Rien."
methode = "commande"
commande = ["outil-nettoie", "--tout"]
"#;
    let mut regles = analyser(texte, "test.toml", &Environnement::depuis(h, |_| None)).unwrap();
    regles[0].integree = integree;
    let mut toutes = Regles::default();
    toutes.ajouter(regles);
    app.regles = toutes;
    app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    app.charger_index();
    // L'onglet Caches, sur le cache de l'outil.
    touche(&mut app, KeyCode::Char('4'));
    Banc {
        app,
        _home: home,
        _donnees: donnees,
        _bin: bin,
    }
}

const REUSSIT: &str = "#!/bin/sh\nexit 0\n";

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    rendu_de_taille(app, 110, 30)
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

/// Ce que fait la boucle principale : lancer la commande confirmée, puis
/// rendre le bilan à l'application (sans mettre de terminal en pause).
fn lancer_comme_la_boucle(app: &mut App) {
    let demande = app.commande_a_lancer.take().expect("commande confirmée");
    let bilan = commande::executer(&demande);
    app.commande_terminee(bilan);
}

#[test]
fn x_propose_la_commande_exacte_avec_annuler_choisi() {
    let mut banc = banc(true, REUSSIT);

    let avant = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('x'));
    let texte = rendu(&mut banc.app);

    assert!(avant.contains("x lancer la commande…"), "{avant}");
    assert!(avant.contains("x : lancer la commande"), "{avant}");
    assert!(texte.contains("$ outil-nettoie --tout"), "{texte}");
    assert!(texte.contains("rien ne passe par la corbeille"), "{texte}");
    assert!(matches!(
        banc.app.fenetre,
        Some(Fenetre::ConfirmerCommande {
            confirmer_choisi: false,
            ..
        })
    ));
}

#[test]
fn entree_seule_annule_et_ne_lance_rien() {
    let mut banc = banc(true, REUSSIT);
    touche(&mut banc.app, KeyCode::Char('x'));

    touche(&mut banc.app, KeyCode::Enter);

    assert_eq!(banc.app.fenetre, None);
    assert_eq!(banc.app.commande_a_lancer, None);
}

#[test]
fn une_commande_confirmee_est_lancee_notee_au_journal_et_resumee() {
    let mut banc = banc(true, REUSSIT);
    touche(&mut banc.app, KeyCode::Char('x'));
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    assert_eq!(banc.app.fenetre, None, "la fenêtre se ferme avant la pause");
    lancer_comme_la_boucle(&mut banc.app);
    let texte = rendu(&mut banc.app);

    assert!(texte.contains("Commande terminée"), "{texte}");
    assert!(texte.contains("Espace gagné sur la partition"), "{texte}");
    let entree = &banc.app.journal[0];
    assert_eq!(entree.action, "commande");
    assert!(entree.chemin.ends_with(".cache/outil"));
    assert_eq!(entree.resultat, Resultat::Fait { destination: None });
    // E3-11 : le texte exact de la commande lancée.
    assert_eq!(entree.commande.as_deref(), Some("outil-nettoie --tout"));
}

#[test]
fn l_onglet_journal_montre_la_commande_sous_son_action() {
    // Préparer : une commande lancée
    let mut banc = banc(true, REUSSIT);
    touche(&mut banc.app, KeyCode::Char('x'));
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);
    lancer_comme_la_boucle(&mut banc.app);
    touche(&mut banc.app, KeyCode::Esc);

    // Agir : ouvrir le Journal
    touche(&mut banc.app, KeyCode::Char('8'));

    // Vérifier : à toutes les tailles, la ligne « $ … » suit l'action
    for (largeur, hauteur) in [(80, 24), (120, 32), (200, 50)] {
        let texte = rendu_de_taille(&mut banc.app, largeur, hauteur);
        let lignes: Vec<&str> = texte.lines().collect();
        let action = lignes
            .iter()
            .position(|l| l.contains("commande"))
            .unwrap_or_else(|| panic!("{largeur}×{hauteur}\n{texte}"));
        assert!(
            lignes[action + 1].contains("$ outil-nettoie --tout"),
            "{largeur}×{hauteur}\n{texte}"
        );
    }
}

#[test]
fn un_echec_est_dit_et_note_avec_son_code() {
    let mut banc = banc(true, "#!/bin/sh\nexit 3\n");
    touche(&mut banc.app, KeyCode::Char('x'));
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    lancer_comme_la_boucle(&mut banc.app);
    let texte = rendu(&mut banc.app);

    assert!(texte.contains("a échoué (code 3)"), "{texte}");
    match &banc.app.journal[0].resultat {
        Resultat::Refuse { raison } => assert!(raison.contains("code 3"), "{raison}"),
        autre => panic!("{autre:?}"),
    }
    // La commande est notée aussi quand elle échoue.
    assert_eq!(
        banc.app.journal[0].commande.as_deref(),
        Some("outil-nettoie --tout")
    );
}

#[test]
fn la_commande_d_une_regle_personnelle_reste_a_lancer_soi_meme() {
    let mut banc = banc(false, REUSSIT);

    let fiche = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('x'));

    assert_eq!(banc.app.fenetre, None);
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("règle personnelle")
    );
    assert!(fiche.contains("à lancer vous-même"), "{fiche}");
}

#[test]
fn un_programme_absent_est_signale_sans_ouvrir_de_fenetre() {
    let mut banc = banc(true, REUSSIT);
    banc.app.chemins_programmes = Some(Path::new("/dossier-inexistant-jdd").into());

    touche(&mut banc.app, KeyCode::Char('x'));

    assert_eq!(banc.app.fenetre, None);
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("« outil-nettoie » n'est pas installé")
    );
}

#[test]
fn depuis_le_bilan_r_relance_un_scan() {
    let mut banc = banc(true, REUSSIT);
    touche(&mut banc.app, KeyCode::Char('x'));
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);
    lancer_comme_la_boucle(&mut banc.app);

    touche(&mut banc.app, KeyCode::Char('r'));

    assert_eq!(banc.app.fenetre, None);
    assert!(banc.app.scan.is_some());
    banc.app.arreter();
}

// --- Copier la commande (E3-10) ---------------------------------------------------

#[test]
fn c_majuscule_copie_la_commande_d_une_regle_personnelle() {
    // Préparer : une règle personnelle, que l'outil ne lance pas (S-15)
    let mut banc = banc(false, REUSSIT);
    let avant = rendu(&mut banc.app);

    // Agir
    touche(&mut banc.app, KeyCode::Char('C'));

    // Vérifier : la commande exacte attend la boucle principale, aucune
    // fenêtre ne s'ouvre et rien n'est lancé
    assert_eq!(
        banc.app.a_copier,
        Some(vec!["outil-nettoie --tout".to_string()])
    );
    assert_eq!(banc.app.fenetre, None);
    assert!(banc.app.commande_a_lancer.is_none());
    assert!(avant.contains("C copier la commande"), "{avant}");
    assert!(avant.contains("C pour la"), "{avant}"); // (la fiche replie la suite)
}

#[test]
fn le_refus_de_x_dit_comment_copier_la_commande() {
    let mut banc = banc(false, REUSSIT);

    touche(&mut banc.app, KeyCode::Char('x'));

    let message = banc.app.message.as_deref().unwrap();
    assert!(message.contains("C pour la copier"), "{message}");
    assert!(message.contains("outil-nettoie --tout"), "{message}");
}

#[test]
fn c_majuscule_copie_aussi_depuis_la_fenetre_de_confirmation() {
    let mut banc = banc(true, REUSSIT);
    touche(&mut banc.app, KeyCode::Char('x'));
    let fenetre = rendu(&mut banc.app);

    touche(&mut banc.app, KeyCode::Char('C'));

    assert!(fenetre.contains("[Copier]"), "{fenetre}");
    assert_eq!(
        banc.app.a_copier,
        Some(vec!["outil-nettoie --tout".to_string()])
    );
    // La fenêtre reste ouverte et rien n'est lancé.
    assert!(matches!(
        banc.app.fenetre,
        Some(Fenetre::ConfirmerCommande { .. })
    ));
    assert!(banc.app.commande_a_lancer.is_none());
}

#[test]
fn sans_commande_c_majuscule_le_dit_sans_rien_copier() {
    let mut banc = banc(true, REUSSIT);
    touche(&mut banc.app, KeyCode::Char('8')); // Journal : pas de commande

    let texte = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('C'));

    assert!(!texte.contains("C copier"), "{texte}");
    assert_eq!(banc.app.a_copier, None);
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("Rien à copier")
    );
}

#[test]
fn la_copie_passe_par_le_presse_papiers_et_le_message_le_dit() {
    // Préparer : un faux wl-copy dans le dossier des programmes du banc
    use j_disk_doctor::presse_papiers::{self, Environnement as Env, Issue};
    let mut banc = banc(false, REUSSIT);
    let bin = banc._bin.path();
    let recu = bin.join("recu");
    let wl_copy = bin.join("wl-copy");
    fs::write(&wl_copy, format!("#!/bin/sh\ncat > '{}'\n", recu.display())).unwrap();
    fs::set_permissions(&wl_copy, fs::Permissions::from_mode(0o755)).unwrap();
    touche(&mut banc.app, KeyCode::Char('C'));

    // Agir : ce que fait la boucle principale
    let lignes = banc.app.a_copier.take().unwrap();
    let env = Env {
        wayland: true,
        x11: false,
        ssh: false,
        vte: false,
        mac: false,
        path: bin.as_os_str().to_owned(),
    };
    let issue = presse_papiers::copier(&lignes, &env, &mut Vec::new());

    // Vérifier
    assert_eq!(issue, Ok(Issue::Copiee("wl-copy")));
    assert_eq!(fs::read_to_string(recu).unwrap(), "outil-nettoie --tout");
    assert_eq!(
        presse_papiers::message(&issue, &lignes),
        "Commande copiée (wl-copy) : outil-nettoie --tout"
    );
}

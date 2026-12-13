//! Préférences retenues d'une session à l'autre (E9-9) et fenêtre
//! Réglages. Chaque test a son dossier de configuration jetable ; aucune
//! préférence réelle n'est lue ni écrite.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use j_disk_doctor::preferences;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::explorateur::Tri;
use j_disk_doctor::ui::onglet_docker::SousOngletDocker;
use j_disk_doctor::ui::theme::Theme;
use j_disk_doctor::ui::{Action, App, Cible, Fenetre, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Une session de `jdd` qui lit ses préférences dans `config`.
fn session(config: &Path) -> App {
    let mut app = App::default();
    app.charger_preferences(preferences::chemin(config));
    app
}

/// `g` dans l'onglet Docker (sous-onglet Images) : un tag gardé de plus.
/// L'onglet est ouvert sans interroger le moteur de la machine.
fn tag_de_plus(app: &mut App) {
    app.onglet_actif = Onglet::Docker;
    app.docker.sous_onglet = SousOngletDocker::Images;
    touche(app, KeyCode::Char('g'));
}

fn fichier(config: &Path) -> PathBuf {
    preferences::chemin(config)
}

fn ecrire(config: &Path, texte: &str) {
    let chemin = fichier(config);
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, texte).unwrap();
}

fn lire(config: &Path) -> String {
    fs::read_to_string(fichier(config)).unwrap()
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

fn cliquer(app: &mut App, cible: Cible) {
    let rect = app
        .zones
        .rect_de(cible)
        .unwrap_or_else(|| panic!("{cible:?} absent de l'écran"));
    app.gerer_souris(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn sans_fichier_les_valeurs_par_defaut_et_rien_n_est_ecrit() {
    // Préparer
    let config = tempfile::tempdir().unwrap();

    // Agir
    let mut app = session(config.path());
    touche(&mut app, KeyCode::Down);

    // Vérifier
    assert!(app.defilement_horizontal);
    assert_eq!(app.docker.garder, 1);
    assert_eq!(app.docker.jours_cache, 7);
    assert_eq!(app.message, None);
    assert!(
        !fichier(config.path()).exists(),
        "rien n'a changé : pas de fichier"
    );
}

#[test]
fn un_reglage_change_est_retrouve_a_la_session_suivante() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());

    // Agir : fenêtre Réglages, cinquième ligne (tri de l'Explorateur).
    touche(&mut app, KeyCode::Char(','));
    for _ in 0..4 {
        touche(&mut app, KeyCode::Down);
    }
    touche(&mut app, KeyCode::Enter);
    let suivante = session(config.path());

    // Vérifier
    assert_eq!(app.explorateur.tri, Tri::Nom);
    assert!(lire(config.path()).contains("tri = \"nom\""));
    assert_eq!(suivante.explorateur.tri, Tri::Nom);
    assert_eq!(suivante.message, None);
}

#[test]
fn la_touche_d_un_onglet_enregistre_aussi() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());

    // Agir : `g` dans l'onglet Docker.
    tag_de_plus(&mut app);

    // Vérifier
    assert_eq!(app.docker.garder, 2);
    assert_eq!(session(config.path()).docker.garder, 2);
}

#[test]
fn le_fichier_ecrit_explique_ses_cles_et_porte_sa_version() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());

    // Agir : la troisième ligne (défilement des noms coupés).
    touche(&mut app, KeyCode::Char(','));
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Enter);
    let texte = lire(config.path());

    // Vérifier
    assert!(
        texte.starts_with("# Préférences de J Disk Doctor"),
        "{texte}"
    );
    assert!(texte.contains("version = 1"), "{texte}");
    assert!(
        texte.contains(
            "[affichage]\ndefilement_horizontal = false\nlangue = \"auto\"\ntheme = \"auto\""
        ),
        "{texte}"
    );
    assert!(
        texte.contains("[docker]\nretention_cache_jours = 7\ntags_gardes = 1"),
        "{texte}"
    );
}

#[test]
fn un_fichier_abime_n_est_jamais_reecrit() {
    // Préparer : un crochet oublié à la ligne 3.
    let config = tempfile::tempdir().unwrap();
    let abime = "version = 1\n[docker]\ntags_gardes = 3\n[explorateur\n";
    ecrire(config.path(), abime);

    // Agir
    let mut app = session(config.path());
    let au_lancement = app.message.clone().unwrap();
    app.message = None;
    tag_de_plus(&mut app);

    // Vérifier : valeurs par défaut, la ligne fautive est donnée, le
    // fichier est intact et l'échec est dit.
    assert!(
        au_lancement.contains("Préférences illisibles (ligne 4 : syntaxe TOML incorrecte"),
        "{au_lancement}"
    );
    assert_eq!(
        app.docker.garder, 2,
        "1 par défaut (le 3 du fichier abîmé n'est pas lu), puis `g`"
    );
    assert_eq!(lire(config.path()), abime);
    let message = app.message.clone().unwrap();
    assert!(message.contains("Réglage non enregistré"), "{message}");
    assert!(message.contains("pas modifié"), "{message}");
}

#[test]
fn une_valeur_hors_bornes_reprend_sa_valeur_par_defaut_seule() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "[docker]\ntags_gardes = 300\nretention_cache_jours = 30\n",
    );

    // Agir
    let app = session(config.path());

    // Vérifier
    assert_eq!(app.docker.garder, 1, "300 : hors de 1 à 20");
    assert_eq!(app.docker.jours_cache, 30, "l'autre clé est gardée");
    let message = app.message.unwrap();
    assert!(message.contains("docker.tags_gardes"), "{message}");
    assert!(message.contains("1 à 20"), "{message}");
}

#[test]
fn une_valeur_du_mauvais_type_ou_non_proposee_est_signalee() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "[explorateur]\ndetaille = \"oui\"\ntri = \"taile\"\n",
    );

    // Agir
    let app = session(config.path());

    // Vérifier
    assert!(!app.explorateur.detaille);
    assert_eq!(app.explorateur.tri, Tri::Taille);
    let message = app.message.unwrap();
    assert!(message.contains("explorateur.detaille"), "{message}");
    assert!(message.contains("(+1 autre)"), "{message}");
}

#[test]
fn une_valeur_hors_du_cycle_mais_dans_les_bornes_est_acceptee() {
    // Préparer : 4 tags, que `g` ne propose pas.
    let config = tempfile::tempdir().unwrap();
    ecrire(config.path(), "[docker]\ntags_gardes = 4\n");
    let mut app = session(config.path());

    // Agir : fenêtre Réglages, ligne des tags.
    touche(&mut app, KeyCode::Char(','));
    let avant = app.docker.garder;
    let ligne = j_disk_doctor::ui::reglages::Reglage::TOUS
        .iter()
        .position(|r| *r == j_disk_doctor::ui::reglages::Reglage::DockerTags)
        .unwrap();
    touche(&mut app, KeyCode::Home);
    for _ in 0..ligne {
        touche(&mut app, KeyCode::Down);
    }
    touche(&mut app, KeyCode::Enter);

    // Vérifier
    assert_eq!(avant, 4);
    assert_eq!(app.docker.garder, 5, "la valeur proposée suivante");
}

#[test]
fn les_cles_inconnues_sont_signalees_puis_gardees() {
    // Préparer : une faute de frappe et une section d'une version future.
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "[docker]\ntags_garde = 2\n\n[futur]\noption = true\n",
    );
    let mut app = session(config.path());
    let message = app.message.clone().unwrap();

    // Agir
    tag_de_plus(&mut app);
    let texte = lire(config.path());

    // Vérifier
    assert!(
        message.contains("clé inconnue « docker.tags_garde »"),
        "{message}"
    );
    assert!(texte.contains("tags_garde = 2"), "{texte}");
    assert!(texte.contains("[futur]\noption = true"), "{texte}");
}

#[test]
fn un_fichier_d_une_version_plus_recente_est_lu_quand_meme() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    ecrire(config.path(), "version = 2\n[docker]\ntags_gardes = 3\n");

    // Agir
    let app = session(config.path());

    // Vérifier
    assert_eq!(app.docker.garder, 3);
    let message = app.message.unwrap();
    assert!(message.contains("version plus récente"), "{message}");
}

#[test]
fn un_dossier_non_modifiable_est_signale_une_fois_et_le_reglage_reste_valable() {
    // Préparer : le dossier de configuration est en lecture seule.
    if rustix::process::geteuid().is_root() {
        return; // root écrit partout : rien à vérifier.
    }
    let config = tempfile::tempdir().unwrap();
    fs::set_permissions(config.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let mut app = session(config.path());

    // Agir : deux changements.
    tag_de_plus(&mut app);
    let premier = app.message.take();
    tag_de_plus(&mut app);
    let second = app.message.take();
    fs::set_permissions(config.path(), fs::Permissions::from_mode(0o700)).unwrap();

    // Vérifier
    assert!(
        premier
            .as_deref()
            .unwrap_or_default()
            .contains("Réglage non enregistré"),
        "{premier:?}"
    );
    assert_eq!(second, None, "signalé une seule fois");
    assert!(app.erreur_preferences.is_some());
    assert_eq!(app.docker.garder, 3, "les réglages restent valables");
}

#[test]
fn l_ecriture_garde_le_lien_symbolique_les_droits_et_ne_laisse_rien_trainer() {
    // Préparer : le fichier est un lien vers un autre dossier (dépôt de
    // fichiers de configuration), en 0600.
    let config = tempfile::tempdir().unwrap();
    let depot = tempfile::tempdir().unwrap();
    let vrai = depot.path().join("preferences.toml");
    fs::write(&vrai, "[docker]\ntags_gardes = 2\n").unwrap();
    fs::set_permissions(&vrai, fs::Permissions::from_mode(0o600)).unwrap();
    let lien = fichier(config.path());
    fs::create_dir_all(lien.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&vrai, &lien).unwrap();
    let mut app = session(config.path());

    // Agir
    tag_de_plus(&mut app);

    // Vérifier
    assert!(
        fs::symlink_metadata(&lien)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let texte = fs::read_to_string(&vrai).unwrap();
    assert!(texte.contains("tags_gardes = 3"), "{texte}");
    let mode = fs::metadata(&vrai).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let restes: Vec<_> = fs::read_dir(depot.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(restes, ["preferences.toml"], "pas de fichier provisoire");
}

#[test]
fn la_fenetre_reglages_s_ouvre_par_la_barre_et_montre_le_fichier() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());
    rendu(&mut app);

    // Agir
    cliquer(&mut app, Cible::Action(Action::OuvrirReglages));
    let texte = rendu(&mut app);

    // Vérifier
    assert!(matches!(
        app.fenetre,
        Some(Fenetre::Reglages { selection: 0 })
    ));
    assert!(texte.contains(" Réglages "), "{texte}");
    assert!(texte.contains("Docker · tags gardés par dépôt"), "{texte}");
    assert!(texte.contains("‹ activé ›"), "{texte}");
    assert!(texte.contains("preferences.toml"), "{texte}");
    assert!(
        texte.contains("Enregistré dès qu'un réglage change"),
        "{texte}"
    );
}

#[test]
fn a_80_colonnes_le_titre_des_exclusions_passe_a_la_ligne_sans_etre_coupe() {
    // AUDIT A-10
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());
    rendu_de_taille(&mut app, 80, 24);
    cliquer(&mut app, Cible::Action(Action::OuvrirReglages));

    let texte = rendu_de_taille(&mut app, 80, 24);

    let debut = texte
        .lines()
        .position(|l| l.contains("Exclusions des scans"))
        .unwrap_or_else(|| panic!("{texte}"));
    let deux: String = texte.lines().skip(debut).take(2).collect();
    assert!(deux.contains("dossiers jamais"), "{texte}");
    assert!(
        deux.contains("Explorateur)"),
        "fin de la phrase visible : {texte}"
    );
}

#[test]
fn un_clic_sur_un_reglage_le_change_et_echap_ferme() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());
    touche(&mut app, KeyCode::Char(','));
    rendu(&mut app);

    // Agir : la ligne des tags Docker (10e).
    cliquer(&mut app, Cible::LigneReglage(9));
    let apres_clic = app.docker.garder;
    let texte = rendu(&mut app);
    touche(&mut app, KeyCode::Esc);

    // Vérifier
    assert_eq!(apres_clic, 2);
    assert!(texte.contains("‹ 2 ›"), "{texte}");
    assert!(session(config.path()).docker.garder == 2, "enregistré");
    assert_eq!(app.fenetre, None);
}

#[test]
fn le_defilement_desactive_ne_decale_plus_et_le_dit() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "[affichage]\ndefilement_horizontal = false\n",
    );
    let mut app = session(config.path());

    // Agir
    app.gerer_touche(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT));

    // Vérifier
    assert_eq!(app.decalage, 0);
    let message = app.message.unwrap();
    assert!(message.contains("Réglages"), "{message}");
}

#[test]
fn le_theme_se_choisit_dans_les_reglages_et_se_retrouve_a_la_session_suivante() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());

    // Agir : première ligne, trois fois (automatique → sombre → clair →
    // sans couleur), puis une session suivante.
    touche(&mut app, KeyCode::Char(','));
    touche(&mut app, KeyCode::Enter);
    touche(&mut app, KeyCode::Enter);
    let en_clair = (app.palette.theme, rendu(&mut app));
    touche(&mut app, KeyCode::Enter);
    let suivante = session(config.path());

    // Vérifier
    assert_eq!(en_clair.0, Theme::Clair);
    assert!(en_clair.1.contains("‹ clair ›"), "{}", en_clair.1);
    assert_eq!(app.palette.theme, Theme::SansCouleur);
    assert!(lire(config.path()).contains("theme = \"sans_couleur\""));
    assert_eq!(suivante.palette.theme, Theme::SansCouleur);
}

#[test]
fn no_color_retire_les_couleurs_en_automatique_et_le_dit() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());

    // Agir
    app.no_color = true;
    app.appliquer_theme();
    touche(&mut app, KeyCode::Char(','));
    let texte = rendu(&mut app);

    // Vérifier
    assert_eq!(app.palette.theme, Theme::SansCouleur);
    assert!(texte.contains("NO_COLOR"), "{texte}");
    assert!(!app.doit_interroger_le_terminal());
}

#[test]
fn un_theme_inconnu_dans_le_fichier_reprend_l_automatique_avec_un_message() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "version = 1\n[affichage]\ntheme = \"violet\"\n",
    );

    // Agir
    let app = session(config.path());

    // Vérifier
    assert_eq!(app.choix_theme, preferences::ChoixTheme::Automatique);
    assert!(
        app.message
            .as_deref()
            .unwrap_or("")
            .contains("affichage.theme"),
        "{:?}",
        app.message
    );
}

#[test]
fn le_reglage_langue_passe_d_automatique_au_francais_puis_a_l_anglais() {
    // Préparer : une session dont l'environnement est en anglais.
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());
    app.langue_environnement = Langue::Anglais;
    touche(&mut app, KeyCode::Char(','));
    let automatique = rendu(&mut app);

    // Agir : deuxième ligne (langue), deux fois.
    touche(&mut app, KeyCode::Down);
    touche(&mut app, KeyCode::Enter);
    let francais = (textes::langue(), rendu(&mut app));
    touche(&mut app, KeyCode::Enter);
    let anglais = (textes::langue(), rendu(&mut app));
    let suivante = session(config.path());
    // Les autres tests de ce fichier restent en français.
    textes::pour_ce_fil(None);

    // Vérifier
    assert!(
        automatique.contains("automatique (English)"),
        "{automatique}"
    );
    assert_eq!(francais.0, Langue::Francais);
    assert!(francais.1.contains("‹ français ›"), "{}", francais.1);
    assert_eq!(anglais.0, Langue::Anglais);
    assert!(anglais.1.contains("English"), "{}", anglais.1);
    assert!(lire(config.path()).contains("langue = \"en\""));
    assert_eq!(suivante.choix_langue, preferences::ChoixLangue::Anglais);
}

#[test]
fn une_langue_inconnue_dans_le_fichier_reprend_automatique_avec_un_message() {
    // Préparer
    let config = tempfile::tempdir().unwrap();
    ecrire(config.path(), "[affichage]\nlangue = \"de\"\n");

    // Agir
    let app = session(config.path());

    // Vérifier
    assert_eq!(app.choix_langue, preferences::ChoixLangue::Automatique);
    let message = app.message.unwrap_or_default();
    assert!(message.contains("langue"), "{message}");
}

/// Va à la ligne `reglage` de la fenêtre Réglages (ouverte) et la change.
fn changer_dans_les_reglages(app: &mut App, reglage: j_disk_doctor::ui::reglages::Reglage) {
    let ligne = j_disk_doctor::ui::reglages::Reglage::TOUS
        .iter()
        .position(|r| *r == reglage)
        .unwrap();
    touche(app, KeyCode::Home);
    for _ in 0..ligne {
        touche(app, KeyCode::Down);
    }
    touche(app, KeyCode::Enter);
}

#[test]
fn le_seuil_d_alerte_se_lit_se_change_et_s_enregistre() {
    use j_disk_doctor::ui::reglages::Reglage;
    // Préparer : un seuil écrit à la main.
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "[alerte]\npourcent_libre = 15\ngo_libres = 7\n",
    );
    let mut app = session(config.path());
    assert_eq!((app.alerte_pourcent, app.alerte_go), (15, 7));

    // Agir : Réglages, chaque ligne de l'alerte une fois.
    touche(&mut app, KeyCode::Char(','));
    changer_dans_les_reglages(&mut app, Reglage::AlertePourcent);
    changer_dans_les_reglages(&mut app, Reglage::AlerteGo);

    // Vérifier : la valeur proposée suivante (7 Go, écrit à la main, passe
    // à 10), enregistrée aussitôt.
    assert_eq!((app.alerte_pourcent, app.alerte_go), (20, 10));
    let texte = lire(config.path());
    assert!(texte.contains("pourcent_libre = 20"), "{texte}");
    assert!(texte.contains("go_libres = 10"), "{texte}");
}

#[test]
fn le_seuil_d_alerte_tourne_en_boucle_dans_les_reglages() {
    use j_disk_doctor::ui::reglages::Reglage;
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());
    touche(&mut app, KeyCode::Char(','));

    // 10 → 15 → 20 → 25 → 5 → 10
    let mut vus = Vec::new();
    for _ in 0..5 {
        changer_dans_les_reglages(&mut app, Reglage::AlertePourcent);
        vus.push(app.alerte_pourcent);
    }

    assert_eq!(vus, [15, 20, 25, 5, 10]);
}

#[test]
fn un_seuil_d_alerte_hors_bornes_reprend_sa_valeur_par_defaut() {
    let config = tempfile::tempdir().unwrap();
    ecrire(
        config.path(),
        "[alerte]\npourcent_libre = 0\ngo_libres = 5\n",
    );

    let chargement = preferences::charger(&fichier(config.path()));

    assert_eq!(chargement.preferences.alerte_pourcent, 10);
    assert_eq!(chargement.preferences.alerte_go, 5);
    assert_eq!(chargement.avertissements.len(), 1);
    assert!(
        chargement.avertissements[0].contains("alerte.pourcent_libre"),
        "{:?}",
        chargement.avertissements
    );
}

#[test]
fn les_reglages_montrent_le_seuil_d_alerte() {
    let config = tempfile::tempdir().unwrap();
    let mut app = session(config.path());
    touche(&mut app, KeyCode::Char(','));

    let ecran = rendu_de_taille(&mut app, 110, 40);

    assert!(ecran.contains("Alerte disque plein"), "{ecran}");
    assert!(ecran.contains("espace libre sous"), "{ecran}");
    assert!(ecran.contains("‹ 10 % ›"), "{ecran}");
    assert!(ecran.contains("‹ 5,0 Go ›"), "{ecran}");
}

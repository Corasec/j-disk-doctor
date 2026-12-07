//! Tests de l'onglet Doublons : recherche, groupes, exemplaire gardé, panier.
//!
//! Un faux dossier personnel jetable, scanné ; rien d'autre n'est touché.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::{App, Config, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const MO: usize = 1024 * 1024;

fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

struct Banc {
    app: App,
    home: TempDir,
    _donnees: TempDir,
}

impl Banc {
    fn chemin(&self, relatif: &str) -> PathBuf {
        self.home.path().join(relatif)
    }
}

/// Trois copies d'une photo de 2 Mo, plus un fichier de même taille au
/// contenu différent.
fn banc() -> Banc {
    // Nom visible : `TempDir::new()` donnerait `/tmp/.tmpXXXX`, un dossier
    // caché, que la recherche écarte (données d'application).
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    let photo: Vec<u8> = (0..2 * MO).map(|i| (i % 253) as u8).collect();
    ecrire(&h.join("Images/photo.raw"), &photo);
    ecrire(&h.join("Downloads/photo.raw"), &photo);
    ecrire(&h.join("Downloads/vieux/photo (1).raw"), &photo);
    ecrire(&h.join("Documents/autre.raw"), &vec![7; 2 * MO]);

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
    app.regles = Default::default();
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        montages: Vec::new(),
    });
    app.charger_index();
    Banc {
        app,
        home,
        _donnees: donnees,
    }
}

fn touche(app: &mut App, code: KeyCode) {
    app.gerer_touche(KeyEvent::new(code, KeyModifiers::NONE));
}

fn rendu(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(110, 24)).unwrap();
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

/// Le texte de la fiche (colonne de droite), lignes recollées et espaces
/// retirés : un chemin renvoyé à la ligne s'y retrouve d'un seul tenant.
fn fiche(texte: &str) -> String {
    texte
        .lines()
        .filter_map(|l| l.rsplit_once('│').map(|(avant, _)| avant))
        .filter_map(|l| l.rsplit_once("││").map(|(_, fiche)| fiche))
        .collect::<String>()
        .split_whitespace()
        .collect()
}

fn sans_espaces(chemin: &Path) -> String {
    chemin.to_string_lossy().split_whitespace().collect()
}

/// Ouvre l'onglet, lance la recherche (Entrée) et attend qu'elle finisse,
/// comme le ferait la boucle de l'interface.
fn chercher(banc: &mut Banc) {
    touche(&mut banc.app, KeyCode::Char('7'));
    touche(&mut banc.app, KeyCode::Enter);
    let debut = Instant::now();
    while banc.app.doublons.recherche.is_some() {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "recherche trop longue"
        );
        std::thread::sleep(Duration::from_millis(5));
        banc.app.verifier_doublons();
    }
}

#[test]
fn avant_la_recherche_l_onglet_explique_et_propose_de_lancer() {
    let mut banc = banc();

    touche(&mut banc.app, KeyCode::Char('7'));
    let texte = rendu(&mut banc.app);

    assert_eq!(banc.app.onglet_actif, Onglet::Doublons);
    assert!(texte.contains("[Chercher les doublons]"), "{texte}");
    assert!(texte.contains("rien n'est modifié"), "{texte}");
    assert!(
        banc.app.doublons.recherche.is_none(),
        "jamais lancée d'office"
    );
}

#[test]
fn la_recherche_trouve_le_groupe_et_garde_la_copie_rangee() {
    let mut banc = banc();

    chercher(&mut banc);
    touche(&mut banc.app, KeyCode::Right);
    let texte = rendu(&mut banc.app);

    assert_eq!(
        banc.app.doublons.groupes.len(),
        1,
        "le fichier différent est écarté"
    );
    assert!(texte.contains("1 groupe · 4,0 Mo récupérables"), "{texte}");
    assert!(texte.contains("▾ photo.raw"), "{texte}");
    assert!(texte.contains("×3"), "{texte}");
    // L'exemplaire gardé est affiché en premier sous le groupe, avec ★.
    let ligne_garde = texte.lines().find(|l| l.contains('★')).unwrap();
    assert!(ligne_garde.contains("Images/photo.raw"), "{texte}");
    assert!(!texte.contains("autre.raw"), "{texte}");
}

#[test]
fn espace_sur_un_groupe_met_ses_copies_au_panier_sauf_l_exemplaire_garde() {
    let mut banc = banc();
    chercher(&mut banc);

    touche(&mut banc.app, KeyCode::Char(' '));

    let elements = banc.app.panier.elements();
    assert_eq!(elements.len(), 2);
    for e in elements {
        assert_ne!(e.chemin, banc.chemin("Images/photo.raw"));
        let garde = e.doublon.as_ref().expect("rattachée à l'exemplaire gardé");
        assert_eq!(garde.chemin, banc.chemin("Images/photo.raw"));
    }
    // Une seconde fois : les copies ressortent.
    touche(&mut banc.app, KeyCode::Char(' '));
    assert!(banc.app.panier.is_empty());
}

#[test]
fn l_exemplaire_garde_ne_peut_pas_aller_au_panier() {
    let mut banc = banc();
    chercher(&mut banc);
    touche(&mut banc.app, KeyCode::Right);
    touche(&mut banc.app, KeyCode::Down); // la ligne ★

    touche(&mut banc.app, KeyCode::Char(' '));

    assert!(banc.app.panier.is_empty());
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("exemplaire gardé")
    );
}

#[test]
fn garder_une_autre_copie_met_le_panier_a_jour() {
    let mut banc = banc();
    chercher(&mut banc);
    touche(&mut banc.app, KeyCode::Char(' ')); // les deux copies au panier
    touche(&mut banc.app, KeyCode::Right);
    touche(&mut banc.app, KeyCode::Down);
    touche(&mut banc.app, KeyCode::Down); // première copie sous ★
    let choisie = match banc.app.doublons.selection().unwrap() {
        j_disk_doctor::ui::onglet_doublons::LigneDoublons::Copie(g, c) => {
            banc.app.doublons.groupes[g].copies[c].chemin.clone()
        }
        autre => panic!("{autre:?}"),
    };

    touche(&mut banc.app, KeyCode::Enter);

    let groupe = &banc.app.doublons.groupes[0];
    assert_eq!(groupe.exemplaire_garde().chemin, choisie);
    // La nouvelle gardée sort du panier ; l'ancienne gardée n'y entre pas
    // d'elle-même ; la troisième copie reste, rattachée à la nouvelle.
    let elements = banc.app.panier.elements();
    assert_eq!(elements.len(), 1, "{elements:#?}");
    assert_ne!(elements[0].chemin, choisie);
    assert_ne!(elements[0].chemin, banc.chemin("Images/photo.raw"));
    assert_eq!(elements[0].doublon.as_ref().unwrap().chemin, choisie);
}

#[test]
fn les_copies_parties_a_la_corbeille_font_disparaitre_le_groupe() {
    let mut banc = banc();
    chercher(&mut banc);
    touche(&mut banc.app, KeyCode::Char(' '));

    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();

    assert!(
        banc.chemin("Images/photo.raw").exists(),
        "l'exemplaire gardé reste"
    );
    assert!(!banc.chemin("Downloads/photo.raw").exists());
    assert!(!banc.chemin("Downloads/vieux/photo (1).raw").exists());
    assert!(banc.app.doublons.groupes.is_empty());
}

#[test]
fn la_fiche_dit_pourquoi_l_exemplaire_est_garde() {
    let mut banc = banc();
    chercher(&mut banc);

    let texte = fiche(&rendu(&mut banc.app));

    assert!(texte.contains("3copiesde2,0Mo"), "{texte}");
    assert!(texte.contains("★gardé:"), "{texte}");
    assert!(
        texte.contains(&sans_espaces(&banc.chemin("Images/photo.raw"))),
        "{texte}"
    );
    assert!(texte.contains("octetparoctet"), "{texte}");
}

#[test]
fn la_fiche_liste_les_chemins_complets_des_copies_a_supprimer() {
    let mut banc = banc();
    chercher(&mut banc);

    let avant = fiche(&rendu(&mut banc.app));
    touche(&mut banc.app, KeyCode::Char(' '));
    let apres = fiche(&rendu(&mut banc.app));

    assert!(avant.contains("Àsupprimer(2):"), "{avant}");
    for copie in ["Downloads/photo.raw", "Downloads/vieux/photo (1).raw"] {
        let chemin = sans_espaces(&banc.chemin(copie));
        assert!(
            avant.contains(&format!("[]{chemin}")),
            "{chemin} absent : {avant}"
        );
        assert!(
            apres.contains(&format!("[x]{chemin}")),
            "{chemin} non cochée : {apres}"
        );
    }
}

#[test]
fn un_nouveau_scan_efface_les_resultats_perimes() {
    let mut banc = banc();
    chercher(&mut banc);

    banc.app.charger_index();

    assert!(!banc.app.doublons.faite);
    assert!(banc.app.doublons.groupes.is_empty());
}

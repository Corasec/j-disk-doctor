//! Onglet Doublons, petits fichiers en double (AUDIT D-2) : la fenêtre qui
//! prévient, la relecture, la section, le panier.
//!
//! La racine relue est le faux dossier personnel (`racine_scan`) : le vrai
//! n'est jamais lu.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::onglet_doublons::LigneDoublons;
use j_disk_doctor::ui::{App, Config, Fenetre, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

const KO: usize = 1024;
const MO: usize = 1024 * KO;

fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn contenu(taille: usize, graine: u8) -> Vec<u8> {
    (0..taille)
        .map(|i| ((i % 251) as u8).wrapping_add(graine))
        .collect()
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

/// Une facture de 300 Ko en trois exemplaires, la même dans un dossier
/// caché (jamais relu), et une photo de 2 Mo en double (dans l'index).
fn banc() -> Banc {
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    let facture = contenu(300 * KO, 1);
    ecrire(&h.join("Documents/facture.pdf"), &facture);
    ecrire(&h.join("Téléchargements/facture.pdf"), &facture);
    ecrire(&h.join("Téléchargements/facture (1).pdf"), &facture);
    ecrire(&h.join(".config/appli/facture.pdf"), &facture);
    let photo = contenu(2 * MO, 9);
    ecrire(&h.join("Images/photo.raw"), &photo);
    ecrire(&h.join("Téléchargements/photo.raw"), &photo);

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
        racine_scan: Some(h.to_path_buf()),
    });
    app.regles = Default::default();
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    app.charger_index();
    touche(&mut app, KeyCode::Char('7'));
    Banc {
        app,
        home,
        _donnees: donnees,
    }
}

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

/// Attend la fin des recherches en cours, comme la boucle de l'interface.
fn attendre(app: &mut App) {
    let debut = Instant::now();
    while app.doublons.cherche() {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "recherche trop longue"
        );
        std::thread::sleep(Duration::from_millis(10));
        app.verifier_doublons();
        app.verifier_petits();
    }
}

/// `f`, puis Entrée sur « Lancer », jusqu'au bout.
fn chercher_petits(banc: &mut Banc) {
    touche(&mut banc.app, KeyCode::Char('f'));
    touche(&mut banc.app, KeyCode::Enter);
    attendre(&mut banc.app);
}

/// Sélectionne la ligne `ligne` de l'onglet.
fn aller_sur(app: &mut App, ligne: LigneDoublons) {
    let i = app
        .doublons
        .lignes()
        .iter()
        .position(|l| *l == ligne)
        .unwrap_or_else(|| panic!("{ligne:?} absente"));
    app.doublons.aller(i);
}

/// Le groupe de petits fichiers (il n'y en a qu'un).
fn groupe_petit(app: &App) -> usize {
    app.doublons
        .groupes
        .iter()
        .position(|g| g.petit)
        .expect("aucun groupe de petits fichiers")
}

#[test]
fn f_previent_de_la_duree_et_echap_ne_lance_rien() {
    // Préparer
    let mut banc = banc();

    // Agir
    touche(&mut banc.app, KeyCode::Char('f'));
    let texte = rendu(&mut banc.app, 80, 24);

    // Vérifier : la fenêtre tient à 80×24, boutons compris.
    assert!(matches!(
        banc.app.fenetre,
        Some(Fenetre::LancerPetits {
            lancer_choisi: true
        })
    ));
    for attendu in [
        "1 Mo et plus",
        "plusieurs minutes",
        "Échap",
        "[Lancer]",
        "[Annuler]",
    ] {
        assert!(texte.contains(attendu), "{attendu} :\n{texte}");
    }
    touche(&mut banc.app, KeyCode::Esc);
    assert!(banc.app.fenetre.is_none());
    assert!(!banc.app.doublons.cherche());
    assert!(banc.app.doublons.bilan_petits.is_none());
}

#[test]
fn tab_puis_entree_choisit_annuler() {
    // Préparer
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('f'));

    // Agir
    touche(&mut banc.app, KeyCode::Tab);
    touche(&mut banc.app, KeyCode::Enter);

    // Vérifier
    assert!(banc.app.fenetre.is_none());
    assert!(!banc.app.doublons.cherche());
}

#[test]
fn la_relecture_trouve_les_petits_doublons_sous_leur_titre() {
    // Préparer
    let mut banc = banc();

    // Agir
    chercher_petits(&mut banc);
    let texte = rendu(&mut banc.app, 120, 32);

    // Vérifier : trois exemplaires (pas celui du dossier caché), et la photo
    // de 2 Mo n'est pas là (c'est la recherche ordinaire qui la trouve).
    let g = groupe_petit(&banc.app);
    let groupe = &banc.app.doublons.groupes[g];
    assert_eq!(groupe.copies.len(), 3);
    assert_eq!(banc.app.doublons.groupes.len(), 1);
    assert!(
        texte.contains("Petits fichiers en double (1) · 16 Ko à 1 Mo"),
        "{texte}"
    );
    assert!(texte.contains("1 groupe de petits fichiers"), "{texte}");
    assert!(texte.contains("facture"), "{texte}");
    let message = banc.app.message.clone().unwrap();
    assert!(message.contains("Petits fichiers : 1 groupe"), "{message}");
}

#[test]
fn la_fiche_de_la_section_dit_ce_qui_n_a_pas_ete_relu() {
    // Préparer
    let mut banc = banc();
    chercher_petits(&mut banc);

    // Agir
    aller_sur(&mut banc.app, LigneDoublons::SectionPetits);
    let texte = rendu(&mut banc.app, 200, 50);

    // Vérifier
    assert!(texte.contains("Dossiers non relus"), "{texte}");
    assert!(texte.contains("1 : dossiers cachés"), "{texte}");
    assert!(texte.contains("cette session seulement"), "{texte}");
}

#[test]
fn espace_met_les_copies_au_panier_rattachees_a_l_exemplaire_garde() {
    // Préparer
    let mut banc = banc();
    chercher_petits(&mut banc);
    let g = groupe_petit(&banc.app);
    aller_sur(&mut banc.app, LigneDoublons::Groupe(g));

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier : Documents/facture.pdf (dossier de référence) est gardé.
    let garde = banc.chemin("Documents/facture.pdf");
    let elements = banc.app.panier.elements();
    assert_eq!(elements.len(), 2, "{elements:?}");
    for element in elements {
        assert_ne!(element.chemin, garde);
        assert_eq!(element.doublon.as_ref().map(|d| &d.chemin), Some(&garde));
    }
}

#[test]
fn une_copie_qui_ne_ressemble_plus_au_garde_reste_en_place() {
    // Préparer : copies au panier, puis l'exemplaire gardé change.
    let mut banc = banc();
    chercher_petits(&mut banc);
    let g = groupe_petit(&banc.app);
    aller_sur(&mut banc.app, LigneDoublons::Groupe(g));
    touche(&mut banc.app, KeyCode::Char(' '));
    let garde = banc.chemin("Documents/facture.pdf");
    let mut modifie = fs::read(&garde).unwrap();
    modifie[1000] ^= 0xFF;
    // Même fichier (même inode) : seul le contenu diffère.
    fs::write(&garde, modifie).unwrap();

    // Agir
    banc.app.simuler();

    // Vérifier (S-14)
    let message = banc.app.message.clone().unwrap();
    assert!(message.contains("0 partirait, 2 resteraient"), "{message}");
}

#[test]
fn la_recherche_ordinaire_garde_les_petits_fichiers_deja_trouves() {
    // Préparer
    let mut banc = banc();
    chercher_petits(&mut banc);

    // Agir : la recherche ordinaire (Relancer), ensuite.
    banc.app.chercher_doublons();
    attendre(&mut banc.app);

    // Vérifier : la photo (index) et la facture (relecture).
    let petits = banc.app.doublons.groupes.iter().filter(|g| g.petit).count();
    assert_eq!(petits, 1);
    assert_eq!(banc.app.doublons.groupes.len(), 2);
    let lignes = banc.app.doublons.lignes();
    let section = lignes
        .iter()
        .position(|l| *l == LigneDoublons::SectionPetits)
        .unwrap();
    assert!(
        matches!(lignes[0], LigneDoublons::Groupe(g) if !banc.app.doublons.groupes[g].petit),
        "{lignes:?}"
    );
    assert!(
        matches!(lignes[section + 1], LigneDoublons::Groupe(g) if banc.app.doublons.groupes[g].petit),
        "{lignes:?}"
    );
}

#[test]
fn la_barre_du_bas_propose_les_petits_fichiers() {
    // Préparer
    let mut banc = banc();
    chercher_petits(&mut banc);
    // Le message de fin prend la droite de la barre : sans lui, la place.
    banc.app.message = None;

    // Agir
    let texte = rendu(&mut banc.app, 200, 50);

    // Vérifier
    let bas = texte.lines().last().unwrap();
    assert!(bas.contains("f petits fichiers"), "{bas}");
}

#[test]
fn a_80_colonnes_l_en_tete_raccourci_laisse_ses_boutons_entiers() {
    // Préparer
    let mut banc = banc();
    chercher_petits(&mut banc);

    // Agir
    let texte = rendu(&mut banc.app, 80, 24);

    // Vérifier
    let entete = texte.lines().nth(3).unwrap();
    assert!(entete.contains("1 groupe · 600,0 Ko"), "{entete}");
    assert!(entete.contains("[Doublons]"), "{entete}");
}

//! L'onglet Doublons en anglais (E9-7) : accueil, liste, fiches, fenêtre
//! des petits fichiers, images similaires, messages et vérification avant
//! la corbeille. Un faux dossier personnel jetable, scanné ; rien d'autre
//! n'est touché.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`) : les
//! autres tests, qui tournent en même temps, restent en français.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::doublons::verifier_avant_corbeille;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::textes::{self, Langue};
use j_disk_doctor::ui::onglet_doublons::LigneDoublons;
use j_disk_doctor::ui::{App, Config, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

mod commun;

use commun::photos::{jpeg, photo, png, redimensionner};

const KO: usize = 1024;
const MO: usize = 1024 * 1024;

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
    _home: TempDir,
    _donnees: TempDir,
}

/// Trois copies d'une photo de 2 Mo, deux versions d'un site (dossiers
/// presque identiques), une facture de 300 Ko en double (petits fichiers,
/// hors de l'index) et une photo avec sa version reçue (images similaires).
fn banc() -> Banc {
    // Nom visible : `TempDir::new()` donnerait un dossier caché, écarté.
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    let photo_raw = contenu(2 * MO, 3);
    ecrire(&h.join("Images/photo.raw"), &photo_raw);
    ecrire(&h.join("Downloads/photo.raw"), &photo_raw);
    ecrire(&h.join("Downloads/vieux/photo (1).raw"), &photo_raw);
    for (d, graine) in [("Downloads/old/site_old", 50), ("Downloads/site", 60)] {
        for i in 0..5 {
            ecrire(
                &h.join(format!("{d}/uploads/image-{i}.bin")),
                &contenu(2 * MO, 20 + i),
            );
        }
        ecrire(
            &h.join(format!("{d}/themes/style.css")),
            &contenu(2 * MO, graine),
        );
    }
    ecrire(
        &h.join("Downloads/old/site_old/sauvegarde/base.sql"),
        &contenu(2 * MO, 70),
    );
    let facture = contenu(300 * KO, 1);
    ecrire(&h.join("Documents/facture.pdf"), &facture);
    ecrire(&h.join("Downloads/facture.pdf"), &facture);
    let original = photo(11, 1800, 1350);
    ecrire(&h.join("Images/2024/plage.png"), &png(&original));
    ecrire(
        &h.join("Downloads/plage-recue.jpg"),
        &jpeg(&redimensionner(&original, 1600, 1200), 95, None),
    );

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
        _home: home,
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

/// L'écran, espaces retirés : un texte renvoyé à la ligne s'y retrouve
/// d'un seul tenant (à condition de chercher lui aussi sans espaces).
fn recolle(ecran: &str) -> String {
    ecran
        .lines()
        .flat_map(|l| l.split('│'))
        .collect::<String>()
        .split_whitespace()
        .collect()
}

fn contient_tout(ecran: &str, attendus: &[&str]) {
    let recolle = recolle(ecran);
    for attendu in attendus {
        let sans: String = attendu.split_whitespace().collect();
        assert!(recolle.contains(&sans), "« {attendu} » absent\n{ecran}");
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

/// Attend la fin des recherches en cours, comme la boucle de l'interface.
fn attendre(app: &mut App) {
    let debut = Instant::now();
    while app.doublons.cherche() {
        assert!(
            debut.elapsed() < Duration::from_secs(60),
            "recherche trop longue"
        );
        std::thread::sleep(Duration::from_millis(10));
        app.verifier_doublons();
        app.verifier_petits();
        app.verifier_images();
    }
}

fn aller_sur(app: &mut App, ligne: LigneDoublons) {
    let i = app
        .doublons
        .lignes()
        .iter()
        .position(|l| *l == ligne)
        .unwrap_or_else(|| panic!("{ligne:?} absente"));
    app.doublons.aller(i);
}

/// Le premier groupe de fichiers (le groupe 0 peut être un dossier).
fn groupe_de_fichiers(app: &App) -> usize {
    app.doublons
        .groupes
        .iter()
        .position(|g| !g.est_dossier())
        .unwrap()
}

fn message(app: &App) -> String {
    app.message.clone().unwrap_or_default()
}

#[test]
fn l_accueil_est_en_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    let ecran = rendu(&mut banc.app, 120, 32);

    // Vérifier
    contient_tout(
        &ecran,
        &[
            "Look for files with identical content",
            "Similar images (i)",
            "Small duplicate files (f)",
            "[Find duplicates]",
            "(Enter)",
        ],
    );
    sans_francais(&ecran, &["Chercher", "Petits fichiers", "Entrée"]);
}

#[test]
fn a_80_colonnes_l_accueil_se_lit_en_entier_dans_les_deux_langues() {
    // AUDIT (fix/audit-anglais) : à 80×24, la fin de l'accueil passait sous
    // les boutons. Le texte se serre (sans lignes vides) pour tenir.
    for (langue, fin, bouton) in [
        (Langue::Anglais, "Never automatic.", "[Find duplicates]"),
        (
            Langue::Francais,
            "Jamais automatique.",
            "[Chercher les doublons]",
        ),
    ] {
        // Préparer
        let _langue = textes::pour_ce_test(langue);
        let mut banc = banc();

        // Agir
        let ecran = rendu(&mut banc.app, 80, 24);

        // Vérifier
        contient_tout(&ecran, &[fin, bouton]);
    }
}

#[test]
fn la_liste_la_fiche_et_le_panier_parlent_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir : recherche, puis Espace sur le premier groupe.
    touche(&mut banc.app, KeyCode::Enter);
    attendre(&mut banc.app);
    let fin = message(&banc.app);
    let g = groupe_de_fichiers(&banc.app);
    aller_sur(&mut banc.app, LigneDoublons::Groupe(g));
    let ecran = rendu(&mut banc.app, 200, 50);
    touche(&mut banc.app, KeyCode::Char(' '));
    let ajout = message(&banc.app);

    // Vérifier
    assert!(fin.starts_with("Search finished: "), "{fin}");
    assert!(fin.contains("1 pair of near-identical folders"), "{fin}");
    contient_tout(
        &ecran,
        &[
            "reclaimable",
            "Near-identical folders (1) · 10 MB and over",
            "% shared",
            "copies of",
            "★ kept:",
            "To delete (2):",
            "compared again byte by byte",
            "[All to the basket]",
        ],
    );
    sans_francais(&ecran, &["récupérables", "gardé", "À supprimer", "commun"]);
    assert_eq!(
        ajout, "2 copies added to the basket; the ★ copy stays.",
        "{ajout}"
    );
}

#[test]
fn la_paire_de_dossiers_parle_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Enter);
    attendre(&mut banc.app);

    // Agir : la paire, dépliée, sur l'ancienne version ; Espace sur les
    // deux versions ; puis la liste complète (d).
    aller_sur(&mut banc.app, LigneDoublons::Paire(0));
    touche(&mut banc.app, KeyCode::Right);
    touche(&mut banc.app, KeyCode::Down);
    let fiche = rendu(&mut banc.app, 200, 50);
    touche(&mut banc.app, KeyCode::Char(' '));
    let ajout = message(&banc.app);
    touche(&mut banc.app, KeyCode::Down);
    touche(&mut banc.app, KeyCode::Char(' '));
    let refus = message(&banc.app);
    touche(&mut banc.app, KeyCode::Up);
    touche(&mut banc.app, KeyCode::Char('d'));
    let liste = rendu(&mut banc.app, 120, 32);

    // Vérifier
    contient_tout(
        &fiche,
        &[
            "of the content shared",
            "Would be lost (2 files,",
            "style.css (modified)",
            "Space: basket · o: open",
        ],
    );
    sans_francais(&fiche, &["Serait perdu", "(modifié)", "commun"]);
    assert!(ajout.contains("added to the basket: 2 files"), "{ajout}");
    assert!(refus.contains("both versions are not removed"), "{refus}");
    contient_tout(&liste, &["What this folder would lose", "lines 1–2 of 2"]);
}

#[test]
fn la_fenetre_et_le_bilan_des_petits_fichiers_parlent_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    touche(&mut banc.app, KeyCode::Char('f'));
    let fenetre = rendu(&mut banc.app, 120, 32);
    touche(&mut banc.app, KeyCode::Enter);
    attendre(&mut banc.app);
    let fin = message(&banc.app);
    aller_sur(&mut banc.app, LigneDoublons::SectionPetits);
    let fiche = rendu(&mut banc.app, 200, 50);

    // Vérifier
    contient_tout(
        &fenetre,
        &[
            "Also look for small duplicate files?",
            "[Start]",
            "[Cancel]",
        ],
    );
    sans_francais(&fenetre, &["Lancer", "Annuler"]);
    assert!(fin.starts_with("Small files: 1 group ("), "{fin}");
    contient_tout(
        &fiche,
        &[
            "Small duplicate files (1) · 16 KB to 1 MB",
            "Results for this session only",
        ],
    );
}

#[test]
fn les_images_similaires_parlent_anglais() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();

    // Agir
    touche(&mut banc.app, KeyCode::Char('i'));
    attendre(&mut banc.app);
    let fin = message(&banc.app);
    aller_sur(&mut banc.app, LigneDoublons::SectionImages);
    let section = rendu(&mut banc.app, 200, 50);
    aller_sur(&mut banc.app, LigneDoublons::GroupeImages(0));
    let groupe = rendu(&mut banc.app, 200, 50);

    // Vérifier
    assert!(fin.starts_with("Similar images: 1 group among"), "{fin}");
    assert!(fin.ends_with("To check before deleting: o to look at them."));
    contient_tout(
        &section,
        &[
            "Similar images (1) · to check",
            "Not examined:",
            "(format not decoded)",
        ],
    );
    contient_tout(
        &groupe,
        &[
            "▲ To check: they look alike, without being identical.",
            "★ kept:",
            "it has the best resolution",
            "Suggested (1):",
            "% alike",
        ],
    );
    sans_francais(&groupe, &["ressemble", "gardée", "Proposées"]);
}

#[test]
fn la_verification_avant_la_corbeille_dit_en_anglais_pourquoi_une_copie_reste() {
    // Préparer
    let _langue = textes::pour_ce_test(Langue::Anglais);
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Enter);
    attendre(&mut banc.app);
    let groupe = &banc.app.doublons.groupes[groupe_de_fichiers(&banc.app)];
    let garde = groupe.pour_le_panier();
    let c = (0..groupe.copies.len())
        .find(|&c| c != groupe.garde)
        .unwrap();
    let copie = &groupe.copies[c];

    // Agir : la copie disparaît avant la corbeille.
    fs::remove_file(&copie.chemin).unwrap();
    let raison = verifier_avant_corbeille(&copie.chemin, copie.identite, &garde);

    // Vérifier
    assert_eq!(raison, Err("the copy no longer exists".to_string()));
}

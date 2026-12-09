//! Tests de la répartition de l'espace par catégorie (E2-7) : totaux par
//! type enregistrés par le scan, tenus à jour par un rescan ciblé, usages
//! reconnus (caches, Dev, corbeille) retirés des types ; fiche de
//! l'Explorateur et fenêtre `g` à 80×24, 120×32 et 200×50.
//!
//! Un faux dossier personnel jetable, scanné ; rien d'autre n'est touché.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Index, Scan, enregistrer, greffer};
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::repartition::{Categorie, Usage};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::types::{TaillesParType, TypeFichier};
use j_disk_doctor::ui::{App, Config, Fenetre, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use tempfile::TempDir;

const KO: usize = 1024;
const MO: usize = 1024 * KO;

fn fichier(chemin: &Path, taille: usize) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, vec![0x5A_u8; taille]).unwrap();
}

/// La place réelle d'un fichier sur le disque (celle que compte le scan).
fn sur_disque(chemin: &Path) -> u64 {
    fs::metadata(chemin).unwrap().blocks() * 512
}

/// Un dossier personnel inventé : des vidéos, des photos (dont 60 petites
/// vignettes), un cache, un site Node avec `node_modules`, une corbeille.
fn preparer(h: &Path) {
    fichier(&h.join("Videos/film.mkv"), 6 * MO);
    fichier(&h.join("Images/photo-1.jpg"), 2 * MO);
    fichier(&h.join("Images/photo-2.jpg"), 3 * MO / 2);
    for i in 0..60 {
        fichier(&h.join(format!("Images/vignettes/v-{i:02}.jpg")), 20 * KO);
    }
    fichier(&h.join(".cache/navigateur/donnees.bin"), 3 * MO);
    fichier(&h.join("site/package.json"), 2);
    fichier(&h.join("site/node_modules/lib/paquet.js"), 2 * MO);
    fichier(&h.join(".local/share/Trash/files/vieux.iso"), 3 * MO / 2);
    fichier(&h.join("notes.txt"), 300);
    fichier(&h.join("petit-dossier/a.txt"), 10);
}

fn indexer(racine: &Path, donnees: &Path) -> PathBuf {
    let chemin = donnees.join("index.sqlite");
    let rapport = scanner(racine, &Options::default(), &Progression::default()).unwrap();
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(5),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    chemin
}

/// Les totaux par type de l'index, par chemin relatif à `racine`.
fn types_par_chemin(index: &Index, racine: &Path) -> BTreeMap<PathBuf, TaillesParType> {
    index
        .types_des_dossiers()
        .unwrap()
        .into_iter()
        .map(|(id, t)| {
            let chemin = index.chemin(id).unwrap();
            (chemin.strip_prefix(racine).unwrap().to_path_buf(), t)
        })
        .collect()
}

/// Nom visible : la détection des projets écarte les dossiers cachés comme
/// `/tmp/.tmpXXXX`.
fn dossier_personnel() -> TempDir {
    tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap()
}

// --- L'index ------------------------------------------------------------------

#[test]
fn le_scan_enregistre_l_espace_de_chaque_type_de_fichier() {
    // Préparer
    let home = dossier_personnel();
    let h = home.path();
    preparer(h);
    let donnees = TempDir::new().unwrap();

    // Agir
    let index = Index::ouvrir(&indexer(h, donnees.path())).unwrap();
    let types = types_par_chemin(&index, h);

    // Vérifier : à la racine, tout compte, petits fichiers compris
    let racine = &types[Path::new("")];
    assert_eq!(
        racine.de(TypeFichier::Video),
        sur_disque(&h.join("Videos/film.mkv"))
    );
    let vignettes: u64 = (0..60)
        .map(|i| sur_disque(&h.join(format!("Images/vignettes/v-{i:02}.jpg"))))
        .sum();
    let images = sur_disque(&h.join("Images/photo-1.jpg"))
        + sur_disque(&h.join("Images/photo-2.jpg"))
        + vignettes;
    assert_eq!(racine.de(TypeFichier::Image), images);
    assert_eq!(
        racine.de(TypeFichier::ImageDisque),
        sur_disque(&h.join(".local/share/Trash/files/vieux.iso"))
    );
    // Les vignettes (plus de 1 Mo à elles toutes) ont leurs totaux ;
    // `site` aussi ; un dossier de moins de 1 Mo, non.
    assert_eq!(
        types[Path::new("Images/vignettes")].de(TypeFichier::Image),
        vignettes
    );
    assert!(types.contains_key(Path::new("site")));
    assert!(!types.contains_key(Path::new("petit-dossier")));
}

#[test]
fn un_rescan_cible_donne_les_memes_totaux_qu_un_scan_complet() {
    // Préparer : un index, puis des changements sur le disque
    let home = dossier_personnel();
    let h = home.path();
    preparer(h);
    let donnees = TempDir::new().unwrap();
    let chemin_index = indexer(h, donnees.path());
    fichier(&h.join("Videos/film-2.mkv"), 2 * MO);
    fs::remove_file(h.join("Images/photo-1.jpg")).unwrap();

    // Agir : greffer les deux dossiers rescannés
    let rapports: Vec<_> = ["Videos", "Images"]
        .iter()
        .map(|d| scanner(&h.join(d), &Options::default(), &Progression::default()).unwrap())
        .collect();
    greffer(&chemin_index, &rapports, None).unwrap();

    // Vérifier : comme un scan complet fait maintenant
    let greffe = types_par_chemin(&Index::ouvrir(&chemin_index).unwrap(), h);
    let autre = TempDir::new().unwrap();
    let complet = types_par_chemin(&Index::ouvrir(&indexer(h, autre.path())).unwrap(), h);
    assert_eq!(greffe, complet);
}

// --- La répartition dans l'application ----------------------------------------

struct Banc {
    app: App,
    home: TempDir,
    _donnees: TempDir,
}

fn banc() -> Banc {
    let home = dossier_personnel();
    let h = home.path();
    preparer(h);
    let donnees = TempDir::new().unwrap();
    indexer(h, donnees.path());
    let mut app = App::avec_config(Config {
        destination: Destination {
            dossier: donnees.path().to_path_buf(),
            proprietaire: None,
        },
        racine_scan: None,
    });
    let env = Environnement::depuis(h, |_| None);
    app.regles = Regles::integrees(&env);
    app.environnement = Some(env);
    app.contexte_corbeille = Some(Contexte {
        personnelle: h.join(".local/share/Trash"),
        regles: Default::default(),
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

/// Remonte à la liste des partitions : la racine du scan (le dossier
/// personnel inventé) est alors la ligne choisie.
fn choisir_la_racine(app: &mut App) {
    touche(app, KeyCode::Backspace);
}

/// Choisit la ligne `nom` du dossier affiché dans l'Explorateur.
fn choisir(app: &mut App, nom: &str) {
    touche(app, KeyCode::Home);
    for _ in 0..50 {
        if app
            .explorateur
            .chemin_selection()
            .is_some_and(|c| c.file_name().is_some_and(|n| n == nom))
        {
            return;
        }
        touche(app, KeyCode::Down);
    }
    panic!("{nom} introuvable");
}

const TAILLES: [(u16, u16); 3] = [(80, 24), (120, 32), (200, 50)];

#[test]
fn les_usages_reconnus_sortent_des_types() {
    let mut banc = banc();
    choisir_la_racine(&mut banc.app);
    let h = banc.home.path();
    let (chemin, r) = banc.app.repartition_selection().expect("répartition");

    assert_eq!(chemin, h);
    let part = |c: Categorie| {
        r.parts
            .iter()
            .find(|p| p.categorie == c)
            .map_or(0, |p| p.taille)
    };
    assert_eq!(
        part(Categorie::Type(TypeFichier::Video)),
        sur_disque(&h.join("Videos/film.mkv"))
    );
    assert!(part(Categorie::Usage(Usage::Caches)) >= 3 * MO as u64);
    assert!(part(Categorie::Usage(Usage::DevRegenerable)) >= 2 * MO as u64);
    assert!(part(Categorie::Usage(Usage::Corbeille)) >= 3 * MO as u64 / 2);
    // L'image disque de la corbeille compte dans la corbeille.
    assert_eq!(part(Categorie::Type(TypeFichier::ImageDisque)), 0);
    // Rien de perdu ni de compté deux fois.
    assert_eq!(r.parts.iter().map(|p| p.taille).sum::<u64>(), r.total);
    assert!(r.parts.windows(2).all(|p| p[0].taille >= p[1].taille));
}

#[test]
fn la_fiche_montre_les_plus_grosses_parts_a_toutes_les_tailles() {
    let mut banc = banc();
    choisir_la_racine(&mut banc.app);
    for (largeur, hauteur) in TAILLES {
        let texte = rendu(&mut banc.app, largeur, hauteur);
        assert!(
            texte.contains("Répartition (g)"),
            "{largeur}×{hauteur}\n{texte}"
        );
        assert!(texte.contains("Vidéos"), "{largeur}×{hauteur}\n{texte}");
        // Les plus petites parts tiennent en une ligne : « + 3 autres : … ».
        assert!(
            texte.contains(" autre :") || texte.contains(" autres :"),
            "{largeur}×{hauteur}\n{texte}"
        );
        // L'état du panier reste visible sous la répartition.
        assert!(texte.contains("panier"), "{largeur}×{hauteur}\n{texte}");
        // Et la barre du bas propose la fenêtre.
        if largeur >= 120 {
            assert!(
                texte.lines().last().unwrap().contains("g répartition"),
                "{texte}"
            );
        }
    }
}

#[test]
fn g_ouvre_la_repartition_complete_et_echap_la_ferme() {
    let mut banc = banc();
    choisir_la_racine(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('g'));
    assert!(matches!(
        banc.app.fenetre,
        Some(Fenetre::Repartition { .. })
    ));
    for (largeur, hauteur) in TAILLES {
        let texte = rendu(&mut banc.app, largeur, hauteur);
        for attendu in [
            "Répartition de l'espace",
            "Vidéos",
            "Caches",
            "Dev régénérable",
            "Corbeille",
            "%",
            "Fermer",
        ] {
            assert!(
                texte.contains(attendu),
                "{attendu} à {largeur}×{hauteur}\n{texte}"
            );
        }
        if largeur >= 120 {
            assert!(texte.contains("onglet 4 Caches"), "{texte}");
        }
    }
    touche(&mut banc.app, KeyCode::Esc);
    assert!(banc.app.fenetre.is_none());
}

#[test]
fn la_fenetre_defile_au_clavier_et_a_la_molette_sur_un_petit_ecran() {
    let mut banc = banc();
    choisir_la_racine(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('g'));
    // 80×14 : la fenêtre est plus courte que sa liste.
    let avant = rendu(&mut banc.app, 80, 14);
    touche(&mut banc.app, KeyCode::End);
    let fin = rendu(&mut banc.app, 80, 14);
    assert_ne!(avant, fin);
    assert!(fin.contains("Autres"), "{fin}");
    // La molette vers le haut revient au début.
    for _ in 0..10 {
        banc.app.gerer_souris(MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: 40,
            row: 7,
            modifiers: KeyModifiers::NONE,
        });
    }
    assert_eq!(rendu(&mut banc.app, 80, 14), avant);
}

#[test]
fn un_fichier_choisi_donne_la_repartition_du_dossier_affiche() {
    let mut banc = banc();
    choisir(&mut banc.app, "Videos");
    touche(&mut banc.app, KeyCode::Enter);
    choisir(&mut banc.app, "film.mkv");
    let (chemin, _) = banc.app.repartition_selection().expect("répartition");
    assert_eq!(chemin, banc.home.path().join("Videos"));
}

#[test]
fn sous_un_mo_g_explique_pourquoi_rien_ne_s_ouvre() {
    let mut banc = banc();
    choisir(&mut banc.app, "petit-dossier");
    touche(&mut banc.app, KeyCode::Char('g'));
    assert!(banc.app.fenetre.is_none());
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(message.contains("moins de 1 Mo"), "{message}");
    // Et la fiche ne montre pas de répartition.
    let texte = rendu(&mut banc.app, 120, 32);
    assert!(!texte.contains("Répartition (g)"), "{texte}");
}

#[test]
fn dans_un_cache_la_repartition_se_fait_par_type() {
    let mut banc = banc();
    choisir(&mut banc.app, ".cache");
    touche(&mut banc.app, KeyCode::Enter);
    choisir(&mut banc.app, "navigateur");
    let (_, r) = banc.app.repartition_selection().expect("répartition");
    assert_eq!(r.dans, Some(Usage::Caches));
    let texte = rendu(&mut banc.app, 120, 32);
    assert!(texte.contains("Caches ; par type"), "{texte}");
}

#[test]
fn la_treemap_ouvre_aussi_la_repartition() {
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('2'));
    assert_eq!(banc.app.onglet_actif, Onglet::Treemap);
    touche(&mut banc.app, KeyCode::Char('g'));
    assert!(matches!(
        banc.app.fenetre,
        Some(Fenetre::Repartition { .. })
    ));
    let texte = rendu(&mut banc.app, 120, 32);
    assert!(texte.contains("Répartition de l'espace"), "{texte}");
}

#[test]
fn sans_totaux_par_type_g_demande_un_nouveau_scan() {
    let mut banc = banc();
    banc.app.repartitions = Default::default();
    touche(&mut banc.app, KeyCode::Char('g'));
    assert!(banc.app.fenetre.is_none());
    let message = banc.app.message.clone().unwrap_or_default();
    assert!(message.contains("relancez un scan complet"), "{message}");
}

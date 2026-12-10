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

mod commun;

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
    banc_avec(&[])
}

/// Le même banc, avec en plus les fichiers `autres` (chemin, contenu).
fn banc_avec(autres: &[(&str, Vec<u8>)]) -> Banc {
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
    for (chemin, contenu) in autres {
        ecrire(&h.join(chemin), contenu);
    }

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

fn rendu(app: &mut App) -> String {
    rendu_de_taille(app, 110, 24)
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
    // La fiche n'est pas vide : elle dit à quoi elle servira.
    assert!(texte.contains("Après la recherche"), "{texte}");
    assert!(texte.contains("rien n'est modifié"), "{texte}");
    assert!(
        banc.app.doublons.recherche.is_none(),
        "jamais lancée d'office"
    );
}

#[test]
fn a_80_colonnes_l_accueil_annonce_le_seuil_des_dossiers_sans_rien_couper() {
    // AUDIT D-3 : le seuil de 10 Mo des dossiers identiques est annoncé
    let mut banc = banc();
    touche(&mut banc.app, KeyCode::Char('7'));

    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    // Le panneau de gauche seulement (la fiche est à droite)
    let accueil: String = texte
        .lines()
        .map(|l| l.chars().take(50).filter(|c| *c != '│').collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    let mots = accueil.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(mots.contains("10 Mo et plus"), "{texte}");
    // Replié à la largeur : la fin des phrases reste visible
    assert!(mots.contains("leurs copies sont voulues"), "{texte}");
    assert!(texte.contains("[Chercher les doublons]"), "{texte}");
    assert!(
        texte.contains("[Images similaires]"),
        "bouton entier : {texte}"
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
fn a_80_colonnes_le_resume_et_ses_boutons_tiennent_sur_la_ligne() {
    let mut banc = banc();
    chercher(&mut banc);

    let texte = rendu_de_taille(&mut banc.app, 80, 24);
    let ligne = texte.lines().find(|l| l.contains("1 groupe")).unwrap();
    assert!(ligne.contains("[Relancer]"), "{ligne}");
    assert!(ligne.contains("[Tout au panier]"), "{ligne}");

    // Tout au panier : le libellé court « Tout retirer » tient aussi.
    touche(&mut banc.app, KeyCode::Char('A'));
    let texte = rendu_de_taille(&mut banc.app, 80, 24);
    let ligne = texte.lines().find(|l| l.contains("1 groupe")).unwrap();
    assert!(ligne.contains("[Tout retirer]"), "{ligne}");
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
fn a_80_colonnes_le_chemin_d_une_copie_se_replie_sous_lui_meme() {
    // AUDIT C-5 : la case n'est pas coupée, la suite du chemin reste alignée
    let mut banc = banc();
    chercher(&mut banc);

    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    // La colonne de la fiche : entre « ││ » et le dernier « │ »
    let fiche: Vec<&str> = texte
        .lines()
        .filter_map(|l| l.rsplit_once('│').map(|(avant, _)| avant))
        .filter_map(|l| l.rsplit_once("││").map(|(_, fiche)| fiche))
        .collect();
    let case = fiche
        .iter()
        .position(|l| l.starts_with("   [ ] "))
        .unwrap_or_else(|| panic!("{texte}"));
    // Marge d'une colonne, puis le retrait de 6 sous le début du chemin
    let suite = fiche[case + 1];
    assert!(
        suite.starts_with("       ") && !suite.starts_with("        "),
        "« {suite} » : {texte}"
    );
}

#[test]
fn un_nouveau_scan_efface_les_resultats_perimes() {
    let mut banc = banc();
    chercher(&mut banc);

    banc.app.charger_index();

    assert!(!banc.app.doublons.faite);
    assert!(banc.app.doublons.groupes.is_empty());
}

// --- Ouvrir une copie pour la vérifier (E7-8) ------------------------------------------

/// De faux `xdg-open` et `dbus-send` qui notent leurs arguments dans
/// `trace` : aucune vraie application ne s'ouvre.
fn faux_ouvreurs(banc: &mut Banc, dossier: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let trace = dossier.join("trace");
    for programme in ["xdg-open", "dbus-send"] {
        let chemin = dossier.join(programme);
        fs::write(
            &chemin,
            format!(
                // Une seule écriture par lancement : plusieurs lancements
                // simultanés ne mélangent pas leurs lignes.
                "#!/bin/sh\nprintf '%s\\n' \"{programme} $*\" >> '{t}'\n",
                t = trace.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&chemin, fs::Permissions::from_mode(0o755)).unwrap();
    }
    banc.app.chemins_programmes = Some(dossier.as_os_str().to_os_string());
    banc.app.session_graphique = true;
    trace
}

/// Attend que le faux programme ait écrit sa ligne.
fn lire_trace(trace: &Path) -> String {
    let debut = Instant::now();
    loop {
        if let Ok(texte) = fs::read_to_string(trace)
            && texte.ends_with('\n')
        {
            return texte;
        }
        assert!(
            debut.elapsed() < Duration::from_secs(10),
            "rien n'a été lancé"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn o_ouvre_la_copie_choisie_avec_l_application_par_defaut() {
    let mut banc = banc();
    let bin = TempDir::new().unwrap();
    let trace = faux_ouvreurs(&mut banc, bin.path());
    chercher(&mut banc);
    touche(&mut banc.app, KeyCode::Right);
    touche(&mut banc.app, KeyCode::Down);
    touche(&mut banc.app, KeyCode::Down); // une copie à supprimer
    let copie = match banc.app.doublons.selection().unwrap() {
        j_disk_doctor::ui::onglet_doublons::LigneDoublons::Copie(g, c) => {
            banc.app.doublons.groupes[g].copies[c].chemin.clone()
        }
        autre => panic!("{autre:?}"),
    };

    touche(&mut banc.app, KeyCode::Char('o'));

    assert_eq!(
        lire_trace(&trace),
        format!("xdg-open {}\n", copie.display())
    );
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .starts_with("Ouverture")
    );
    assert!(copie.exists(), "ouvrir ne modifie rien");
    assert!(banc.app.panier.is_empty());
}

#[test]
fn maj_o_montre_l_exemplaire_garde_dans_son_dossier() {
    let mut banc = banc();
    let bin = TempDir::new().unwrap();
    let trace = faux_ouvreurs(&mut banc, bin.path());
    chercher(&mut banc);

    // Sur la ligne du groupe : c'est l'exemplaire gardé qui est montré.
    touche(&mut banc.app, KeyCode::Char('O'));

    let ligne = lire_trace(&trace);
    assert!(ligne.starts_with("dbus-send "), "{ligne}");
    assert!(
        ligne.contains("org.freedesktop.FileManager1.ShowItems"),
        "{ligne}"
    );
    assert!(ligne.contains("/Images/photo.raw"), "{ligne}");
}

#[test]
fn sans_session_graphique_rien_ne_s_ouvre_et_l_outil_le_dit() {
    let mut banc = banc();
    let bin = TempDir::new().unwrap();
    let trace = faux_ouvreurs(&mut banc, bin.path());
    banc.app.session_graphique = false;
    chercher(&mut banc);

    touche(&mut banc.app, KeyCode::Char('o'));

    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("pas de session graphique")
    );
    std::thread::sleep(Duration::from_millis(100));
    assert!(!trace.exists());
}

#[test]
fn o_sur_un_groupe_ouvre_toutes_les_copies_pour_les_comparer() {
    let mut banc = banc();
    let bin = TempDir::new().unwrap();
    let trace = faux_ouvreurs(&mut banc, bin.path());
    chercher(&mut banc);

    touche(&mut banc.app, KeyCode::Char('o')); // sur la ligne du groupe

    // Les trois lancements sont en parallèle : attendre les trois lignes.
    let debut = Instant::now();
    let lignes = loop {
        let texte = fs::read_to_string(&trace).unwrap_or_default();
        if texte.matches('\n').count() == 3 {
            break texte;
        }
        assert!(debut.elapsed() < Duration::from_secs(10), "{texte}");
        std::thread::sleep(Duration::from_millis(10));
    };
    for copie in [
        "Images/photo.raw",
        "Downloads/photo.raw",
        "Downloads/vieux/photo (1).raw",
    ] {
        let attendu = format!("xdg-open {}\n", banc.chemin(copie).display());
        assert!(lignes.contains(&attendu), "{copie} non ouverte : {lignes}");
    }
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .starts_with("3 copies ouvertes"),
        "{:?}",
        banc.app.message
    );
    assert!(banc.app.panier.is_empty(), "ouvrir ne touche pas au panier");
}

// --- Tout au panier ----------------------------------------------------------------------

#[test]
fn tout_au_panier_prend_les_copies_de_tous_les_groupes_puis_libere_en_gardant_les_etoiles() {
    let chanson: Vec<u8> = (0..3 * MO / 2).map(|i| (i % 241) as u8).collect();
    let mut banc = banc_avec(&[
        ("Music/chanson.mp3", chanson.clone()),
        ("Downloads/chanson.mp3", chanson),
    ]);
    chercher(&mut banc);
    assert_eq!(banc.app.doublons.groupes.len(), 2);
    assert!(rendu(&mut banc.app).contains("[Tout au panier] (A)"));

    touche(&mut banc.app, KeyCode::Char('A'));

    // 2 copies de la photo + 1 de la chanson ; aucun exemplaire ★.
    let mut au_panier: Vec<_> = banc
        .app
        .panier
        .elements()
        .iter()
        .map(|e| e.chemin.clone())
        .collect();
    au_panier.sort();
    let mut attendu = vec![
        banc.chemin("Downloads/chanson.mp3"),
        banc.chemin("Downloads/photo.raw"),
        banc.chemin("Downloads/vieux/photo (1).raw"),
    ];
    attendu.sort();
    assert_eq!(au_panier, attendu);
    assert!(
        banc.app
            .message
            .as_deref()
            .unwrap()
            .contains("3 copies ajoutées")
    );
    assert!(rendu(&mut banc.app).contains("[Tout retirer du panier]"));

    // Libérer depuis le panier, comme d'habitude.
    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();

    for parti in &attendu {
        assert!(!parti.exists(), "{parti:?} devrait être à la corbeille");
    }
    assert!(banc.chemin("Images/photo.raw").exists());
    assert!(banc.chemin("Music/chanson.mp3").exists());
    assert!(banc.app.doublons.groupes.is_empty());
}

#[test]
fn tout_au_panier_une_seconde_fois_retire_tout() {
    let mut banc = banc();
    chercher(&mut banc);

    touche(&mut banc.app, KeyCode::Char('A'));
    touche(&mut banc.app, KeyCode::Char('A'));

    assert!(banc.app.panier.is_empty());
}

// --- Dossiers identiques (E7-4) ---------------------------------------------------------

#[test]
fn un_dossier_copie_s_affiche_et_part_en_entier_par_le_panier() {
    // Deux albums identiques de plus de 10 Mo (gros et petits fichiers).
    let mut fichiers = Vec::new();
    for dossier in ["Pictures/album", "Downloads/album"] {
        for i in 0..6u8 {
            let contenu: Vec<u8> = (0..2 * MO).map(|j| (j % 239) as u8 ^ i).collect();
            fichiers.push((format!("{dossier}/photo-{i}.raw"), contenu));
        }
        fichiers.push((
            format!("{dossier}/légendes.txt"),
            b"plage, montagne".to_vec(),
        ));
    }
    let autres: Vec<(&str, Vec<u8>)> = fichiers
        .iter()
        .map(|(c, v)| (c.as_str(), v.clone()))
        .collect();
    let mut banc = banc_avec(&autres);
    chercher(&mut banc);

    let texte = rendu(&mut banc.app);
    assert!(texte.contains("album/"), "{texte}");
    let g = banc
        .app
        .doublons
        .groupes
        .iter()
        .position(|g| g.est_dossier())
        .expect("un groupe de dossiers");
    // Les photos de l'album copié ne forment pas des groupes à part.
    assert!(
        banc.app.doublons.groupes.iter().all(|g| g.est_dossier()
            || g.copies
                .iter()
                .all(|c| !c.chemin.to_string_lossy().contains("album"))),
        "{:#?}",
        banc.app.doublons.groupes
    );
    banc.app.doublons.aller(g);

    touche(&mut banc.app, KeyCode::Char(' '));

    let element = &banc.app.panier.elements()[0];
    assert!(element.est_dossier);
    assert_eq!(element.chemin, banc.chemin("Downloads/album"));
    assert_eq!(
        element.doublon.as_ref().unwrap().chemin,
        banc.chemin("Pictures/album")
    );

    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();

    assert!(!banc.chemin("Downloads/album").exists());
    assert!(banc.chemin("Pictures/album/légendes.txt").exists());
}

// --- Dossiers presque identiques (E7-9) ------------------------------------------------

/// 2 Mo de contenu dérivé de `graine`.
fn contenu(graine: u8) -> Vec<u8> {
    (0..2 * MO)
        .map(|i| ((i % 251) as u8).wrapping_add(graine))
        .collect()
}

/// Le banc habituel plus deux versions d'un site : cinq gros fichiers
/// communs, un modifié, et une sauvegarde propre à l'ancienne version.
fn banc_avec_deux_versions() -> Banc {
    let mut fichiers = Vec::new();
    for (d, graine) in [("Downloads/old/site_old", 50), ("Downloads/site", 60)] {
        for i in 0..5 {
            fichiers.push((format!("{d}/uploads/image-{i}.png"), contenu(20 + i)));
        }
        fichiers.push((format!("{d}/themes/style.css"), contenu(graine)));
    }
    fichiers.push((
        "Downloads/old/site_old/sauvegarde/base.sql".into(),
        contenu(70),
    ));
    let autres: Vec<(&str, Vec<u8>)> = fichiers
        .iter()
        .map(|(c, v)| (c.as_str(), v.clone()))
        .collect();
    banc_avec(&autres)
}

/// Cherche, va sur la paire (dernière ligne), la déplie et choisit
/// l'ancienne version (première des deux).
fn choisir_ancienne_version(banc: &mut Banc) {
    chercher(banc);
    touche(&mut banc.app, KeyCode::End);
    touche(&mut banc.app, KeyCode::Right);
    touche(&mut banc.app, KeyCode::Down);
}

#[test]
fn la_paire_est_listee_et_la_fiche_dit_ce_que_chaque_dossier_perdrait() {
    // Préparer
    let mut banc = banc_avec_deux_versions();

    // Agir
    choisir_ancienne_version(&mut banc);
    // Plus haut que d'habitude : la fiche entière doit tenir.
    let texte = rendu_de_taille(&mut banc.app, 110, 40);

    // Vérifier
    assert!(texte.contains("Dossiers presque identiques (1)"), "{texte}");
    assert!(texte.contains("site_old/ ↔ site/"), "{texte}");
    assert!(texte.contains("% commun"), "{texte}");
    let fiche = fiche(&texte);
    assert!(fiche.contains("Seraitperdu"), "{fiche}");
    assert!(fiche.contains("sauvegarde/base.sql"), "{fiche}");
    assert!(fiche.contains("themes/style.css(modifié)"), "{fiche}");
}

#[test]
fn espace_met_un_dossier_au_panier_et_le_panier_refuse_l_autre_version() {
    // Préparer
    let mut banc = banc_avec_deux_versions();
    choisir_ancienne_version(&mut banc);

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));
    touche(&mut banc.app, KeyCode::Down);
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    let elements = banc.app.panier.elements();
    assert_eq!(elements.len(), 1, "{elements:#?}");
    assert_eq!(elements[0].chemin, banc.chemin("Downloads/old/site_old"));
    let garde = elements[0].doublon.as_ref().unwrap();
    assert_eq!(garde.chemin, banc.chemin("Downloads/site"));
    assert!(
        garde.presque.is_some(),
        "de quoi revérifier avant la corbeille"
    );
    let message = banc.app.message.clone().unwrap();
    assert!(message.contains("on ne retire pas les deux"), "{message}");
}

#[test]
fn la_confirmation_annonce_la_perte_puis_seul_le_dossier_choisi_part() {
    // Préparer
    let mut banc = banc_avec_deux_versions();
    choisir_ancienne_version(&mut banc);
    touche(&mut banc.app, KeyCode::Char(' '));

    // Agir : panier, puis Entrée (confirmation).
    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    let confirmation = rendu_de_taille(&mut banc.app, 110, 32);
    banc.app.confirmer();

    // Vérifier
    assert!(confirmation.contains("⚠"), "{confirmation}");
    assert!(
        confirmation.contains("⚠ 2 fichiers (4,0 Mo) perdus en retirant"),
        "{confirmation}"
    );
    assert!(!banc.chemin("Downloads/old/site_old").exists());
    assert!(banc.chemin("Downloads/site/themes/style.css").exists());
    assert!(banc.app.doublons.presque.is_empty(), "la paire disparaît");
}

#[test]
fn d_montre_la_liste_complete_de_ce_que_perdrait_le_dossier() {
    // Préparer
    let mut banc = banc_avec_deux_versions();
    choisir_ancienne_version(&mut banc);

    // Agir
    touche(&mut banc.app, KeyCode::Char('d'));
    let texte = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Esc);

    // Vérifier
    assert!(texte.contains("Ce que perdrait ce dossier"), "{texte}");
    assert!(texte.contains("sauvegarde/base.sql"), "{texte}");
    assert!(texte.contains("lignes 1–2 sur 2"), "{texte}");
    assert!(banc.app.fenetre.is_none(), "Échap ferme la liste");
}

// --- Images similaires (E7-5) ------------------------------------------------------

use commun::photos::{jpeg, photo, png, redimensionner};
use j_disk_doctor::risque::Risque;
use j_disk_doctor::ui::Fenetre;

/// Le banc habituel, plus une photo et la version reçue par messagerie
/// (redimensionnée, en JPEG), et une autre photo sans rapport.
fn banc_avec_photos(autres: &[(&str, Vec<u8>)]) -> Banc {
    let original = photo(11, 1800, 1350);
    let mut fichiers = vec![
        ("Images/2024/plage.png", png(&original)),
        (
            "Downloads/plage-recue.jpg",
            jpeg(&redimensionner(&original, 1600, 1200), 95, None),
        ),
        ("Images/2024/montagne.png", png(&photo(12, 1800, 1350))),
    ];
    fichiers.extend(autres.iter().cloned());
    banc_avec(&fichiers)
}

/// Ouvre l'onglet, lance la recherche d'images (i) et attend qu'elle finisse.
fn chercher_images(banc: &mut Banc) {
    touche(&mut banc.app, KeyCode::Char('7'));
    touche(&mut banc.app, KeyCode::Char('i'));
    let debut = Instant::now();
    while banc.app.doublons.recherche_images.is_some() {
        assert!(
            debut.elapsed() < Duration::from_secs(60),
            "recherche trop longue"
        );
        std::thread::sleep(Duration::from_millis(5));
        banc.app.verifier_images();
    }
}

/// Met la sélection sur une ligne de l'onglet.
fn aller_a(banc: &mut Banc, ligne: LigneDoublons) {
    let position = banc
        .app
        .doublons
        .lignes()
        .iter()
        .position(|l| *l == ligne)
        .unwrap_or_else(|| panic!("{ligne:?} absente"));
    banc.app.doublons.aller(position);
}

use j_disk_doctor::ui::onglet_doublons::LigneDoublons;

#[test]
fn i_trouve_la_version_recue_et_la_montre_a_verifier() {
    // Préparer
    let mut banc = banc_avec_photos(&[]);

    // Agir
    chercher_images(&mut banc);
    let texte = rendu(&mut banc.app);

    // Vérifier : la section, son groupe ; la fiche de la section dit ce qui
    // n'a pas été examiné (les fichiers .raw du banc)
    assert!(
        texte.contains("Images similaires (1) · à vérifier"),
        "{texte}"
    );
    assert_eq!(banc.app.doublons.images.len(), 1);
    let fiche_section = fiche(&texte);
    assert!(
        fiche_section.contains("3imagesexaminées"),
        "{fiche_section}"
    );
    assert!(
        fiche_section.contains("RAW(formatnondécodé)"),
        "{fiche_section}"
    );
    assert!(
        banc.app.message.as_deref().unwrap().contains("1 groupe"),
        "{:?}",
        banc.app.message
    );
}

#[test]
fn la_fiche_du_groupe_garde_l_originale_et_donne_la_ressemblance() {
    let mut banc = banc_avec_photos(&[]);
    chercher_images(&mut banc);

    aller_a(&mut banc, LigneDoublons::GroupeImages(0));
    let fiche = fiche(&rendu_de_taille(&mut banc.app, 160, 40));

    assert!(fiche.contains("Àvérifier"), "{fiche}");
    assert!(fiche.contains("meilleurerésolution"), "{fiche}");
    assert!(fiche.contains("1800×1350"), "{fiche}");
    assert!(fiche.contains("1600×1200"), "{fiche}");
    assert!(fiche.contains("ressembleà"), "{fiche}");
    assert!(fiche.contains(&sans_espaces(&banc.chemin("Downloads/plage-recue.jpg"))[..20]));
}

#[test]
fn espace_met_la_version_recue_au_panier_a_verifier_jamais_l_originale() {
    let mut banc = banc_avec_photos(&[]);
    chercher_images(&mut banc);
    aller_a(&mut banc, LigneDoublons::GroupeImages(0));

    touche(&mut banc.app, KeyCode::Char(' '));

    let elements = banc.app.panier.elements();
    assert_eq!(elements.len(), 1, "{elements:?}");
    assert_eq!(elements[0].chemin, banc.chemin("Downloads/plage-recue.jpg"));
    assert_eq!(elements[0].risque, Some(Risque::AVerifier));
    let garde = elements[0].doublon.as_ref().unwrap();
    assert!(garde.image, "revérifiée par ressemblance");
    assert_eq!(garde.chemin, banc.chemin("Images/2024/plage.png"));
}

#[test]
fn garder_la_version_recue_met_l_originale_au_panier_a_sa_place() {
    // Préparer : la version reçue au panier
    let mut banc = banc_avec_photos(&[]);
    chercher_images(&mut banc);
    aller_a(&mut banc, LigneDoublons::GroupeImages(0));
    touche(&mut banc.app, KeyCode::Char(' '));
    touche(&mut banc.app, KeyCode::Right);
    aller_a(&mut banc, LigneDoublons::Image(0, 1));

    // Agir : Entrée sur la version reçue, puis Espace sur l'originale
    touche(&mut banc.app, KeyCode::Enter);
    aller_a(&mut banc, LigneDoublons::Image(0, 0));
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    let chemins: Vec<_> = banc
        .app
        .panier
        .elements()
        .iter()
        .map(|e| e.chemin.clone())
        .collect();
    assert_eq!(chemins, [banc.chemin("Images/2024/plage.png")]);
}

#[test]
fn la_simulation_du_panier_revoit_la_ressemblance_sans_rien_toucher() {
    // Préparer : la version reçue au panier
    let mut banc = banc_avec_photos(&[]);
    chercher_images(&mut banc);
    aller_a(&mut banc, LigneDoublons::GroupeImages(0));
    touche(&mut banc.app, KeyCode::Char(' '));

    // Agir : panier, simuler
    touche(&mut banc.app, KeyCode::Char('p'));
    touche(&mut banc.app, KeyCode::Char('s'));

    // Vérifier : elle partirait (les deux images ont été redécodées et se
    // ressemblent) ; rien n'a bougé
    let Some(Fenetre::Simulation(simulation)) = &banc.app.fenetre else {
        panic!("{:?}", banc.app.fenetre);
    };
    assert_eq!(simulation.partiraient().count(), 1, "{simulation:?}");
    assert!(banc.chemin("Downloads/plage-recue.jpg").exists());
}

#[test]
fn une_image_copiee_a_l_identique_n_est_proposee_qu_une_fois() {
    // Préparer : une copie exacte de l'originale, en plus
    let copie = png(&photo(11, 1800, 1350));
    let mut banc = banc_avec_photos(&[("Downloads/plage-copie.png", copie)]);

    // Agir : les doublons, puis les images
    chercher(&mut banc);
    touche(&mut banc.app, KeyCode::Char('i'));
    let debut = Instant::now();
    while banc.app.doublons.recherche_images.is_some() {
        assert!(debut.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(5));
        banc.app.verifier_images();
    }

    // Vérifier : les deux PNG identiques forment un groupe de doublons ;
    // celui qui y est proposé ne l'est pas une seconde fois parmi les
    // images, où reste la version reçue
    let copie = banc.chemin("Downloads/plage-copie.png");
    let groupe = banc
        .app
        .doublons
        .groupes
        .iter()
        .find(|g| g.copies.iter().any(|c| c.chemin == copie))
        .expect("les deux PNG sont des doublons exacts");
    let proposee = groupe.copies_supprimables().next().unwrap().chemin.clone();
    let images = &banc.app.doublons.images[0];
    assert!(
        images.supprimables().all(|im| im.copie.chemin != proposee),
        "{images:?}"
    );
    let proposees: Vec<_> = images
        .supprimables()
        .map(|im| im.copie.chemin.clone())
        .collect();
    assert_eq!(proposees, [banc.chemin("Downloads/plage-recue.jpg")]);
}

#[test]
fn le_bouton_des_images_s_affiche_quand_la_place_le_permet() {
    let mut banc = banc_avec_photos(&[]);
    chercher(&mut banc);

    let large = rendu_de_taille(&mut banc.app, 200, 50);
    let etroit = rendu_de_taille(&mut banc.app, 80, 24);

    assert!(large.contains("[Images similaires] (i)"), "{large}");
    assert!(large.contains("[Tout au panier] (A)"), "{large}");
    // À 80 colonnes, il cède la place ; la touche reste rappelée en bas.
    assert!(etroit.contains("[Relancer]"), "{etroit}");
}

#[test]
fn la_memoire_des_empreintes_est_gardee_dans_le_dossier_de_donnees() {
    let mut banc = banc_avec_photos(&[]);

    chercher_images(&mut banc);

    assert!(banc._donnees.path().join("empreintes.sqlite").exists());
}

#[test]
fn une_image_partie_a_la_corbeille_fait_disparaitre_son_groupe() {
    let mut banc = banc_avec_photos(&[]);
    chercher_images(&mut banc);

    banc.app
        .doublons
        .masquer(&[banc.chemin("Downloads/plage-recue.jpg")]);

    assert!(banc.app.doublons.images.is_empty());
    // La section reste : sa fiche garde le bilan de la recherche.
    assert!(
        banc.app
            .doublons
            .lignes()
            .contains(&LigneDoublons::SectionImages)
    );
}

#[test]
fn apres_la_recherche_d_images_le_resume_dit_encore_recuperables() {
    // AUDIT C-8 : le décompte des images s'efface avant « récupérables »
    let mut banc = banc_avec_photos(&[]);
    chercher(&mut banc);
    chercher_images(&mut banc);

    let texte = rendu_de_taille(&mut banc.app, 120, 32);

    let resume = texte
        .lines()
        .find(|l| l.contains(" groupe"))
        .unwrap_or_else(|| panic!("{texte}"));
    assert!(resume.contains("récupérables"), "{resume}");
}

#[test]
fn sans_recherche_de_doublons_le_resume_ne_parle_que_des_images() {
    let mut banc = banc_avec_photos(&[]);
    chercher_images(&mut banc);

    let texte = rendu_de_taille(&mut banc.app, 120, 32);

    assert!(texte.contains("1 groupe d'images similaires"), "{texte}");
    assert!(!texte.contains("0 groupe ·"), "{texte}");
    assert!(texte.contains("[Chercher les doublons]"), "{texte}");
}

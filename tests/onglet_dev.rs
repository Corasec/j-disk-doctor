//! Tests de l'onglet Dev, sous-onglet Projets : liste, état git, dossiers
//! régénérables au panier, puis à la corbeille.
//!
//! Un faux dossier personnel jetable, scanné ; rien d'autre n'est touché.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::index::{Scan, enregistrer};
use j_disk_doctor::regles::Environnement;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::ui::{App, Config, Fenetre, Onglet, dessiner};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn git(dossier: &Path, arguments: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dossier)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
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

/// Un site Node sans git (node_modules, .next), et `preparer` pour le reste ;
/// puis scan, index, et ouverture de l'onglet 5 une fois git analysé.
/// `None` si git manque sur la machine.
fn banc(preparer: impl FnOnce(&Path) -> bool) -> Option<Banc> {
    let home = tempfile::Builder::new()
        .prefix("jdd-test")
        .tempdir()
        .unwrap();
    let h = home.path();
    ecrire(&h.join("site/package.json"), "{}");
    ecrire(
        &h.join("site/node_modules/lodash/index.js"),
        &"x".repeat(5000),
    );
    ecrire(&h.join("site/.next/cache/a"), "a");
    if !preparer(h) {
        return None;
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
    app.environnement = Some(Environnement::depuis(h, |_| None));
    app.contexte_corbeille = Some(Contexte {
        personnelle: donnees.path().join("Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    });
    app.charger_index();
    touche(&mut app, KeyCode::Char('5'));
    let debut = Instant::now();
    while app.dev.analyse_en_cours() {
        assert!(debut.elapsed() < Duration::from_secs(20), "git trop long");
        std::thread::sleep(Duration::from_millis(5));
        app.dev.relever();
    }
    Some(Banc {
        app,
        home,
        _donnees: donnees,
    })
}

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

/// Choisit le projet `nom` dans la liste.
fn choisir(banc: &mut Banc, nom: &str) {
    let p = banc
        .app
        .dev
        .projets
        .iter()
        .position(|p| p.nom() == nom)
        .unwrap();
    let ligne = banc
        .app
        .dev
        .lignes()
        .iter()
        .position(|l| *l == j_disk_doctor::ui::onglet_dev::LigneDev::Projet(p))
        .unwrap();
    banc.app.dev.aller(ligne);
}

/// Un dépôt avec un commit, jamais poussé, et un `node_modules` ignoré.
fn depot_non_pousse(h: &Path) -> bool {
    let depot = h.join("appli");
    ecrire(&depot.join("package.json"), "{}");
    ecrire(&depot.join(".gitignore"), "node_modules/\n");
    ecrire(&depot.join("node_modules/x/i.js"), "x");
    git(&depot, &["init", "-b", "main"])
        && git(&depot, &["add", "."])
        && git(&depot, &["commit", "-m", "premier"])
}

#[test]
fn l_onglet_liste_les_projets_avec_git_et_regenerables() {
    // Préparer
    let Some(mut banc) = banc(depot_non_pousse) else {
        return;
    };

    // Agir
    let texte = rendu(&mut banc.app);

    // Vérifier
    assert_eq!(banc.app.onglet_actif, Onglet::Dev);
    assert!(texte.contains("[Projets (2 · "), "{texte}");
    // La ligne du projet dans la liste (la fiche cite aussi son nom).
    let ligne = |nom: &str| {
        texte
            .lines()
            .find(|l| l.contains(&format!("▸ {nom} ")))
            .unwrap()
            .to_string()
    };
    assert!(ligne("site").contains('—'), "pas de git : {texte}");
    assert!(ligne("appli").contains("⚠ non poussé"), "{texte}");
}

#[test]
fn a_80_colonnes_les_sous_onglets_tiennent_sur_la_ligne() {
    let Some(mut banc) = banc(depot_non_pousse) else {
        return;
    };

    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    // Les trois sous-onglets sont là ; le choisi garde ses chiffres.
    let ligne = texte.lines().find(|l| l.contains("Outils")).unwrap();
    assert!(ligne.contains("[Projets (2 · "), "{ligne}");
    assert!(ligne.contains(" Inutilisés "), "{ligne}");
}

#[test]
fn a_80_colonnes_un_nom_de_projet_long_est_coupe_et_suivi_d_un_espace() {
    // AUDIT A-9 : le nom ne se colle pas à la colonne Git
    let Some(mut banc) = banc(|h| {
        let depot = h.join("un-nom-de-projet-vraiment-tres-long-pour-la-colonne");
        ecrire(&depot.join("package.json"), "{}");
        ecrire(&depot.join("node_modules/x/i.js"), "x");
        true
    }) else {
        return;
    };

    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    let ligne = texte
        .lines()
        .find(|l| l.contains("▸ un-nom-de"))
        .unwrap_or_else(|| panic!("{texte}"));
    assert!(
        ligne.contains("… "),
        "coupé par « … » puis un espace : {ligne}"
    );
}

#[test]
fn a_80_colonnes_la_recette_repliee_reste_alignee_sous_le_dossier() {
    // AUDIT C-5 : « dépendances Node · ↻ npm install » replié dans la fiche
    let Some(mut banc) = banc(depot_non_pousse) else {
        return;
    };
    choisir(&mut banc, "appli");

    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    let fiche: Vec<&str> = texte
        .lines()
        .filter_map(|l| l.rsplit_once('│').map(|(avant, _)| avant))
        .filter_map(|l| l.rsplit_once("││").map(|(_, fiche)| fiche))
        .collect();
    let debut = fiche
        .iter()
        .position(|l| l.contains("dépendances"))
        .unwrap_or_else(|| panic!("{texte}"));
    let suite = fiche[debut + 1];
    // Marge d'une colonne, puis le retrait de 11 sous « node_modules »
    assert!(
        suite.starts_with(&" ".repeat(12)) && !suite.trim().is_empty(),
        "« {suite} » : {texte}"
    );
    let recette: String = fiche[debut..]
        .iter()
        .take(4)
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(recette.contains("npm install"), "{recette}");
}

#[test]
fn espace_sur_un_projet_met_ses_dossiers_regenerables_au_panier() {
    // Préparer
    let Some(mut banc) = banc(|_| true) else {
        return;
    };
    choisir(&mut banc, "site");

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    let mut au_panier: Vec<PathBuf> = banc
        .app
        .panier
        .elements()
        .iter()
        .map(|e| e.chemin.clone())
        .collect();
    au_panier.sort();
    assert_eq!(
        au_panier,
        [banc.chemin("site/.next"), banc.chemin("site/node_modules")]
    );
}

#[test]
fn un_projet_jamais_pousse_met_ses_dossiers_ignores_au_panier_avec_un_avertissement() {
    // Préparer : node_modules est ignoré par git (AUDIT D-1).
    let Some(mut banc) = banc(depot_non_pousse) else {
        return;
    };
    choisir(&mut banc, "appli");
    let fiche = rendu(&mut banc.app);

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    assert!(fiche.contains("les dossiers ignorés par git"), "{fiche}");
    let au_panier: Vec<_> = banc
        .app
        .panier
        .elements()
        .iter()
        .map(|e| &e.chemin)
        .collect();
    assert_eq!(au_panier, [&banc.chemin("appli/node_modules")]);
    let message = banc.app.message.clone().unwrap();
    assert!(
        message.contains("1 dossier de « appli » ajouté"),
        "{message}"
    );
    assert!(message.contains("⚠ Ignoré par git dans appli"), "{message}");
    assert!(message.contains("jamais poussée"), "{message}");
}

#[test]
fn un_dossier_suivi_par_git_n_est_jamais_mis_au_panier() {
    // Préparer : un projet PHP poussé dont le vendor/ est commité.
    let Some(mut banc) = banc(|h| {
        let distant = h.join("distant.git");
        let depot = h.join("php");
        ecrire(&depot.join("composer.json"), "{}");
        ecrire(&depot.join("vendor/lib.php"), "<?php");
        git(h, &["init", "--bare", "distant.git"])
            && git(&depot, &["init", "-b", "main"])
            && git(&depot, &["add", "."])
            && git(&depot, &["commit", "-m", "premier"])
            && git(
                &depot,
                &["remote", "add", "origin", distant.to_str().unwrap()],
            )
            && git(&depot, &["push", "-u", "origin", "main"])
    }) else {
        return;
    };
    choisir(&mut banc, "php");

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));

    // Vérifier
    assert!(
        banc.app.panier.is_empty(),
        "{:?}",
        banc.app.panier.elements()
    );
    let message = banc.app.message.clone().unwrap();
    assert!(message.contains("suivi par git"), "{message}");
}

#[test]
fn un_dossier_regenerable_part_a_la_corbeille_et_disparait_de_la_liste() {
    // Préparer : node_modules seul, depuis le projet déplié.
    let Some(mut banc) = banc(|_| true) else {
        return;
    };
    choisir(&mut banc, "site");
    touche(&mut banc.app, KeyCode::Right);
    let ligne = banc
        .app
        .dev
        .lignes()
        .iter()
        .position(|l| {
            matches!(l, j_disk_doctor::ui::onglet_dev::LigneDev::Regenerable(p, r)
                if banc.app.dev.projets[*p].regenerables[*r].chemin.ends_with("node_modules"))
        })
        .unwrap();
    banc.app.dev.aller(ligne);
    touche(&mut banc.app, KeyCode::Char(' '));

    // Agir
    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();

    // Vérifier
    assert!(!banc.chemin("site/node_modules").exists());
    assert!(banc.chemin("site/package.json").exists());
    assert!(banc.chemin("site/.next").exists());
    let site = banc
        .app
        .dev
        .projets
        .iter()
        .find(|p| p.nom() == "site")
        .unwrap();
    assert_eq!(site.regenerables.len(), 1, "seul .next reste proposé");
}

#[test]
fn le_sous_onglet_outils_montre_les_versions_et_la_commande_officielle() {
    // Préparer : deux versions de Node posées par nvm.
    let Some(mut banc) = banc(|h| {
        ecrire(&h.join(".nvm/versions/node/v16.20.2/bin/node"), "elf");
        ecrire(&h.join(".nvm/versions/node/v22.1.0/bin/node"), "elf");
        ecrire(&h.join("site/.nvmrc"), "16");
        true
    }) else {
        return;
    };

    // Agir : Maj+Tab vers « Outils installés », puis la première version.
    touche(&mut banc.app, KeyCode::BackTab);
    touche(&mut banc.app, KeyCode::Down);
    let texte = rendu(&mut banc.app);

    // Vérifier
    assert_eq!(banc.app.onglet_actif, Onglet::Dev, "on reste dans l'onglet");
    assert!(texte.contains("[Outils"), "{texte}");
    assert!(texte.contains("▾ Node (nvm) · 2 versions"), "{texte}");
    assert!(texte.contains("v22.1.0"), "{texte}");
    assert!(texte.contains("nvm uninstall v16.20.2"), "fiche : {texte}");
    assert!(texte.contains("Utilisée par 1 projet :"), "fiche : {texte}");
    let ligne_22 = texte.lines().find(|l| l.contains("v22.1.0")).unwrap();
    assert!(ligne_22.contains("aucun"), "{ligne_22}");

    // Espace ne met rien au panier : lecture seule.
    touche(&mut banc.app, KeyCode::Char(' '));
    assert!(banc.app.panier.is_empty());

    // Tab passe à Projets, à Inutilisés, puis à l'onglet suivant.
    touche(&mut banc.app, KeyCode::Tab);
    assert_eq!(banc.app.onglet_actif, Onglet::Dev);
    let texte = rendu(&mut banc.app);
    assert!(
        texte.contains("Outils demandés"),
        "fiche du projet : {texte}"
    );
    assert!(texte.contains("v16.20.2 (nvm)"), "{texte}");
    touche(&mut banc.app, KeyCode::Tab);
    assert_eq!(banc.app.onglet_actif, Onglet::Dev, "puis Inutilisés");
    touche(&mut banc.app, KeyCode::Tab);
    assert_ne!(banc.app.onglet_actif, Onglet::Dev);
}

/// Trois Node par nvm (le site demande 16, la 18 est par défaut) : la 14
/// est inutilisée.
fn trois_node(h: &Path) -> bool {
    for v in ["v14.21.3", "v16.20.2", "v18.20.5"] {
        ecrire(&h.join(format!(".nvm/versions/node/{v}/bin/node")), "elf");
    }
    ecrire(&h.join(".nvm/alias/default"), "18");
    ecrire(&h.join("site/.nvmrc"), "16");
    true
}

/// Ouvre le sous-onglet Inutilisés.
fn inutilises(banc: &mut Banc) {
    touche(&mut banc.app, KeyCode::Tab);
}

#[test]
fn seule_la_version_inutilisee_est_proposee_et_part_a_la_corbeille() {
    // Préparer : nvm est une fonction du shell, jamais un programme du PATH.
    let Some(mut banc) = banc(trois_node) else {
        return;
    };
    inutilises(&mut banc);
    let texte = rendu(&mut banc.app);
    assert!(texte.contains("[Inutilisés (1 · "), "{texte}");
    assert!(texte.contains("v14.21.3"), "{texte}");
    assert!(
        !texte.contains("v16.20.2"),
        "utilisée par le site : {texte}"
    );
    assert!(
        texte.contains("site 16 (.nvmrc)"),
        "la fiche dit pourquoi : {texte}"
    );

    // Agir
    touche(&mut banc.app, KeyCode::Char(' '));
    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();

    // Vérifier
    assert!(!banc.chemin(".nvm/versions/node/v14.21.3").exists());
    assert!(banc.chemin(".nvm/versions/node/v16.20.2").exists());
    assert!(banc.chemin(".nvm/versions/node/v18.20.5").exists());
    assert!(banc.app.dev.inutilises.is_empty(), "elle quitte la liste");
}

#[test]
fn une_commande_officielle_installee_est_proposee_plutot_que_la_corbeille() {
    // Préparer : les mêmes versions posées par fnm, et un faux `fnm` dans
    // un PATH jetable (jamais lancé ici).
    let Some(mut banc) = banc(|h| {
        for v in ["v14.21.3", "v16.20.2"] {
            ecrire(
                &h.join(format!(
                    ".local/share/fnm/node-versions/{v}/installation/bin/node"
                )),
                "elf",
            );
        }
        ecrire(&h.join("site/.nvmrc"), "16");
        true
    }) else {
        return;
    };
    let bin = TempDir::new().unwrap();
    let faux = bin.path().join("fnm");
    fs::write(&faux, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&faux, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    banc.app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    inutilises(&mut banc);

    // Agir : Espace, puis x.
    touche(&mut banc.app, KeyCode::Char(' '));
    let message = banc.app.message.clone().unwrap();
    touche(&mut banc.app, KeyCode::Char('x'));

    // Vérifier
    assert!(banc.app.panier.is_empty(), "la commande passe d'abord");
    assert!(
        message.contains("x pour lancer « fnm uninstall v14.21.3 »"),
        "{message}"
    );
    match &banc.app.fenetre {
        Some(Fenetre::ConfirmerCommande {
            demande,
            confirmer_choisi,
        }) => {
            assert_eq!(demande.arguments, ["fnm", "uninstall", "v14.21.3"]);
            assert!(!confirmer_choisi, "Annuler est choisi par défaut");
        }
        autre => panic!("pas de confirmation : {autre:?}"),
    }
}

// --- Commande de réinstallation (E5-12) -------------------------------------------

#[test]
fn un_dossier_regenerable_supprime_garde_la_commande_qui_le_recree() {
    // Préparer : un fichier de verrouillage npm, node_modules choisi
    let Some(mut banc) = banc(|h| {
        ecrire(&h.join("site/package-lock.json"), "{}");
        true
    }) else {
        return;
    };
    let attendu = format!(
        "cd {} && npm ci",
        j_disk_doctor::commande::texte_shell(&[banc.chemin("site").to_string_lossy().into_owned()])
    );
    choisir(&mut banc, "site");
    touche(&mut banc.app, KeyCode::Right);
    let ligne = banc
        .app
        .dev
        .lignes()
        .iter()
        .position(|l| {
            matches!(l, j_disk_doctor::ui::onglet_dev::LigneDev::Regenerable(p, r)
                if banc.app.dev.projets[*p].regenerables[*r].chemin.ends_with("node_modules"))
        })
        .unwrap();
    banc.app.dev.aller(ligne);
    let fiche = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('C'));
    let avant = banc.app.a_copier.take();
    touche(&mut banc.app, KeyCode::Char(' '));

    // Agir : à la corbeille
    banc.app.ouvrir_panier();
    touche(&mut banc.app, KeyCode::Enter);
    banc.app.confirmer();
    let compte_rendu = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('C'));

    // Vérifier : la fiche, le panier, le compte rendu, la copie, le journal
    assert!(fiche.contains("npm ci"), "fiche : {fiche}");
    assert!(fiche.contains("C copier la commande"), "barre : {fiche}");
    assert_eq!(avant, Some(vec![attendu.clone()]), "C avant la suppression");
    assert!(!banc.chemin("site/node_modules").exists());
    assert!(compte_rendu.contains("↻ cd "), "{compte_rendu}");
    assert!(compte_rendu.contains("&& npm ci"), "{compte_rendu}");
    assert_eq!(banc.app.a_copier, Some(vec![attendu.clone()]));
    let journal = j_disk_doctor::journal::Journal::ouvrir(banc._donnees.path())
        .unwrap()
        .dernieres(1)
        .unwrap();
    assert_eq!(journal[0].reinstaller.as_deref(), Some(attendu.as_str()));

    // L'onglet Journal la montre sous l'entrée.
    banc.app.fenetre = None;
    touche(&mut banc.app, KeyCode::Char('8'));
    let onglet = rendu(&mut banc.app);
    assert!(onglet.contains("↻ cd "), "{onglet}");
}

#[test]
fn une_version_desinstallee_dit_comment_la_reinstaller() {
    // Préparer : deux Node par fnm, le site demande la 16 ; un faux `fnm`
    // qui réussit sans rien faire, dans un PATH jetable.
    let Some(mut banc) = banc(|h| {
        for v in ["v14.21.3", "v16.20.2"] {
            ecrire(
                &h.join(format!(
                    ".local/share/fnm/node-versions/{v}/installation/bin/node"
                )),
                "elf",
            );
        }
        ecrire(&h.join("site/.nvmrc"), "16");
        true
    }) else {
        return;
    };
    let bin = TempDir::new().unwrap();
    let faux = bin.path().join("fnm");
    fs::write(&faux, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&faux, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    banc.app.chemins_programmes = Some(bin.path().as_os_str().to_os_string());
    inutilises(&mut banc);
    let fiche = rendu(&mut banc.app);

    // Agir : x, confirmer, la commande, le bilan
    touche(&mut banc.app, KeyCode::Char('x'));
    banc.app.confirmer_commande();
    let demande = banc.app.commande_a_lancer.take().unwrap();
    banc.app
        .commande_terminee(j_disk_doctor::commande::executer(&demande));
    let bilan = rendu(&mut banc.app);
    touche(&mut banc.app, KeyCode::Char('C'));

    // Vérifier
    assert!(
        fiche.contains("↻ Réinstaller : fnm install"), // (la fiche replie la suite)
        "{fiche}"
    );
    assert_eq!(demande.reinstaller.as_deref(), Some("fnm install v14.21.3"));
    assert!(bilan.contains("Pour la réinstaller"), "{bilan}");
    assert!(bilan.contains("↻ fnm install v14.21.3"), "{bilan}");
    assert_eq!(
        banc.app.a_copier,
        Some(vec!["fnm install v14.21.3".to_string()])
    );
    let journal = j_disk_doctor::journal::Journal::ouvrir(banc._donnees.path())
        .unwrap()
        .dernieres(1)
        .unwrap();
    assert_eq!(
        journal[0].reinstaller.as_deref(),
        Some("fnm install v14.21.3")
    );
}

#[test]
fn la_molette_deplace_la_selection_dans_la_liste() {
    use j_disk_doctor::ui::Cible;
    use ratatui::crossterm::event::{MouseEvent, MouseEventKind};
    let Some(mut banc) = banc(depot_non_pousse) else {
        return;
    };
    rendu(&mut banc.app);
    let rect = banc.app.zones.rect_de(Cible::Ligne(0)).expect("une ligne");
    let molette = |app: &mut App, kind| {
        app.gerer_souris(MouseEvent {
            kind,
            column: rect.x + 2,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        })
    };

    // Deux projets : la molette s'arrête au dernier.
    molette(&mut banc.app, MouseEventKind::ScrollDown);
    assert_eq!(banc.app.dev.curseur.selection, 1);
    molette(&mut banc.app, MouseEventKind::ScrollUp);
    assert_eq!(banc.app.dev.curseur.selection, 0);
}

#[test]
fn un_texte_de_liste_vide_garde_sa_marge_sur_chaque_ligne() {
    // Préparer : aucun outil installé ; à 80 colonnes, le texte du
    // sous-onglet Outils tient sur deux lignes.
    let Some(mut banc) = banc(|_| true) else {
        return;
    };
    touche(&mut banc.app, KeyCode::BackTab);

    // Agir
    let texte = rendu_de_taille(&mut banc.app, 80, 24);

    // Vérifier : chaque ligne du texte commence une colonne après le cadre
    // (« │ A… »), la ligne repliée comme la première. Le texte s'arrête à
    // la première ligne vide (« │  » suivi d'espaces).
    let lignes: Vec<&str> = texte
        .lines()
        .skip_while(|l| !l.contains("Aucun outil trouvé"))
        .take_while(|l| l.chars().nth(2).is_some_and(|c| c != ' '))
        .collect();
    assert!(lignes.len() >= 2, "texte replié attendu :\n{texte}");
    for ligne in lignes {
        let debut: String = ligne.chars().take(3).collect();
        assert!(
            debut.starts_with("│ ") && !debut.ends_with(' '),
            "marge perdue : « {ligne} »\n{texte}"
        );
    }
}

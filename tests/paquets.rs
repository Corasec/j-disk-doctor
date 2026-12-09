//! Fichiers des paquets (S-13) : à quel paquet appartient un fichier, pour
//! chaque famille de distributions, et ce qu'en font le panier et la fiche
//! de l'Explorateur. Faux systèmes jetables ; aucune base réelle n'est lue.

mod commun;

use std::path::Path;
use std::time::{Duration, Instant};

use commun::systeme_factice::{Systeme, construire, ecrire, executable};
use j_disk_doctor::applis::proprietaires::Proprietaires;
use j_disk_doctor::corbeille::Contexte;
use j_disk_doctor::index::emplacement::Destination;
use j_disk_doctor::panier::Identite;
use j_disk_doctor::panier::admissibilite::Candidat;
use j_disk_doctor::ui::{App, Config, LecturePaquets};

/// Les paquets qui possèdent `chemin`, « nom (gestionnaire) ».
fn possesseurs(p: &Proprietaires, chemin: &str) -> Option<String> {
    p.possession(Path::new(chemin)).map(|x| x.texte())
}

#[test]
fn chaque_famille_de_distributions_dit_qui_possede_quoi() {
    // Préparer : sur un même faux système, une base de chaque format.
    let s = construire();
    let r = s.racine();
    // pacman (Arch) : chemins relatifs, nom dans desc.
    ecrire(
        &r.join("var/lib/pacman/local/firefox-150-1/desc"),
        b"%NAME%\nfirefox\n",
    );
    ecrire(
        &r.join("var/lib/pacman/local/firefox-150-1/files"),
        b"%FILES%\nusr/\nusr/lib/firefox/firefox\n\n%BACKUP%\netc/x\n",
    );
    // apk (Alpine) : F: dossier, R: fichier.
    ecrire(
        &r.join("lib/apk/db/installed"),
        b"P:htop\nV:3\nF:usr/bin\nR:htop\n\nP:musl\nF:lib\nR:ld-musl.so\n",
    );
    // portage (Gentoo) : un chemin avec une espace, un lien.
    ecrire(
        &r.join("var/db/pkg/app-editors/vim-9.0/CONTENTS"),
        b"dir /usr/share/vim\nobj /usr/share/vim/mon fichier.txt 0123abcd 1700000000\nsym /usr/bin/vi -> vim 1700000000\n",
    );
    // pkgtools (Slackware) : après « FILE LIST: », chemins relatifs.
    ecrire(
        &r.join("var/lib/pkgtools/packages/nano-8.0-x86_64-1"),
        b"PACKAGE NAME: nano\nFILE LIST:\n./\ninstall/slack-desc\nusr/bin/nano\n",
    );
    // xbps (Void) : plist XML, entités.
    ecrire(
        &r.join("var/db/xbps/.curl-files.plist"),
        b"<dict><key>files</key><array><dict><key>file</key><string>/usr/bin/curl&amp;co</string><key>sha256</key><string>ab</string></dict></array></dict>",
    );
    // eopkg (Solus) : files.xml, chemins relatifs.
    ecrire(
        &r.join("var/lib/eopkg/package/git/files.xml"),
        b"<Files><File><Path>usr/bin/git</Path></File></Files>",
    );

    // Agir
    let p = Proprietaires::lire(&s.sources());

    // Vérifier
    assert_eq!(
        possesseurs(&p, "/usr/bin/gimp").as_deref(),
        Some("gimp (dpkg)")
    );
    assert_eq!(
        possesseurs(&p, "/usr/lib/firefox").as_deref(),
        Some("firefox (pacman)")
    );
    assert!(
        possesseurs(&p, "/etc/x").is_none(),
        "%BACKUP% n'est pas %FILES%"
    );
    assert_eq!(
        possesseurs(&p, "/usr/bin/htop").as_deref(),
        Some("htop (apk)")
    );
    assert_eq!(
        possesseurs(&p, "/usr/share/vim/mon fichier.txt").as_deref(),
        Some("app-editors/vim-9.0 (portage)")
    );
    assert_eq!(
        possesseurs(&p, "/usr/bin/vi").as_deref(),
        Some("app-editors/vim-9.0 (portage)")
    );
    assert_eq!(
        possesseurs(&p, "/usr/bin/nano").as_deref(),
        Some("nano-8.0-x86_64-1 (pkgtools)")
    );
    assert!(possesseurs(&p, "/install").is_none());
    assert_eq!(
        possesseurs(&p, "/usr/bin/curl&co").as_deref(),
        Some("curl (xbps)")
    );
    assert_eq!(
        possesseurs(&p, "/usr/bin/git").as_deref(),
        Some("git (eopkg)")
    );
    assert_eq!(
        p.gestionnaires,
        [
            "dpkg", "pacman", "apk", "portage", "pkgtools", "xbps", "eopkg"
        ]
    );
}

#[test]
fn rpm_est_interroge_par_sa_commande() {
    // Préparer : une base rpm et un faux rpm qui répond comme `rpm -qa`.
    let s = construire();
    let r = s.racine();
    std::fs::create_dir_all(r.join("usr/lib/sysimage/rpm")).unwrap();
    executable(
        &r.join("bin/rpm"),
        "#!/bin/sh\nprintf 'bash\\t/usr/bin/bash\\nbash\\t/usr/share/doc/bash\\nzsh\\t/usr/bin/zsh\\n'\n",
    );

    // Agir
    let p = Proprietaires::lire(&s.sources());

    // Vérifier
    assert_eq!(
        possesseurs(&p, "/usr/bin/bash").as_deref(),
        Some("bash (rpm)")
    );
    // Le faux système a aussi gimp (dpkg) dans /usr/bin.
    assert_eq!(
        possesseurs(&p, "/usr/bin").as_deref(),
        Some("bash (rpm), gimp (dpkg), zsh (rpm)")
    );
}

/// L'application sur le faux système : journal et corbeille jetables.
fn banc() -> (App, Systeme) {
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
    app.environnement = Some(sources.env.clone());
    app.racine_systeme = sources.racine.clone();
    app.chemins_programmes = Some(sources.path.clone());
    (app, systeme)
}

fn candidat(chemin: &Path) -> Candidat {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(chemin).unwrap();
    Candidat {
        chemin: chemin.to_path_buf(),
        identite: Some(Identite {
            peripherique: m.dev(),
            inode: m.ino(),
        }),
        taille: 4096,
        est_dossier: m.is_dir(),
        id_dossier: None,
        est_partition: false,
        est_petits_fichiers: false,
    }
}

#[test]
fn un_fichier_d_un_paquet_ne_va_pas_au_panier() {
    // Préparer : /opt/vlc-greffons/greffon appartient au paquet vlc.
    let (mut app, s) = banc();
    let greffon = s.racine().join("opt/vlc-greffons/greffon");

    // Agir
    app.basculer_candidat(candidat(&greffon), "greffon");

    // Vérifier
    assert!(app.panier.is_empty());
    let message = app.message.clone().unwrap();
    assert!(
        message.contains("appartient au paquet vlc (dpkg)"),
        "{message}"
    );
    assert!(message.contains("onglet 9"), "{message}");
}

#[test]
fn un_dossier_qui_contient_un_seul_fichier_d_un_paquet_est_refuse_entier() {
    // Préparer : le dossier contient aussi un fichier à soi.
    let (mut app, s) = banc();
    let dossier = s.racine().join("opt/vlc-greffons");
    ecrire(&dossier.join("a-moi.txt"), b"x");

    // Agir
    app.basculer_candidat(candidat(&dossier), "vlc-greffons");

    // Vérifier
    assert!(app.panier.is_empty());
    let message = app.message.clone().unwrap();
    assert!(
        message.contains("contient des fichiers du paquet vlc"),
        "{message}"
    );
}

#[test]
fn un_dossier_sans_fichier_de_paquet_va_au_panier() {
    // Préparer : /opt/android-studio n'appartient à aucun paquet.
    let (mut app, s) = banc();

    // Agir
    app.basculer_candidat(
        candidat(&s.racine().join("opt/android-studio")),
        "android-studio",
    );

    // Vérifier
    assert_eq!(app.panier.len(), 1, "{:?}", app.message);
}

#[test]
fn le_dossier_personnel_ne_fait_jamais_lire_les_bases() {
    // Préparer
    let (mut app, s) = banc();

    // Agir
    app.basculer_candidat(candidat(&s.home().join(".cache/gimp")), "gimp");

    // Vérifier
    assert_eq!(app.panier.len(), 1);
    assert!(matches!(app.paquets, LecturePaquets::AFaire));
}

#[test]
fn la_fiche_annonce_le_paquet_sans_faire_attendre_l_affichage() {
    // Préparer
    let (mut app, s) = banc();
    let gimp = s.racine().join("usr/bin/gimp");
    ecrire(&gimp, b"x");

    // Agir : la première fois, la lecture part en arrière-plan.
    let d_abord = app.ligne_paquet(&gimp, false);
    let debut = Instant::now();
    while !matches!(app.paquets, LecturePaquets::Prete(_)) {
        assert!(
            debut.elapsed() < Duration::from_secs(10),
            "lecture trop lente"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.relever_paquets();
    }
    let ensuite = app.ligne_paquet(&gimp, false);
    let dossier = app.ligne_paquet(&s.racine().join("usr/bin"), true);
    let a_soi = app.ligne_paquet(&s.racine().join("opt/android-studio"), true);

    // Vérifier
    assert_eq!(d_abord.as_deref(), Some("Paquets : lecture des bases…"));
    assert_eq!(ensuite.as_deref(), Some("Paquet : gimp (dpkg)"));
    assert_eq!(
        dossier.as_deref(),
        Some("Contient des fichiers de : gimp (dpkg)")
    );
    assert_eq!(a_soi, None);
}

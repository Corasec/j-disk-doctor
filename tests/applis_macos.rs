//! Onglet Applications sur macOS et Homebrew (E9-8, D-112) : applis
//! `.app` (plist binaire et XML), casks, App Store, formules. Tout est lu
//! dans un faux système jetable ; macOS est choisi par
//! `Environnement::systeme`, sous Linux.

mod commun;

use std::os::unix::fs::symlink;
use std::path::Path;

use commun::systeme_factice::{ecrire, executable};
use j_disk_doctor::applis::{self, Appli, Desinstallation, Inventaire, Methode, Origine, Sources};
use j_disk_doctor::plateforme::Systeme;
use j_disk_doctor::regles::Environnement;
use tempfile::TempDir;

/// `CFBundleDisplayName` « Lecteur Á » (UTF-16), identifiant
/// `com.exemple.lecteur`, version 2.4.1 : écrit par `plistlib` de Python,
/// au format binaire.
const LECTEUR_BINAIRE: &str = "62706c6973743030d90102030405060708090a0b0f1011121314155f1013434642756e646c65446973706c61794e616d655f1015434642756e646c65446f63756d656e7454797065735f1012434642756e646c654964656e7469666965725c434642756e646c654e616d655f101a434642756e646c6553686f727456657273696f6e537472696e675f100f434642756e646c6556657273696f6e5f10164c534d696e696d756d53797374656d56657273696f6e5f10174e53486967685265736f6c7574696f6e43617061626c65564e6f6d62726569004c006500630074006500750072002000c1a10cd10d0e5f1010434642756e646c65547970654e616d6553446f635f1013636f6d2e6578656d706c652e6c656374657572594c656374657572204155322e342e31533234315431322e300912000111700008001b00310049005e006b0088009a00b300cd00d400e700e900ec00ff0103011901230129012d013201330000000000000201000000000000001600000000000000000000000000000138";

fn octets(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn info_plist(identifiant: &str, nom: &str, version: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\
         <key>CFBundleIdentifier</key><string>{identifiant}</string>\n\
         <key>CFBundleName</key><string>{nom}</string>\n\
         <key>CFBundleShortVersionString</key><string>{version}</string>\n\
         </dict>\n</plist>\n"
    )
}

/// Un faux Mac (ou un faux Linux avec Homebrew) : sa racine, le dossier
/// personnel `Users/ana` dedans.
struct Machine {
    dossier: TempDir,
}

impl Machine {
    fn racine(&self) -> &Path {
        self.dossier.path()
    }

    fn sources(&self, systeme: Systeme) -> Sources {
        Sources {
            racine: self.racine().to_path_buf(),
            env: Environnement {
                systeme,
                ..Environnement::depuis(&self.racine().join("Users/ana"), |_| None)
            },
            path: self.racine().join("bin").into_os_string(),
        }
    }
}

/// - `/Applications` : Lecteur A (plist binaire, glissée à la main),
///   Éditeur B (cask `editeur-b`), Magasin C (App Store), Safari (Apple,
///   écartée), `Suite D/Outil D.app` (dans un sous-dossier) ;
///   `~/Applications/Perso E.app` sans `Info.plist`.
/// - Homebrew dans `/opt/homebrew` : formules `pv` (demandée), `ncurses`
///   (dépendance), `xz` en deux versions (`opt/xz` vise 5.8.4) ; casks
///   `editeur-b` (son appli) et `police-f` (des polices, pas d'appli).
fn mac() -> Machine {
    let machine = Machine {
        dossier: TempDir::new().unwrap(),
    };
    let r = machine.racine();
    let apps = r.join("Applications");
    ecrire(
        &apps.join("Lecteur A.app/Contents/Info.plist"),
        &octets(LECTEUR_BINAIRE),
    );
    ecrire(
        &apps.join("Lecteur A.app/Contents/MacOS/lecteur"),
        &[0; 3000],
    );
    ecrire(
        &apps.join("Éditeur B.app/Contents/Info.plist"),
        info_plist("com.exemple.editeur-b", "Éditeur B", "2.0").as_bytes(),
    );
    ecrire(
        &apps.join("Magasin C.app/Contents/Info.plist"),
        info_plist("com.exemple.magasin", "Magasin C", "5.1").as_bytes(),
    );
    ecrire(
        &apps.join("Magasin C.app/Contents/_MASReceipt/receipt"),
        b"recu",
    );
    ecrire(
        &apps.join("Safari.app/Contents/Info.plist"),
        info_plist("com.apple.Safari", "Safari", "19.0").as_bytes(),
    );
    ecrire(
        &apps.join("Suite D/Outil D.app/Contents/Info.plist"),
        info_plist("com.exemple.outil-d", "Outil D", "1.0").as_bytes(),
    );
    ecrire(&apps.join("Suite D/Lisez-moi.txt"), b"texte");
    ecrire(
        &r.join("Users/ana/Applications/Perso E.app/Contents/MacOS/perso"),
        b"#!/bin/sh\n",
    );

    let brew = r.join("opt/homebrew");
    let recu = |demande: bool| {
        format!(
            "{{\"installed_on_request\":{demande},\"installed_as_dependency\":{},\
             \"time\":1797614358}}",
            !demande
        )
    };
    ecrire(
        &brew.join("Cellar/pv/1.12.7/INSTALL_RECEIPT.json"),
        recu(true).as_bytes(),
    );
    ecrire(&brew.join("Cellar/pv/1.12.7/bin/pv"), &[0; 2000]);
    ecrire(
        &brew.join("Cellar/ncurses/6.6/INSTALL_RECEIPT.json"),
        recu(false).as_bytes(),
    );
    for version in ["5.8.4", "5.8.5"] {
        ecrire(
            &brew.join(format!("Cellar/xz/{version}/INSTALL_RECEIPT.json")),
            recu(true).as_bytes(),
        );
    }
    std::fs::create_dir_all(brew.join("opt")).unwrap();
    symlink("../Cellar/xz/5.8.4", brew.join("opt/xz")).unwrap();

    let cask = brew.join("Caskroom/editeur-b");
    ecrire(&cask.join("2.0/.vide"), b"");
    ecrire(
        &cask.join(".metadata/INSTALL_RECEIPT.json"),
        "{\"uninstall_artifacts\":[{\"app\":[\"Éditeur B.app\"]},{\"zap\":[]}]}".as_bytes(),
    );
    let police = brew.join("Caskroom/police-f");
    ecrire(&police.join("1.0/ttf/Police-F.ttf"), &[0; 500]);
    ecrire(
        &police.join(".metadata/1.0/20261201000000.000/Casks/police-f.json"),
        b"{\"name\":[\"Police F\"],\"version\":\"1.0\",\"artifacts\":[{\"font\":[\"ttf/Police-F.ttf\"]}]}",
    );

    executable(&r.join("bin/brew"), "#!/bin/sh\n");
    executable(&r.join("bin/xdg-open"), "#!/bin/sh\n");
    machine
}

fn trouver<'a>(liste: &'a [Appli], id: &str) -> &'a Appli {
    liste.iter().find(|a| a.id == id).unwrap_or_else(|| {
        panic!(
            "{id} absent de {:?}",
            liste.iter().map(|a| &a.id).collect::<Vec<_>>()
        )
    })
}

fn inventaire(machine: &Machine, systeme: Systeme) -> Inventaire {
    applis::inventorier(&machine.sources(systeme))
}

#[test]
fn sur_mac_les_applis_sont_lues_dans_leur_info_plist() {
    // Agir
    let m = mac();
    let inv = inventaire(&m, Systeme::Mac);

    // Vérifier : plist binaire, nom affiché en UTF-16, version, taille.
    let lecteur = trouver(&inv.paquets, "com.exemple.lecteur");
    assert_eq!(lecteur.nom, "Lecteur Á");
    assert_eq!(lecteur.origine, Origine::AppMac);
    assert_eq!(lecteur.version.as_deref(), Some("2.4.1"));
    assert_eq!(lecteur.bundle.as_deref(), Some("com.exemple.lecteur"));
    assert_eq!(
        lecteur.lanceur.as_deref(),
        Some("Lecteur Á"),
        "l'appli est son lanceur"
    );
    assert!(lecteur.taille >= 3000, "mesurée : {}", lecteur.taille);
    assert!(
        lecteur.raison.contains("Applications"),
        "{}",
        lecteur.raison
    );
    // Une appli dans un sous-dossier, une autre sans Info.plist.
    assert_eq!(trouver(&inv.paquets, "com.exemple.outil-d").nom, "Outil D");
    let perso = trouver(&inv.paquets, "Perso E.app");
    assert_eq!(
        (perso.nom.as_str(), perso.bundle.as_deref()),
        ("Perso E", None)
    );
    // Les applis d'Apple font partie du système.
    assert!(inv.paquets.iter().all(|a| a.nom != "Safari"));
    assert!(
        inv.gestionnaires.contains(&"brew"),
        "{:?}",
        inv.gestionnaires
    );
}

#[test]
fn sur_mac_l_origine_dit_comment_enlever_l_appli() {
    // Agir
    let m = mac();
    let inv = inventaire(&m, Systeme::Mac);
    let path = m.racine().join("bin").into_os_string();

    // Vérifier : l'appli du cask porte le nom du cask (pour brew), et n'est
    // pas listée une seconde fois comme cask.
    let editeur = trouver(&inv.paquets, "editeur-b");
    assert_eq!(editeur.origine, Origine::HomebrewCask);
    assert_eq!(editeur.nom, "Éditeur B");
    assert_eq!(editeur.bundle.as_deref(), Some("com.exemple.editeur-b"));
    assert!(
        editeur
            .chemin
            .as_ref()
            .unwrap()
            .ends_with("Applications/Éditeur B.app")
    );
    assert_eq!(
        inv.paquets.iter().filter(|a| a.id == "editeur-b").count(),
        1
    );
    assert_eq!(
        applis::methode(editeur, &path),
        Methode::Commande(vec![
            "brew".into(),
            "uninstall".into(),
            "--cask".into(),
            "editeur-b".into()
        ])
    );
    let magasin = trouver(&inv.paquets, "com.exemple.magasin");
    assert_eq!(magasin.origine, Origine::AppStore);
    assert_eq!(applis::methode(magasin, &path), Methode::Finder);
    let lecteur = trouver(&inv.paquets, "com.exemple.lecteur");
    assert_eq!(applis::methode(lecteur, &path), Methode::Finder);
}

#[test]
fn x_sur_une_appli_sans_gestionnaire_la_montre_dans_le_dossier() {
    // Préparer
    let m = mac();
    let inv = inventaire(&m, Systeme::Mac);
    let lecteur = trouver(&inv.paquets, "com.exemple.lecteur");
    let path = m.racine().join("bin").into_os_string();

    // Agir
    let resultat = applis::desinstallation(lecteur, &path, Path::new("/nulle-part"), true);

    // Vérifier : le dossier qui la contient s'ouvre (ici sous Linux,
    // `xdg-open` ; sur un Mac, `open -R`, couvert par les tests d'`ouvrir`).
    let Ok(Desinstallation::Finder(ouverture)) = resultat else {
        panic!("{resultat:?}");
    };
    assert!(ouverture.programme.ends_with("xdg-open"), "{ouverture:?}");
    assert!(
        ouverture
            .arguments
            .iter()
            .any(|a| Path::new(a).ends_with("Applications")),
        "{ouverture:?}"
    );
}

#[test]
fn les_formules_demandees_sont_listees_les_dependances_non() {
    // Agir
    let m = mac();
    let inv = inventaire(&m, Systeme::Mac);

    // Vérifier
    let pv = trouver(&inv.paquets, "pv");
    assert_eq!(pv.origine, Origine::Homebrew);
    assert_eq!(pv.version.as_deref(), Some("1.12.7"));
    assert!(pv.taille >= 2000, "{}", pv.taille);
    assert!(pv.raison.contains("à la demande"), "{}", pv.raison);
    assert!(inv.paquets.iter().all(|a| a.id != "ncurses"), "dépendance");
    assert_eq!(
        trouver(&inv.paquets, "xz").version.as_deref(),
        Some("5.8.4"),
        "la version visée par opt/xz"
    );
}

#[test]
fn la_commande_d_une_formule_vise_brew_sans_sudo_et_mesure_le_dossier_homebrew() {
    // Préparer
    let m = mac();
    let inv = inventaire(&m, Systeme::Mac);
    let pv = trouver(&inv.paquets, "pv");
    let path = m.racine().join("bin").into_os_string();

    // Agir
    let resultat = applis::desinstallation(pv, &path, Path::new("/nulle-part"), true);

    // Vérifier
    let Ok(Desinstallation::Commande(demande)) = resultat else {
        panic!("{resultat:?}");
    };
    assert_eq!(demande.arguments, ["brew", "uninstall", "pv"]);
    assert_eq!(
        std::fs::canonicalize(&demande.chemin).unwrap(),
        std::fs::canonicalize(m.racine().join("opt/homebrew")).unwrap()
    );
}

#[test]
fn un_cask_sans_appli_est_liste_pour_lui_meme_sans_lanceur() {
    // Agir
    let m = mac();
    let inv = inventaire(&m, Systeme::Mac);

    // Vérifier : listé (avec `t`, tous les paquets), son nom affiché lu
    // dans sa description.
    let police = trouver(&inv.paquets, "police-f");
    assert_eq!(police.origine, Origine::HomebrewCask);
    assert_eq!(police.nom, "Police F");
    assert_eq!(police.version.as_deref(), Some("1.0"));
    assert_eq!(police.lanceur, None);
    assert!(police.taille >= 500, "{}", police.taille);
}

#[test]
fn sous_linux_homebrew_est_lu_mais_pas_les_applis_mac() {
    // Agir
    let m = mac();
    let inv = inventaire(&m, Systeme::Linux);

    // Vérifier : formules et casks oui ; aucune appli `.app` ; le cask
    // editeur-b, sans son appli, est listé pour lui-même.
    assert!(inv.paquets.iter().any(|a| a.id == "pv"));
    assert!(
        inv.paquets.iter().all(|a| a.bundle.is_none()),
        "aucune .app"
    );
    assert_eq!(
        trouver(&inv.paquets, "editeur-b")
            .chemin
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap(),
        "editeur-b"
    );
}

#[test]
fn sans_homebrew_ni_applis_rien_n_est_ajoute() {
    // Préparer : un système vide.
    let m = Machine {
        dossier: TempDir::new().unwrap(),
    };

    // Agir
    let inv = inventaire(&m, Systeme::Mac);

    // Vérifier
    assert!(inv.paquets.is_empty(), "{:?}", inv.paquets);
    assert!(!inv.gestionnaires.contains(&"brew"));
}

/// Essai sur un vrai Homebrew (`scripts/essai-homebrew.sh`) : son dossier
/// (`Cellar`, `Caskroom`, `opt`), copié d'un conteneur où `xz` et `pv`
/// (qui tire `ncurses`) et le cask `font-hack` ont été installés.
#[test]
#[ignore = "lancé par scripts/essai-homebrew.sh (JDD_ESSAI_HOMEBREW)"]
fn un_vrai_homebrew_est_lu_comme_attendu() {
    let racine = std::env::var_os("JDD_ESSAI_HOMEBREW").expect("JDD_ESSAI_HOMEBREW");
    let sources = Sources {
        racine: racine.into(),
        env: Environnement {
            systeme: Systeme::Linux,
            ..Environnement::depuis(Path::new("/nulle-part"), |_| None)
        },
        path: std::ffi::OsString::new(),
    };
    let inv = applis::inventorier(&sources);
    let resume: Vec<String> = inv
        .paquets
        .iter()
        .map(|a| format!("{} {:?} {:?} {}", a.id, a.origine, a.version, a.taille))
        .collect();
    println!("{}", resume.join("\n"));
    assert_eq!(inv.gestionnaires, ["brew"]);
    for id in ["xz", "pv"] {
        let a = trouver(&inv.paquets, id);
        assert_eq!(a.origine, Origine::Homebrew);
        assert!(a.taille > 0 && a.version.is_some(), "{id}");
    }
    assert!(
        inv.paquets.iter().all(|a| a.id != "ncurses"),
        "dépendance listée"
    );
    let police = trouver(&inv.paquets, "font-hack");
    assert_eq!(police.origine, Origine::HomebrewCask);
    assert_eq!(police.nom, "Hack");
}

//! Traces et restes des applis dans `~/Library` sur macOS (E9-8, D-113).
//! Tout est lu dans un faux Mac jetable ; macOS est choisi par
//! `Environnement::systeme`, sous Linux.

mod commun;

use std::path::Path;

use commun::systeme_factice::{ecrire, executable};
use j_disk_doctor::applis::{self, Appli, Inventaire, Nature, Sources};
use j_disk_doctor::plateforme::Systeme;
use j_disk_doctor::regles::Environnement;
use j_disk_doctor::risque::Risque;
use tempfile::TempDir;

/// Au-dessus du seuil des restes (1 Mo).
const DEUX_MO: usize = 2 * 1024 * 1024;

fn info_plist(identifiant: &str, nom: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\
         <key>CFBundleIdentifier</key><string>{identifiant}</string>\n\
         <key>CFBundleName</key><string>{nom}</string>\n\
         </dict>\n</plist>\n"
    )
}

/// Un faux Mac : `/Applications/Lecteur A.app` (`com.exemple.lecteur`),
/// un service du système (`/System/Library/CoreServices/Service X.app`,
/// `com.exemple.service`), un programme `/usr/libexec/servd`, et le
/// `~/Library` de `ana` :
/// - traces de Lecteur A : `Caches/com.exemple.lecteur`, `Application
///   Support/Lecteur A` (par son nom), `Preferences/com.exemple.lecteur.plist`
///   et `com.exemple.lecteur.assistant.plist` (sous-identifiant), `Saved
///   Application State/com.exemple.lecteur.savedState`,
///   `LaunchAgents/com.exemple.lecteur.maj.plist` ;
/// - restes : `Containers/com.ancien.visionneuse` et sa
///   `Preferences/com.ancien.visionneuse.plist` (un seul reste),
///   `Application Support/Ancien Outil` ;
/// - jamais des restes : `Caches/com.apple.Safari`, `Application
///   Support/AddressBook`, `Caches/com.exemple.service`, `Caches/servd`,
///   `LaunchAgents/jdd.check.plist`, `Group Containers/…`.
struct Mac {
    dossier: TempDir,
}

impl Mac {
    fn new() -> Self {
        let mac = Mac {
            dossier: TempDir::new().unwrap(),
        };
        let r = mac.dossier.path();
        ecrire(
            &r.join("Applications/Lecteur A.app/Contents/Info.plist"),
            info_plist("com.exemple.lecteur", "Lecteur A").as_bytes(),
        );
        ecrire(
            &r.join("System/Library/CoreServices/Service X.app/Contents/Info.plist"),
            info_plist("com.exemple.service", "Service X").as_bytes(),
        );
        executable(&r.join("usr/libexec/servd"), "#!/bin/sh\n");
        executable(&r.join("bin/xdg-open"), "#!/bin/sh\n");
        let gros = vec![1u8; DEUX_MO];
        let l = mac.library();
        for (chemin, contenu) in [
            ("Caches/com.exemple.lecteur/donnees", &gros[..]),
            ("Application Support/Lecteur A/base", &gros[..]),
            ("Preferences/com.exemple.lecteur.plist", b"<plist/>"),
            (
                "Preferences/com.exemple.lecteur.assistant.plist",
                b"<plist/>",
            ),
            (
                "Saved Application State/com.exemple.lecteur.savedState/fenetres",
                b"etat",
            ),
            ("LaunchAgents/com.exemple.lecteur.maj.plist", b"<plist/>"),
            ("Containers/com.ancien.visionneuse/Data/base", &gros[..]),
            ("Preferences/com.ancien.visionneuse.plist", b"<plist/>"),
            ("Application Support/Ancien Outil/base", &gros[..]),
            ("Caches/com.apple.Safari/donnees", &gros[..]),
            ("Application Support/AddressBook/base", &gros[..]),
            ("Caches/com.exemple.service/donnees", &gros[..]),
            ("Caches/servd/donnees", &gros[..]),
            ("LaunchAgents/jdd.check.plist", b"<plist/>"),
            (
                "Group Containers/EQUIPE.com.ancien.visionneuse/base",
                &gros[..],
            ),
        ] {
            ecrire(&l.join(chemin), contenu);
        }
        mac
    }

    fn library(&self) -> std::path::PathBuf {
        self.dossier.path().join("Users/ana/Library")
    }

    fn inventaire(&self, systeme: Systeme) -> Inventaire {
        let r = self.dossier.path();
        applis::inventorier(&Sources {
            racine: r.to_path_buf(),
            env: Environnement {
                systeme,
                ..Environnement::depuis(&r.join("Users/ana"), |_| None)
            },
            path: r.join("bin").into_os_string(),
        })
    }
}

fn lecteur(inv: &Inventaire) -> &Appli {
    inv.paquets
        .iter()
        .find(|a| a.id == "com.exemple.lecteur")
        .expect("Lecteur A listé")
}

/// La trace de l'appli à ce chemin (relatif à `~/Library`), s'il y en a une.
fn trace<'a>(appli: &'a Appli, library: &Path, chemin: &str) -> Option<&'a applis::Trace> {
    appli
        .traces
        .iter()
        .find(|t| t.chemin == library.join(chemin))
}

#[test]
fn les_traces_d_une_appli_mac_sont_trouvees_par_son_identifiant_et_son_nom() {
    // Agir
    let mac = Mac::new();
    let inv = mac.inventaire(Systeme::Mac);

    // Vérifier : chaque trace, avec son risque et sa nature.
    let l = mac.library();
    let appli = lecteur(&inv);
    for (chemin, risque, nature) in [
        (
            "Caches/com.exemple.lecteur",
            Risque::Regenerable,
            Nature::Cache,
        ),
        (
            "Application Support/Lecteur A",
            Risque::AVerifier,
            Nature::Donnees,
        ),
        (
            "Preferences/com.exemple.lecteur.plist",
            Risque::AVerifier,
            Nature::Configuration,
        ),
        (
            "Preferences/com.exemple.lecteur.assistant.plist",
            Risque::AVerifier,
            Nature::Configuration,
        ),
        (
            "Saved Application State/com.exemple.lecteur.savedState",
            Risque::Regenerable,
            Nature::EtatFenetres,
        ),
        (
            "LaunchAgents/com.exemple.lecteur.maj.plist",
            Risque::AVerifier,
            Nature::TacheDeFond,
        ),
    ] {
        let t = trace(appli, &l, chemin).unwrap_or_else(|| {
            panic!(
                "{chemin} absent de {:?}",
                appli.traces.iter().map(|t| &t.chemin).collect::<Vec<_>>()
            )
        });
        assert_eq!((t.risque, t.nature), (risque, nature), "{chemin}");
    }
    assert_eq!(appli.traces.len(), 6, "{:?}", appli.traces);
    assert!(appli.taille_traces() >= 2 * DEUX_MO as u64);
}

#[test]
fn les_restes_mac_sont_regroupes_par_nom_et_toujours_a_verifier() {
    // Agir
    let mac = Mac::new();
    let inv = mac.inventaire(Systeme::Mac);

    // Vérifier : le conteneur et la préférence de l'appli disparue font un
    // seul reste ; le dossier « Ancien Outil » un autre.
    let mut noms: Vec<&str> = inv.restes.iter().map(|r| r.nom.as_str()).collect();
    noms.sort_unstable();
    assert_eq!(noms, ["Ancien Outil", "com.ancien.visionneuse"]);
    let l = mac.library();
    let visionneuse = inv
        .restes
        .iter()
        .find(|r| r.nom == "com.ancien.visionneuse")
        .unwrap();
    let mut chemins: Vec<_> = visionneuse
        .traces
        .iter()
        .map(|t| t.chemin.clone())
        .collect();
    chemins.sort();
    assert_eq!(
        chemins,
        [
            l.join("Containers/com.ancien.visionneuse"),
            l.join("Preferences/com.ancien.visionneuse.plist"),
        ]
    );
    let natures: Vec<Nature> = visionneuse.traces.iter().map(|t| t.nature).collect();
    assert!(natures.contains(&Nature::ConteneurMac), "{natures:?}");
    assert!(
        inv.restes
            .iter()
            .flat_map(|r| &r.traces)
            .all(|t| t.risque == Risque::AVerifier)
    );
}

#[test]
fn ni_apple_ni_le_systeme_ni_jdd_ni_les_group_containers_ne_sont_des_restes() {
    // Agir
    let mac = Mac::new();
    let inv = mac.inventaire(Systeme::Mac);

    // Vérifier : aucun reste ni aucune trace dans ces dossiers.
    let l = mac.library();
    let partout: Vec<&Path> = inv
        .restes
        .iter()
        .chain(&inv.paquets)
        .flat_map(|a| &a.traces)
        .map(|t| t.chemin.as_path())
        .collect();
    for chemin in [
        "Caches/com.apple.Safari",
        "Application Support/AddressBook",
        "Caches/com.exemple.service",
        "Caches/servd",
        "LaunchAgents/jdd.check.plist",
        "Group Containers/EQUIPE.com.ancien.visionneuse",
    ] {
        assert!(
            !partout.iter().any(|c| c.starts_with(l.join(chemin))),
            "{chemin} proposé : {partout:?}"
        );
    }
}

#[test]
fn sous_linux_la_bibliotheque_n_est_pas_lue() {
    // Agir : le même dossier personnel, lu comme sous Linux.
    let mac = Mac::new();
    let inv = mac.inventaire(Systeme::Linux);

    // Vérifier : `~/Library` n'est qu'un dossier ordinaire, rien n'en
    // sort, ni trace ni reste.
    let l = mac.library();
    assert!(
        inv.restes
            .iter()
            .chain(&inv.paquets)
            .flat_map(|a| &a.traces)
            .all(|t| !t.chemin.starts_with(&l)),
        "{:?}",
        inv.restes
    );
}

//! Garde-fou de portabilité (D-105) : les appels propres à Linux ne
//! s'écrivent qu'aux **coutures** connues, listées dans la carte de
//! `src/plateforme.rs`. Ailleurs, ce test échoue : du code qui ne marcherait
//! que sous Linux ne peut pas entrer sans qu'on le voie, et sans qu'on dise
//! ce qu'il faut sur macOS.
//!
//! Pour ajouter un tel appel : le placer derrière `plateforme` (une
//! fonction `#[cfg(target_os = "linux")]` et sa jumelle, ou
//! `plateforme::disponible`), l'ajouter à la carte, puis à la liste
//! ci-dessous avec sa raison.

use std::path::{Path, PathBuf};

/// (motif, fichiers où il est permis, raison).
const COUTURES: &[(&str, &[&str], &str)] = &[
    (
        "\"/proc",
        &[
            "scan/montages.rs",
            "corbeille/verifications.rs",
            "corbeille/vidage.rs",
            "doublons/mod.rs",
            "snapshot/systeme.rs",
        ],
        "volumes ; corbeille (refusée hors Linux) ; zone jamais examinée par les doublons ; \
         nom de la machine du snapshot",
    ),
    ("mountinfo", &["scan/montages.rs"], "volumes"),
    (
        "statx",
        &["corbeille/mod.rs", "corbeille/vidage.rs"],
        "fonctions #[cfg(target_os = \"linux\")] de la corbeille",
    ),
    ("OFlags::PATH", &["plateforme.rs"], "REPERE_SEUL"),
    (
        "OFlags::NOATIME",
        &["plateforme.rs"],
        "SANS_DATE_D_OUVERTURE",
    ),
    (
        "NO_AUTOMOUNT",
        &["plateforme.rs", "corbeille/vidage.rs"],
        "SANS_AUTOMONTAGE ; fonction #[cfg(target_os = \"linux\")]",
    ),
    (
        "GET_SUBVOL_INFO",
        &["scan/instantanes.rs"],
        "fonction #[cfg(target_os = \"linux\")]",
    ),
    (
        "FS_IOC_FIEMAP",
        &["partage.rs"],
        "fonction #[cfg(target_os = \"linux\")]",
    ),
    ("\"xdg-open\"", &["ouvrir.rs"], "ouvrir (refusé hors Linux)"),
    (
        "\"gio\"",
        &["ouvrir.rs", "snapshot/configs.rs"],
        "ouvrir (refusé hors Linux) ; « gio » est aussi une unité de taille du snapshot",
    ),
    (
        "\"dbus-send\"",
        &["ouvrir.rs"],
        "ouvrir (refusé hors Linux)",
    ),
    (
        "\"notify-send\"",
        &["surveillance.rs"],
        "notification (« impossible » sans lui)",
    ),
    (
        "\"systemctl\"",
        &["planification.rs"],
        "scans planifiés (refusés hors Linux)",
    ),
    (
        "\"wl-copy\"",
        &["presse_papiers.rs"],
        "presse-papiers (seulement sous Wayland)",
    ),
    (
        "\"xclip\"",
        &["presse_papiers.rs"],
        "presse-papiers (seulement sous X11)",
    ),
    (
        "\"xsel\"",
        &["presse_papiers.rs"],
        "presse-papiers (seulement sous X11)",
    ),
];

fn fichiers_rust(dossier: &Path, trouves: &mut Vec<PathBuf>) {
    for entree in std::fs::read_dir(dossier).unwrap() {
        let chemin = entree.unwrap().path();
        if chemin.is_dir() {
            fichiers_rust(&chemin, trouves);
        } else if chemin.extension().is_some_and(|e| e == "rs") {
            trouves.push(chemin);
        }
    }
}

#[test]
fn les_appels_propres_a_linux_ne_s_ecrivent_qu_aux_coutures_connues() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut fichiers = Vec::new();
    fichiers_rust(&src, &mut fichiers);
    let mut hors_couture = Vec::new();
    for fichier in &fichiers {
        let relatif = fichier
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let texte = std::fs::read_to_string(fichier).unwrap();
        for (numero, ligne) in texte.lines().enumerate() {
            // Un commentaire peut parler de Linux sans rien appeler.
            if ligne.trim_start().starts_with("//") {
                continue;
            }
            for (motif, permis, _) in COUTURES {
                if ligne.contains(motif) && !permis.contains(&relatif.as_str()) {
                    hors_couture.push(format!("src/{relatif}:{} : {motif}", numero + 1));
                }
            }
        }
    }
    assert!(
        hors_couture.is_empty(),
        "appel propre à Linux hors des coutures (voir la carte de src/plateforme.rs) :\n{}",
        hors_couture.join("\n")
    );
}

#[test]
fn chaque_couture_permise_sert_encore() {
    // Une autorisation devenue inutile (code déplacé) est retirée : la
    // liste reste le reflet exact du code.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut inutiles = Vec::new();
    for (motif, permis, _) in COUTURES {
        for fichier in *permis {
            let texte = std::fs::read_to_string(src.join(fichier)).unwrap();
            let sert = texte
                .lines()
                .any(|l| !l.trim_start().starts_with("//") && l.contains(motif));
            if !sert {
                inutiles.push(format!("{motif} dans {fichier}"));
            }
        }
    }
    assert!(
        inutiles.is_empty(),
        "autorisations inutiles :\n{}",
        inutiles.join("\n")
    );
}

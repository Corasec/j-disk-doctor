//! La langue de `jdd` (E9-7) vue de la ligne de commande : le vrai
//! binaire, lancé avec différentes variables de langue et un dossier de
//! configuration jetable (aucune préférence réelle n'est lue).

use std::path::Path;
use std::process::{Command, Output};

/// `jdd <arguments>` avec ces variables de langue ; les préférences sont
/// lues dans `config`.
fn jdd(config: &Path, langue: &[(&str, &str)], arguments: &[&str]) -> Output {
    let mut commande = Command::new(env!("CARGO_BIN_EXE_jdd"));
    commande
        .args(arguments)
        .env("XDG_CONFIG_HOME", config)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG");
    for (nom, valeur) in langue {
        commande.env(nom, valeur);
    }
    commande.output().unwrap()
}

fn sortie(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn erreurs(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn l_aide_suit_la_langue_du_systeme() {
    // Préparer
    let config = tempfile::tempdir().unwrap();

    // Agir
    let anglais = jdd(config.path(), &[("LANG", "en_US.UTF-8")], &["--help"]);
    let francais = jdd(config.path(), &[("LANG", "fr_FR.UTF-8")], &["--help"]);
    let scan = jdd(
        config.path(),
        &[("LANG", "de_DE.UTF-8")],
        &["scan", "--help"],
    );

    // Vérifier
    assert!(
        sortie(&anglais).contains("Usage: jdd [COMMAND]"),
        "{}",
        sortie(&anglais)
    );
    assert!(sortie(&anglais).contains("Print help"));
    assert!(sortie(&francais).contains("Utilisation : jdd [COMMANDE]"));
    assert!(sortie(&francais).contains("Affiche l'aide"));
    // Toute autre langue que le français : anglais.
    assert!(sortie(&scan).contains("[PATH]"), "{}", sortie(&scan));
}

#[test]
fn lc_messages_passe_avant_lang_et_lc_all_avant_tout() {
    // Préparer
    let config = tempfile::tempdir().unwrap();

    // Agir
    let messages = jdd(
        config.path(),
        &[("LANG", "C.UTF-8"), ("LC_MESSAGES", "fr_FR.UTF-8")],
        &["--help"],
    );
    let tout = jdd(
        config.path(),
        &[("LC_ALL", "en_GB.UTF-8"), ("LC_MESSAGES", "fr_FR.UTF-8")],
        &["--help"],
    );

    // Vérifier
    assert!(sortie(&messages).contains("Utilisation"));
    assert!(sortie(&tout).contains("Usage:"));
}

#[test]
fn une_erreur_de_ligne_de_commande_est_dans_la_langue_du_systeme() {
    // Préparer
    let config = tempfile::tempdir().unwrap();

    // Agir
    let anglais = jdd(config.path(), &[("LANG", "en_US.UTF-8")], &["sacn"]);
    let francais = jdd(config.path(), &[("LANG", "fr_FR.UTF-8")], &["sacn"]);

    // Vérifier : même code de sortie (2), message traduit.
    assert_eq!(anglais.status.code(), Some(2));
    assert_eq!(
        erreurs(&anglais),
        "Error: unknown subcommand: sacn (did you mean \"scan\"?).\nFor help: jdd --help\n"
    );
    assert_eq!(francais.status.code(), Some(2));
    assert!(erreurs(&francais).starts_with("Erreur : sous-commande inconnue : sacn"));
}

#[test]
fn le_reglage_langue_passe_avant_la_langue_du_systeme() {
    // Préparer : réglage « en » enregistré, système en français.
    let config = tempfile::tempdir().unwrap();
    let dossier = config.path().join("j-disk-doctor");
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::write(
        dossier.join("preferences.toml"),
        "[affichage]\nlangue = \"en\"\n",
    )
    .unwrap();

    // Agir
    let aide = jdd(config.path(), &[("LANG", "fr_FR.UTF-8")], &["--help"]);

    // Vérifier
    assert!(sortie(&aide).contains("Usage: jdd"), "{}", sortie(&aide));
}

#[test]
fn jdd_scan_d_un_dossier_parle_la_langue_du_systeme() {
    // Préparer : un dossier jetable, et un dossier de données jetable (un
    // scan d'un seul dossier n'écrit pas d'index, mais on ne prend aucun
    // risque avec les vrais dossiers).
    let config = tempfile::tempdir().unwrap();
    let donnees = tempfile::tempdir().unwrap();
    let dossier = tempfile::tempdir().unwrap();
    std::fs::create_dir(dossier.path().join("photos")).unwrap();
    std::fs::write(
        dossier.path().join("photos/vacances.jpg"),
        vec![7u8; 300_000],
    )
    .unwrap();
    let chemin = dossier.path().to_str().unwrap();
    let scan = |langue: &str| {
        let mut commande = Command::new(env!("CARGO_BIN_EXE_jdd"));
        commande
            .args(["scan", chemin])
            .env("XDG_CONFIG_HOME", config.path())
            .env("XDG_DATA_HOME", donnees.path())
            .env_remove("JDD_RACINE_SCAN")
            .env_remove("LC_ALL")
            .env_remove("LANG")
            .env("LC_MESSAGES", langue);
        commande.output().unwrap()
    };

    // Agir
    let anglais = scan("en_US.UTF-8");
    let francais = scan("fr_FR.UTF-8");

    // Vérifier
    assert!(anglais.status.success(), "{}", erreurs(&anglais));
    let texte = sortie(&anglais);
    for attendu in [
        "Scan finished in",
        "Total: 1 file · ",
        "Largest folders",
        "Scan of a single folder: the disk index is not modified.",
    ] {
        assert!(texte.contains(attendu), "« {attendu} » absent :\n{texte}");
    }
    let texte = sortie(&francais);
    assert!(texte.contains("Scan terminé en"), "{texte}");
    assert!(texte.contains("Plus gros dossiers"), "{texte}");
}

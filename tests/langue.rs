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

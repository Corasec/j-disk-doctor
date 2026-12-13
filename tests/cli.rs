//! Tests d'intégration de la ligne de commande.
//!
//! Chaque fichier de `tests/` est compilé comme un programme à part qui utilise
//! la bibliothèque `j_disk_doctor` de l'extérieur, comme le ferait le binaire.

use clap::Parser;
use j_disk_doctor::cli::{self, Cli, Commande};

#[test]
fn sans_argument_jdd_ouvre_l_interface() {
    // Agir
    let cli = Cli::try_parse_from(["jdd"]).expect("`jdd` seul doit être accepté");

    // Vérifier : pas de sous-commande = interface
    assert_eq!(cli.commande, None);
}

#[test]
fn jdd_scan_lance_un_scan_utilisateur() {
    let cli = Cli::try_parse_from(["jdd", "scan"]).expect("`jdd scan` doit être accepté");

    assert_eq!(
        cli.commande,
        Some(Commande::Scan {
            chemin: None,
            privilegie: false,
            planifie: false
        })
    );
}

#[test]
fn l_option_privileged_active_le_scan_privilegie() {
    let cli = Cli::try_parse_from(["jdd", "scan", "--privileged"])
        .expect("`jdd scan --privileged` doit être accepté");

    assert_eq!(
        cli.commande,
        Some(Commande::Scan {
            chemin: None,
            privilegie: true,
            planifie: false
        })
    );
}

#[test]
fn jdd_scan_accepte_un_chemin() {
    let cli = Cli::try_parse_from(["jdd", "scan", "/home/moi/Downloads"])
        .expect("`jdd scan <chemin>` doit être accepté");

    assert_eq!(
        cli.commande,
        Some(Commande::Scan {
            chemin: Some("/home/moi/Downloads".into()),
            privilegie: false,
            planifie: false
        })
    );
}

#[test]
fn une_sous_commande_inconnue_est_refusee() {
    let resultat = Cli::try_parse_from(["jdd", "supprimer-tout"]);

    assert!(
        resultat.is_err(),
        "une sous-commande inconnue doit être refusée"
    );
}

#[test]
fn l_option_privileged_n_existe_pas_sans_scan() {
    // Le mode privilégié ne concerne que le scan : l'interface ne doit jamais
    // pouvoir être lancée avec (décision D-11).
    let resultat = Cli::try_parse_from(["jdd", "--privileged"]);

    assert!(resultat.is_err());
}

// --- En français (AUDIT L3-8) -------------------------------------------------

#[test]
fn l_aide_est_en_francais() {
    let aide = cli::commande().render_long_help().to_string();
    let aide_scan = cli::commande()
        .find_subcommand_mut("scan")
        .expect("sous-commande scan")
        .render_long_help()
        .to_string();

    for texte in [&aide, &aide_scan] {
        // Rendue seule, la sous-commande ne connaît pas encore « jdd ».
        assert!(texte.contains("Utilisation : "), "{texte}");
        assert!(texte.contains("Affiche l'aide"), "{texte}");
        assert!(!texte.contains("Print help"), "{texte}");
        assert!(!texte.contains("Usage:"), "{texte}");
    }
    assert!(aide.contains("Commandes"), "{aide}");
    assert!(aide.contains("Affiche la version"), "{aide}");
}

#[test]
fn une_option_inconnue_est_expliquee_en_francais() {
    let erreur = cli::analyser(["jdd", "scan", "--vite"]).unwrap_err();

    assert_eq!(cli::expliquer(&erreur), "argument inconnu : --vite");
}

#[test]
fn une_sous_commande_mal_tapee_propose_la_bonne() {
    let erreur = cli::analyser(["jdd", "scna"]).unwrap_err();

    assert_eq!(
        cli::expliquer(&erreur),
        "sous-commande inconnue : scna (vouliez-vous dire « scan » ?)"
    );
}

#[test]
fn la_version_francisee_lit_les_memes_commandes() {
    let cli = cli::analyser(["jdd", "scan", "--privileged"]).expect("accepté");

    assert_eq!(
        cli.commande,
        Some(Commande::Scan {
            chemin: None,
            privilegie: true,
            planifie: false
        })
    );
}

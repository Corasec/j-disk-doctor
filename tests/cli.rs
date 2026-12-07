//! Tests d'intégration de la ligne de commande.
//!
//! Chaque fichier de `tests/` est compilé comme un programme à part qui utilise
//! la bibliothèque `j_disk_doctor` de l'extérieur, comme le ferait le binaire.

use clap::Parser;
use j_disk_doctor::cli::{Cli, Commande};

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
            privilegie: false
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
            privilegie: true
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
            privilegie: false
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

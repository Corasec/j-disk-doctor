//! Point d'entrée du binaire `jdd`. Il lit la ligne de commande et délègue.

use std::process::ExitCode;

use clap::error::ErrorKind;
use j_disk_doctor::cli::{self, Commande};
use j_disk_doctor::regles::motif::Environnement;
use j_disk_doctor::{
    erreur, planification, preferences, restauration, scan, snapshot, surveillance, textes, ui,
};

// `ExitCode` : le code de sortie rendu au shell (0 : réussi ; 1 : erreur ;
// 2 : ligne de commande incorrecte, comme le veut l'usage).
fn main() -> ExitCode {
    // Assez de fichiers ouverts pour vider une arborescence très profonde
    // (AUDIT P-21).
    j_disk_doctor::ressources::relever_fichiers_ouverts();
    // La langue d'abord (E9-7) : l'aide et les erreurs de la ligne de
    // commande sont déjà dans la bonne.
    textes::choisir(langue_au_demarrage());
    let cli = match cli::analyser(std::env::args_os()) {
        Ok(cli) => cli,
        // L'aide et la version : `exit` les affiche et quitte (code 0).
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::DisplayHelp
                    | ErrorKind::DisplayVersion
                    | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            ) =>
        {
            e.exit()
        }
        Err(e) => {
            eprintln!(
                "{}",
                textes::t().erreur_ligne_de_commande(&cli::expliquer(&e))
            );
            return ExitCode::from(2);
        }
    };

    // `match` doit traiter tous les cas possibles : si on ajoute une sous-commande
    // à l'`enum Commande` sans la gérer ici, le programme ne compile plus.
    let resultat = match cli.commande {
        None => ui::lancer(),
        Some(Commande::Scan {
            chemin,
            privilegie,
            planifie,
        }) => {
            if planifie {
                scan::lancer_planifie()
            } else {
                scan::lancer(chemin, privilegie)
            }
        }
        Some(Commande::Verifier) => surveillance::verifier(),
        Some(Commande::Planifier { arreter, etat }) => planification::lancer(if arreter {
            planification::Demande::Arreter
        } else if etat {
            planification::Demande::Etat
        } else {
            planification::Demande::Activer
        }),
        Some(Commande::Snapshot {
            liste,
            secrets,
            sortie,
        }) => snapshot::lancer(liste, secrets, sortie.as_deref()),
        Some(Commande::Restore {
            archive,
            script,
            plan,
        }) => match restauration::lancer(&archive, script.as_deref(), plan) {
            // Arrêtée avant la fin (« quitter ») : code 1, sans message
            // d'erreur (le bilan est déjà affiché).
            Ok(false) => return ExitCode::FAILURE,
            autre => autre.map(|_| ()),
        },
    };
    match resultat {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Chaque cause traduite (AUDIT L3-8), au lieu de « Error: … Caused by: ».
            eprintln!("{}", textes::t().erreur(&erreur::chaine(&e)));
            ExitCode::FAILURE
        }
    }
}

/// La langue du réglage « langue » des préférences, ou en automatique (et
/// sans fichier de préférences) celle de l'environnement.
fn langue_au_demarrage() -> textes::Langue {
    let choix = Environnement::actuel()
        .map(|env| {
            preferences::charger(&preferences::chemin(&env.config))
                .preferences
                .langue
        })
        .unwrap_or_default();
    choix.resoudre(textes::detecter_dans_l_environnement())
}

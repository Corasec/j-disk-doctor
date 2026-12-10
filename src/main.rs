//! Point d'entrée du binaire `jdd`. Il lit la ligne de commande et délègue.

use std::process::ExitCode;

use clap::error::ErrorKind;
use j_disk_doctor::cli::{self, Commande};
use j_disk_doctor::{erreur, scan, ui};

// `ExitCode` : le code de sortie rendu au shell (0 : réussi ; 1 : erreur ;
// 2 : ligne de commande incorrecte, comme le veut l'usage).
fn main() -> ExitCode {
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
            eprintln!("Erreur : {}.\nPour l'aide : jdd --help", cli::expliquer(&e));
            return ExitCode::from(2);
        }
    };

    // `match` doit traiter tous les cas possibles : si on ajoute une sous-commande
    // à l'`enum Commande` sans la gérer ici, le programme ne compile plus.
    let resultat = match cli.commande {
        None => ui::lancer(),
        Some(Commande::Scan { chemin, privilegie }) => scan::lancer(chemin, privilegie),
    };
    match resultat {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Chaque cause traduite (AUDIT L3-8), au lieu de « Error: … Caused by: ».
            eprintln!("Erreur : {}", erreur::chaine(&e));
            ExitCode::FAILURE
        }
    }
}

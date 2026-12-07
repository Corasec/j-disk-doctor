//! Point d'entrée du binaire `jdd`. Il lit la ligne de commande et délègue.

use clap::Parser;
use j_disk_doctor::cli::{Cli, Commande};
use j_disk_doctor::{scan, ui};

// `anyhow::Result<()>` : soit tout s'est bien passé (`Ok(())`), soit une erreur
// qui sera affichée proprement avec sa chaîne de causes si `main` la renvoie.
fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // `match` doit traiter tous les cas possibles : si on ajoute une sous-commande
    // à l'`enum Commande` sans la gérer ici, le programme ne compile plus.
    match cli.commande {
        None => ui::lancer(),
        Some(Commande::Scan { chemin, privilegie }) => scan::lancer(chemin, privilegie),
    }
}

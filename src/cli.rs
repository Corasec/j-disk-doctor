//! Définition de la ligne de commande.
//!
//! `clap` génère l'analyse des arguments et l'aide (`jdd --help`) à partir
//! de ces structures : les commentaires `///` deviennent les textes d'aide.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Comprendre, nettoyer et sauvegarder intelligemment une machine Linux de développeur.
///
/// Sans sous-commande, ouvre l'interface terminal.
#[derive(Debug, Parser)]
#[command(name = "jdd", version)]
pub struct Cli {
    // `Option<T>` : soit `Some(valeur)`, soit `None`. Ici `None` = pas de sous-commande.
    #[command(subcommand)]
    pub commande: Option<Commande>,
}

/// Les sous-commandes disponibles.
#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum Commande {
    /// Scanne le disque et met à jour l'index, sans interface.
    ///
    /// Sans chemin : toutes les partitions locales. Avec un chemin : ce dossier
    /// seulement, sans franchir de point de montage.
    Scan {
        /// Dossier à scanner (par défaut : toutes les partitions locales).
        chemin: Option<PathBuf>,

        /// Scanne aussi les zones réservées à root, en lecture seule.
        /// À lancer avec `sudo` ; l'interface, elle, ne doit jamais tourner en root.
        #[arg(long = "privileged")]
        privilegie: bool,
    },
}

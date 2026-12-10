//! Définition de la ligne de commande.
//!
//! `clap` génère l'analyse des arguments et l'aide (`jdd --help`) à partir
//! de ces structures : les commentaires `///` deviennent les textes d'aide.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, Command, CommandFactory, FromArgMatches, Parser, Subcommand};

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

/// La présentation de l'aide, en français (`clap` écrit « Usage: »).
const MODELE_AIDE: &str = "{about-with-newline}\nUtilisation : {usage}\n\n{all-args}{after-help}";

/// La ligne de commande, avec son aide en français (AUDIT L3-8). `clap`
/// fabrique la commande à partir de [`Cli`] ; on remplace ensuite ce qu'il
/// écrit en anglais : titres, options `--help` et `--version`.
pub fn commande() -> Command {
    franciser(Cli::command()).disable_version_flag(true).arg(
        Arg::new("version")
            .short('V')
            .long("version")
            .action(ArgAction::Version)
            .help("Affiche la version"),
    )
}

/// Une commande et ses sous-commandes, en français.
fn franciser(commande: Command) -> Command {
    let commande = commande
        .help_template(MODELE_AIDE)
        .subcommand_help_heading("Commandes")
        .subcommand_value_name("COMMANDE")
        .disable_help_subcommand(true)
        .disable_help_flag(true)
        .arg(
            Arg::new("aide")
                .short('h')
                .long("help")
                .action(ArgAction::HelpLong)
                .help("Affiche l'aide"),
        );
    let noms: Vec<String> = commande
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    // `fold` : on part de la commande et on la transforme une sous-commande
    // après l'autre.
    noms.into_iter()
        .fold(commande, |c, nom| c.mut_subcommand(nom, franciser))
}

/// Lit la ligne de commande avec l'aide en français.
pub fn analyser<I, T>(arguments: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let correspondances = commande().try_get_matches_from(arguments)?;
    Cli::from_arg_matches(&correspondances)
}

/// Une erreur de ligne de commande, en français (`clap` l'écrit en anglais).
pub fn expliquer(erreur: &clap::Error) -> String {
    let valeur = |genre: ContextKind| match erreur.get(genre) {
        Some(ContextValue::String(s)) => Some(s.clone()),
        Some(ContextValue::Strings(v)) => v.first().cloned(),
        _ => None,
    };
    let argument = valeur(ContextKind::InvalidArg).unwrap_or_default();
    let mut texte = match erreur.kind() {
        ErrorKind::UnknownArgument => format!("argument inconnu : {argument}"),
        ErrorKind::InvalidSubcommand => format!(
            "sous-commande inconnue : {}",
            valeur(ContextKind::InvalidSubcommand).unwrap_or_default()
        ),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => format!(
            "valeur refusée pour {argument} : {}",
            valeur(ContextKind::InvalidValue).unwrap_or_default()
        ),
        ErrorKind::TooManyValues | ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => {
            format!("nombre de valeurs incorrect pour {argument}")
        }
        ErrorKind::ArgumentConflict => format!("options incompatibles : {argument}"),
        ErrorKind::MissingRequiredArgument => format!("argument manquant : {argument}"),
        ErrorKind::InvalidUtf8 => "argument illisible (caractères invalides)".to_string(),
        genre => format!("ligne de commande incorrecte ({genre})"),
    };
    if let Some(proposition) =
        valeur(ContextKind::SuggestedSubcommand).or_else(|| valeur(ContextKind::SuggestedArg))
    {
        texte.push_str(&format!(" (vouliez-vous dire « {proposition} » ?)"));
    }
    texte
}

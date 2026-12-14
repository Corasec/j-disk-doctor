//! Définition de la ligne de commande.
//!
//! `clap` génère l'analyse des arguments et l'aide (`jdd --help`) à partir
//! de ces structures : les commentaires `///` deviennent les textes d'aide.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, Command, CommandFactory, FromArgMatches, Parser, Subcommand};

use crate::textes;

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
///
/// Noms des commandes et des options en anglais, quelle que soit la langue
/// de l'interface (D-101) : on les tape dans des scripts et des minuteries,
/// ils ne doivent pas dépendre de la langue. Les noms français d'avant
/// restent acceptés (`alias`, cachés dans l'aide).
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

        /// Lancé par la minuterie hebdomadaire (E9-2) : sauté si l'interface
        /// est ouverte ou si l'index vient d'un scan privilégié. Caché dans
        /// l'aide : on ne le tape pas soi-même.
        #[arg(
            long = "scheduled",
            alias = "planifie",
            hide = true,
            conflicts_with_all = ["chemin", "privilegie"]
        )]
        planifie: bool,
    },

    /// Vérifie l'espace libre des partitions et prévient si l'une est
    /// presque pleine (E9-2). Ne lit aucun fichier.
    #[command(name = "check", alias = "verifier")]
    Verifier,

    /// Active les vérifications et scans planifiés (minuteries systemd de
    /// l'utilisateur), ou les retire.
    #[command(name = "schedule", alias = "planifier")]
    Planifier {
        /// Retire les minuteries.
        #[arg(long = "stop", alias = "arreter", conflicts_with = "etat")]
        arreter: bool,

        /// Montre ce qui est planifié.
        #[arg(long = "status", alias = "etat")]
        etat: bool,
    },

    /// Prépare la migration vers une autre machine (module 8, M5) : une
    /// archive des réglages et la liste de ce qui est à réinstaller.
    Snapshot {
        /// Montre ce que le snapshot noterait, sans rien écrire.
        #[arg(long = "list")]
        liste: bool,
        /// Ajoute les secrets, chiffrés par une phrase de passe.
        #[arg(long = "secrets", conflicts_with = "liste")]
        secrets: bool,
        /// Où écrire l'archive : un dossier, ou un nom de fichier.
        #[arg(
            long = "output",
            short = 'o',
            value_name = "PATH",
            conflicts_with = "liste"
        )]
        sortie: Option<std::path::PathBuf>,
    },

    /// Restaure un snapshot sur cette machine, étape par étape (module 8,
    /// D-17, E8-7) ; ou montre seulement le plan, ou l'écrit en script `sh`.
    Restore {
        /// L'archive écrite par `jdd snapshot`.
        #[arg(value_name = "ARCHIVE")]
        archive: std::path::PathBuf,
        /// Écrit le plan en script, sans rien lancer.
        #[arg(long = "script", value_name = "FILE", conflicts_with = "plan")]
        script: Option<std::path::PathBuf>,
        /// Montre le plan, sans rien lancer.
        #[arg(long = "plan")]
        plan: bool,
    },
}

/// La ligne de commande, avec son aide dans la langue de l'interface
/// (AUDIT L3-8, E9-7). `clap` fabrique la commande à partir de [`Cli`] ;
/// on remplace ensuite tous ses textes par ceux de `crate::textes` : les
/// commentaires `///` ci-dessus ne servent que de documentation du code.
pub fn commande() -> Command {
    let t = textes::t();
    let commande = Cli::command()
        .about(t.cli_a_propos())
        .long_about(t.cli_a_propos_long())
        .mut_subcommand("scan", |scan| {
            scan.about(t.cli_scan_a_propos())
                .long_about(t.cli_scan_a_propos_long())
                .mut_arg("chemin", |a| {
                    a.help(t.cli_scan_chemin())
                        .value_name(t.cli_scan_nom_chemin())
                })
                .mut_arg("privilegie", |a| {
                    a.help(t.cli_scan_privilegie())
                        .long_help(t.cli_scan_privilegie_long())
                })
        })
        .mut_subcommand("check", |verifier| {
            verifier
                .about(t.cli_verifier_a_propos())
                .long_about(t.cli_verifier_a_propos_long())
        })
        .mut_subcommand("schedule", |planifier| {
            planifier
                .about(t.cli_planifier_a_propos())
                .long_about(t.cli_planifier_a_propos_long())
                .mut_arg("arreter", |a| a.help(t.cli_planifier_arreter()))
                .mut_arg("etat", |a| a.help(t.cli_planifier_etat()))
        })
        .mut_subcommand("snapshot", |snapshot| {
            snapshot
                .about(t.cli_snapshot_a_propos())
                .long_about(t.cli_snapshot_a_propos_long())
                .mut_arg("liste", |a| a.help(t.cli_snapshot_liste()))
                .mut_arg("secrets", |a| a.help(t.cli_snapshot_secrets()))
                .mut_arg("sortie", |a| a.help(t.cli_snapshot_sortie()))
        })
        .mut_subcommand("restore", |restore| {
            restore
                .about(t.cli_restore_a_propos())
                .long_about(t.cli_restore_a_propos_long())
                .mut_arg("archive", |a| a.help(t.cli_restore_archive()))
                .mut_arg("script", |a| a.help(t.cli_restore_script()))
                .mut_arg("plan", |a| a.help(t.cli_restore_plan()))
        });
    traduire(commande).disable_version_flag(true).arg(
        Arg::new("version")
            .short('V')
            .long("version")
            .action(ArgAction::Version)
            .help(t.cli_version()),
    )
}

/// Une commande et ses sous-commandes, avec les titres de l'aide et les
/// options `--help` dans la langue de l'interface (`clap` les écrit en
/// anglais, avec ses propres mots).
fn traduire(commande: Command) -> Command {
    let t = textes::t();
    let modele = format!(
        "{{about-with-newline}}\n{} : {{usage}}\n\n{{all-args}}{{after-help}}",
        t.cli_utilisation()
    );
    // En anglais, pas d'espace avant les deux-points.
    let modele = modele.replace("Usage :", "Usage:");
    let commande = commande
        .help_template(modele)
        .subcommand_help_heading(t.cli_commandes())
        .subcommand_value_name(t.cli_commande())
        .disable_help_subcommand(true)
        .disable_help_flag(true)
        .arg(
            Arg::new("aide")
                .short('h')
                .long("help")
                .action(ArgAction::HelpLong)
                .help(t.cli_aide()),
        );
    let noms: Vec<String> = commande
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    // `fold` : on part de la commande et on la transforme une sous-commande
    // après l'autre.
    noms.into_iter()
        .fold(commande, |c, nom| c.mut_subcommand(nom, traduire))
}

/// Lit la ligne de commande, aide et erreurs dans la langue de l'interface.
pub fn analyser<I, T>(arguments: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let correspondances = commande().try_get_matches_from(arguments)?;
    Cli::from_arg_matches(&correspondances)
}

/// Une erreur de ligne de commande, dans la langue de l'interface (`clap`
/// l'écrit en anglais, avec ses propres mots).
pub fn expliquer(erreur: &clap::Error) -> String {
    let t = textes::t();
    let valeur = |genre: ContextKind| match erreur.get(genre) {
        Some(ContextValue::String(s)) => Some(s.clone()),
        Some(ContextValue::Strings(v)) => v.first().cloned(),
        _ => None,
    };
    // `clap` range ses suggestions de la moins proche à la plus proche
    // (`scna` : « snapshot », puis « scan ») : la dernière est la bonne.
    let suggestion = |genre: ContextKind| match erreur.get(genre) {
        Some(ContextValue::String(s)) => Some(s.clone()),
        Some(ContextValue::Strings(v)) => v.last().cloned(),
        _ => None,
    };
    let argument = valeur(ContextKind::InvalidArg).unwrap_or_default();
    let mut texte = match erreur.kind() {
        ErrorKind::UnknownArgument => t.cli_argument_inconnu(&argument),
        ErrorKind::InvalidSubcommand => t.cli_sous_commande_inconnue(
            &valeur(ContextKind::InvalidSubcommand).unwrap_or_default(),
        ),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => t.cli_valeur_refusee(
            &argument,
            &valeur(ContextKind::InvalidValue).unwrap_or_default(),
        ),
        ErrorKind::TooManyValues | ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => {
            t.cli_nombre_de_valeurs(&argument)
        }
        ErrorKind::ArgumentConflict => t.cli_options_incompatibles(&argument),
        ErrorKind::MissingRequiredArgument => t.cli_argument_manquant(&argument),
        ErrorKind::InvalidUtf8 => t.cli_argument_illisible().to_string(),
        genre => t.cli_incorrecte(&genre.to_string()),
    };
    if let Some(proposition) = suggestion(ContextKind::SuggestedSubcommand)
        .or_else(|| suggestion(ContextKind::SuggestedArg))
    {
        texte.push_str(&t.cli_vouliez_vous_dire(&proposition));
    }
    texte
}

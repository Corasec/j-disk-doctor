//! Les textes en anglais.

use super::{Age, Ecoule, Langue, Textes};

/// L'anglais (`impl Textes for Anglais`).
pub struct Anglais;

/// « s » au pluriel anglais (tout sauf 1).
fn s(n: i64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

impl Textes for Anglais {
    fn unites_taille(&self) -> [&'static str; 6] {
        ["B", "KB", "MB", "GB", "TB", "PB"]
    }

    fn separateur_decimal(&self) -> char {
        '.'
    }

    fn separateur_milliers(&self) -> char {
        ','
    }

    fn est_pluriel(&self, n: u64) -> bool {
        n != 1
    }

    fn format_date_heure(&self) -> &'static str {
        // ISO 8601 : sans ambiguïté entre l'ordre américain et l'européen.
        "%Y-%m-%d %H:%M"
    }

    fn age_court(&self, age: Age) -> String {
        match age {
            Age::Aujourdhui => "today".into(),
            Age::Hier => "1 d".into(),
            Age::Jours(j) => format!("{j} d"),
            Age::Mois(m) => format!("{m} mo"),
            Age::Ans(a) => format!("{a} yr"),
        }
    }

    fn il_y_a(&self, age: Age) -> String {
        match age {
            Age::Aujourdhui => "today".into(),
            Age::Hier => "yesterday".into(),
            age => format!("{} ago", self.age_court(age)),
        }
    }

    fn depuis(&self, ecoule: Ecoule) -> String {
        match ecoule {
            Ecoule::Instant => "just now".into(),
            Ecoule::Minutes(n) => format!("{n} min ago"),
            Ecoule::Heures(n) => format!("{n} h ago"),
            Ecoule::Jours(n) => format!("{n} d ago"),
            Ecoule::Mois(n) => format!("{n} month{} ago", s(n)),
            Ecoule::Ans(n) => format!("{n} year{} ago", s(n)),
        }
    }

    fn cli_a_propos(&self) -> &'static str {
        "Understand, clean up and wisely back up a Linux developer machine."
    }

    fn cli_a_propos_long(&self) -> &'static str {
        "Understand, clean up and wisely back up a Linux developer machine.\n\n\
         Without a subcommand, opens the terminal interface."
    }

    fn cli_utilisation(&self) -> &'static str {
        "Usage"
    }

    fn cli_commandes(&self) -> &'static str {
        "Commands"
    }

    fn cli_commande(&self) -> &'static str {
        "COMMAND"
    }

    fn cli_aide(&self) -> &'static str {
        "Print help"
    }

    fn cli_version(&self) -> &'static str {
        "Print version"
    }

    fn cli_scan_a_propos(&self) -> &'static str {
        "Scan the disk and update the index, without the interface"
    }

    fn cli_scan_a_propos_long(&self) -> &'static str {
        "Scan the disk and update the index, without the interface.\n\n\
         Without a path: every local partition. With a path: that folder only, \
         without crossing mount points."
    }

    fn cli_scan_nom_chemin(&self) -> &'static str {
        "PATH"
    }

    fn cli_scan_chemin(&self) -> &'static str {
        "Folder to scan (default: every local partition)"
    }

    fn cli_scan_privilegie(&self) -> &'static str {
        "Also scan areas reserved to root, read-only"
    }

    fn cli_scan_privilegie_long(&self) -> &'static str {
        "Also scan areas reserved to root, read-only. Run it with `sudo`; the \
         interface itself must never run as root"
    }

    fn cli_verifier_a_propos(&self) -> &'static str {
        "Checks free space and warns when a disk is almost full"
    }

    fn cli_verifier_a_propos_long(&self) -> &'static str {
        "Checks the free space of each partition and warns (desktop notification) when \
         one is almost full. Reads no file: almost instant.\n\n\
         Threshold: less than 10% and less than 5 GB free, adjustable (Settings, or \
         [alerte] in preferences.toml). Run every hour by jdd planifier."
    }

    fn cli_planifier_a_propos(&self) -> &'static str {
        "Schedules the free space check and a weekly scan"
    }

    fn cli_planifier_a_propos_long(&self) -> &'static str {
        "Schedules the free space check (every hour) and a disk scan (every week, low \
         priority, on AC power), with two systemd timers of your account, without sudo or \
         a permanent service. Without systemd: shows the lines to add to your crontab.\n\n\
         Nothing is scheduled until you run this command."
    }

    fn cli_planifier_arreter(&self) -> &'static str {
        "Removes the timers"
    }

    fn cli_planifier_etat(&self) -> &'static str {
        "Shows what is scheduled"
    }

    fn cli_argument_inconnu(&self, argument: &str) -> String {
        format!("unknown argument: {argument}")
    }

    fn cli_sous_commande_inconnue(&self, nom: &str) -> String {
        format!("unknown subcommand: {nom}")
    }

    fn cli_valeur_refusee(&self, argument: &str, valeur: &str) -> String {
        format!("invalid value for {argument}: {valeur}")
    }

    fn cli_nombre_de_valeurs(&self, argument: &str) -> String {
        format!("wrong number of values for {argument}")
    }

    fn cli_options_incompatibles(&self, argument: &str) -> String {
        format!("options cannot be used together: {argument}")
    }

    fn cli_argument_manquant(&self, argument: &str) -> String {
        format!("missing argument: {argument}")
    }

    fn cli_argument_illisible(&self) -> &'static str {
        "unreadable argument (invalid characters)"
    }

    fn cli_incorrecte(&self, genre: &str) -> String {
        format!("invalid command line ({genre})")
    }

    fn cli_vouliez_vous_dire(&self, proposition: &str) -> String {
        format!(" (did you mean \"{proposition}\"?)")
    }

    fn erreur(&self, message: &str) -> String {
        format!("Error: {message}")
    }

    fn erreur_ligne_de_commande(&self, message: &str) -> String {
        format!("Error: {message}.\nFor help: jdd --help")
    }

    fn langue_automatique(&self, trouvee: Langue) -> String {
        format!("automatic ({})", trouvee.nom())
    }
}

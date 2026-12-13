//! Les textes en français.

use super::{Age, Ecoule, Langue, Textes};

/// Le français (`impl Textes for Francais`).
pub struct Francais;

impl Textes for Francais {
    fn unites_taille(&self) -> [&'static str; 6] {
        ["o", "Ko", "Mo", "Go", "To", "Po"]
    }

    fn separateur_decimal(&self) -> char {
        ','
    }

    fn separateur_milliers(&self) -> char {
        ' '
    }

    fn est_pluriel(&self, n: u64) -> bool {
        n > 1
    }

    fn format_date_heure(&self) -> &'static str {
        "%d/%m/%Y %H:%M"
    }

    fn age_court(&self, age: Age) -> String {
        match age {
            Age::Aujourdhui => "auj.".into(),
            Age::Hier => "hier".into(),
            Age::Jours(j) => format!("{j} j"),
            Age::Mois(m) => format!("{m} mois"),
            Age::Ans(a) => format!("{a} an{}", if a > 1 { "s" } else { "" }),
        }
    }

    fn il_y_a(&self, age: Age) -> String {
        match age {
            Age::Aujourdhui => "aujourd'hui".into(),
            Age::Hier => "hier".into(),
            age => format!("il y a {}", self.age_court(age)),
        }
    }

    fn depuis(&self, ecoule: Ecoule) -> String {
        match ecoule {
            Ecoule::Instant => "à l'instant".into(),
            Ecoule::Minutes(n) => format!("il y a {n} min"),
            Ecoule::Heures(n) => format!("il y a {n} h"),
            Ecoule::Jours(n) => format!("il y a {n} j"),
            Ecoule::Mois(n) => format!("il y a {n} mois"),
            Ecoule::Ans(n) => format!("il y a {n} an{}", if n > 1 { "s" } else { "" }),
        }
    }

    fn cli_a_propos(&self) -> &'static str {
        "Comprendre, nettoyer et sauvegarder intelligemment une machine Linux de développeur."
    }

    fn cli_a_propos_long(&self) -> &'static str {
        "Comprendre, nettoyer et sauvegarder intelligemment une machine Linux de développeur.\n\n\
         Sans sous-commande, ouvre l'interface terminal."
    }

    fn cli_utilisation(&self) -> &'static str {
        "Utilisation"
    }

    fn cli_commandes(&self) -> &'static str {
        "Commandes"
    }

    fn cli_commande(&self) -> &'static str {
        "COMMANDE"
    }

    fn cli_aide(&self) -> &'static str {
        "Affiche l'aide"
    }

    fn cli_version(&self) -> &'static str {
        "Affiche la version"
    }

    fn cli_scan_a_propos(&self) -> &'static str {
        "Scanne le disque et met à jour l'index, sans interface"
    }

    fn cli_scan_a_propos_long(&self) -> &'static str {
        "Scanne le disque et met à jour l'index, sans interface.\n\n\
         Sans chemin : toutes les partitions locales. Avec un chemin : ce dossier \
         seulement, sans franchir de point de montage."
    }

    fn cli_scan_nom_chemin(&self) -> &'static str {
        "CHEMIN"
    }

    fn cli_scan_chemin(&self) -> &'static str {
        "Dossier à scanner (par défaut : toutes les partitions locales)"
    }

    fn cli_scan_privilegie(&self) -> &'static str {
        "Scanne aussi les zones réservées à root, en lecture seule"
    }

    fn cli_scan_privilegie_long(&self) -> &'static str {
        "Scanne aussi les zones réservées à root, en lecture seule. À lancer avec \
         `sudo` ; l'interface, elle, ne doit jamais tourner en root"
    }

    fn cli_verifier_a_propos(&self) -> &'static str {
        "Vérifie l'espace libre et prévient si un disque est presque plein"
    }

    fn cli_verifier_a_propos_long(&self) -> &'static str {
        "Vérifie l'espace libre de chaque partition et prévient (notification de \
         bureau) si l'une est presque pleine. Ne lit aucun fichier : quasi instantané.\n\n\
         Seuil : moins de 10 % et moins de 5 Go libres, réglable (Réglages, ou [alerte] \
         dans preferences.toml). Lancé toutes les heures par jdd planifier."
    }

    fn cli_planifier_a_propos(&self) -> &'static str {
        "Planifie la vérification de l'espace libre et un scan hebdomadaire"
    }

    fn cli_planifier_a_propos_long(&self) -> &'static str {
        "Planifie la vérification de l'espace libre (toutes les heures) et un scan du \
         disque (chaque semaine, priorité basse, sur secteur), par deux minuteries \
         systemd de votre compte, sans sudo ni service permanent. Sans systemd : affiche \
         les lignes à ajouter à votre crontab.\n\n\
         Rien n'est planifié tant que vous ne lancez pas cette commande."
    }

    fn cli_planifier_arreter(&self) -> &'static str {
        "Retire les minuteries"
    }

    fn cli_planifier_etat(&self) -> &'static str {
        "Montre ce qui est planifié"
    }

    fn cli_argument_inconnu(&self, argument: &str) -> String {
        format!("argument inconnu : {argument}")
    }

    fn cli_sous_commande_inconnue(&self, nom: &str) -> String {
        format!("sous-commande inconnue : {nom}")
    }

    fn cli_valeur_refusee(&self, argument: &str, valeur: &str) -> String {
        format!("valeur refusée pour {argument} : {valeur}")
    }

    fn cli_nombre_de_valeurs(&self, argument: &str) -> String {
        format!("nombre de valeurs incorrect pour {argument}")
    }

    fn cli_options_incompatibles(&self, argument: &str) -> String {
        format!("options incompatibles : {argument}")
    }

    fn cli_argument_manquant(&self, argument: &str) -> String {
        format!("argument manquant : {argument}")
    }

    fn cli_argument_illisible(&self) -> &'static str {
        "argument illisible (caractères invalides)"
    }

    fn cli_incorrecte(&self, genre: &str) -> String {
        format!("ligne de commande incorrecte ({genre})")
    }

    fn cli_vouliez_vous_dire(&self, proposition: &str) -> String {
        format!(" (vouliez-vous dire « {proposition} » ?)")
    }

    fn erreur(&self, message: &str) -> String {
        format!("Erreur : {message}")
    }

    fn erreur_ligne_de_commande(&self, message: &str) -> String {
        format!("Erreur : {message}.\nPour l'aide : jdd --help")
    }

    fn langue_automatique(&self, trouvee: Langue) -> String {
        format!("automatique ({})", trouvee.nom())
    }
}

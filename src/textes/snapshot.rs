//! Les textes du snapshot (module 8, M5) : `jdd snapshot`.

use super::{Anglais, Francais};
use crate::snapshot::Raison;

/// Les parties de l'inventaire, dans l'ordre de l'affichage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Partie {
    Configs,
    Secrets,
    ADecider,
    Paquets,
    DepotsFlatpak,
    DepotsGit,
    Outils,
    Extensions,
    Crates,
    Images,
    Signales,
}

/// Les textes de `jdd snapshot`.
pub trait TextesSnapshot {
    // --- Ligne de commande -------------------------------------------------------
    fn cli_snapshot_a_propos(&self) -> &'static str;
    fn cli_snapshot_a_propos_long(&self) -> &'static str;
    fn cli_snapshot_liste(&self) -> &'static str;
    fn snapshot_archive_a_venir(&self) -> &'static str;
    fn snapshot_en_root(&self) -> &'static str;

    // --- Inventaire ----------------------------------------------------------------
    /// Ce qui est signalé quand les versions d'outils manquent.
    fn snapshot_versions_d_outils(&self) -> &'static str;
    fn snapshot_entete(&self) -> &'static str;
    fn snapshot_systeme(&self, nom: &str, id: &str, architecture: &str, machine: &str) -> String;
    fn snapshot_partie(&self, partie: Partie, nombre: usize) -> String;
    fn snapshot_classique(&self) -> &'static str;
    fn snapshot_flatpak_systeme(&self) -> &'static str;
    fn snapshot_par_defaut(&self) -> &'static str;
    fn snapshot_globaux(&self, paquets: &str) -> String;
    fn snapshot_depuis_git(&self, adresse: &str) -> String;
    fn snapshot_tete_detachee(&self) -> &'static str;
    fn snapshot_rien(&self) -> &'static str;
    fn snapshot_raison(&self, raison: &Raison) -> String;

    // --- Configurations (E8-2) -------------------------------------------------------
    fn snapshot_secrets_a_part(&self) -> &'static str;
    fn snapshot_en_texte(&self, commande: &str) -> String;
    fn snapshot_sauf(&self, n: usize) -> String;
    /// Après la liste « à décider » : comment en garder un.
    fn snapshot_a_decider_aide(&self, dossier: &str) -> String;
    fn sauvegarde_texte_reserve(&self) -> &'static str;
    fn sauvegarde_plafond_illisible(&self, plafond: &str) -> String;
    fn sauvegarde_hors_du_dossier_personnel(&self, chemin: &str) -> String;
    fn sauvegarde_sans_joker(&self, chemin: &str) -> String;
}

impl TextesSnapshot for Francais {
    fn cli_snapshot_a_propos(&self) -> &'static str {
        "Prépare la migration vers une autre machine (réglages et outils)"
    }
    fn cli_snapshot_a_propos_long(&self) -> &'static str {
        "Prépare la migration vers une autre machine : ce qu'il faut pour retrouver \
         son environnement de travail (réglages, liste des paquets, dépôts git, \
         outils), sans les données.\n\n\
         Pour l'instant, seule la liste est prête (--list) : les fichiers de \
         configuration qui partiraient, les secrets (qui ne partiront qu'avec \
         --secrets, chiffrés), ce qui est à décider, et ce qui est à réinstaller. \
         Rien n'est copié ni modifié.\n\n\
         Ce qui part se décide par des règles de sauvegarde ; pour ajouter les \
         siennes, un fichier .toml dans ~/.config/j-disk-doctor/sauvegarde/ :\n\n\
         [[sauvegarde]]\n\
         id = \"appli-a\"\n\
         nom = \"Réglages de l'appli A\"\n\
         famille = \"Outils\"\n\
         chemins = [\"~/.config/appli-a\"]\n\
         decision = \"garder\"        # ou \"secret\", ou \"jamais\"\n\
         c_est_quoi = \"Thème et raccourcis de l'appli A.\"\n\n\
         Une règle de même id qu'une règle fournie la remplace : decision = \"jamais\", \
         sans chemins, l'éteint. Un fichier de plus de 10 Mo ne part pas \
         (plafond = \"50 Mo\" pour changer)."
    }
    fn cli_snapshot_liste(&self) -> &'static str {
        "Montre ce que le snapshot noterait, sans rien écrire"
    }
    fn snapshot_archive_a_venir(&self) -> &'static str {
        "La création de l'archive n'est pas encore prête : jdd snapshot --list montre ce \
         qu'elle noterait."
    }
    fn snapshot_en_root(&self) -> &'static str {
        "jdd snapshot se lance sans sudo : c'est votre environnement qui est inventorié, \
         pas celui de root."
    }

    fn snapshot_versions_d_outils(&self) -> &'static str {
        "versions d'outils"
    }
    fn snapshot_entete(&self) -> &'static str {
        "Ce que le snapshot garderait et noterait pour tout réinstaller (rien n'est copié \
         ni écrit) :"
    }
    fn snapshot_systeme(&self, nom: &str, id: &str, architecture: &str, machine: &str) -> String {
        format!("Système d'origine : {nom} ({id}, {architecture}), machine « {machine} »")
    }
    fn snapshot_partie(&self, partie: Partie, nombre: usize) -> String {
        let titre = match partie {
            Partie::Paquets => "Paquets installés à la main",
            Partie::DepotsFlatpak => "Dépôts flatpak",
            Partie::Configs => "Fichiers de configuration",
            Partie::Secrets => "Secrets",
            Partie::ADecider => "À décider (ne partent pas)",
            Partie::DepotsGit => "Dépôts git",
            Partie::Outils => "Versions d'outils",
            Partie::Extensions => "Extensions d'éditeur",
            Partie::Crates => "Programmes de cargo install",
            Partie::Images => "Images de conteneurs",
            Partie::Signales => "À signaler",
        };
        format!("{titre} ({})", crate::format::nombre(nombre as u64))
    }
    fn snapshot_classique(&self) -> &'static str {
        "classique"
    }
    fn snapshot_flatpak_systeme(&self) -> &'static str {
        "pour tout le système"
    }
    fn snapshot_par_defaut(&self) -> &'static str {
        "par défaut"
    }
    fn snapshot_globaux(&self, paquets: &str) -> String {
        format!("paquets npm globaux : {paquets}")
    }
    fn snapshot_depuis_git(&self, adresse: &str) -> String {
        format!("depuis {adresse}")
    }
    fn snapshot_tete_detachee(&self) -> &'static str {
        "pas sur une branche"
    }
    fn snapshot_rien(&self) -> &'static str {
        "Rien à noter."
    }
    fn snapshot_raison(&self, raison: &Raison) -> String {
        match raison {
            Raison::SansDistant => {
                "aucun dépôt distant : un git clone ne le rendrait pas, à copier à part".into()
            }
            Raison::TravailLocal(detail) => {
                format!("{detail} ; un git clone ne rendrait que ce qui est poussé")
            }
            Raison::ImageLocale => "image construite sur cette machine : à reconstruire".into(),
            Raison::SansCommande => "pas de commande sûre pour la réinstaller".into(),
            Raison::CrateLocale => {
                "installé par cargo install depuis un dossier local : à réinstaller depuis lui"
                    .into()
            }
            Raison::AutrePartition => {
                "sur une autre partition : non parcouru, ses dépôts git ne sont pas cherchés".into()
            }
            Raison::PaquetsSansDistinction => {
                "ni dnf ni zypper n'ont répondu : les paquets installés à la main ne se \
                 distinguent pas des dépendances, tous sont notés"
                    .into()
            }
            Raison::SansIndex => {
                "elles viennent de l'index, et aucun scan n'a été fait : lancez jdd scan, \
                 puis recommencez"
                    .into()
            }
            Raison::IndexIllisible(erreur) => {
                // L'erreur dit déjà quoi faire (« relancez un scan… »).
                format!("index illisible : {erreur}")
            }
            Raison::MoteurMuet(explication) | Raison::Illisible(explication) => explication.clone(),
            Raison::TropGros(octets) => format!(
                "{} : trop gros pour une configuration, ne part pas, à copier à part",
                crate::format::taille(*octets)
            ),
            Raison::SansProgramme(programme) => {
                format!("{programme} est absent : ces réglages ne sont pas notés")
            }
        }
    }

    fn snapshot_secrets_a_part(&self) -> &'static str {
        "  Ne partent qu'avec jdd snapshot --secrets, chiffrés."
    }
    fn snapshot_en_texte(&self, commande: &str) -> String {
        format!("noté en texte par {commande}")
    }
    fn snapshot_sauf(&self, n: usize) -> String {
        format!(
            "{} élément{} à part",
            crate::format::nombre(n as u64),
            crate::format::pluriel(n)
        )
    }
    fn snapshot_a_decider_aide(&self, dossier: &str) -> String {
        format!(
            "  Pour en garder un : une règle [[sauvegarde]] (decision = \"garder\") dans un \
             fichier .toml de {dossier} ; voir jdd snapshot --help."
        )
    }
    fn sauvegarde_texte_reserve(&self) -> &'static str {
        "« texte » (une commande lancée pendant le snapshot) est réservé aux règles \
         fournies avec jdd"
    }
    fn sauvegarde_plafond_illisible(&self, plafond: &str) -> String {
        format!("plafond « {plafond} » illisible (exemple : \"50 Mo\")")
    }
    fn sauvegarde_hors_du_dossier_personnel(&self, chemin: &str) -> String {
        format!(
            "« {chemin} » : seulement le dossier personnel (~/…) ou un dossier XDG \
             ($XDG_CONFIG_HOME/…)"
        )
    }
    fn sauvegarde_sans_joker(&self, chemin: &str) -> String {
        format!("« {chemin} » : ** n'est pas permis dans une règle de sauvegarde")
    }
}

impl TextesSnapshot for Anglais {
    fn cli_snapshot_a_propos(&self) -> &'static str {
        "Prepares the move to another machine (settings and tools)"
    }
    fn cli_snapshot_a_propos_long(&self) -> &'static str {
        "Prepares the move to another machine: what you need to get your working \
         environment back (settings, list of packages, git repositories, tools), \
         without the data.\n\n\
         For now, only the list is ready (--list): the configuration files that \
         would be saved, the secrets (only saved with --secrets, encrypted), what \
         is to be decided, and what is to be reinstalled. Nothing is copied or \
         changed.\n\n\
         What is saved is decided by backup rules; to add your own, a .toml file \
         in ~/.config/j-disk-doctor/sauvegarde/ (the keys are in French):\n\n\
         [[sauvegarde]]\n\
         id = \"app-a\"\n\
         nom = \"App A settings\"\n\
         famille = \"Outils\"\n\
         chemins = [\"~/.config/app-a\"]\n\
         decision = \"garder\"        # keep; or \"secret\", or \"jamais\" (never)\n\
         c_est_quoi = \"Theme and shortcuts of app A.\"\n\n\
         A rule with the same id as a shipped rule replaces it: decision = \"jamais\", \
         without chemins, turns it off. A file over 10 MB is not saved (plafond = \
         \"50 MB\" to change it)."
    }
    fn cli_snapshot_liste(&self) -> &'static str {
        "Shows what the snapshot would record, without writing anything"
    }
    fn snapshot_archive_a_venir(&self) -> &'static str {
        "Creating the archive is not ready yet: jdd snapshot --list shows what it would \
         record."
    }
    fn snapshot_en_root(&self) -> &'static str {
        "run jdd snapshot without sudo: it inventories your environment, not root's."
    }

    fn snapshot_versions_d_outils(&self) -> &'static str {
        "tool versions"
    }
    fn snapshot_entete(&self) -> &'static str {
        "What the snapshot would save and record to reinstall everything (nothing is \
         copied or written):"
    }
    fn snapshot_systeme(&self, nom: &str, id: &str, architecture: &str, machine: &str) -> String {
        format!("Original system: {nom} ({id}, {architecture}), machine \"{machine}\"")
    }
    fn snapshot_partie(&self, partie: Partie, nombre: usize) -> String {
        let titre = match partie {
            Partie::Paquets => "Packages installed by hand",
            Partie::DepotsFlatpak => "Flatpak remotes",
            Partie::Configs => "Configuration files",
            Partie::Secrets => "Secrets",
            Partie::ADecider => "To decide (not saved)",
            Partie::DepotsGit => "Git repositories",
            Partie::Outils => "Tool versions",
            Partie::Extensions => "Editor extensions",
            Partie::Crates => "cargo install programs",
            Partie::Images => "Container images",
            Partie::Signales => "To note",
        };
        format!("{titre} ({})", crate::format::nombre(nombre as u64))
    }
    fn snapshot_classique(&self) -> &'static str {
        "classic"
    }
    fn snapshot_flatpak_systeme(&self) -> &'static str {
        "system-wide"
    }
    fn snapshot_par_defaut(&self) -> &'static str {
        "default"
    }
    fn snapshot_globaux(&self, paquets: &str) -> String {
        format!("global npm packages: {paquets}")
    }
    fn snapshot_depuis_git(&self, adresse: &str) -> String {
        format!("from {adresse}")
    }
    fn snapshot_tete_detachee(&self) -> &'static str {
        "not on a branch"
    }
    fn snapshot_rien(&self) -> &'static str {
        "Nothing to record."
    }
    fn snapshot_raison(&self, raison: &Raison) -> String {
        match raison {
            Raison::SansDistant => {
                "no remote: a git clone would not bring it back, copy it separately".into()
            }
            Raison::TravailLocal(detail) => {
                format!("{detail}; a git clone would only bring back what is pushed")
            }
            Raison::ImageLocale => "image built on this machine: to be rebuilt".into(),
            Raison::SansCommande => "no safe command to reinstall it".into(),
            Raison::CrateLocale => {
                "installed by cargo install from a local folder: reinstall it from there".into()
            }
            Raison::AutrePartition => {
                "on another partition: not walked, its git repositories are not looked for".into()
            }
            Raison::PaquetsSansDistinction => {
                "neither dnf nor zypper answered: packages installed by hand cannot be told \
                 from dependencies, all are recorded"
                    .into()
            }
            Raison::SansIndex => {
                "they come from the index, and no scan was made: run jdd scan, then try again"
                    .into()
            }
            Raison::IndexIllisible(erreur) => {
                format!("index unreadable: {erreur}")
            }
            Raison::MoteurMuet(explication) | Raison::Illisible(explication) => explication.clone(),
            Raison::TropGros(octets) => format!(
                "{}: too big for a configuration, not saved, copy it separately",
                crate::format::taille(*octets)
            ),
            Raison::SansProgramme(programme) => {
                format!("{programme} is missing: these settings are not recorded")
            }
        }
    }

    fn snapshot_secrets_a_part(&self) -> &'static str {
        "  Only saved with jdd snapshot --secrets, encrypted."
    }
    fn snapshot_en_texte(&self, commande: &str) -> String {
        format!("saved as text by {commande}")
    }
    fn snapshot_sauf(&self, n: usize) -> String {
        format!(
            "{} item{} left out",
            crate::format::nombre(n as u64),
            crate::format::pluriel(n)
        )
    }
    fn snapshot_a_decider_aide(&self, dossier: &str) -> String {
        format!(
            "  To keep one: a [[sauvegarde]] rule (decision = \"garder\") in a .toml file \
             in {dossier}; see jdd snapshot --help."
        )
    }
    fn sauvegarde_texte_reserve(&self) -> &'static str {
        "\"texte\" (a command run during the snapshot) is reserved to the rules shipped \
         with jdd"
    }
    fn sauvegarde_plafond_illisible(&self, plafond: &str) -> String {
        format!("limit \"{plafond}\" unreadable (example: \"50 MB\")")
    }
    fn sauvegarde_hors_du_dossier_personnel(&self, chemin: &str) -> String {
        format!("\"{chemin}\": only the home folder (~/…) or an XDG folder ($XDG_CONFIG_HOME/…)")
    }
    fn sauvegarde_sans_joker(&self, chemin: &str) -> String {
        format!("\"{chemin}\": ** is not allowed in a backup rule")
    }
}

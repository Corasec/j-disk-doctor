//! Les textes écrits hors de l'interface plein écran (E9-7) : la sortie de
//! `jdd scan`, les refus au lancement (pas de terminal, droits), l'écran
//! d'une commande officielle lancée hors de l'interface, et les plantages.

use super::{Anglais, Francais};
use crate::scan::montages::Categorie;

/// Ce qui s'écrit hors de l'interface.
pub trait TextesScan {
    // --- jdd scan ------------------------------------------------------------------
    fn acces_impossible(&self, chemin: &str) -> String;
    fn scan_impossible(&self, chemin: &str) -> String;
    fn enregistrement_index_impossible(&self) -> &'static str;
    fn mise_a_jour_index_impossible(&self) -> &'static str;
    fn prefixe_preferences(&self, refus: &str) -> String;
    fn scan_limite(&self, racine: &str) -> String;
    fn partition_exclue(&self, racine: &str) -> String;
    fn scan_d_un_dossier(&self) -> &'static str;
    fn scan_interrompu_index_garde(&self) -> &'static str;
    fn index_enregistre(&self, chemin: &str, taille: &str, duree: &str) -> String;
    fn historique_non_mis_a_jour(&self, erreur: &str) -> String;
    fn preferences_illisibles_scan(&self, raison: &str) -> String;
    fn privilegie_sans_root(&self) -> &'static str;
    fn root_sans_privilegie(&self) -> &'static str;
    fn progression_cli(&self, fichiers: u64, taille: &str, courant: &str) -> String;

    // --- Résumé de jdd scan ------------------------------------------------------
    fn scan_fini(&self, interrompu: bool, duree: &str) -> String;
    fn total_scan(&self, fichiers: u64, dossiers: u64, sur_disque: &str, apparents: &str)
    -> String;
    fn partitions_scannees(&self) -> &'static str;
    fn n_fichiers(&self, n: u64) -> String;
    fn aucune_partition_reconnue(&self) -> &'static str;
    fn ignores(&self, liste: &str) -> String;
    fn plus_gros_dossiers(&self) -> &'static str;
    fn plus_gros_fichiers(&self) -> &'static str;
    fn zones_illisibles(&self, n: &str) -> String;
    fn pour_les_inclure(&self) -> &'static str;
    fn dossiers_exclus(&self, n: &str) -> String;
    /// AUDIT P-3 : instantanés non montés, non parcourus.
    fn instantanes_non_parcourus(&self, n: &str, nombre: usize) -> String;
    fn categorie(&self, categorie: Categorie) -> &'static str;
    fn montage_en_double(&self) -> &'static str;

    // --- Lancement ---------------------------------------------------------------
    fn pas_de_clavier(&self) -> &'static str;
    fn sortie_pas_terminal(&self) -> &'static str;
    fn terminal_dumb(&self) -> &'static str;
    fn langue_non_utf8(&self, nom: &str, valeur: &str) -> String;
    fn ctrl_z_sans_effet(&self) -> &'static str;

    // --- Commandes hors de l'interface -------------------------------------------
    fn titre_commande(&self, nom: &str) -> String;
    fn sudo_mot_de_passe(&self) -> &'static str;
    fn termine(&self) -> &'static str;
    fn entree_pour_revenir(&self) -> &'static str;
    fn titre_lot_docker(&self, n: usize) -> String;

    // --- Plantages ---------------------------------------------------------------
    fn cause_inconnue(&self) -> &'static str;
    fn calcul_arrete(&self, cause: &str) -> String;
    fn scan_arrete(&self) -> &'static str;
    /// Pourquoi une zone n'a pas été lue.
    fn acces_refuse(&self) -> &'static str;
    fn pas_un_dossier(&self, chemin: &str) -> String;
    fn exclusion_refusee(&self, raison: &str) -> String;
    fn exclusion_du_dossier_personnel(&self, texte: &str) -> String;
}

impl TextesScan for Francais {
    fn acces_impossible(&self, chemin: &str) -> String {
        format!("impossible d'accéder à {chemin}")
    }
    fn scan_impossible(&self, chemin: &str) -> String {
        format!("scan de {chemin} impossible")
    }
    fn enregistrement_index_impossible(&self) -> &'static str {
        "enregistrement de l'index impossible"
    }
    fn mise_a_jour_index_impossible(&self) -> &'static str {
        "mise à jour de l'index impossible"
    }
    fn prefixe_preferences(&self, refus: &str) -> String {
        format!("Préférences : {refus}")
    }
    fn scan_limite(&self, racine: &str) -> String {
        format!("Scan limité à {racine} (JDD_RACINE_SCAN, essais)")
    }
    fn partition_exclue(&self, racine: &str) -> String {
        format!("Partition exclue (Réglages) : {racine}")
    }
    fn scan_d_un_dossier(&self) -> &'static str {
        "Scan d'un seul dossier : l'index du disque n'est pas modifié."
    }
    fn scan_interrompu_index_garde(&self) -> &'static str {
        "Scan interrompu : l'index précédent est conservé."
    }
    fn index_enregistre(&self, chemin: &str, taille: &str, duree: &str) -> String {
        format!("Index enregistré : {chemin} ({taille}, écrit en {duree})")
    }
    fn historique_non_mis_a_jour(&self, erreur: &str) -> String {
        format!("Historique non mis à jour : {erreur}")
    }
    fn preferences_illisibles_scan(&self, raison: &str) -> String {
        format!("fichier illisible ({raison}) : aucune exclusion appliquée")
    }
    fn privilegie_sans_root(&self) -> &'static str {
        "--privileged demande les droits root. Relancez avec : sudo jdd scan --privileged"
    }
    fn root_sans_privilegie(&self) -> &'static str {
        "jdd est lancé en root. Pour un scan complet en lecture seule, ajoutez \
         explicitement --privileged ; sinon, relancez sans sudo."
    }
    fn progression_cli(&self, fichiers: u64, taille: &str, courant: &str) -> String {
        format!("{} · {taille} · {courant}", self.n_fichiers(fichiers))
    }

    fn scan_fini(&self, interrompu: bool, duree: &str) -> String {
        let quoi = if interrompu {
            "Scan interrompu"
        } else {
            "Scan terminé"
        };
        format!("{quoi} en {duree}.")
    }
    fn total_scan(
        &self,
        fichiers: u64,
        dossiers: u64,
        sur_disque: &str,
        apparents: &str,
    ) -> String {
        format!(
            "Total : {} · {} dossier{} · {sur_disque} sur disque ({apparents} apparents)",
            self.n_fichiers(fichiers),
            crate::format::nombre(dossiers),
            if dossiers > 1 { "s" } else { "" },
        )
    }
    fn partitions_scannees(&self) -> &'static str {
        "Partitions scannées"
    }
    fn n_fichiers(&self, n: u64) -> String {
        format!(
            "{} fichier{}",
            crate::format::nombre(n),
            if n > 1 { "s" } else { "" }
        )
    }
    fn aucune_partition_reconnue(&self) -> &'static str {
        "(aucune partition de disque reconnue : parcouru tel quel)"
    }
    fn ignores(&self, liste: &str) -> String {
        format!("Ignorés : {liste}")
    }
    fn plus_gros_dossiers(&self) -> &'static str {
        "Plus gros dossiers"
    }
    fn plus_gros_fichiers(&self) -> &'static str {
        "Plus gros fichiers"
    }
    fn zones_illisibles(&self, n: &str) -> String {
        format!("Zones illisibles : {n}")
    }
    fn pour_les_inclure(&self) -> &'static str {
        "Pour les inclure, en lecture seule : sudo jdd scan --privileged"
    }
    fn dossiers_exclus(&self, n: &str) -> String {
        format!("Dossiers exclus (Réglages) : {n}, non parcourus")
    }
    fn instantanes_non_parcourus(&self, n: &str, nombre: usize) -> String {
        let s = if nombre > 1 { "s" } else { "" };
        format!(
            "Instantané{s} btrfs ou ZFS : {n}, non parcouru{s} (leurs données sont déjà \
             comptées dans les fichiers d'origine)"
        )
    }
    fn categorie(&self, categorie: Categorie) -> &'static str {
        match categorie {
            Categorie::DisqueLocal => "partition locale",
            Categorie::Virtuel => "système virtuel",
            Categorie::Image => "image en lecture seule",
            Categorie::Conteneur => "couche de conteneur",
            Categorie::Reseau => "montage réseau",
            Categorie::Amovible => "support amovible",
            Categorie::Instantane => "instantanés",
            Categorie::Inconnu => "type inconnu",
            Categorie::FichierMonte => "fichier monté seul",
            Categorie::SystemeMac => "volume du système macOS",
        }
    }
    fn montage_en_double(&self) -> &'static str {
        "montage en double"
    }

    fn pas_de_clavier(&self) -> &'static str {
        "aucun terminal (tâche planifiée, service ?) : l'interface de jdd a besoin d'un \
         terminal ; sans interface : « jdd scan »"
    }
    fn sortie_pas_terminal(&self) -> &'static str {
        "la sortie n'est pas un terminal (redirigée vers un fichier ou un tube ?) : \
         l'interface de jdd a besoin d'un terminal ; sans interface : « jdd scan »"
    }
    fn terminal_dumb(&self) -> &'static str {
        "ce terminal ne sait pas dessiner (TERM=dumb : shell d'Emacs, fenêtre d'un \
         éditeur ?) : lancez jdd dans un vrai terminal ; sans interface : « jdd scan »"
    }
    fn langue_non_utf8(&self, nom: &str, valeur: &str) -> String {
        format!(
            "langue du système {nom}={valeur}, pas en UTF-8 : si les cadres ou les accents \
             s'affichent mal, lancez « LC_ALL=C.UTF-8 jdd » ou passez le terminal en UTF-8"
        )
    }
    fn ctrl_z_sans_effet(&self) -> &'static str {
        "Ctrl+Z sans effet : jdd n'a pas été lancé depuis un shell qui gère les \
         tâches (fg), personne ne pourrait le reprendre."
    }

    fn titre_commande(&self, nom: &str) -> String {
        format!("J Disk Doctor · commande officielle : {nom}")
    }
    fn sudo_mot_de_passe(&self) -> &'static str {
        "(sudo demande votre mot de passe ; J Disk Doctor ne le voit pas.)"
    }
    fn termine(&self) -> &'static str {
        "Terminé."
    }
    fn entree_pour_revenir(&self) -> &'static str {
        "Entrée pour revenir à J Disk Doctor… "
    }
    fn titre_lot_docker(&self, n: usize) -> String {
        format!(
            "J Disk Doctor · nettoyage Docker ({n} commande{})",
            if n > 1 { "s" } else { "" }
        )
    }

    fn cause_inconnue(&self) -> &'static str {
        "cause inconnue"
    }
    fn calcul_arrete(&self, cause: &str) -> String {
        format!(
            "Un calcul en arrière-plan s'est arrêté brutalement (défaut à signaler ; le reste \
             continue) : {cause}"
        )
    }
    fn scan_arrete(&self) -> &'static str {
        "le scan s'est arrêté brutalement"
    }
    fn acces_refuse(&self) -> &'static str {
        "accès refusé"
    }
    fn pas_un_dossier(&self, chemin: &str) -> String {
        format!("{chemin} n'est pas un dossier")
    }
    fn exclusion_refusee(&self, raison: &str) -> String {
        format!("exclusion refusée : {raison}")
    }
    fn exclusion_du_dossier_personnel(&self, texte: &str) -> String {
        format!("exclusion refusée : « {texte} » est le dossier personnel entier")
    }
}

impl TextesScan for Anglais {
    fn acces_impossible(&self, chemin: &str) -> String {
        format!("cannot access {chemin}")
    }
    fn scan_impossible(&self, chemin: &str) -> String {
        format!("cannot scan {chemin}")
    }
    fn enregistrement_index_impossible(&self) -> &'static str {
        "cannot save the index"
    }
    fn mise_a_jour_index_impossible(&self) -> &'static str {
        "cannot update the index"
    }
    fn prefixe_preferences(&self, refus: &str) -> String {
        format!("Preferences: {refus}")
    }
    fn scan_limite(&self, racine: &str) -> String {
        format!("Scan limited to {racine} (JDD_RACINE_SCAN, tests)")
    }
    fn partition_exclue(&self, racine: &str) -> String {
        format!("Partition excluded (Settings): {racine}")
    }
    fn scan_d_un_dossier(&self) -> &'static str {
        "Scan of a single folder: the disk index is not modified."
    }
    fn scan_interrompu_index_garde(&self) -> &'static str {
        "Scan interrupted: the previous index is kept."
    }
    fn index_enregistre(&self, chemin: &str, taille: &str, duree: &str) -> String {
        format!("Index saved: {chemin} ({taille}, written in {duree})")
    }
    fn historique_non_mis_a_jour(&self, erreur: &str) -> String {
        format!("History not updated: {erreur}")
    }
    fn preferences_illisibles_scan(&self, raison: &str) -> String {
        format!("unreadable file ({raison}): no exclusion applied")
    }
    fn privilegie_sans_root(&self) -> &'static str {
        "--privileged needs root rights. Run again with: sudo jdd scan --privileged"
    }
    fn root_sans_privilegie(&self) -> &'static str {
        "jdd is running as root. For a full read-only scan, add --privileged \
         explicitly; otherwise, run again without sudo."
    }
    fn progression_cli(&self, fichiers: u64, taille: &str, courant: &str) -> String {
        format!("{} · {taille} · {courant}", self.n_fichiers(fichiers))
    }

    fn scan_fini(&self, interrompu: bool, duree: &str) -> String {
        let quoi = if interrompu {
            "Scan interrupted"
        } else {
            "Scan finished"
        };
        format!("{quoi} in {duree}.")
    }
    fn total_scan(
        &self,
        fichiers: u64,
        dossiers: u64,
        sur_disque: &str,
        apparents: &str,
    ) -> String {
        format!(
            "Total: {} · {} folder{} · {sur_disque} on disk ({apparents} apparent)",
            self.n_fichiers(fichiers),
            crate::format::nombre(dossiers),
            if dossiers == 1 { "" } else { "s" },
        )
    }
    fn partitions_scannees(&self) -> &'static str {
        "Partitions scanned"
    }
    fn n_fichiers(&self, n: u64) -> String {
        format!(
            "{} file{}",
            crate::format::nombre(n),
            if n == 1 { "" } else { "s" }
        )
    }
    fn aucune_partition_reconnue(&self) -> &'static str {
        "(no disk partition recognised: read as is)"
    }
    fn ignores(&self, liste: &str) -> String {
        format!("Skipped: {liste}")
    }
    fn plus_gros_dossiers(&self) -> &'static str {
        "Largest folders"
    }
    fn plus_gros_fichiers(&self) -> &'static str {
        "Largest files"
    }
    fn zones_illisibles(&self, n: &str) -> String {
        format!("Unreadable areas: {n}")
    }
    fn pour_les_inclure(&self) -> &'static str {
        "To include them, read-only: sudo jdd scan --privileged"
    }
    fn dossiers_exclus(&self, n: &str) -> String {
        format!("Folders excluded (Settings): {n}, not read")
    }
    fn instantanes_non_parcourus(&self, n: &str, nombre: usize) -> String {
        let s = if nombre > 1 { "s" } else { "" };
        format!(
            "btrfs or ZFS snapshot{s}: {n}, not read (their data is already counted in the \
             original files)"
        )
    }
    fn categorie(&self, categorie: Categorie) -> &'static str {
        match categorie {
            Categorie::DisqueLocal => "local partition",
            Categorie::Virtuel => "virtual file system",
            Categorie::Image => "read-only image",
            Categorie::Conteneur => "container layer",
            Categorie::Reseau => "network mount",
            Categorie::Amovible => "removable media",
            Categorie::Instantane => "snapshots",
            Categorie::Inconnu => "unknown type",
            Categorie::FichierMonte => "single mounted file",
            Categorie::SystemeMac => "macOS system volume",
        }
    }
    fn montage_en_double(&self) -> &'static str {
        "duplicate mount"
    }

    fn pas_de_clavier(&self) -> &'static str {
        "no terminal (scheduled task, service?): the jdd interface needs a terminal; \
         without the interface: \"jdd scan\""
    }
    fn sortie_pas_terminal(&self) -> &'static str {
        "the output is not a terminal (redirected to a file or a pipe?): the jdd \
         interface needs a terminal; without the interface: \"jdd scan\""
    }
    fn terminal_dumb(&self) -> &'static str {
        "this terminal cannot draw (TERM=dumb: Emacs shell, editor window?): run jdd \
         in a real terminal; without the interface: \"jdd scan\""
    }
    fn langue_non_utf8(&self, nom: &str, valeur: &str) -> String {
        format!(
            "system language {nom}={valeur}, not UTF-8: if frames or accents look wrong, \
             run \"LC_ALL=C.UTF-8 jdd\" or switch the terminal to UTF-8"
        )
    }
    fn ctrl_z_sans_effet(&self) -> &'static str {
        "Ctrl+Z has no effect: jdd was not started from a shell with job control \
         (fg), nobody could resume it."
    }

    fn titre_commande(&self, nom: &str) -> String {
        format!("J Disk Doctor · official command: {nom}")
    }
    fn sudo_mot_de_passe(&self) -> &'static str {
        "(sudo asks for your password; J Disk Doctor does not see it.)"
    }
    fn termine(&self) -> &'static str {
        "Done."
    }
    fn entree_pour_revenir(&self) -> &'static str {
        "Enter to go back to J Disk Doctor… "
    }
    fn titre_lot_docker(&self, n: usize) -> String {
        format!(
            "J Disk Doctor · Docker cleanup ({n} command{})",
            if n == 1 { "" } else { "s" }
        )
    }

    fn cause_inconnue(&self) -> &'static str {
        "unknown cause"
    }
    fn calcul_arrete(&self, cause: &str) -> String {
        format!(
            "A background computation stopped abruptly (a bug to report; the rest goes on): \
             {cause}"
        )
    }
    fn scan_arrete(&self) -> &'static str {
        "the scan stopped abruptly"
    }
    fn acces_refuse(&self) -> &'static str {
        "access denied"
    }
    fn pas_un_dossier(&self, chemin: &str) -> String {
        format!("{chemin} is not a folder")
    }
    fn exclusion_refusee(&self, raison: &str) -> String {
        format!("exclusion refused: {raison}")
    }
    fn exclusion_du_dossier_personnel(&self, texte: &str) -> String {
        format!("exclusion refused: \"{texte}\" is the whole home folder")
    }
}

//! Les messages généraux de l'interface (E9-7) : index, scan et rescan,
//! préférences et exclusions, journal. Ceux d'un onglet ou du panier sont
//! avec les textes de cet onglet.

use super::{Anglais, Francais};

/// Les messages généraux.
pub trait Messages {
    /// « (+3 autres) » après le premier d'une liste de refus.
    fn premier_et_autres(&self, premier: &str, autres: usize) -> String;
    fn regle_ignoree(&self, quoi: &str) -> String;
    fn historique_non_mis_a_jour_ui(&self, erreur: &str) -> String;
    fn index_illisible(&self, erreur: &str) -> String;
    fn rescan_en_cours(&self) -> &'static str;
    fn scan_indisponible(&self) -> &'static str;
    fn prefixe_preferences_ui(&self, refus: &str) -> String;
    fn partitions_exclues(&self, n: usize) -> String;
    fn scan_impossible_ui(&self, erreur: &str) -> String;
    fn scan_complet_en_cours(&self) -> &'static str;
    fn exclu_rien_a_relire(&self, nom: &str) -> String;
    fn rescanne_apres(&self, chemin: &str) -> String;
    fn rescan_de(&self, chemin: &str) -> String;
    fn rescan_annule(&self) -> &'static str;
    fn echec_rescan(&self, erreur: &str) -> String;
    fn scan_annule(&self) -> &'static str;
    fn scan_termine(&self, duree: &str, fichiers: u64, taille: &str, exclus: usize) -> String;
    fn echec_scan(&self, erreur: &str) -> String;
    fn rescan_termine(&self) -> &'static str;
    fn rescan_plus_dans_l_index(&self) -> &'static str;
    fn rescanne(&self, nom: &str) -> String;
    fn n_dossiers_rescannes(&self, n: usize) -> String;
    /// « « src » rescanné en 0,2 s : 3 Mo de moins. » ; `ecart` est vide
    /// quand la taille n'a pas changé.
    fn bilan_rescan(&self, quoi: &str, duree: &str, difference: i128, ecart: &str) -> String;
    fn suppr_pour_retirer_exclusion(&self) -> &'static str;
    fn defilement_desactive(&self) -> &'static str;
    fn preferences_illisibles_ui(&self, raison: &str) -> String;
    fn seul_un_dossier_s_exclut(&self) -> &'static str;
    fn exclu_par_motif(&self, motif: &str) -> String;
    fn ni_racine_ni_home(&self) -> &'static str;
    /// Une fonction pas encore écrite pour ce système (seuls Linux et macOS le
    /// sont, D-105).
    fn pas_encore_ici(&self, fonction: crate::plateforme::Fonction) -> String;
    fn nom_non_representable(&self) -> &'static str;
    fn sera_exclu(&self, dossier: &str) -> String;
    fn reglage_non_enregistre(&self, erreur: &str) -> String;
    fn rien_a_copier(&self) -> &'static str;
    fn ecriture_journal_impossible(&self, erreur: &str) -> String;
    fn journal_illisible(&self, erreur: &str) -> String;
    fn conseil_index(&self) -> &'static str;
    fn conseil_base(&self) -> &'static str;
    fn base_abimee_detail(&self, cause: &str, conseil: &str, fichier: &str) -> String;
    fn dossier_donnees_inconnu(&self) -> &'static str;
    /// E1-11 : `r` alors que l'index vient d'un scan privilégié.
    fn privilegie_question(&self) -> &'static str;
    fn privilegie_explication(&self, quand: &str) -> String;
    fn privilegie_conseil(&self) -> &'static str;
    fn bouton_scanner(&self) -> &'static str;
}

impl Messages for Francais {
    fn premier_et_autres(&self, premier: &str, autres: usize) -> String {
        match autres {
            0 => premier.to_string(),
            1 => format!("{premier} (+1 autre)"),
            n => format!("{premier} (+{n} autres)"),
        }
    }
    fn regle_ignoree(&self, quoi: &str) -> String {
        format!("Règle ignorée : {quoi}")
    }
    fn historique_non_mis_a_jour_ui(&self, erreur: &str) -> String {
        format!("Historique non mis à jour : {erreur}")
    }
    fn index_illisible(&self, erreur: &str) -> String {
        format!("Index illisible : {erreur}")
    }
    fn rescan_en_cours(&self) -> &'static str {
        "Rescan d'un dossier en cours : réessayez dans un instant."
    }
    fn scan_indisponible(&self) -> &'static str {
        "Scan indisponible."
    }
    fn prefixe_preferences_ui(&self, refus: &str) -> String {
        format!("Préférences : {refus}")
    }
    fn partitions_exclues(&self, n: usize) -> String {
        let s = if n > 1 { "s" } else { "" };
        format!("{n} partition{s} exclue{s} par les Réglages.")
    }
    fn scan_impossible_ui(&self, erreur: &str) -> String {
        format!("Scan impossible : {erreur}")
    }
    fn scan_complet_en_cours(&self) -> &'static str {
        "Un scan complet est en cours."
    }
    fn exclu_rien_a_relire(&self, nom: &str) -> String {
        format!("« {nom} » est exclu des scans (Réglages) : rien à relire.")
    }
    fn rescanne_apres(&self, chemin: &str) -> String {
        format!("{chemin} sera rescanné après le rescan en cours.")
    }
    fn rescan_de(&self, chemin: &str) -> String {
        format!("Rescan de {chemin}…")
    }
    fn rescan_annule(&self) -> &'static str {
        "Rescan annulé : l'index est inchangé."
    }
    fn echec_rescan(&self, erreur: &str) -> String {
        format!("Échec du rescan : {erreur}")
    }
    fn scan_annule(&self) -> &'static str {
        "Scan annulé : l'index précédent est conservé."
    }
    fn scan_termine(&self, duree: &str, fichiers: u64, taille: &str, exclus: usize) -> String {
        let exclus = match exclus {
            0 => String::new(),
            1 => " 1 dossier exclu (Réglages).".to_string(),
            n => format!(" {n} dossiers exclus (Réglages)."),
        };
        format!(
            "Scan terminé en {duree} : {} fichier{}, {taille} sur disque.{exclus}",
            crate::format::nombre(fichiers),
            if fichiers > 1 { "s" } else { "" },
        )
    }
    fn echec_scan(&self, erreur: &str) -> String {
        format!("Échec du scan : {erreur}")
    }
    fn rescan_termine(&self) -> &'static str {
        "Rescan terminé."
    }
    fn rescan_plus_dans_l_index(&self) -> &'static str {
        "Rescan terminé : ces dossiers ne sont plus dans l'index (r pour un scan complet)."
    }
    fn rescanne(&self, nom: &str) -> String {
        format!("« {nom} » rescanné")
    }
    fn n_dossiers_rescannes(&self, n: usize) -> String {
        format!("{n} dossiers rescannés")
    }
    fn bilan_rescan(&self, quoi: &str, duree: &str, difference: i128, ecart: &str) -> String {
        let variation = match difference {
            0 => "taille inchangée".to_string(),
            d if d < 0 => format!("{ecart} de moins"),
            _ => format!("{ecart} de plus"),
        };
        format!("{quoi} en {duree} : {variation}.")
    }
    fn suppr_pour_retirer_exclusion(&self) -> &'static str {
        "Suppr (ou clic sur ✕) pour retirer cette exclusion."
    }
    fn defilement_desactive(&self) -> &'static str {
        "Défilement horizontal désactivé : il se réactive dans les Réglages (touche « , »)."
    }
    fn preferences_illisibles_ui(&self, raison: &str) -> String {
        format!(
            "Préférences illisibles ({raison}) : valeurs par défaut ; le fichier n'est pas \
             modifié tant qu'il n'est pas corrigé."
        )
    }
    fn seul_un_dossier_s_exclut(&self) -> &'static str {
        "Seul un dossier peut être exclu des scans."
    }
    fn exclu_par_motif(&self, motif: &str) -> String {
        format!("Exclu par le motif « {motif} » : à retirer dans les Réglages (touche « , »).")
    }
    fn ni_racine_ni_home(&self) -> &'static str {
        "Ni la racine ni le dossier personnel entier ne peuvent être exclus : le scan serait vide."
    }
    fn pas_encore_ici(&self, fonction: crate::plateforme::Fonction) -> String {
        use crate::plateforme::Fonction;
        match fonction {
            Fonction::Volumes => {
                "La liste des volumes n'est pas encore disponible sur ce système.".into()
            }
            Fonction::ScanComplet => "Le scan de tout le disque n'est pas encore disponible sur \
                                      ce système ; jdd scan <dossier> scanne un dossier."
                .into(),
            Fonction::Ouvrir => {
                "L'ouverture des fichiers n'est pas encore disponible sur ce système.".into()
            }
            Fonction::ScansPlanifies => {
                "Les scans planifiés ne sont pas encore disponibles sur ce système.".into()
            }
        }
    }
    fn nom_non_representable(&self) -> &'static str {
        "Ce nom contient des caractères non représentables : à écrire à la main dans le \
         fichier de préférences."
    }
    fn sera_exclu(&self, dossier: &str) -> String {
        format!("{dossier} sera exclu des prochains scans (r : scanner maintenant, e : annuler).")
    }
    fn reglage_non_enregistre(&self, erreur: &str) -> String {
        format!("Réglage non enregistré : {erreur}. Il reste valable jusqu'à la fermeture.")
    }
    fn rien_a_copier(&self) -> &'static str {
        "Rien à copier ici : C copie la commande officielle de l'élément choisi."
    }
    fn ecriture_journal_impossible(&self, erreur: &str) -> String {
        format!("Écriture du journal impossible : {erreur}")
    }
    fn journal_illisible(&self, erreur: &str) -> String {
        format!("Journal illisible : {erreur}")
    }
    fn conseil_index(&self) -> &'static str {
        "un nouveau scan (r) le remplace"
    }
    fn conseil_base(&self) -> &'static str {
        "jdd n'y touche pas ; pour en commencer un nouveau, mettez-le de côté (renommez-le)"
    }
    fn base_abimee_detail(&self, cause: &str, conseil: &str, fichier: &str) -> String {
        format!("{cause} ; {conseil}. Fichier : {fichier}")
    }
    fn dossier_donnees_inconnu(&self) -> &'static str {
        "dossier de données inconnu"
    }
    fn privilegie_question(&self) -> &'static str {
        "Remplacer le scan privilégié ?"
    }
    fn privilegie_explication(&self, quand: &str) -> String {
        format!(
            "L'index actuel vient d'un scan avec sudo ({quand}) : il voit aussi les zones réservées à root. Un scan lancé d'ici ne les lit pas : elles redeviendront illisibles."
        )
    }
    fn privilegie_conseil(&self) -> &'static str {
        "Pour les garder : quitter et relancer sudo jdd scan --privileged."
    }
    fn bouton_scanner(&self) -> &'static str {
        "Scanner quand même"
    }
}

impl Messages for Anglais {
    fn premier_et_autres(&self, premier: &str, autres: usize) -> String {
        match autres {
            0 => premier.to_string(),
            1 => format!("{premier} (+1 other)"),
            n => format!("{premier} (+{n} others)"),
        }
    }
    fn regle_ignoree(&self, quoi: &str) -> String {
        format!("Rule ignored: {quoi}")
    }
    fn historique_non_mis_a_jour_ui(&self, erreur: &str) -> String {
        format!("History not updated: {erreur}")
    }
    fn index_illisible(&self, erreur: &str) -> String {
        format!("Unreadable index: {erreur}")
    }
    fn rescan_en_cours(&self) -> &'static str {
        "A folder is being rescanned: try again in a moment."
    }
    fn scan_indisponible(&self) -> &'static str {
        "Scan unavailable."
    }
    fn prefixe_preferences_ui(&self, refus: &str) -> String {
        format!("Preferences: {refus}")
    }
    fn partitions_exclues(&self, n: usize) -> String {
        let s = if n == 1 { "" } else { "s" };
        format!("{n} partition{s} excluded by the Settings.")
    }
    fn scan_impossible_ui(&self, erreur: &str) -> String {
        format!("Cannot scan: {erreur}")
    }
    fn scan_complet_en_cours(&self) -> &'static str {
        "A full scan is running."
    }
    fn exclu_rien_a_relire(&self, nom: &str) -> String {
        format!("\"{nom}\" is excluded from scans (Settings): nothing to read.")
    }
    fn rescanne_apres(&self, chemin: &str) -> String {
        format!("{chemin} will be rescanned after the current rescan.")
    }
    fn rescan_de(&self, chemin: &str) -> String {
        format!("Rescanning {chemin}…")
    }
    fn rescan_annule(&self) -> &'static str {
        "Rescan cancelled: the index is unchanged."
    }
    fn echec_rescan(&self, erreur: &str) -> String {
        format!("Rescan failed: {erreur}")
    }
    fn scan_annule(&self) -> &'static str {
        "Scan cancelled: the previous index is kept."
    }
    fn scan_termine(&self, duree: &str, fichiers: u64, taille: &str, exclus: usize) -> String {
        let exclus = match exclus {
            0 => String::new(),
            1 => " 1 folder excluded (Settings).".to_string(),
            n => format!(" {n} folders excluded (Settings)."),
        };
        format!(
            "Scan finished in {duree}: {} file{}, {taille} on disk.{exclus}",
            crate::format::nombre(fichiers),
            if fichiers == 1 { "" } else { "s" },
        )
    }
    fn echec_scan(&self, erreur: &str) -> String {
        format!("Scan failed: {erreur}")
    }
    fn rescan_termine(&self) -> &'static str {
        "Rescan finished."
    }
    fn rescan_plus_dans_l_index(&self) -> &'static str {
        "Rescan finished: these folders are no longer in the index (r for a full scan)."
    }
    fn rescanne(&self, nom: &str) -> String {
        format!("\"{nom}\" rescanned")
    }
    fn n_dossiers_rescannes(&self, n: usize) -> String {
        format!("{n} folders rescanned")
    }
    fn bilan_rescan(&self, quoi: &str, duree: &str, difference: i128, ecart: &str) -> String {
        let variation = match difference {
            0 => "size unchanged".to_string(),
            d if d < 0 => format!("{ecart} less"),
            _ => format!("{ecart} more"),
        };
        format!("{quoi} in {duree}: {variation}.")
    }
    fn suppr_pour_retirer_exclusion(&self) -> &'static str {
        "Del (or click ✕) to remove this exclusion."
    }
    fn defilement_desactive(&self) -> &'static str {
        "Horizontal scrolling is off: turn it back on in the Settings (\",\" key)."
    }
    fn preferences_illisibles_ui(&self, raison: &str) -> String {
        format!(
            "Unreadable preferences ({raison}): default values; the file is left unchanged \
             until it is fixed."
        )
    }
    fn seul_un_dossier_s_exclut(&self) -> &'static str {
        "Only a folder can be excluded from scans."
    }
    fn exclu_par_motif(&self, motif: &str) -> String {
        format!("Excluded by the pattern \"{motif}\": remove it in the Settings (\",\" key).")
    }
    fn ni_racine_ni_home(&self) -> &'static str {
        "Neither the root nor the whole home folder can be excluded: the scan would be empty."
    }
    fn pas_encore_ici(&self, fonction: crate::plateforme::Fonction) -> String {
        use crate::plateforme::Fonction;
        match fonction {
            Fonction::Volumes => "The volume list is not available on this system yet.".into(),
            Fonction::ScanComplet => {
                "Scanning the whole disk is not available on this system yet; \
                                      jdd scan <folder> scans a folder."
                    .into()
            }
            Fonction::Ouvrir => "Opening files is not available on this system yet.".into(),
            Fonction::ScansPlanifies => {
                "Scheduled scans are not available on this system yet.".into()
            }
        }
    }
    fn nom_non_representable(&self) -> &'static str {
        "This name holds characters that cannot be written here: add it by hand to the \
         preferences file."
    }
    fn sera_exclu(&self, dossier: &str) -> String {
        format!("{dossier} will be excluded from the next scans (r: scan now, e: undo).")
    }
    fn reglage_non_enregistre(&self, erreur: &str) -> String {
        format!("Setting not saved: {erreur}. It stays in effect until you quit.")
    }
    fn rien_a_copier(&self) -> &'static str {
        "Nothing to copy here: C copies the official command of the selected item."
    }
    fn ecriture_journal_impossible(&self, erreur: &str) -> String {
        format!("Cannot write the log: {erreur}")
    }
    fn journal_illisible(&self, erreur: &str) -> String {
        format!("Unreadable log: {erreur}")
    }
    fn conseil_index(&self) -> &'static str {
        "a new scan (r) replaces it"
    }
    fn conseil_base(&self) -> &'static str {
        "jdd leaves it alone; to start a new one, move it aside (rename it)"
    }
    fn base_abimee_detail(&self, cause: &str, conseil: &str, fichier: &str) -> String {
        format!("{cause}; {conseil}. File: {fichier}")
    }
    fn dossier_donnees_inconnu(&self) -> &'static str {
        "unknown data folder"
    }
    fn privilegie_question(&self) -> &'static str {
        "Replace the privileged scan?"
    }
    fn privilegie_explication(&self, quand: &str) -> String {
        format!(
            "The current index comes from a scan with sudo ({quand}): it also sees the areas reserved to root. A scan started from here cannot read them: they will become unreadable again."
        )
    }
    fn privilegie_conseil(&self) -> &'static str {
        "To keep them: quit and run sudo jdd scan --privileged again."
    }
    fn bouton_scanner(&self) -> &'static str {
        "Scan anyway"
    }
}

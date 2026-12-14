//! Les textes du Journal (E9-7) : sous-onglets Actions et Évolution, et
//! les fenêtres de la commande officielle (confirmation, compte rendu).
//!
//! Le détail d'une action déjà notée (la raison d'un refus) reste dans la
//! langue où il a été écrit (D-97) ; le nom de l'action, gardé comme clé
//! dans le journal (`corbeille`, `suppression`…), est traduit à l'affichage.

use super::{Anglais, Francais};

/// Les formats des dates courtes : jour et heure de l'année en cours
/// (11 colonnes au plus), jour d'une année passée, date complète.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatsDates {
    pub jour_heure: &'static str,
    pub jour_annee: &'static str,
    pub date: &'static str,
}

/// Les textes du Journal et de la commande officielle.
pub trait TextesJournal {
    // --- Actions ----------------------------------------------------------
    fn formats_dates(&self) -> FormatsDates;
    /// Date, Action (12 colonnes), Élément, Taille, Résultat.
    fn colonnes_journal(&self) -> [&'static str; 5];
    /// Le nom affiché d'une action notée (`corbeille`…), `None` si inconnue.
    fn action_journal(&self, action: &str) -> Option<&'static str>;
    fn aucune_action(&self) -> &'static str;
    fn voir_la_corbeille(&self) -> &'static str;
    fn vider_la_corbeille(&self) -> &'static str;
    fn raccourci_corbeille(&self) -> &'static str;
    fn sous_onglet_actions(&self, n: usize) -> String;
    fn sous_onglet_evolution(&self, scans: usize) -> String;
    /// « fait » : 8 colonnes au plus.
    fn resultat_fait(&self) -> &'static str;
    fn resultat_refuse(&self, raison: &str) -> String;
    fn journal_inaccessible(&self, erreur: &str) -> String;
    fn journal_inaccessible_rien_fait(&self, erreur: &str) -> String;
    fn ouverture_journal_impossible(&self, chemin: &str) -> String;

    // --- Évolution ----------------------------------------------------------
    fn historique_illisible(&self, erreur: &str) -> String;
    fn ouverture_historique_impossible(&self, chemin: &str) -> String;
    fn aucun_scan_note(&self) -> &'static str;
    fn espace_occupe(&self, point: &str, plusieurs: bool) -> String;
    fn evolution_apres_prochain_scan(&self) -> &'static str;
    /// Date, Occupé, Écart, Compté (10 colonnes), Scan (11).
    fn colonnes_evolution(&self) -> [&'static str; 5];
    fn scan_sudo(&self) -> &'static str;
    fn scan_utilisateur(&self) -> &'static str;
    fn occupe_pourcentage(&self, taille: &str, pourcentage: &str) -> String;
    fn capacite(&self, taille: &str) -> String;
    fn compte(&self, taille: &str) -> String;
    /// Trois lignes courtes (la fiche est étroite).
    fn premier_scan_note(&self) -> [&'static str; 3];
    fn depuis_le(&self, date: &str) -> String;
    fn sudo_et_utilisateur(&self) -> &'static str;
    fn peu_comparables(&self) -> &'static str;
    fn a_grossi(&self) -> &'static str;
    fn a_diminue(&self) -> &'static str;
    fn aucun_dossier_change(&self) -> &'static str;
    fn libere_avec_jdd(&self, taille: &str) -> String;

    // --- Commande officielle ------------------------------------------------
    fn lancer_la_commande_officielle(&self, nom: &str) -> String;
    fn dossier_concerne(&self, taille: &str) -> String;
    fn on_perd(&self, texte: &str) -> String;
    fn pause_sudo(&self) -> &'static str;
    fn pause(&self) -> &'static str;
    fn commande_terminee(&self) -> &'static str;
    fn espace_libre_avant_apres(&self, avant: &str, apres: &str) -> String;
    fn pour_la_reinstaller(&self) -> &'static str;
    fn tailles_du_dernier_scan(&self) -> &'static str;
    fn commande_echouee(&self, commande: &str, code: i32) -> String;
    fn commande_interrompue(&self, commande: &str) -> String;
    fn commande_non_demarree(&self, commande: &str, erreur: &str) -> String;
    fn commande_vide(&self) -> &'static str;
    fn pas_de_commande_pour_element(&self) -> &'static str;
    fn commande_personnelle(&self, commande: &str) -> String;
    fn programme_absent(&self, nom: &str) -> String;
    fn sudo_absent(&self) -> &'static str;
    /// --- Copie d'une commande (touche C) ---
    fn copie_rien(&self) -> &'static str;
    fn copie_controle(&self) -> &'static str;
    fn copie_terminal_impossible(&self, erreur: &str) -> String;
    fn copie_lancement_impossible(&self, erreur: &str) -> String;
    fn copie_non_transmise(&self, erreur: &str) -> String;
    fn copie_a_echoue(&self, statut: &str) -> String;
    fn copie_ne_repond_pas(&self) -> &'static str;
    fn copie_attente_impossible(&self, erreur: &str) -> String;
    /// « xclip : ne répond pas ».
    fn copie_echec_de(&self, programme: &str, raison: &str) -> String;
    fn copie_echecs_separateur(&self) -> &'static str;
    /// `n` commandes copiées par `programme` ; `apercu` : la première.
    fn copiee(&self, n: usize, programme: &str, apercu: &str) -> String;
    /// Copie confiée au terminal (OSC 52).
    fn envoyee_au_terminal(&self, apercu: &str, outil_absent: bool) -> String;
    /// Terminal connu pour ignorer OSC 52 (VTE, E3-12).
    fn copie_ignoree(&self, apercu: &str, outil_absent: bool) -> String;
    fn copie_impossible(&self, raison: &str) -> String;
}

impl TextesJournal for Francais {
    fn formats_dates(&self) -> FormatsDates {
        FormatsDates {
            jour_heure: "%d/%m %H:%M",
            jour_annee: "%d/%m/%y",
            date: "%d/%m/%Y",
        }
    }
    fn colonnes_journal(&self) -> [&'static str; 5] {
        ["Date", "Action", "Élément", "Taille", "Résultat"]
    }
    fn action_journal(&self, action: &str) -> Option<&'static str> {
        match action {
            "corbeille" => Some("corbeille"),
            "suppression" => Some("suppression"),
            "restauration" => Some("restauration"),
            "commande" => Some("commande"),
            "docker" => Some("docker"),
            "snapshot" => Some("snapshot"),
            _ => None,
        }
    }
    fn aucune_action(&self) -> &'static str {
        "Aucune action pour l'instant."
    }
    fn voir_la_corbeille(&self) -> &'static str {
        "Voir la corbeille"
    }
    fn vider_la_corbeille(&self) -> &'static str {
        "Vider la corbeille…"
    }
    fn raccourci_corbeille(&self) -> &'static str {
        "c corbeille"
    }
    fn sous_onglet_actions(&self, n: usize) -> String {
        format!("Actions ({n})")
    }
    fn sous_onglet_evolution(&self, scans: usize) -> String {
        format!(
            "Évolution ({scans} scan{})",
            if scans > 1 { "s" } else { "" }
        )
    }
    fn resultat_fait(&self) -> &'static str {
        "fait"
    }
    fn resultat_refuse(&self, raison: &str) -> String {
        format!("refusé : {raison}")
    }
    fn journal_inaccessible(&self, erreur: &str) -> String {
        format!("Journal inaccessible : {erreur}")
    }
    fn journal_inaccessible_rien_fait(&self, erreur: &str) -> String {
        format!("Journal inaccessible, rien n'a été fait : {erreur}")
    }
    fn ouverture_journal_impossible(&self, chemin: &str) -> String {
        format!("ouverture du journal {chemin} impossible")
    }

    fn historique_illisible(&self, erreur: &str) -> String {
        format!("Historique illisible : {erreur}")
    }
    fn ouverture_historique_impossible(&self, chemin: &str) -> String {
        format!("ouverture de l'historique {chemin} impossible")
    }
    fn aucun_scan_note(&self) -> &'static str {
        "Aucun scan complet noté pour l'instant : lancez un scan (r)."
    }
    fn espace_occupe(&self, point: &str, plusieurs: bool) -> String {
        format!(
            "Espace occupé · {point}{}",
            if plusieurs {
                "  (←→ partition)"
            } else {
                ""
            }
        )
    }
    fn evolution_apres_prochain_scan(&self) -> &'static str {
        "L'évolution apparaîtra après le prochain scan complet."
    }
    fn colonnes_evolution(&self) -> [&'static str; 5] {
        ["Date", "Occupé", "Écart", "Compté", "Scan"]
    }
    fn scan_sudo(&self) -> &'static str {
        "sudo ⚠"
    }
    fn scan_utilisateur(&self) -> &'static str {
        "utilisateur"
    }
    fn occupe_pourcentage(&self, taille: &str, pourcentage: &str) -> String {
        format!("Occupé : {taille} ({pourcentage})")
    }
    fn capacite(&self, taille: &str) -> String {
        format!("Capacité : {taille}")
    }
    fn compte(&self, taille: &str) -> String {
        format!("Compté : {taille}")
    }
    fn premier_scan_note(&self) -> [&'static str; 3] {
        [
            "Premier scan noté :",
            "la comparaison viendra",
            "avec le suivant.",
        ]
    }
    fn depuis_le(&self, date: &str) -> String {
        format!("Depuis le {date} :")
    }
    fn sudo_et_utilisateur(&self) -> &'static str {
        "⚠ sudo et utilisateur :"
    }
    fn peu_comparables(&self) -> &'static str {
        "  peu comparables"
    }
    fn a_grossi(&self) -> &'static str {
        "A grossi :"
    }
    fn a_diminue(&self) -> &'static str {
        "A diminué :"
    }
    fn aucun_dossier_change(&self) -> &'static str {
        "Aucun dossier n'a changé de plus de 10 Mo."
    }
    fn libere_avec_jdd(&self, taille: &str) -> String {
        format!("Libéré avec jdd : {taille}")
    }

    fn lancer_la_commande_officielle(&self, nom: &str) -> String {
        format!("Lancer la commande officielle ? · {nom}")
    }
    fn dossier_concerne(&self, taille: &str) -> String {
        format!("Dossier concerné : {taille} au dernier scan.")
    }
    fn on_perd(&self, texte: &str) -> String {
        format!("On perd : {texte}")
    }
    fn pause_sudo(&self) -> &'static str {
        "L'interface se met en pause pendant la commande. sudo vous demandera votre mot de passe \
         dans le terminal ; J Disk Doctor ne le voit pas."
    }
    fn pause(&self) -> &'static str {
        "L'interface se met en pause pendant la commande, puis revient."
    }
    fn commande_terminee(&self) -> &'static str {
        "Commande terminée."
    }
    fn espace_libre_avant_apres(&self, avant: &str, apres: &str) -> String {
        format!(
            "Espace libre : {avant} avant, {apres} après. D'autres programmes peuvent aussi avoir \
             écrit pendant ce temps."
        )
    }
    fn pour_la_reinstaller(&self) -> &'static str {
        "Pour la réinstaller plus tard (C la copie ; gardée dans le Journal) :"
    }
    fn tailles_du_dernier_scan(&self) -> &'static str {
        "Les tailles affichées datent du dernier scan : rescannez pour les mettre à jour."
    }
    fn commande_echouee(&self, commande: &str, code: i32) -> String {
        format!("« {commande} » a échoué (code {code})")
    }
    fn commande_interrompue(&self, commande: &str) -> String {
        format!("« {commande} » a été interrompue")
    }
    fn commande_non_demarree(&self, commande: &str, erreur: &str) -> String {
        format!("« {commande} » n'a pas pu démarrer : {erreur}")
    }
    fn commande_vide(&self) -> &'static str {
        "commande vide"
    }
    fn pas_de_commande_pour_element(&self) -> &'static str {
        "Pas de commande officielle pour cet élément."
    }
    fn commande_personnelle(&self, commande: &str) -> String {
        format!(
            "Commande d'une règle personnelle : à lancer vous-même (C pour la copier) : {commande}"
        )
    }
    fn programme_absent(&self, nom: &str) -> String {
        format!(
            "« {nom} » n'est pas installé sur ce système : la commande ne peut pas être lancée."
        )
    }
    fn sudo_absent(&self) -> &'static str {
        "« sudo » n'est pas installé : lancez la commande en root vous-même."
    }
    fn copie_rien(&self) -> &'static str {
        "rien à copier"
    }
    fn copie_controle(&self) -> &'static str {
        "caractère de contrôle dans la commande : elle n'est pas copiée"
    }
    fn copie_terminal_impossible(&self, erreur: &str) -> String {
        format!("écriture vers le terminal impossible : {erreur}")
    }
    fn copie_lancement_impossible(&self, erreur: &str) -> String {
        format!("lancement impossible ({erreur})")
    }
    fn copie_non_transmise(&self, erreur: &str) -> String {
        format!("texte non transmis ({erreur})")
    }
    fn copie_a_echoue(&self, statut: &str) -> String {
        format!("a échoué ({statut})")
    }
    fn copie_ne_repond_pas(&self) -> &'static str {
        "ne répond pas"
    }
    fn copie_attente_impossible(&self, erreur: &str) -> String {
        format!("attente impossible ({erreur})")
    }
    fn copie_echec_de(&self, programme: &str, raison: &str) -> String {
        format!("{programme} : {raison}")
    }
    fn copie_echecs_separateur(&self) -> &'static str {
        " ; "
    }
    fn copiee(&self, n: usize, programme: &str, apercu: &str) -> String {
        if n > 1 {
            format!("{n} commandes copiées ({programme}) : {apercu}")
        } else {
            format!("Commande copiée ({programme}) : {apercu}")
        }
    }
    fn envoyee_au_terminal(&self, apercu: &str, outil_absent: bool) -> String {
        let conseil = if outil_absent {
            " Pour une copie sûre, installez wl-clipboard (Wayland) ou xclip (X11)."
        } else {
            ""
        };
        format!(
            "Copie demandée (OSC 52), sans garantie : {apercu}. Si le collage (Ctrl+Maj+V) \
             ne donne rien, votre terminal l'a ignorée : sélectionnez la commande avec \
             Maj + glisser.{conseil}"
        )
    }
    fn copie_ignoree(&self, apercu: &str, outil_absent: bool) -> String {
        let selection = if outil_absent {
            "Installez wl-clipboard (Wayland) ou xclip (X11) ; en attendant, sélectionnez"
        } else {
            "Sélectionnez"
        };
        format!(
            "Copie sans doute ignorée : ce terminal (GNOME Terminal ou un autre terminal \
             VTE) n'accepte pas la demande de copie (OSC 52). {selection} la commande avec \
             Maj + glisser : {apercu}"
        )
    }
    fn copie_impossible(&self, raison: &str) -> String {
        format!("Copie impossible : {raison}.")
    }
}

impl TextesJournal for Anglais {
    fn formats_dates(&self) -> FormatsDates {
        FormatsDates {
            jour_heure: "%m-%d %H:%M",
            jour_annee: "%Y-%m-%d",
            date: "%Y-%m-%d",
        }
    }
    fn colonnes_journal(&self) -> [&'static str; 5] {
        ["Date", "Action", "Item", "Size", "Result"]
    }
    fn action_journal(&self, action: &str) -> Option<&'static str> {
        match action {
            "corbeille" => Some("trash"),
            "suppression" => Some("deletion"),
            "restauration" => Some("restore"),
            "commande" => Some("command"),
            "docker" => Some("docker"),
            "snapshot" => Some("snapshot"),
            _ => None,
        }
    }
    fn aucune_action(&self) -> &'static str {
        "No action yet."
    }
    fn voir_la_corbeille(&self) -> &'static str {
        "See the trash"
    }
    fn vider_la_corbeille(&self) -> &'static str {
        "Empty the trash…"
    }
    fn raccourci_corbeille(&self) -> &'static str {
        "c trash"
    }
    fn sous_onglet_actions(&self, n: usize) -> String {
        format!("Actions ({n})")
    }
    fn sous_onglet_evolution(&self, scans: usize) -> String {
        format!(
            "History ({scans} scan{})",
            if scans == 1 { "" } else { "s" }
        )
    }
    fn resultat_fait(&self) -> &'static str {
        "done"
    }
    fn resultat_refuse(&self, raison: &str) -> String {
        format!("refused: {raison}")
    }
    fn journal_inaccessible(&self, erreur: &str) -> String {
        format!("Log unavailable: {erreur}")
    }
    fn journal_inaccessible_rien_fait(&self, erreur: &str) -> String {
        format!("Log unavailable, nothing was done: {erreur}")
    }
    fn ouverture_journal_impossible(&self, chemin: &str) -> String {
        format!("cannot open the log {chemin}")
    }

    fn historique_illisible(&self, erreur: &str) -> String {
        format!("Unreadable history: {erreur}")
    }
    fn ouverture_historique_impossible(&self, chemin: &str) -> String {
        format!("cannot open the history {chemin}")
    }
    fn aucun_scan_note(&self) -> &'static str {
        "No full scan recorded yet: start a scan (r)."
    }
    fn espace_occupe(&self, point: &str, plusieurs: bool) -> String {
        format!(
            "Space used · {point}{}",
            if plusieurs {
                "  (←→ partition)"
            } else {
                ""
            }
        )
    }
    fn evolution_apres_prochain_scan(&self) -> &'static str {
        "The history will show after the next full scan."
    }
    fn colonnes_evolution(&self) -> [&'static str; 5] {
        ["Date", "Used", "Change", "Counted", "Scan"]
    }
    fn scan_sudo(&self) -> &'static str {
        "sudo ⚠"
    }
    fn scan_utilisateur(&self) -> &'static str {
        "user"
    }
    fn occupe_pourcentage(&self, taille: &str, pourcentage: &str) -> String {
        format!("Used: {taille} ({pourcentage})")
    }
    fn capacite(&self, taille: &str) -> String {
        format!("Capacity: {taille}")
    }
    fn compte(&self, taille: &str) -> String {
        format!("Counted: {taille}")
    }
    fn premier_scan_note(&self) -> [&'static str; 3] {
        [
            "First scan recorded:",
            "the comparison will come",
            "with the next one.",
        ]
    }
    fn depuis_le(&self, date: &str) -> String {
        format!("Since {date}:")
    }
    fn sudo_et_utilisateur(&self) -> &'static str {
        "⚠ sudo and user:"
    }
    fn peu_comparables(&self) -> &'static str {
        "  hardly comparable"
    }
    fn a_grossi(&self) -> &'static str {
        "Grew:"
    }
    fn a_diminue(&self) -> &'static str {
        "Shrank:"
    }
    fn aucun_dossier_change(&self) -> &'static str {
        "No folder changed by more than 10 MB."
    }
    fn libere_avec_jdd(&self, taille: &str) -> String {
        format!("Freed with jdd: {taille}")
    }

    fn lancer_la_commande_officielle(&self, nom: &str) -> String {
        format!("Run the official command? · {nom}")
    }
    fn dossier_concerne(&self, taille: &str) -> String {
        format!("Folder size at the last scan: {taille}.")
    }
    fn on_perd(&self, texte: &str) -> String {
        format!("You lose: {texte}")
    }
    fn pause_sudo(&self) -> &'static str {
        "The interface pauses during the command. sudo will ask for your password in the \
         terminal; J Disk Doctor does not see it."
    }
    fn pause(&self) -> &'static str {
        "The interface pauses during the command, then comes back."
    }
    fn commande_terminee(&self) -> &'static str {
        "Command finished."
    }
    fn espace_libre_avant_apres(&self, avant: &str, apres: &str) -> String {
        format!(
            "Free space: {avant} before, {apres} after. Other programs may also have written in \
             the meantime."
        )
    }
    fn pour_la_reinstaller(&self) -> &'static str {
        "To reinstall it later (C copies it; kept in the Log):"
    }
    fn tailles_du_dernier_scan(&self) -> &'static str {
        "The sizes shown come from the last scan: scan again to update them."
    }
    fn commande_echouee(&self, commande: &str, code: i32) -> String {
        format!("\"{commande}\" failed (code {code})")
    }
    fn commande_interrompue(&self, commande: &str) -> String {
        format!("\"{commande}\" was interrupted")
    }
    fn commande_non_demarree(&self, commande: &str, erreur: &str) -> String {
        format!("\"{commande}\" could not start: {erreur}")
    }
    fn commande_vide(&self) -> &'static str {
        "empty command"
    }
    fn pas_de_commande_pour_element(&self) -> &'static str {
        "No official command for this item."
    }
    fn commande_personnelle(&self, commande: &str) -> String {
        format!("Command of a personal rule: run it yourself (C to copy it): {commande}")
    }
    fn programme_absent(&self, nom: &str) -> String {
        format!("\"{nom}\" is not installed on this system: the command cannot be run.")
    }
    fn sudo_absent(&self) -> &'static str {
        "\"sudo\" is not installed: run the command as root yourself."
    }
    fn copie_rien(&self) -> &'static str {
        "nothing to copy"
    }
    fn copie_controle(&self) -> &'static str {
        "control character in the command: it is not copied"
    }
    fn copie_terminal_impossible(&self, erreur: &str) -> String {
        format!("cannot write to the terminal: {erreur}")
    }
    fn copie_lancement_impossible(&self, erreur: &str) -> String {
        format!("cannot start ({erreur})")
    }
    fn copie_non_transmise(&self, erreur: &str) -> String {
        format!("text not passed on ({erreur})")
    }
    fn copie_a_echoue(&self, statut: &str) -> String {
        format!("failed ({statut})")
    }
    fn copie_ne_repond_pas(&self) -> &'static str {
        "does not answer"
    }
    fn copie_attente_impossible(&self, erreur: &str) -> String {
        format!("cannot wait for it ({erreur})")
    }
    fn copie_echec_de(&self, programme: &str, raison: &str) -> String {
        format!("{programme}: {raison}")
    }
    fn copie_echecs_separateur(&self) -> &'static str {
        "; "
    }
    fn copiee(&self, n: usize, programme: &str, apercu: &str) -> String {
        if n > 1 {
            format!("{n} commands copied ({programme}): {apercu}")
        } else {
            format!("Command copied ({programme}): {apercu}")
        }
    }
    fn envoyee_au_terminal(&self, apercu: &str, outil_absent: bool) -> String {
        let conseil = if outil_absent {
            " For a reliable copy, install wl-clipboard (Wayland) or xclip (X11)."
        } else {
            ""
        };
        format!(
            "Copy requested (OSC 52), not guaranteed: {apercu}. If pasting (Ctrl+Shift+V) \
             gives nothing, your terminal ignored it: select the command with Shift + \
             drag.{conseil}"
        )
    }
    fn copie_ignoree(&self, apercu: &str, outil_absent: bool) -> String {
        let selection = if outil_absent {
            "Install wl-clipboard (Wayland) or xclip (X11); meanwhile, select"
        } else {
            "Select"
        };
        format!(
            "Copy most likely ignored: this terminal (GNOME Terminal or another VTE \
             terminal) does not accept copy requests (OSC 52). {selection} the command \
             with Shift + drag: {apercu}"
        )
    }
    fn copie_impossible(&self, raison: &str) -> String {
        format!("Cannot copy: {raison}.")
    }
}

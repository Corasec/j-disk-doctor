//! Les textes de l'alerte « disque presque plein » et des minuteries
//! (E9-2) : `jdd check`, `jdd schedule`, `jdd scan --scheduled`.

use super::{Anglais, Francais};

/// Les textes de la surveillance de l'espace libre.
pub trait TextesSurveillance {
    // --- Alerte ------------------------------------------------------------------
    fn alerte_titre(&self, point: &str) -> String;
    fn alerte_corps(&self, libre: &str, pourcent: u64) -> String;
    /// Dans la barre de l'interface, au lancement.
    fn alerte_lancement(&self, point: &str, libre: &str, pourcent: u64) -> String;
    fn seuil_alerte(&self, pourcent: u64, taille: &str) -> String;
    fn aucune_partition_mesuree(&self) -> &'static str;
    fn espace_partition(&self, libre: &str, capacite: &str, pourcent: u64, sous: bool) -> String;
    fn alerte_envoyee(&self, point: &str) -> String;
    fn notification_impossible(&self) -> &'static str;
    fn alerte_deja_envoyee(&self) -> &'static str;
    fn alertes_non_retenues(&self, erreur: &str) -> String;

    // --- Minuteries ----------------------------------------------------------------
    fn minuterie_verifier(&self) -> &'static str;
    fn minuterie_scan(&self) -> &'static str;
    fn fichier_ecrit_par_jdd(&self) -> &'static str;
    fn systemctl_sans_reponse(&self) -> &'static str;
    fn systemctl_refus(&self, erreur: &str) -> String;
    fn binaire_introuvable(&self) -> &'static str;
    fn planifier_en_root(&self) -> &'static str;
    fn dossier_personnel_inconnu(&self) -> &'static str;
    fn binaire_de_compilation(&self, chemin: &str) -> String;
    fn chemin_inutilisable(&self, chemin: &str) -> String;
    fn fichier_non_ecrit(&self, chemin: &str) -> String;
    fn fichier_non_retire(&self, chemin: &str) -> String;
    fn sans_systemd(&self) -> &'static str;
    /// AUDIT P-15 : sans systemd ni cron installé.
    fn sans_systemd_ni_cron(&self) -> &'static str;
    /// AUDIT P-16 : en SSH, sans linger.
    fn sans_linger(&self) -> &'static str;
    fn sans_systemd_notification(&self) -> &'static str;
    fn sans_systemd_retirer(&self) -> &'static str;
    fn sans_systemd_etat(&self) -> &'static str;
    fn minuteries_activees(&self, dossier: &str, binaire: &str) -> String;
    /// AUDIT P-12 : les variables écrites dans les tâches.
    fn variables_transmises(&self, noms: &str) -> String;
    /// AUDIT P-12 : une valeur impossible à écrire dans une tâche.
    fn variable_inutilisable(&self, nom: &str) -> String;
    /// macOS (D-105) : tâches launchd.
    fn taches_launchd_activees(&self, dossier: &str, binaire: &str) -> String;
    fn launchctl_refus(&self, erreur: &str) -> String;
    fn aucune_minuterie(&self) -> &'static str;
    fn minuteries_retirees(&self) -> &'static str;
    fn minuterie_absente(&self) -> &'static str;
    fn minuterie_sans_systemd(&self) -> &'static str;
    fn minuterie_etat(
        &self,
        active: bool,
        prochaine: Option<&str>,
        derniere: Option<&str>,
    ) -> String;
    fn scan_planifie_interface_ouverte(&self) -> &'static str;
    fn scan_planifie_index_privilegie(&self) -> &'static str;
}

impl TextesSurveillance for Francais {
    fn alerte_titre(&self, point: &str) -> String {
        format!("Disque presque plein : {point}")
    }
    fn alerte_corps(&self, libre: &str, pourcent: u64) -> String {
        format!("Plus que {libre} libres ({pourcent} %). Ouvrez jdd pour faire de la place.")
    }
    fn alerte_lancement(&self, point: &str, libre: &str, pourcent: u64) -> String {
        format!("⚠ {point} presque plein : plus que {libre} libres ({pourcent} %)")
    }
    fn seuil_alerte(&self, pourcent: u64, taille: &str) -> String {
        format!(
            "Seuil d'alerte : moins de {pourcent} % et moins de {taille} libres \
             (Réglages, ou [alerte] dans preferences.toml)."
        )
    }
    fn aucune_partition_mesuree(&self) -> &'static str {
        "Aucune partition n'a pu être mesurée."
    }
    fn espace_partition(&self, libre: &str, capacite: &str, pourcent: u64, sous: bool) -> String {
        let alerte = if sous { "  ⚠ presque plein" } else { "" };
        format!("{libre} libres sur {capacite} ({pourcent} %){alerte}")
    }
    fn alerte_envoyee(&self, point: &str) -> String {
        format!("Alerte envoyée au bureau : {point}.")
    }
    fn notification_impossible(&self) -> &'static str {
        "(notification de bureau impossible : pas de session graphique joignable, ou \
         notify-send absent ; l'alerte sera rappelée à l'ouverture de jdd)"
    }
    fn alerte_deja_envoyee(&self) -> &'static str {
        "Alerte déjà envoyée : elle sera répétée si la place libre fond de moitié, ou dans \
         un jour."
    }
    fn alertes_non_retenues(&self, erreur: &str) -> String {
        format!("alertes envoyées non retenues ({erreur}) : elles pourront se répéter")
    }

    fn minuterie_verifier(&self) -> &'static str {
        "Vérification de l'espace libre (jdd check, toutes les heures)"
    }
    fn minuterie_scan(&self) -> &'static str {
        "Scan du disque (jdd scan, chaque semaine, priorité basse, sur secteur)"
    }
    fn fichier_ecrit_par_jdd(&self) -> &'static str {
        "Écrit par jdd schedule ; retiré par jdd schedule --stop."
    }
    fn systemctl_sans_reponse(&self) -> &'static str {
        "systemctl n'a pas répondu en 30 s"
    }
    fn systemctl_refus(&self, erreur: &str) -> String {
        format!("systemctl --user a refusé : {erreur}")
    }
    fn binaire_introuvable(&self) -> &'static str {
        "impossible de trouver le chemin de jdd lui-même"
    }
    fn planifier_en_root(&self) -> &'static str {
        "jdd schedule se lance sans sudo : les minuteries sont celles de votre compte"
    }
    fn dossier_personnel_inconnu(&self) -> &'static str {
        "dossier personnel inconnu (variable HOME absente)"
    }
    fn binaire_de_compilation(&self, chemin: &str) -> String {
        format!(
            "Attention : {chemin} est dans un dossier de compilation et peut disparaître. \
             Installez jdd (install.sh), puis relancez jdd schedule depuis la version \
             installée."
        )
    }
    fn chemin_inutilisable(&self, chemin: &str) -> String {
        format!(
            "le chemin de jdd ({chemin}) ne peut pas s'écrire dans une minuterie : \
             installez jdd dans un dossier au nom simple (par exemple ~/.local/bin)"
        )
    }
    fn fichier_non_ecrit(&self, chemin: &str) -> String {
        format!("impossible d'écrire {chemin}")
    }
    fn fichier_non_retire(&self, chemin: &str) -> String {
        format!("impossible de retirer {chemin}")
    }
    fn sans_systemd(&self) -> &'static str {
        "systemd ne gère pas votre session : rien n'a été installé. Pour planifier quand \
         même, ajoutez ces lignes à votre crontab (crontab -e) :"
    }
    fn sans_systemd_ni_cron(&self) -> &'static str {
        "systemd ne gère pas votre session, et aucun cron n'est installé (crontab \
         introuvable) : rien n'a été installé. Pour planifier quand même, installez un cron \
         (cronie, ou le crond de BusyBox), activez son service, puis ajoutez ces lignes à \
         votre crontab (crontab -e) :"
    }
    fn sans_linger(&self) -> &'static str {
        "Vous êtes connecté par SSH : ces minuteries ne tournent que pendant qu'une de vos \
         sessions est ouverte (une échéance manquée est rattrapée à la connexion suivante). \
         Pour qu'elles tournent aussi quand vous n'êtes pas connecté : loginctl enable-linger"
    }
    fn sans_systemd_notification(&self) -> &'static str {
        "Lancé par cron, jdd ne peut souvent pas afficher de notification de bureau : \
         l'alerte part alors dans le courriel de cron, et l'interface la rappelle à son \
         ouverture."
    }
    fn sans_systemd_retirer(&self) -> &'static str {
        "Si vous avez ajouté les lignes de jdd à votre crontab, retirez-les avec crontab -e."
    }
    fn sans_systemd_etat(&self) -> &'static str {
        "systemd ne gère pas votre session : voyez votre crontab (crontab -l)."
    }
    fn minuteries_activees(&self, dossier: &str, binaire: &str) -> String {
        format!(
            "Minuteries activées : espace libre vérifié toutes les heures, disque scanné \
             chaque semaine (priorité basse, sur secteur seulement). Une échéance manquée \
             est rattrapée au démarrage suivant.\n\
             Fichiers : {dossier} (jdd-check, jdd-scan). Binaire lancé : {binaire}.\n\
             État : jdd schedule --status. Pour tout retirer : jdd schedule --stop."
        )
    }
    fn variables_transmises(&self, noms: &str) -> String {
        format!(
            "Les tâches planifiées ne lisent pas les fichiers de votre shell : ces variables \
             leur sont transmises : {noms}. Si vous les changez, relancez jdd schedule."
        )
    }
    fn variable_inutilisable(&self, nom: &str) -> String {
        format!(
            "la valeur de {nom} ne peut pas s'écrire dans une tâche planifiée (retour à la \
             ligne ou %) : rien n'a été installé"
        )
    }
    fn taches_launchd_activees(&self, dossier: &str, binaire: &str) -> String {
        format!(
            "Tâches activées : espace libre vérifié toutes les heures, disque scanné chaque \
             semaine (priorité basse). Une échéance manquée pendant la veille est rattrapée \
             au réveil.\n\
             Fichiers : {dossier} (jdd.check, jdd.scan). Binaire lancé : {binaire}.\n\
             État : jdd schedule --status. Pour tout retirer : jdd schedule --stop."
        )
    }
    fn launchctl_refus(&self, erreur: &str) -> String {
        format!("launchctl a refusé : {erreur}")
    }
    fn aucune_minuterie(&self) -> &'static str {
        "Aucune minuterie jdd en place : rien à retirer."
    }
    fn minuteries_retirees(&self) -> &'static str {
        "Minuteries retirées : plus de vérification ni de scan planifiés."
    }
    fn minuterie_absente(&self) -> &'static str {
        "non planifiée (jdd schedule pour l'activer)"
    }
    fn minuterie_sans_systemd(&self) -> &'static str {
        "fichiers présents, mais systemd ne gère pas cette session"
    }
    fn minuterie_etat(
        &self,
        active: bool,
        prochaine: Option<&str>,
        derniere: Option<&str>,
    ) -> String {
        let etat = if active { "active" } else { "arrêtée" };
        let prochaine = prochaine.map_or(String::new(), |p| format!(", prochaine : {p}"));
        let derniere = derniere.unwrap_or("jamais");
        format!("{etat}{prochaine}, dernière : {derniere}")
    }
    fn scan_planifie_interface_ouverte(&self) -> &'static str {
        "Scan planifié sauté : l'interface de jdd est ouverte."
    }
    fn scan_planifie_index_privilegie(&self) -> &'static str {
        "Scan planifié sauté : l'index vient d'un scan privilégié (sudo), qu'un scan \
         ordinaire remplacerait. Relancez-le avec sudo, ou lancez r dans l'interface."
    }
}

impl TextesSurveillance for Anglais {
    fn alerte_titre(&self, point: &str) -> String {
        format!("Disk almost full: {point}")
    }
    fn alerte_corps(&self, libre: &str, pourcent: u64) -> String {
        format!("Only {libre} free ({pourcent}%). Open jdd to free up space.")
    }
    fn alerte_lancement(&self, point: &str, libre: &str, pourcent: u64) -> String {
        format!("⚠ {point} almost full: only {libre} free ({pourcent}%)")
    }
    fn seuil_alerte(&self, pourcent: u64, taille: &str) -> String {
        format!(
            "Alert threshold: less than {pourcent}% and less than {taille} free \
             (Settings, or [alerte] in preferences.toml)."
        )
    }
    fn aucune_partition_mesuree(&self) -> &'static str {
        "No partition could be measured."
    }
    fn espace_partition(&self, libre: &str, capacite: &str, pourcent: u64, sous: bool) -> String {
        let alerte = if sous { "  ⚠ almost full" } else { "" };
        format!("{libre} free of {capacite} ({pourcent}%){alerte}")
    }
    fn alerte_envoyee(&self, point: &str) -> String {
        format!("Alert sent to the desktop: {point}.")
    }
    fn notification_impossible(&self) -> &'static str {
        "(desktop notification impossible: no graphical session reachable, or notify-send \
         missing; the alert will be shown again when jdd opens)"
    }
    fn alerte_deja_envoyee(&self) -> &'static str {
        "Alert already sent: it will be repeated if the free space halves, or in a day."
    }
    fn alertes_non_retenues(&self, erreur: &str) -> String {
        format!("alerts sent not remembered ({erreur}): they may be repeated")
    }

    fn minuterie_verifier(&self) -> &'static str {
        "Free space check (jdd check, every hour)"
    }
    fn minuterie_scan(&self) -> &'static str {
        "Disk scan (jdd scan, every week, low priority, on AC power)"
    }
    fn fichier_ecrit_par_jdd(&self) -> &'static str {
        "Written by jdd schedule; removed by jdd schedule --stop."
    }
    fn systemctl_sans_reponse(&self) -> &'static str {
        "systemctl did not answer within 30 s"
    }
    fn systemctl_refus(&self, erreur: &str) -> String {
        format!("systemctl --user refused: {erreur}")
    }
    fn binaire_introuvable(&self) -> &'static str {
        "cannot find the path of jdd itself"
    }
    fn planifier_en_root(&self) -> &'static str {
        "run jdd schedule without sudo: the timers belong to your account"
    }
    fn dossier_personnel_inconnu(&self) -> &'static str {
        "home folder unknown (HOME variable missing)"
    }
    fn binaire_de_compilation(&self, chemin: &str) -> String {
        format!(
            "Warning: {chemin} is in a build folder and may disappear. Install jdd \
             (install.sh), then run jdd schedule again from the installed version."
        )
    }
    fn chemin_inutilisable(&self, chemin: &str) -> String {
        format!(
            "the path of jdd ({chemin}) cannot be written in a timer: install jdd in a \
             folder with a simple name (for example ~/.local/bin)"
        )
    }
    fn fichier_non_ecrit(&self, chemin: &str) -> String {
        format!("cannot write {chemin}")
    }
    fn fichier_non_retire(&self, chemin: &str) -> String {
        format!("cannot remove {chemin}")
    }
    fn sans_systemd(&self) -> &'static str {
        "systemd does not manage your session: nothing was installed. To schedule anyway, \
         add these lines to your crontab (crontab -e):"
    }
    fn sans_systemd_ni_cron(&self) -> &'static str {
        "systemd does not manage your session, and no cron is installed (crontab not \
         found): nothing was installed. To schedule anyway, install a cron (cronie, or \
         BusyBox's crond), enable its service, then add these lines to your crontab \
         (crontab -e):"
    }
    fn sans_linger(&self) -> &'static str {
        "You are connected over SSH: these timers only run while one of your sessions is \
         open (a missed run is caught up at the next login). To have them run when you \
         are not logged in too: loginctl enable-linger"
    }
    fn sans_systemd_notification(&self) -> &'static str {
        "Run by cron, jdd often cannot show a desktop notification: the alert then goes to \
         cron's email, and the interface shows it again when it opens."
    }
    fn sans_systemd_retirer(&self) -> &'static str {
        "If you added the jdd lines to your crontab, remove them with crontab -e."
    }
    fn sans_systemd_etat(&self) -> &'static str {
        "systemd does not manage your session: see your crontab (crontab -l)."
    }
    fn minuteries_activees(&self, dossier: &str, binaire: &str) -> String {
        format!(
            "Timers enabled: free space checked every hour, disk scanned every week (low \
             priority, on AC power only). A missed run is caught up at the next boot.\n\
             Files: {dossier} (jdd-check, jdd-scan). Program run: {binaire}.\n\
             Status: jdd schedule --status. To remove everything: jdd schedule --stop."
        )
    }
    fn variables_transmises(&self, noms: &str) -> String {
        format!(
            "Scheduled tasks do not read your shell's files: these variables are passed to \
             them: {noms}. If you change them, run jdd schedule again."
        )
    }
    fn variable_inutilisable(&self, nom: &str) -> String {
        format!(
            "the value of {nom} cannot be written in a scheduled task (line break or %): \
             nothing was installed"
        )
    }
    fn taches_launchd_activees(&self, dossier: &str, binaire: &str) -> String {
        format!(
            "Tasks enabled: free space checked every hour, disk scanned every week (low \
             priority). A run missed during sleep is caught up on wake.\n\
             Files: {dossier} (jdd.check, jdd.scan). Program run: {binaire}.\n\
             Status: jdd schedule --status. To remove everything: jdd schedule --stop."
        )
    }
    fn launchctl_refus(&self, erreur: &str) -> String {
        format!("launchctl refused: {erreur}")
    }
    fn aucune_minuterie(&self) -> &'static str {
        "No jdd timer in place: nothing to remove."
    }
    fn minuteries_retirees(&self) -> &'static str {
        "Timers removed: no more scheduled checks or scans."
    }
    fn minuterie_absente(&self) -> &'static str {
        "not scheduled (jdd schedule to enable it)"
    }
    fn minuterie_sans_systemd(&self) -> &'static str {
        "files present, but systemd does not manage this session"
    }
    fn minuterie_etat(
        &self,
        active: bool,
        prochaine: Option<&str>,
        derniere: Option<&str>,
    ) -> String {
        let etat = if active { "active" } else { "stopped" };
        let prochaine = prochaine.map_or(String::new(), |p| format!(", next: {p}"));
        let derniere = derniere.unwrap_or("never");
        format!("{etat}{prochaine}, last: {derniere}")
    }
    fn scan_planifie_interface_ouverte(&self) -> &'static str {
        "Scheduled scan skipped: the jdd interface is open."
    }
    fn scan_planifie_index_privilegie(&self) -> &'static str {
        "Scheduled scan skipped: the index comes from a privileged scan (sudo), which an \
         ordinary scan would replace. Run it again with sudo, or press r in the interface."
    }
}

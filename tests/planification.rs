//! `jdd schedule`, `jdd check` et `jdd scan --scheduled` (E9-2), de bout
//! en bout : le vrai binaire, avec un faux `systemctl` et un faux
//! `notify-send` qui notent leurs arguments. Aucune vraie minuterie n'est
//! installée, aucune vraie notification n'apparaît : tout se passe dans des
//! dossiers jetables.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use j_disk_doctor::cli::{self, Commande};
use tempfile::TempDir;

/// Un compte jetable : dossier personnel, configuration, données, et un
/// dossier de faux programmes en tête du `PATH`.
struct Compte {
    racine: TempDir,
}

impl Compte {
    fn nouveau() -> Self {
        let compte = Self {
            racine: tempfile::tempdir().unwrap(),
        };
        for dossier in ["home", "config", "donnees", "bin", "a-scanner"] {
            fs::create_dir_all(compte.chemin(dossier)).unwrap();
        }
        fs::write(compte.chemin("a-scanner/notes.txt"), "quelques octets").unwrap();
        compte
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.path().join(relatif)
    }

    fn unites(&self) -> PathBuf {
        self.chemin("config/systemd/user")
    }

    /// Ce que les faux programmes ont reçu, une ligne par appel.
    fn appels(&self, programme: &str) -> String {
        fs::read_to_string(self.chemin(&format!("{programme}.appels"))).unwrap_or_default()
    }

    /// Un faux programme : note ses arguments, écrit `sortie`, rend `code`.
    fn faux(&self, programme: &str, sortie: &str, code: i32) {
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nprintf '%s' '{sortie}'\nexit {code}\n",
            self.chemin(&format!("{programme}.appels")).display()
        );
        let fichier = self.chemin(&format!("bin/{programme}"));
        fs::write(&fichier, script).unwrap();
        fs::set_permissions(&fichier, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Un `systemctl --user` qui fonctionne, dont l'environnement a le même
    /// `XDG_CONFIG_HOME` que le shell (session de bureau qui l'importe).
    fn avec_systemd(&self) {
        self.faux(
            "systemctl",
            &format!(
                "ActiveState=active\nNextElapseUSecRealtime=Mon 2026-12-14 00:00:00 CET\n\
                 LastTriggerUSec=n/a\nXDG_CONFIG_HOME={}\n",
                self.chemin("config").display()
            ),
            0,
        );
    }

    /// Un seuil que tout disque franchit : l'alerte part à coup sûr.
    fn seuil_toujours_franchi(&self) {
        fs::create_dir_all(self.chemin("config/j-disk-doctor")).unwrap();
        fs::write(
            self.chemin("config/j-disk-doctor/preferences.toml"),
            "[alerte]\npourcent_libre = 100\ngo_libres = 100000\n",
        )
        .unwrap();
    }

    fn jdd(&self, arguments: &[&str]) -> Output {
        self.jdd_en(arguments, "fr_FR.UTF-8")
    }

    fn jdd_en(&self, arguments: &[&str], langue: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_jdd"))
            .args(arguments)
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.chemin("bin").display()),
            )
            .env("HOME", self.chemin("home"))
            .env("XDG_CONFIG_HOME", self.chemin("config"))
            .env("XDG_DATA_HOME", self.chemin("donnees"))
            .env("JDD_RACINE_SCAN", self.chemin("a-scanner"))
            .env("LC_MESSAGES", langue)
            .output()
            .unwrap()
    }
}

fn sortie(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn erreurs(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

// --- jdd schedule --------------------------------------------------------------

#[test]
fn planifier_ecrit_les_minuteries_et_les_active() {
    // Préparer
    let compte = Compte::nouveau();
    compte.avec_systemd();

    // Agir
    let resultat = compte.jdd(&["schedule"]);

    // Vérifier
    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    assert!(
        sortie(&resultat).contains("Minuteries activées"),
        "{}",
        sortie(&resultat)
    );
    for fichier in [
        "jdd-check.service",
        "jdd-check.timer",
        "jdd-scan.service",
        "jdd-scan.timer",
    ] {
        assert!(
            compte.unites().join(fichier).is_file(),
            "{fichier} manquant"
        );
    }
    let service = fs::read_to_string(compte.unites().join("jdd-scan.service")).unwrap();
    assert!(service.contains("scan --scheduled"), "{service}");
    let appels = compte.appels("systemctl");
    assert!(appels.contains("--user daemon-reload"), "{appels}");
    assert!(
        appels.contains("--user enable --now jdd-check.timer jdd-scan.timer"),
        "{appels}"
    );
}

#[test]
fn sans_systemd_planifier_n_ecrit_rien_et_donne_les_lignes_crontab() {
    // Préparer : `systemctl --user` échoue (pas de session systemd).
    let compte = Compte::nouveau();
    compte.faux("systemctl", "", 1);
    compte.faux("crontab", "", 0);

    // Agir
    let resultat = compte.jdd(&["schedule"]);

    // Vérifier
    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    let texte = sortie(&resultat);
    assert!(
        texte.contains("systemd ne gère pas votre session"),
        "{texte}"
    );
    // Les dossiers déplacés du shell sont transmis (AUDIT P-12).
    let config = compte.chemin("config");
    assert!(
        texte.contains(&format!(
            "17 * * * * XDG_CONFIG_HOME='{}' ",
            config.display()
        )),
        "{texte}"
    );
    assert!(texte.contains("' check"), "{texte}");
    assert!(texte.contains("nice -n 19 ionice -c 3 '"), "{texte}");
    assert!(
        !compte.unites().exists(),
        "aucun fichier ne doit être écrit"
    );
}

#[test]
fn sans_systemd_ni_cron_le_message_dit_d_installer_un_cron() {
    // Préparer : ni session systemd, ni `crontab` (Void, Gentoo de base) ;
    // PATH réduit aux faux programmes (AUDIT P-15).
    let compte = Compte::nouveau();
    compte.faux("systemctl", "", 1);

    // Agir
    let resultat = Command::new(env!("CARGO_BIN_EXE_jdd"))
        .arg("schedule")
        .env_clear()
        .env("PATH", compte.chemin("bin"))
        .env("HOME", compte.chemin("home"))
        .env("LC_MESSAGES", "fr_FR.UTF-8")
        .output()
        .unwrap();

    // Vérifier : le message le dit, les lignes restent données.
    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    let texte = sortie(&resultat);
    assert!(texte.contains("aucun cron n'est installé"), "{texte}");
    assert!(texte.contains("cronie"), "{texte}");
    assert!(texte.contains("' check >/dev/null"), "{texte}");
}

#[test]
fn les_unites_vont_ou_systemd_les_cherche_avec_les_dossiers_du_shell() {
    // Préparer : le gestionnaire systemd n'a pas XDG_CONFIG_HOME (le shell
    // l'a posé dans ~/.bashrc) : il cherche dans ~/.config (AUDIT P-12).
    let compte = Compte::nouveau();
    compte.faux("systemctl", "HOME=/ailleurs\nLANG=fr_FR.UTF-8\n", 0);

    // Agir
    let resultat = compte.jdd(&["schedule"]);

    // Vérifier : unités dans ~/.config/systemd/user, dossiers transmis.
    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    let unites = compte.chemin("home/.config/systemd/user");
    let service = fs::read_to_string(unites.join("jdd-scan.service")).unwrap();
    let donnees = compte.chemin("donnees");
    assert!(
        service.contains(&format!(
            "Environment=\"XDG_DATA_HOME={}\"\n",
            donnees.display()
        )),
        "{service}"
    );
    assert!(
        !compte.unites().exists(),
        "rien dans le XDG_CONFIG_HOME du shell"
    );
    assert!(sortie(&resultat).contains("XDG_CONFIG_HOME, XDG_DATA_HOME"));

    // --stop retire aussi les unités qu'une ancienne version aurait
    // écrites selon le shell.
    fs::create_dir_all(compte.unites()).unwrap();
    fs::write(compte.unites().join("jdd-check.timer"), "ancienne").unwrap();
    assert!(compte.jdd(&["schedule", "--stop"]).status.success());
    assert!(!compte.unites().join("jdd-check.timer").exists());
    assert!(!unites.join("jdd-scan.service").exists());
}

#[test]
fn planifier_arreter_desactive_et_retire_les_fichiers() {
    // Préparer
    let compte = Compte::nouveau();
    compte.avec_systemd();
    assert!(compte.jdd(&["schedule"]).status.success());

    // Agir
    let resultat = compte.jdd(&["schedule", "--stop"]);

    // Vérifier
    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    assert!(sortie(&resultat).contains("Minuteries retirées"));
    assert!(
        compte
            .appels("systemctl")
            .contains("--user disable --now jdd-check.timer jdd-scan.timer")
    );
    let restants: Vec<_> = fs::read_dir(compte.unites()).unwrap().collect();
    assert!(restants.is_empty(), "{restants:?}");
}

#[test]
fn planifier_arreter_sans_minuterie_le_dit() {
    let compte = Compte::nouveau();
    compte.avec_systemd();

    let resultat = compte.jdd(&["schedule", "--stop"]);

    assert!(resultat.status.success());
    assert!(sortie(&resultat).contains("Aucune minuterie jdd en place"));
}

#[test]
fn planifier_etat_montre_chaque_minuterie_et_le_seuil() {
    // Préparer
    let compte = Compte::nouveau();
    compte.avec_systemd();
    assert!(compte.jdd(&["schedule"]).status.success());

    // Agir
    let resultat = compte.jdd(&["schedule", "--status"]);

    // Vérifier
    let texte = sortie(&resultat);
    assert!(
        texte.contains("active, prochaine : Mon 2026-12-14 00:00:00 CET, dernière : jamais"),
        "{texte}"
    );
    assert!(texte.contains("Vérification de l'espace libre"), "{texte}");
    assert!(texte.contains("Scan du disque"), "{texte}");
    assert!(
        texte.contains("Seuil d'alerte : moins de 10 % et moins de 5,0 Go libres"),
        "{texte}"
    );
}

#[test]
fn planifier_etat_sans_minuterie_dit_comment_l_activer() {
    let compte = Compte::nouveau();
    compte.avec_systemd();

    let texte = sortie(&compte.jdd(&["schedule", "--status"]));

    assert!(
        texte.contains("non planifiée (jdd schedule pour l'activer)"),
        "{texte}"
    );
}

// --- jdd check ---------------------------------------------------------------

#[test]
fn verifier_sous_le_seuil_envoie_une_notification_une_seule_fois() {
    // Préparer
    let compte = Compte::nouveau();
    compte.seuil_toujours_franchi();
    compte.faux("notify-send", "", 0);
    let point = compte.chemin("a-scanner").display().to_string();

    // Agir : deux vérifications de suite.
    let premiere = compte.jdd(&["check"]);
    let seconde = compte.jdd(&["check"]);

    // Vérifier : une seule notification, la seconde fois « déjà envoyée ».
    assert!(premiere.status.success(), "{}", erreurs(&premiere));
    assert!(
        sortie(&premiere).contains("⚠ presque plein"),
        "{}",
        sortie(&premiere)
    );
    assert!(sortie(&premiere).contains(&format!("Alerte envoyée au bureau : {point}.")));
    let appels = compte.appels("notify-send");
    assert_eq!(appels.lines().count(), 1, "{appels}");
    assert!(
        appels.contains(&format!("Disque presque plein : {point}")),
        "{appels}"
    );
    assert!(appels.contains("--urgency=critical"), "{appels}");
    assert!(
        sortie(&seconde).contains("Alerte déjà envoyée"),
        "{}",
        sortie(&seconde)
    );
    assert!(compte.chemin("donnees/j-disk-doctor/alertes.tsv").is_file());
}

#[test]
fn verifier_au_dessus_du_seuil_ne_notifie_rien() {
    // Préparer : seuil par défaut, le dossier jetable a de la place.
    let compte = Compte::nouveau();
    compte.faux("notify-send", "", 0);

    // Agir
    let resultat = compte.jdd(&["check"]);

    // Vérifier
    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    let texte = sortie(&resultat);
    assert!(texte.contains("Seuil d'alerte : moins de 10 %"), "{texte}");
    assert!(texte.contains("libres sur"), "{texte}");
    assert!(!texte.contains("presque plein"), "{texte}");
    assert_eq!(compte.appels("notify-send"), "");
}

#[test]
fn verifier_sans_bureau_ecrit_l_alerte_sur_la_sortie_d_erreur() {
    // Préparer : `notify-send` échoue (pas de session graphique).
    let compte = Compte::nouveau();
    compte.seuil_toujours_franchi();
    compte.faux("notify-send", "", 1);

    // Agir
    let resultat = compte.jdd(&["check"]);

    // Vérifier : pas une erreur, mais l'alerte se lit dans le journal.
    assert!(resultat.status.success());
    let texte = erreurs(&resultat);
    assert!(texte.contains("Disque presque plein"), "{texte}");
    assert!(
        texte.contains("notification de bureau impossible"),
        "{texte}"
    );
}

// --- jdd scan --scheduled --------------------------------------------------------

#[test]
fn le_scan_planifie_enregistre_l_index_comme_un_scan_ordinaire() {
    let compte = Compte::nouveau();

    let resultat = compte.jdd(&["scan", "--scheduled"]);

    assert!(resultat.status.success(), "{}", erreurs(&resultat));
    assert!(
        compte
            .chemin("donnees/j-disk-doctor/index.sqlite")
            .is_file()
    );
}

#[test]
fn le_scan_planifie_est_saute_quand_l_interface_est_ouverte() {
    // Préparer : le verrou que prend l'interface.
    let compte = Compte::nouveau();
    let donnees = compte.chemin("donnees/j-disk-doctor");
    let _interface = j_disk_doctor::planification::verrou_interface(&donnees).unwrap();

    // Agir
    let resultat = compte.jdd(&["scan", "--scheduled"]);

    // Vérifier
    assert!(resultat.status.success());
    assert!(
        sortie(&resultat).contains("Scan planifié sauté : l'interface de jdd est ouverte"),
        "{}",
        sortie(&resultat)
    );
    assert!(!donnees.join("index.sqlite").exists());
}

#[test]
fn le_scan_planifie_ne_remplace_pas_un_scan_privilegie() {
    // Préparer : un index, marqué comme venant d'un scan privilégié.
    let compte = Compte::nouveau();
    assert!(compte.jdd(&["scan"]).status.success());
    let index = compte.chemin("donnees/j-disk-doctor/index.sqlite");
    marquer_privilegie(&index);
    let avant = fs::metadata(&index).unwrap().modified().unwrap();

    // Agir
    let resultat = compte.jdd(&["scan", "--scheduled"]);

    // Vérifier
    assert!(resultat.status.success());
    assert!(
        sortie(&resultat).contains("l'index vient d'un scan privilégié"),
        "{}",
        sortie(&resultat)
    );
    assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(), avant);
}

fn marquer_privilegie(index: &Path) {
    let base = rusqlite::Connection::open(index).unwrap();
    base.execute("UPDATE meta SET valeur = '1' WHERE cle = 'privilegie'", [])
        .unwrap();
}

// --- Ligne de commande ----------------------------------------------------------

#[test]
fn les_anciens_noms_francais_restent_acceptes() {
    let check = cli::analyser(["jdd", "verifier"]).unwrap();
    assert_eq!(check.commande, Some(Commande::Verifier));
    let stop = cli::analyser(["jdd", "planifier", "--arreter"]).unwrap();
    assert_eq!(
        stop.commande,
        Some(Commande::Planifier {
            arreter: true,
            etat: false
        })
    );
    let status = cli::analyser(["jdd", "planifier", "--etat"]).unwrap();
    assert_eq!(
        status.commande,
        Some(Commande::Planifier {
            arreter: false,
            etat: true
        })
    );
    let scan = cli::analyser(["jdd", "scan", "--planifie"]).unwrap();
    assert!(matches!(
        scan.commande,
        Some(Commande::Scan { planifie: true, .. })
    ));
}

#[test]
fn l_aide_ne_montre_que_les_noms_anglais() {
    let mut commande = cli::commande();
    let aide = commande.render_long_help().to_string();
    assert!(
        aide.contains("check") && aide.contains("schedule"),
        "{aide}"
    );
    assert!(
        !aide.contains("verifier") && !aide.contains("planifier"),
        "{aide}"
    );
    let mut schedule = cli::commande();
    let schedule = schedule.find_subcommand_mut("schedule").unwrap();
    let aide = schedule.render_long_help().to_string();
    assert!(
        aide.contains("--stop") && aide.contains("--status"),
        "{aide}"
    );
    assert!(
        !aide.contains("--arreter") && !aide.contains("--etat"),
        "{aide}"
    );
}

#[test]
fn le_scan_planifie_refuse_un_chemin_ou_le_mode_privilegie() {
    assert!(cli::analyser(["jdd", "scan", "--scheduled", "/tmp"]).is_err());
    assert!(cli::analyser(["jdd", "scan", "--scheduled", "--privileged"]).is_err());
    assert!(cli::analyser(["jdd", "schedule", "--stop", "--status"]).is_err());
}

#[test]
fn en_anglais_la_verification_et_la_notification_sont_en_anglais() {
    let compte = Compte::nouveau();
    compte.seuil_toujours_franchi();
    compte.faux("notify-send", "", 0);

    let resultat = compte.jdd_en(&["check"], "en_US.UTF-8");

    let texte = sortie(&resultat);
    assert!(
        texte.contains("Alert threshold: less than 100% and less than"),
        "{texte}"
    );
    assert!(texte.contains("free of"), "{texte}");
    assert!(texte.contains("⚠ almost full"), "{texte}");
    assert!(compte.appels("notify-send").contains("Disk almost full: "));
}

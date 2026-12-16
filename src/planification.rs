//! Les vérifications et scans planifiés (E9-2, D-100) : `jdd schedule`.
//!
//! Aucun service de `jdd` ne tourne en permanence. On confie l'horloge au
//! système, par deux **minuteries systemd de l'utilisateur** (pas de
//! `sudo`), écrites dans `~/.config/systemd/user/` :
//!
//! - `jdd-check.timer` : `jdd check` toutes les heures (l'espace
//!   libre seulement, quasi instantané ; voir `crate::surveillance`) ;
//! - `jdd-scan.timer` : `jdd scan --scheduled` chaque semaine, en priorité
//!   minimale (processeur et disque), sur secteur seulement.
//!
//! `Persistent=true` : une échéance manquée (PC éteint) est rattrapée au
//! démarrage suivant. Sans systemd (Alpine, Void, Gentoo avec OpenRC…),
//! `jdd schedule` affiche les lignes `crontab` à ajouter soi-même : `jdd`
//! ne modifie jamais la crontab.
//!
//! Rien n'est activé tant que l'utilisateur ne le demande pas.

use std::fs::File;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, bail};

use crate::textes::t;

/// Les deux minuteries, et ce qu'elles lancent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Minuterie {
    Verifier,
    Scan,
}

impl Minuterie {
    pub const TOUTES: [Minuterie; 2] = [Minuterie::Verifier, Minuterie::Scan];

    /// Le nom des fichiers, sans extension.
    pub fn nom(self) -> &'static str {
        match self {
            Minuterie::Verifier => "jdd-check",
            Minuterie::Scan => "jdd-scan",
        }
    }

    fn arguments(self) -> &'static str {
        match self {
            Minuterie::Verifier => "check",
            Minuterie::Scan => "scan --scheduled",
        }
    }

    /// Ce qu'elle fait, dans une phrase.
    pub fn description(self) -> &'static str {
        match self {
            Minuterie::Verifier => t().minuterie_verifier(),
            Minuterie::Scan => t().minuterie_scan(),
        }
    }

    /// Le fichier `.service` : ce qui est lancé, et comment.
    pub fn service(self, binaire: &str) -> String {
        let (conditions, priorite) = match self {
            Minuterie::Verifier => ("", "Nice=10\n"),
            // Sur batterie, le scan attend : pas la peine de vider la
            // batterie pour un index. Le processeur et le disque ne servent
            // qu'à ce que rien d'autre ne demande.
            Minuterie::Scan => (
                "ConditionACPower=true\n",
                "Nice=19\nIOSchedulingClass=idle\n",
            ),
        };
        format!(
            "# {entete}\n\
             [Unit]\n\
             Description={description}\n\
             {conditions}\n\
             [Service]\n\
             Type=oneshot\n\
             ExecStart={binaire} {arguments}\n\
             {priorite}",
            entete = t().fichier_ecrit_par_jdd(),
            description = self.description(),
            arguments = self.arguments(),
        )
    }

    /// Le fichier `.timer` : quand.
    pub fn minuterie(self) -> String {
        let (quand, decalage) = match self {
            Minuterie::Verifier => ("hourly", "5min"),
            Minuterie::Scan => ("weekly", "1h"),
        };
        format!(
            "# {entete}\n\
             [Unit]\n\
             Description={description}\n\
             \n\
             [Timer]\n\
             OnCalendar={quand}\n\
             Persistent=true\n\
             RandomizedDelaySec={decalage}\n\
             \n\
             [Install]\n\
             WantedBy=timers.target\n",
            entete = t().fichier_ecrit_par_jdd(),
            description = self.description(),
        )
    }

    /// La ligne `crontab` équivalente, pour les systèmes sans systemd.
    pub fn ligne_crontab(self, binaire_shell: &str) -> String {
        match self {
            Minuterie::Verifier => format!("17 * * * * {binaire_shell} check"),
            Minuterie::Scan => {
                format!("30 3 * * 0 nice -n 19 ionice -c 3 {binaire_shell} scan --scheduled")
            }
        }
    }
}

/// Le chemin du binaire tel qu'écrit après `ExecStart=` : entre guillemets,
/// `%` doublé (systemd y voit sinon un spécificateur), `\` et `"` échappés.
/// `None` : chemin qui n'est pas de l'UTF-8, ou qui contient un retour à la
/// ligne (impossible à écrire dans un fichier d'unité).
pub fn binaire_pour_systemd(chemin: &Path) -> Option<String> {
    let texte = chemin.to_str()?;
    if texte.contains('\n') {
        return None;
    }
    let echappe = texte
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    Some(format!("\"{echappe}\""))
}

/// Le chemin du binaire pour un shell (`crontab`), entre apostrophes.
pub fn binaire_pour_shell(chemin: &Path) -> Option<String> {
    let texte = chemin.to_str()?;
    if texte.contains('\n') || texte.contains('%') {
        // `%` est un retour à la ligne pour cron.
        return None;
    }
    Some(format!("'{}'", texte.replace('\'', "'\\''")))
}

/// Le dossier des unités de l'utilisateur : `$XDG_CONFIG_HOME/systemd/user`.
pub fn dossier_unites(config: &Path) -> PathBuf {
    config.join("systemd").join("user")
}

/// `systemctl --user …`, 30 secondes au plus.
fn systemctl(arguments: &[&str]) -> Result<crate::externe::Sortie, String> {
    let mut commande = Command::new("systemctl");
    commande.arg("--user").args(arguments);
    match crate::externe::interroger(&mut commande, Duration::from_secs(30)) {
        Ok(sortie) if sortie.statut.success() => Ok(sortie),
        Ok(sortie) => Err(String::from_utf8_lossy(&sortie.erreurs).trim().to_string()),
        Err(crate::externe::Echec::Lancement(e)) => Err(crate::erreur::io(&e)),
        Err(crate::externe::Echec::Delai) => Err(t().systemctl_sans_reponse().into()),
    }
}

/// systemd gère-t-il la session de l'utilisateur ? (`systemctl --user`
/// répond.) Faux sans systemd, dans un conteneur, ou sous `su` sans session.
pub fn systemd_utilisateur() -> bool {
    systemctl(&["show-environment"]).is_ok()
}

/// Le binaire en cours, tel que les minuteries le lanceront.
fn binaire_actuel() -> anyhow::Result<PathBuf> {
    let binaire = std::env::current_exe().context(t().binaire_introuvable())?;
    Ok(std::fs::canonicalize(&binaire).unwrap_or(binaire))
}

/// Ce que demande `jdd schedule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demande {
    Activer,
    Arreter,
    Etat,
}

/// `jdd schedule` : active, retire ou décrit les minuteries.
pub fn lancer(demande: Demande) -> anyhow::Result<()> {
    if rustix::process::geteuid().is_root() {
        bail!("{}", t().planifier_en_root());
    }
    // Couture (voir `plateforme`) : launchd sur macOS, à écrire.
    crate::plateforme::disponible(crate::plateforme::Fonction::ScansPlanifies)
        .map_err(anyhow::Error::msg)?;
    let env = crate::regles::Environnement::actuel().context(t().dossier_personnel_inconnu())?;
    let dossier = dossier_unites(&env.config);
    match demande {
        Demande::Activer => activer(&dossier),
        Demande::Arreter => arreter(&dossier),
        Demande::Etat => etat(&dossier),
    }
}

fn activer(dossier: &Path) -> anyhow::Result<()> {
    let binaire = binaire_actuel()?;
    let chemin = binaire.display().to_string();
    // Un binaire de compilation (`target/release/jdd`) peut disparaître à
    // la prochaine compilation : on le dit, sans refuser.
    if binaire.components().any(|c| c.as_os_str() == "target") {
        eprintln!("{}", t().binaire_de_compilation(&chemin));
    }
    if !systemd_utilisateur() {
        let ligne = |m: Minuterie| {
            binaire_pour_shell(&binaire)
                .map(|b| m.ligne_crontab(&b))
                .ok_or_else(|| anyhow::anyhow!("{}", t().chemin_inutilisable(&chemin)))
        };
        println!("{}", t().sans_systemd());
        for m in Minuterie::TOUTES {
            println!("  {}", ligne(m)?);
        }
        println!("{}", t().sans_systemd_notification());
        return Ok(());
    }
    let Some(exec) = binaire_pour_systemd(&binaire) else {
        bail!("{}", t().chemin_inutilisable(&chemin));
    };
    std::fs::create_dir_all(dossier).with_context(|| t().creation_impossible(dossier))?;
    for m in Minuterie::TOUTES {
        for (extension, contenu) in [("service", m.service(&exec)), ("timer", m.minuterie())] {
            let fichier = dossier.join(format!("{}.{extension}", m.nom()));
            std::fs::write(&fichier, contenu)
                .with_context(|| t().fichier_non_ecrit(&fichier.display().to_string()))?;
        }
    }
    systemctl(&["daemon-reload"]).map_err(|e| anyhow::anyhow!("{}", t().systemctl_refus(&e)))?;
    let timers: Vec<String> = Minuterie::TOUTES
        .iter()
        .map(|m| format!("{}.timer", m.nom()))
        .collect();
    let mut arguments = vec!["enable", "--now"];
    arguments.extend(timers.iter().map(String::as_str));
    systemctl(&arguments).map_err(|e| anyhow::anyhow!("{}", t().systemctl_refus(&e)))?;
    println!(
        "{}",
        t().minuteries_activees(&dossier.display().to_string(), &chemin)
    );
    Ok(())
}

fn arreter(dossier: &Path) -> anyhow::Result<()> {
    let presentes: Vec<Minuterie> = Minuterie::TOUTES
        .into_iter()
        .filter(|m| dossier.join(format!("{}.timer", m.nom())).exists())
        .collect();
    if presentes.is_empty() {
        println!("{}", t().aucune_minuterie());
        if !systemd_utilisateur() {
            println!("{}", t().sans_systemd_retirer());
        }
        return Ok(());
    }
    if systemd_utilisateur() {
        let timers: Vec<String> = presentes
            .iter()
            .map(|m| format!("{}.timer", m.nom()))
            .collect();
        let mut arguments = vec!["disable", "--now"];
        arguments.extend(timers.iter().map(String::as_str));
        // Une minuterie déjà arrêtée n'empêche pas de retirer les fichiers.
        if let Err(e) = systemctl(&arguments) {
            eprintln!("{}", t().systemctl_refus(&e));
        }
    }
    for m in Minuterie::TOUTES {
        for extension in ["service", "timer"] {
            let fichier = dossier.join(format!("{}.{extension}", m.nom()));
            match std::fs::remove_file(&fichier) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(e)
                        .with_context(|| t().fichier_non_retire(&fichier.display().to_string()));
                }
            }
        }
    }
    if systemd_utilisateur() {
        let _ = systemctl(&["daemon-reload"]);
    }
    println!("{}", t().minuteries_retirees());
    Ok(())
}

/// Une valeur de `systemctl show` : `n/a` ou vide → `None`.
fn propriete<'a>(sortie: &'a str, nom: &str) -> Option<&'a str> {
    sortie
        .lines()
        .find_map(|l| l.strip_prefix(nom)?.strip_prefix('='))
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "n/a")
}

fn etat(dossier: &Path) -> anyhow::Result<()> {
    let systemd = systemd_utilisateur();
    for m in Minuterie::TOUTES {
        let present = dossier.join(format!("{}.timer", m.nom())).exists();
        let ligne = if !present {
            t().minuterie_absente().to_string()
        } else if !systemd {
            t().minuterie_sans_systemd().to_string()
        } else {
            let timer = format!("{}.timer", m.nom());
            let sortie = systemctl(&[
                "show",
                &timer,
                "--property=ActiveState,NextElapseUSecRealtime,LastTriggerUSec",
            ])
            .map(|s| String::from_utf8_lossy(&s.sortie).into_owned())
            .unwrap_or_default();
            t().minuterie_etat(
                propriete(&sortie, "ActiveState") == Some("active"),
                propriete(&sortie, "NextElapseUSecRealtime"),
                propriete(&sortie, "LastTriggerUSec"),
            )
        };
        println!("{} : {ligne}", m.description());
    }
    let seuil = crate::surveillance::seuil_des_preferences();
    println!(
        "{}",
        t().seuil_alerte(
            seuil.pourcent,
            &crate::format::taille(seuil.go.saturating_mul(1024 * 1024 * 1024))
        )
    );
    if !systemd {
        println!("{}", t().sans_systemd_etat());
    }
    Ok(())
}

// --- L'interface ouverte -----------------------------------------------------

/// Le fichier que l'interface garde verrouillé tant qu'elle est ouverte.
pub const FICHIER_VERROU: &str = "interface.verrou";

/// Pris par l'interface : un verrou **partagé** (plusieurs interfaces
/// peuvent être ouvertes), relâché par le système à sa fermeture, même
/// après un plantage. `None` si le fichier ne peut pas être ouvert : rien
/// de grave, un scan planifié pourrait seulement tourner pendant ce temps.
pub fn verrou_interface(dossier_donnees: &Path) -> Option<File> {
    crate::index::emplacement::creer_dossier(dossier_donnees, None).ok()?;
    let fichier = File::create(dossier_donnees.join(FICHIER_VERROU)).ok()?;
    rustix::fs::flock(
        fichier.as_fd(),
        rustix::fs::FlockOperation::NonBlockingLockShared,
    )
    .ok()?;
    Some(fichier)
}

/// Une interface est-elle ouverte ? (Son verrou partagé empêche d'en
/// prendre un exclusif.)
pub fn interface_ouverte(dossier_donnees: &Path) -> bool {
    let Ok(fichier) = File::open(dossier_donnees.join(FICHIER_VERROU)) else {
        return false;
    };
    rustix::fs::flock(
        fichier.as_fd(),
        rustix::fs::FlockOperation::NonBlockingLockExclusive,
    )
    .is_err()
}

/// `jdd scan --scheduled` : `None` s'il peut tourner, sinon pourquoi il
/// est sauté.
pub fn raison_de_sauter(dossier_donnees: &Path) -> Option<&'static str> {
    if interface_ouverte(dossier_donnees) {
        return Some(t().scan_planifie_interface_ouverte());
    }
    // Un scan privilégié n'est jamais remplacé en silence (E1-11).
    let index = dossier_donnees.join(crate::index::emplacement::NOM_INDEX);
    if index.exists()
        && crate::index::Index::ouvrir(&index)
            .is_ok_and(|i| i.meta("privilegie").ok().flatten().as_deref() == Some("1"))
    {
        return Some(t().scan_planifie_index_privilegie());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textes::{self, Langue};

    #[test]
    fn le_service_du_scan_tourne_en_priorite_minimale_et_sur_secteur() {
        let _fr = textes::pour_ce_test(Langue::Francais);
        let service = Minuterie::Scan.service("\"/home/ana/.local/bin/jdd\"");
        assert!(service.contains("ExecStart=\"/home/ana/.local/bin/jdd\" scan --scheduled\n"));
        assert!(service.contains("Nice=19\n"));
        assert!(service.contains("IOSchedulingClass=idle\n"));
        assert!(service.contains("ConditionACPower=true\n"));
        assert!(service.contains("Type=oneshot\n"));
    }

    #[test]
    fn la_verification_tourne_meme_sur_batterie() {
        let service = Minuterie::Verifier.service("\"/usr/local/bin/jdd\"");
        assert!(service.contains("ExecStart=\"/usr/local/bin/jdd\" check\n"));
        assert!(!service.contains("ConditionACPower"));
    }

    #[test]
    fn les_minuteries_rattrapent_une_echeance_manquee() {
        let verifier = Minuterie::Verifier.minuterie();
        assert!(verifier.contains("OnCalendar=hourly\n"));
        assert!(verifier.contains("Persistent=true\n"));
        assert!(verifier.contains("WantedBy=timers.target\n"));
        assert!(Minuterie::Scan.minuterie().contains("OnCalendar=weekly\n"));
    }

    #[test]
    fn le_chemin_du_binaire_est_echappe_pour_systemd() {
        assert_eq!(
            binaire_pour_systemd(Path::new("/opt/mes outils/jdd")).unwrap(),
            "\"/opt/mes outils/jdd\""
        );
        assert_eq!(
            binaire_pour_systemd(Path::new("/opt/100%/j\"dd")).unwrap(),
            "\"/opt/100%%/j\\\"dd\""
        );
        assert_eq!(binaire_pour_systemd(Path::new("/opt/a\nb")), None);
    }

    #[test]
    fn le_chemin_du_binaire_est_protege_pour_le_shell() {
        assert_eq!(
            binaire_pour_shell(Path::new("/home/ana/l'outil/jdd")).unwrap(),
            "'/home/ana/l'\\''outil/jdd'"
        );
        // `%` : un retour à la ligne pour cron.
        assert_eq!(binaire_pour_shell(Path::new("/opt/100%/jdd")), None);
    }

    #[test]
    fn la_ligne_crontab_du_scan_est_de_basse_priorite() {
        let ligne = Minuterie::Scan.ligne_crontab("'/usr/bin/jdd'");
        assert_eq!(
            ligne,
            "30 3 * * 0 nice -n 19 ionice -c 3 '/usr/bin/jdd' scan --scheduled"
        );
        assert_eq!(
            Minuterie::Verifier.ligne_crontab("'/usr/bin/jdd'"),
            "17 * * * * '/usr/bin/jdd' check"
        );
    }

    #[test]
    fn les_proprietes_de_systemctl_show_sont_lues() {
        let sortie = "ActiveState=active\nNextElapseUSecRealtime=Mon 2026-12-14 00:00:00 CET\nLastTriggerUSec=n/a\n";
        assert_eq!(propriete(sortie, "ActiveState"), Some("active"));
        assert_eq!(
            propriete(sortie, "NextElapseUSecRealtime"),
            Some("Mon 2026-12-14 00:00:00 CET")
        );
        assert_eq!(propriete(sortie, "LastTriggerUSec"), None);
        assert_eq!(propriete(sortie, "Absente"), None);
    }

    #[test]
    fn le_verrou_de_l_interface_se_voit_et_disparait_a_sa_fermeture() {
        let dossier = tempfile::tempdir().unwrap();
        assert!(!interface_ouverte(dossier.path()));
        let verrou = verrou_interface(dossier.path()).unwrap();
        // Une deuxième interface peut s'ouvrir aussi (verrou partagé).
        let deuxieme = verrou_interface(dossier.path()).unwrap();
        assert!(interface_ouverte(dossier.path()));
        drop(verrou);
        assert!(interface_ouverte(dossier.path()));
        drop(deuxieme);
        // Un autre test du même binaire qui lance un programme peut, entre
        // `fork` et `exec`, garder un instant une copie du descripteur, donc
        // le verrou : on laisse une seconde au plus pour qu'il soit relâché.
        let debut = std::time::Instant::now();
        while interface_ouverte(dossier.path()) {
            assert!(
                debut.elapsed() < std::time::Duration::from_secs(1),
                "verrou toujours pris après la fermeture des deux interfaces"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

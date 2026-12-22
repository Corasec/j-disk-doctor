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
//! Sur macOS (D-105, jamais essayé sur un Mac) : deux **tâches launchd de
//! l'utilisateur**, `jdd.check` et `jdd.scan`, mêmes rythmes, écrites dans
//! `~/Library/LaunchAgents/` et chargées par `launchctl bootstrap`. launchd
//! ne sait pas attendre le secteur : le scan tourne aussi sur batterie, en
//! priorité basse.
//!
//! Rien n'est activé tant que l'utilisateur ne le demande pas.

use std::fs::File;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, bail};

use crate::textes::t;

/// Les variables XDG que les tâches doivent recevoir (AUDIT P-12). systemd
/// (session de l'utilisateur), cron et launchd ne lisent pas `~/.bashrc` ni
/// `~/.profile` : une variable qui y déplace les données ou les réglages de
/// jdd (`XDG_DATA_HOME`…) leur manquerait, et le scan planifié écrirait son
/// index ailleurs que là où l'interface le lit. Seules celles qui diffèrent
/// de leur valeur par défaut sont gardées, avec les mêmes exigences que
/// [`crate::regles::Environnement`] (absolue, pas `/`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Variables(Vec<(&'static str, String)>);

impl Variables {
    pub fn depuis(home: &Path, variable: impl Fn(&str) -> Option<String>) -> Self {
        let mut liste = Vec::new();
        for (nom, defaut) in [
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_STATE_HOME", ".local/state"),
            ("XDG_CACHE_HOME", ".cache"),
        ] {
            if let Some(valeur) = variable(nom) {
                let chemin = Path::new(&valeur);
                if chemin.is_absolute() && chemin != Path::new("/") && chemin != home.join(defaut) {
                    liste.push((nom, valeur));
                }
            }
        }
        Self(liste)
    }

    /// Celles de l'environnement en cours.
    pub fn actuelles(home: &Path) -> Self {
        Self::depuis(home, |nom| std::env::var(nom).ok())
    }

    /// Leurs noms, pour le message.
    pub fn noms(&self) -> Vec<&'static str> {
        self.0.iter().map(|(nom, _)| *nom).collect()
    }

    /// La première dont la valeur ne s'écrit ni dans une unité, ni dans une
    /// crontab, ni dans un `.plist` (retour à la ligne, `%`, caractère de
    /// contrôle).
    pub fn inutilisable(&self) -> Option<&'static str> {
        self.0
            .iter()
            .find(|(_, v)| v.contains('%') || v.chars().any(char::is_control))
            .map(|(nom, _)| *nom)
    }

    /// Lignes `Environment=` d'une unité systemd, valeurs échappées comme le
    /// binaire ([`binaire_pour_systemd`]).
    fn pour_systemd(&self) -> String {
        self.0
            .iter()
            .map(|(nom, v)| {
                let echappe = v.replace('\\', "\\\\").replace('"', "\\\"");
                format!("Environment=\"{nom}={echappe}\"\n")
            })
            .collect()
    }

    /// Préfixe d'une ligne `crontab` : `NOM='valeur' ` pour chacune.
    fn pour_shell(&self) -> String {
        self.0
            .iter()
            .map(|(nom, v)| format!("{nom}='{}' ", v.replace('\'', "'\\''")))
            .collect()
    }

    /// La clé `EnvironmentVariables` d'un `.plist` (vide sans variable).
    fn pour_plist(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let entrees: String = self
            .0
            .iter()
            .map(|(nom, v)| {
                format!(
                    "    <key>{nom}</key>\n    <string>{}</string>\n",
                    echapper_xml(v)
                )
            })
            .collect();
        format!("<key>EnvironmentVariables</key>\n  <dict>\n{entrees}  </dict>\n  ")
    }
}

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

    /// Le fichier `.service` : ce qui est lancé, et comment, avec les
    /// variables à transmettre (AUDIT P-12).
    pub fn service(self, binaire: &str, variables: &Variables) -> String {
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
             {environnement}\
             ExecStart={binaire} {arguments}\n\
             {priorite}",
            environnement = variables.pour_systemd(),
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

    /// Le nom de la tâche launchd (macOS) : unique, sans nom de domaine
    /// (le projet n'en a pas).
    pub fn etiquette(self) -> &'static str {
        match self {
            Minuterie::Verifier => "jdd.check",
            Minuterie::Scan => "jdd.scan",
        }
    }

    /// Le fichier `.plist` de la tâche launchd (macOS). `binaire` : déjà
    /// échappé pour XML ([`binaire_pour_plist`]). Une échéance manquée
    /// pendant la veille est lancée au réveil.
    pub fn plist(self, binaire: &str, variables: &Variables) -> String {
        let (arguments, quand, priorite) = match self {
            Minuterie::Verifier => (
                "<string>check</string>",
                "<key>StartInterval</key>\n  <integer>3600</integer>",
                "<key>Nice</key>\n  <integer>10</integer>",
            ),
            // Dimanche, 3 h 30, comme la ligne `crontab`.
            Minuterie::Scan => (
                "<string>scan</string>\n    <string>--scheduled</string>",
                "<key>StartCalendarInterval</key>\n  <dict>\n    \
                 <key>Weekday</key>\n    <integer>0</integer>\n    \
                 <key>Hour</key>\n    <integer>3</integer>\n    \
                 <key>Minute</key>\n    <integer>30</integer>\n  </dict>",
                "<key>Nice</key>\n  <integer>19</integer>\n  \
                 <key>LowPriorityIO</key>\n  <true/>",
            ),
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <!-- {entete} -->\n\
             <plist version=\"1.0\">\n\
             <dict>\n  \
             <key>Label</key>\n  <string>{etiquette}</string>\n  \
             <key>ProgramArguments</key>\n  <array>\n    \
             <string>{binaire}</string>\n    {arguments}\n  </array>\n  \
             {quand}\n  \
             {environnement}\
             <key>ProcessType</key>\n  <string>Background</string>\n  \
             {priorite}\n\
             </dict>\n\
             </plist>\n",
            entete = echapper_xml(t().fichier_ecrit_par_jdd()).replace("--", "-"),
            etiquette = self.etiquette(),
            environnement = variables.pour_plist(),
        )
    }

    /// La ligne `crontab` équivalente, pour les systèmes sans systemd.
    pub fn ligne_crontab(self, binaire_shell: &str, variables: &Variables) -> String {
        let env = variables.pour_shell();
        match self {
            // La sortie normale est jetée : cron enverrait sinon un courriel
            // à chaque passage. Restent les erreurs, et l'alerte qui n'a pas
            // pu partir en notification (AUDIT P-14).
            Minuterie::Verifier => format!("17 * * * * {env}{binaire_shell} check >/dev/null"),
            Minuterie::Scan => format!(
                "30 3 * * 0 {env}nice -n 19 ionice -c 3 {binaire_shell} scan --scheduled >/dev/null"
            ),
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

/// Le chemin du binaire pour un `.plist` (macOS) : `&`, `<`, `>` échappés.
/// `None` : chemin qui n'est pas de l'UTF-8 ou contient un caractère de
/// contrôle (interdit en XML).
pub fn binaire_pour_plist(chemin: &Path) -> Option<String> {
    let texte = chemin.to_str()?;
    if texte.chars().any(char::is_control) {
        return None;
    }
    Some(echapper_xml(texte))
}

fn echapper_xml(texte: &str) -> String {
    texte
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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

/// Le dossier des tâches launchd de l'utilisateur (macOS).
pub fn dossier_taches_mac(home: &Path) -> PathBuf {
    home.join("Library").join("LaunchAgents")
}

/// Le dossier des unités de l'utilisateur : `$XDG_CONFIG_HOME/systemd/user`.
pub fn dossier_unites(config: &Path) -> PathBuf {
    config.join("systemd").join("user")
}

/// Le dossier où **systemd** cherche les unités de l'utilisateur (AUDIT
/// P-12) : selon son propre `XDG_CONFIG_HOME` (lu dans `systemctl --user
/// show-environment`), qui peut différer de celui du shell, sinon
/// `~/.config`. Une unité écrite ailleurs ne serait jamais trouvée.
pub fn config_de_systemd(environnement: &str, home: &Path) -> PathBuf {
    propriete(environnement, "XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|c| c.is_absolute() && c != Path::new("/"))
        .unwrap_or_else(|| home.join(".config"))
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
    // Couture (voir `plateforme`) : refus sur un système non prévu.
    crate::plateforme::disponible(crate::plateforme::Fonction::ScansPlanifies)
        .map_err(anyhow::Error::msg)?;
    let env = crate::regles::Environnement::actuel().context(t().dossier_personnel_inconnu())?;
    #[cfg(target_os = "macos")]
    return launchd::lancer(
        demande,
        &dossier_taches_mac(&env.home),
        &Variables::actuelles(&env.home),
    );
    // Les unités vont là où systemd les cherche ; celles d'une version
    // précédente de jdd, écrites selon le XDG_CONFIG_HOME du shell, sont
    // aussi retirées par --stop (AUDIT P-12).
    #[cfg(not(target_os = "macos"))]
    let (dossier, ancien) = {
        let du_shell = dossier_unites(&env.config);
        let dossier = match systemctl(&["show-environment"]) {
            Ok(sortie) => dossier_unites(&config_de_systemd(
                &String::from_utf8_lossy(&sortie.sortie),
                &env.home,
            )),
            Err(_) => du_shell.clone(),
        };
        (dossier, du_shell)
    };
    #[cfg(not(target_os = "macos"))]
    match demande {
        Demande::Activer => activer(&dossier, &Variables::actuelles(&env.home)),
        Demande::Arreter => arreter(&[dossier, ancien]),
        Demande::Etat => etat(&dossier),
    }
}

// systemd : inutilisée sur macOS (launchd).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn activer(dossier: &Path, variables: &Variables) -> anyhow::Result<()> {
    if let Some(nom) = variables.inutilisable() {
        bail!("{}", t().variable_inutilisable(nom));
    }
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
                .map(|b| m.ligne_crontab(&b, variables))
                .ok_or_else(|| anyhow::anyhow!("{}", t().chemin_inutilisable(&chemin)))
        };
        // Sans cron installé (Void, Gentoo de base), le dire (AUDIT P-15).
        let chemins = std::env::var_os("PATH").unwrap_or_default();
        if crate::commande::trouver("crontab", &chemins).is_some() {
            println!("{}", t().sans_systemd());
        } else {
            println!("{}", t().sans_systemd_ni_cron());
        }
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
        for (extension, contenu) in [
            ("service", m.service(&exec, variables)),
            ("timer", m.minuterie()),
        ] {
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
    annoncer_variables(variables);
    let utilisateur = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .ok();
    if en_ssh(|nom| std::env::var_os(nom).is_some())
        && linger(utilisateur, Path::new("/var/lib/systemd/linger")) == Some(false)
    {
        println!("{}", t().sans_linger());
    }
    Ok(())
}

/// La session est-elle une connexion SSH ?
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn en_ssh(definie: impl Fn(&str) -> bool) -> bool {
    definie("SSH_CONNECTION") || definie("SSH_TTY")
}

/// Le « linger » de l'utilisateur (AUDIT P-16) : son gestionnaire systemd
/// tourne-t-il même sans session ouverte ? systemd le note par un fichier à
/// son nom dans `/var/lib/systemd/linger` (`loginctl enable-linger`).
/// `None` : nom de l'utilisateur inconnu.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn linger(utilisateur: Option<String>, dossier: &Path) -> Option<bool> {
    let nom = utilisateur.filter(|n| !n.is_empty() && !n.contains('/'))?;
    Some(dossier.join(nom).exists())
}

/// Dit quelles variables les tâches reçoivent, s'il y en a.
fn annoncer_variables(variables: &Variables) {
    if !variables.noms().is_empty() {
        println!("{}", t().variables_transmises(&variables.noms().join(", ")));
    }
}

// systemd : inutilisée sur macOS (launchd).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn arreter(dossiers: &[PathBuf]) -> anyhow::Result<()> {
    let present = |m: Minuterie| {
        dossiers
            .iter()
            .any(|d| d.join(format!("{}.timer", m.nom())).exists())
    };
    let presentes: Vec<Minuterie> = Minuterie::TOUTES
        .into_iter()
        .filter(|m| present(*m))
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
    for dossier in dossiers {
        for m in Minuterie::TOUTES {
            for extension in ["service", "timer"] {
                let fichier = dossier.join(format!("{}.{extension}", m.nom()));
                match std::fs::remove_file(&fichier) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(e).with_context(|| {
                            t().fichier_non_retire(&fichier.display().to_string())
                        });
                    }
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
// systemd : inutilisée sur macOS (launchd).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn propriete<'a>(sortie: &'a str, nom: &str) -> Option<&'a str> {
    sortie
        .lines()
        .find_map(|l| l.strip_prefix(nom)?.strip_prefix('='))
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "n/a")
}

// systemd : inutilisée sur macOS (launchd).
#[cfg_attr(target_os = "macos", allow(dead_code))]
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

// --- macOS : launchd ---------------------------------------------------------

/// Les tâches launchd (D-105). Jamais essayé sur un Mac : voir
/// docs/ESSAI-MACOS.md.
#[cfg(target_os = "macos")]
mod launchd {
    use super::*;

    /// `launchctl …`, 30 secondes au plus.
    fn launchctl(arguments: &[&str]) -> Result<crate::externe::Sortie, String> {
        let mut commande = Command::new("/bin/launchctl");
        commande.args(arguments);
        match crate::externe::interroger(&mut commande, Duration::from_secs(30)) {
            Ok(sortie) if sortie.statut.success() => Ok(sortie),
            Ok(sortie) => Err(String::from_utf8_lossy(&sortie.erreurs).trim().to_string()),
            Err(crate::externe::Echec::Lancement(e)) => Err(crate::erreur::io(&e)),
            Err(crate::externe::Echec::Delai) => Err(t().systemctl_sans_reponse().into()),
        }
    }

    /// Le domaine de la session graphique de l'utilisateur.
    fn domaine() -> String {
        format!("gui/{}", rustix::process::getuid().as_raw())
    }

    fn fichier(dossier: &Path, m: Minuterie) -> PathBuf {
        dossier.join(format!("{}.plist", m.etiquette()))
    }

    pub fn lancer(demande: Demande, dossier: &Path, variables: &Variables) -> anyhow::Result<()> {
        match demande {
            Demande::Activer => activer(dossier, variables),
            Demande::Arreter => arreter(dossier),
            Demande::Etat => etat(dossier),
        }
    }

    fn activer(dossier: &Path, variables: &Variables) -> anyhow::Result<()> {
        if let Some(nom) = variables.inutilisable() {
            bail!("{}", t().variable_inutilisable(nom));
        }
        let binaire = binaire_actuel()?;
        let chemin = binaire.display().to_string();
        if binaire.components().any(|c| c.as_os_str() == "target") {
            eprintln!("{}", t().binaire_de_compilation(&chemin));
        }
        let Some(exec) = binaire_pour_plist(&binaire) else {
            bail!("{}", t().chemin_inutilisable(&chemin));
        };
        std::fs::create_dir_all(dossier).with_context(|| t().creation_impossible(dossier))?;
        for m in Minuterie::TOUTES {
            let plist = fichier(dossier, m);
            std::fs::write(&plist, m.plist(&exec, variables))
                .with_context(|| t().fichier_non_ecrit(&plist.display().to_string()))?;
            // Déjà chargée (jdd schedule relancé) : on la décharge d'abord,
            // pour que la nouvelle version soit prise.
            let _ = launchctl(&["bootout", &format!("{}/{}", domaine(), m.etiquette())]);
            let plist = plist.display().to_string();
            launchctl(&["bootstrap", &domaine(), &plist])
                .map_err(|e| anyhow::anyhow!("{}", t().launchctl_refus(&e)))?;
        }
        println!(
            "{}",
            t().taches_launchd_activees(&dossier.display().to_string(), &chemin)
        );
        annoncer_variables(variables);
        Ok(())
    }

    fn arreter(dossier: &Path) -> anyhow::Result<()> {
        if !Minuterie::TOUTES
            .iter()
            .any(|m| fichier(dossier, *m).exists())
        {
            println!("{}", t().aucune_minuterie());
            return Ok(());
        }
        for m in Minuterie::TOUTES {
            // Une tâche déjà déchargée n'empêche pas de retirer le fichier.
            let _ = launchctl(&["bootout", &format!("{}/{}", domaine(), m.etiquette())]);
            let plist = fichier(dossier, m);
            match std::fs::remove_file(&plist) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(e)
                        .with_context(|| t().fichier_non_retire(&plist.display().to_string()));
                }
            }
        }
        println!("{}", t().minuteries_retirees());
        Ok(())
    }

    fn etat(dossier: &Path) -> anyhow::Result<()> {
        for m in Minuterie::TOUTES {
            let ligne = if !fichier(dossier, m).exists() {
                t().minuterie_absente().to_string()
            } else {
                // `launchctl print` répond si la tâche est chargée.
                let chargee =
                    launchctl(&["print", &format!("{}/{}", domaine(), m.etiquette())]).is_ok();
                t().minuterie_etat(chargee, None, None)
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
        Ok(())
    }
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
    fn sur_macos_les_taches_launchd_lancent_jdd_avec_un_chemin_echappe() {
        let _fr = textes::pour_ce_test(Langue::Francais);
        let exec = binaire_pour_plist(Path::new("/Users/ana/outils & co/<jdd>")).unwrap();
        assert_eq!(exec, "/Users/ana/outils &amp; co/&lt;jdd&gt;");
        let verifier = Minuterie::Verifier.plist(&exec, &Variables::default());
        assert!(
            verifier.contains("<string>jdd.check</string>"),
            "{verifier}"
        );
        assert!(verifier.contains(
            "<string>/Users/ana/outils &amp; co/&lt;jdd&gt;</string>\n    <string>check</string>"
        ));
        assert!(verifier.contains("<integer>3600</integer>"));
        // Un commentaire XML ne peut pas contenir « -- ».
        let commentaire = verifier.lines().find(|l| l.starts_with("<!--")).unwrap();
        assert!(
            !commentaire[4..commentaire.len() - 3].contains("--"),
            "{commentaire}"
        );

        let scan = Minuterie::Scan.plist(&exec, &Variables::default());
        assert!(scan.contains("<string>jdd.scan</string>"));
        assert!(scan.contains("<string>scan</string>\n    <string>--scheduled</string>"));
        assert!(scan.contains("<key>Weekday</key>\n    <integer>0</integer>"));
        assert!(scan.contains("<key>LowPriorityIO</key>\n  <true/>"));
        // Chaque balise ouverte est refermée.
        for balise in ["dict", "array", "plist"] {
            assert_eq!(
                scan.matches(&format!("<{balise}")).count(),
                scan.matches(&format!("</{balise}>")).count(),
                "{balise}"
            );
        }
        assert_eq!(binaire_pour_plist(Path::new("/a\nb")), None);
        assert_eq!(
            dossier_taches_mac(Path::new("/Users/ana")),
            Path::new("/Users/ana/Library/LaunchAgents")
        );
    }

    #[test]
    fn les_variables_xdg_deplacees_sont_transmises_aux_taches() {
        // Préparer : XDG_DATA_HOME déplacé (avec une apostrophe et un
        // guillemet), XDG_CONFIG_HOME à sa valeur par défaut, XDG_CACHE_HOME
        // relatif (ignoré), XDG_STATE_HOME à `/` (ignoré).
        let variables = Variables::depuis(Path::new("/home/ana"), |nom| match nom {
            "XDG_DATA_HOME" => Some("/home/ana/données d'ana \"x\"".into()),
            "XDG_CONFIG_HOME" => Some("/home/ana/.config".into()),
            "XDG_CACHE_HOME" => Some("cache".into()),
            "XDG_STATE_HOME" => Some("/".into()),
            _ => None,
        });
        assert_eq!(variables.noms(), ["XDG_DATA_HOME"]);
        assert_eq!(variables.inutilisable(), None);

        // systemd : une ligne Environment= avant ExecStart, guillemet échappé.
        let service = Minuterie::Scan.service("\"/usr/bin/jdd\"", &variables);
        assert!(
            service.contains(
                "Environment=\"XDG_DATA_HOME=/home/ana/données d'ana \\\"x\\\"\"\nExecStart="
            ),
            "{service}"
        );
        // cron : préfixe de la commande, apostrophe protégée.
        let ligne = Minuterie::Verifier.ligne_crontab("'/usr/bin/jdd'", &variables);
        assert_eq!(
            ligne,
            "17 * * * * XDG_DATA_HOME='/home/ana/données d'\\''ana \"x\"' '/usr/bin/jdd' check >/dev/null"
        );
        let scan = Minuterie::Scan.ligne_crontab("'/usr/bin/jdd'", &variables);
        assert!(scan.starts_with("30 3 * * 0 XDG_DATA_HOME='"), "{scan}");
        // launchd : la clé EnvironmentVariables, balises refermées.
        let plist = Minuterie::Verifier.plist("/usr/bin/jdd", &variables);
        assert!(plist.contains("<key>EnvironmentVariables</key>"), "{plist}");
        assert!(plist.contains("<string>/home/ana/données d'ana \"x\"</string>"));
        assert_eq!(
            plist.matches("<dict>").count(),
            plist.matches("</dict>").count()
        );
        // Sans variable déplacée : rien de plus qu'avant.
        let rien = Variables::default();
        assert!(
            !Minuterie::Verifier
                .service("jdd", &rien)
                .contains("Environment=")
        );
        assert!(
            !Minuterie::Verifier
                .plist("jdd", &rien)
                .contains("EnvironmentVariables")
        );
    }

    #[test]
    fn une_valeur_impossible_a_ecrire_est_refusee() {
        let variables = Variables::depuis(Path::new("/home/ana"), |nom| {
            (nom == "XDG_CONFIG_HOME").then(|| "/home/ana/100%".to_string())
        });
        assert_eq!(variables.inutilisable(), Some("XDG_CONFIG_HOME"));
    }

    #[test]
    fn les_unites_vont_ou_systemd_les_cherche() {
        let home = Path::new("/home/ana");
        let sortie = "HOME=/home/ana\nXDG_CONFIG_HOME=/home/ana/reglages\nLANG=fr_FR.UTF-8\n";
        assert_eq!(
            config_de_systemd(sortie, home),
            Path::new("/home/ana/reglages")
        );
        // Sans la variable dans l'environnement de systemd : ~/.config,
        // quel que soit celui du shell.
        assert_eq!(
            config_de_systemd("HOME=/home/ana\n", home),
            Path::new("/home/ana/.config")
        );
        assert_eq!(
            config_de_systemd("XDG_CONFIG_HOME=relatif\n", home),
            Path::new("/home/ana/.config")
        );
    }

    #[test]
    fn le_service_du_scan_tourne_en_priorite_minimale_et_sur_secteur() {
        let _fr = textes::pour_ce_test(Langue::Francais);
        let service =
            Minuterie::Scan.service("\"/home/ana/.local/bin/jdd\"", &Variables::default());
        assert!(service.contains("ExecStart=\"/home/ana/.local/bin/jdd\" scan --scheduled\n"));
        assert!(service.contains("Nice=19\n"));
        assert!(service.contains("IOSchedulingClass=idle\n"));
        assert!(service.contains("ConditionACPower=true\n"));
        assert!(service.contains("Type=oneshot\n"));
    }

    #[test]
    fn la_verification_tourne_meme_sur_batterie() {
        let service = Minuterie::Verifier.service("\"/usr/local/bin/jdd\"", &Variables::default());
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
    fn la_ligne_crontab_du_scan_est_de_basse_priorite_et_silencieuse() {
        // Sortie normale jetée : pas un courriel de cron par passage ; les
        // erreurs et l'alerte non notifiée restent (AUDIT P-14).
        let ligne = Minuterie::Scan.ligne_crontab("'/usr/bin/jdd'", &Variables::default());
        assert_eq!(
            ligne,
            "30 3 * * 0 nice -n 19 ionice -c 3 '/usr/bin/jdd' scan --scheduled >/dev/null"
        );
        assert_eq!(
            Minuterie::Verifier.ligne_crontab("'/usr/bin/jdd'", &Variables::default()),
            "17 * * * * '/usr/bin/jdd' check >/dev/null"
        );
    }

    #[test]
    fn le_linger_se_lit_au_fichier_que_systemd_ecrit() {
        let dossier = tempfile::tempdir().unwrap();
        std::fs::write(dossier.path().join("ana"), "").unwrap();
        assert_eq!(linger(Some("ana".into()), dossier.path()), Some(true));
        assert_eq!(linger(Some("bob".into()), dossier.path()), Some(false));
        assert_eq!(linger(None, dossier.path()), None);
        assert_eq!(linger(Some("../ana".into()), dossier.path()), None);
    }

    #[test]
    fn une_session_ssh_se_reconnait_a_ses_variables() {
        assert!(en_ssh(|n| n == "SSH_CONNECTION"));
        assert!(en_ssh(|n| n == "SSH_TTY"));
        assert!(!en_ssh(|n| n == "DISPLAY"));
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

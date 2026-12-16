//! Snapshot & Migration (module 8, M5) : transporter son *setup* d'une
//! machine à l'autre. Conception : `docs/SNAPSHOT.md` (D-16, D-17, D-102).
//!
//! Cette partie (E8-3) fait l'inventaire de ce qui est **seulement listé** :
//! ce qu'on réinstalle au lieu de le copier (paquets, dépôts git, outils,
//! extensions d'éditeur, images Docker). Rien n'est copié, rien n'est
//! modifié : tout est lu, et les programmes interrogés (`git`, `docker`,
//! `dnf`) le sont en lecture seule, avec un délai.
//!
//! Le résultat est un [`Manifeste`] : le contenu de `manifeste.toml` dans
//! l'archive, et ce que montre `jdd snapshot --list`.

pub mod archive;
pub mod configs;
pub mod depots;
pub mod etc;
pub mod images;
pub mod outils;
pub mod paquets;
pub mod phrase;
pub mod secrets;
pub mod systeme;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::applis::Sources;
use crate::index::Index;
use crate::regles::Regles;
use crate::scan::exclusions::Exclusions;

/// La version du format de `manifeste.toml`.
pub const FORMAT: u32 = 1;

/// Tout ce que note le snapshot pour réinstaller.
///
/// `#[serde(default)]` : un champ absent du fichier vaut sa valeur par
/// défaut (une liste vide) ; `skip_serializing_if` : une liste vide n'est
/// pas écrite. Le fichier reste court et lisible.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Manifeste {
    pub format: u32,
    /// Date de création, en secondes depuis le 1er janvier 1970.
    pub cree: i64,
    /// Le nom de la machine d'origine.
    pub machine: String,
    pub systeme: Systeme,
    /// Les fichiers de configuration (et secrets) qui partent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub configs: Vec<Config>,
    /// Les secrets sont dans `secrets.age`, chiffrés (`--secrets`) ; leur
    /// liste est à l'intérieur, pas ici.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub secrets_inclus: bool,
    /// Fichiers de `/etc` qu'aucun paquet ne livre, hors des endroits que
    /// suivent les règles : comptés, pas sauvegardés.
    #[serde(skip_serializing_if = "is_zero")]
    pub etc_non_suivis: u64,
    /// Les candidats qu'aucune règle ne couvre : ils ne partent pas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub a_decider: Vec<Candidat>,
    /// Ce que contient l'archive, fichier par fichier (rempli à l'écriture
    /// de l'archive, vide pour `--list`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fichiers: Vec<Fichier>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paquets: Vec<Paquet>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depots_flatpak: Vec<DepotFlatpak>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depots_git: Vec<DepotGit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outils: Vec<Outil>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<Extension>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub crates: Vec<Crate>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageDocker>,
    /// Ce qu'un `git clone` ou une réinstallation ne rendrait pas, et ce qui
    /// n'a pas pu être lu.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signales: Vec<Signale>,
}

/// Le système d'origine (`/etc/os-release`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Systeme {
    /// `ID` : `ubuntu`, `fedora`, `arch`…
    pub id: String,
    /// `ID_LIKE` : les distributions parentes (`debian`, `rhel fedora`…).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub id_like: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    /// `PRETTY_NAME`, pour l'affichage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nom: Option<String>,
    /// `x86_64`, `aarch64`…
    pub architecture: String,
}

/// Le gestionnaire qui réinstalle un paquet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gestionnaire {
    Apt,
    Dnf,
    Zypper,
    /// rpm sans dnf ni zypper connus.
    Rpm,
    Pacman,
    Apk,
    /// Gentoo (`emerge --noreplace`).
    Portage,
    /// Void (`xbps-install`).
    Xbps,
    /// Paquets ajoutés à l'image d'un système atomique (`rpm-ostree
    /// install`).
    RpmOstree,
    Snap,
    Flatpak,
    Nix,
}

impl Gestionnaire {
    pub fn nom(self) -> &'static str {
        match self {
            Gestionnaire::Apt => "apt",
            Gestionnaire::Dnf => "dnf",
            Gestionnaire::Zypper => "zypper",
            Gestionnaire::Rpm => "rpm",
            Gestionnaire::Pacman => "pacman",
            Gestionnaire::Apk => "apk",
            Gestionnaire::Portage => "portage",
            Gestionnaire::Xbps => "xbps",
            Gestionnaire::RpmOstree => "rpm-ostree",
            Gestionnaire::Snap => "snap",
            Gestionnaire::Flatpak => "flatpak",
            Gestionnaire::Nix => "nix",
        }
    }
}

fn faux(b: &bool) -> bool {
    !b
}

/// Un paquet installé à la main.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paquet {
    pub gestionnaire: Gestionnaire,
    pub nom: String,
    /// Snap en confinement classique (`snap install --classic`).
    #[serde(default, skip_serializing_if = "faux")]
    pub classique: bool,
    /// Flatpak installé pour tout le système (sinon pour l'utilisateur).
    #[serde(default, skip_serializing_if = "faux")]
    pub systeme: bool,
}

/// Un dépôt flatpak configuré (`flatpak remote-add`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepotFlatpak {
    pub nom: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "faux")]
    pub systeme: bool,
}

/// Un dépôt git à recloner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepotGit {
    /// Relatif au dossier personnel, écrit `~/…`.
    pub chemin: String,
    /// L'adresse du dépôt distant (`origin`, sinon le premier), sans
    /// identifiants.
    pub distant: String,
    /// La branche en cours, si le dépôt est sur une branche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branche: Option<String>,
}

/// Une version d'outil posée par un gestionnaire de versions (nvm, pyenv,
/// rustup, pipx, sdkmanager…), d'après l'onglet Dev.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outil {
    pub outil: String,
    pub gestionnaire: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "faux")]
    pub defaut: bool,
    /// La commande officielle qui la réinstalle, en liste d'arguments.
    pub reinstaller: Vec<String>,
    /// Node : les paquets npm installés globalement avec cette version.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub globaux: Vec<String>,
}

/// Une extension d'éditeur (`code --install-extension`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extension {
    /// L'éditeur : sa commande (`code`, `code-insiders`, `codium`), ou
    /// `flatpak:<identifiant>` pour une installation flatpak.
    pub editeur: String,
    pub id: String,
}

/// Un programme installé par `cargo install`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crate {
    pub nom: String,
    /// Installé depuis un dépôt git (`cargo install --git`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<String>,
}

/// Une image de conteneur à retélécharger (`docker pull`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageDocker {
    /// `docker` ou `podman`.
    pub moteur: String,
    /// `depot:tag`.
    pub nom: String,
}

/// Un fichier ou dossier de configuration qui part (E8-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// L'`id` de la règle de sauvegarde.
    pub regle: String,
    /// Son nom, dans la langue de l'inventaire.
    pub nom: String,
    /// `~/…` ; pour une règle sans chemin (`crontab`), son `id`.
    pub chemin: String,
    /// Ne part qu'avec `--secrets`, chiffré.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// Octets qui partiraient.
    pub taille: u64,
    /// La commande dont la sortie est gardée à la place des fichiers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texte: Vec<String>,
    /// Ce qui, à l'intérieur, ne part pas avec lui (chemins relatifs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sauf: Vec<String>,
}

/// Un élément de l'archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fichier {
    /// Son chemin dans l'archive (`configs/home/.bashrc`).
    pub archive: String,
    /// Où il va : `~/.bashrc`. Absent pour un texte (`dconf dump /`), que
    /// la restauration relit par sa commande.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vers: Option<String>,
    pub genre: Genre,
    /// Les droits, en octal (`0644`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub droits: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub taille: u64,
    /// Empreinte xxh3 (128 bits, en hexadécimal) du contenu d'un fichier :
    /// à la restauration, un fichier déjà là et identique est laissé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empreinte: Option<String>,
    /// La cible d'un lien symbolique, telle quelle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cible: Option<String>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// Ce qu'est un élément de l'archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    Dossier,
    Fichier,
    Lien,
    /// La sortie d'une commande.
    Texte,
}

/// Un candidat qu'aucune règle de sauvegarde ne couvre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidat {
    pub chemin: String,
    pub taille: u64,
}

/// Quelque chose à signaler, avec sa raison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signale {
    /// Ce dont il s'agit : un chemin `~/…`, un nom d'image, d'outil…
    pub quoi: String,
    pub raison: Raison,
}

/// Pourquoi c'est signalé. Gardé tel quel, et non en phrase : la phrase
/// s'écrit à l'affichage, dans la langue du moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Raison {
    /// Un dépôt git sans dépôt distant : un `git clone` ne le rendrait pas.
    SansDistant,
    /// Du travail qui n'est que sur cette machine (la phrase de git, déjà
    /// dans la langue de l'inventaire).
    TravailLocal(String),
    /// Une image construite sur cette machine : à reconstruire.
    ImageLocale,
    /// Une version d'outil sans commande sûre pour la réinstaller.
    SansCommande,
    /// Un programme `cargo install` depuis un dossier local.
    CrateLocale,
    /// Un dossier sur une autre partition, non parcouru.
    AutrePartition,
    /// rpm sans dnf ni zypper : impossible de séparer les paquets installés
    /// à la main des dépendances ; tous sont notés.
    PaquetsSansDistinction,
    /// Les versions d'outils viennent de l'index : aucun scan n'a été fait.
    SansIndex,
    /// L'index n'a pas pu être lu (l'erreur).
    IndexIllisible(String),
    /// Le moteur de conteneurs n'a pas répondu (l'explication).
    MoteurMuet(String),
    /// Une lecture impossible (l'explication).
    Illisible(String),
    /// Un fichier au-dessus du plafond de sa règle (sa taille) : à copier à
    /// part.
    TropGros(u64),
    /// Le programme qui note un réglage en texte manque (`dconf`).
    SansProgramme(String),
    /// Des fichiers de `/etc` illisibles sous le compte de l'utilisateur
    /// (une seule ligne pour tous : il y en a souvent une dizaine).
    IllisiblesSansRoot(Vec<String>),
    /// Aucune base de paquets lue : impossible de savoir ce qui, dans
    /// `/etc`, a été modifié.
    EtcSansBase,
}

/// Ce qu'il faut pour faire l'inventaire.
pub struct Contexte<'a> {
    /// La racine du système (`/`, ou un faux système dans les tests), le
    /// dossier personnel et le `PATH`.
    pub sources: &'a Sources,
    /// Les règles de nettoyage : un cache n'est pas parcouru pour y chercher
    /// des dépôts git.
    pub regles: &'a Regles,
    /// Les exclusions de l'utilisateur : jamais parcourues.
    pub exclusions: &'a Exclusions,
    /// Les points de montage (table des montages) : jamais franchis par la
    /// recherche des dépôts git.
    pub points_de_montage: &'a std::collections::HashSet<std::path::PathBuf>,
    /// L'index du dernier scan, pour les versions d'outils.
    pub index: Option<Result<&'a Index, String>>,
    /// Les variables d'environnement (`CARGO_HOME`…).
    pub variable: &'a (dyn Fn(&str) -> Option<String> + Sync),
    /// Le moteur de conteneurs, s'il y en a un.
    pub moteur: Option<crate::docker::Moteur>,
    pub maintenant: i64,
}

/// Fait tout l'inventaire. Peut prendre quelques secondes (parcours du
/// dossier personnel, git, le moteur de conteneurs).
pub fn inventorier(contexte: &Contexte) -> Manifeste {
    inventorier_tout(contexte).0
}

/// L'inventaire, et ce qui part des configurations (pour l'archive).
pub fn inventorier_tout(contexte: &Contexte) -> (Manifeste, Vec<configs::APrendre>) {
    let sources = contexte.sources;
    let mut manifeste = Manifeste {
        format: FORMAT,
        cree: contexte.maintenant,
        machine: systeme::machine(sources),
        systeme: systeme::lire(sources),
        ..Manifeste::default()
    };
    let a_prendre = configs::lire(contexte, &mut manifeste);
    paquets::lire(sources, &mut manifeste);
    depots::lire(contexte, &mut manifeste);
    outils::lire(contexte, &mut manifeste);
    if let Some(moteur) = &contexte.moteur {
        images::lire(moteur, &mut manifeste);
    }
    (manifeste, a_prendre)
}

/// Un chemin du dossier personnel écrit `~/…` (le manifeste ne dépend pas
/// du nom du compte) ; un chemin ailleurs reste tel quel.
pub fn relatif_au_home(chemin: &Path, home: &Path) -> String {
    match chemin.strip_prefix(home) {
        Ok(reste) if reste.as_os_str().is_empty() => "~".to_string(),
        Ok(reste) => format!("~/{}", reste.display()),
        Err(_) => chemin.display().to_string(),
    }
}

/// Les `[remote "nom"]` et leur `url` d'un fichier INI : `.git/config`
/// comme `repo/config` de flatpak (même format).
pub fn depots_ini(texte: &str) -> Vec<(String, String)> {
    let mut depots = Vec::new();
    let mut courant: Option<String> = None;
    for ligne in texte.lines().map(str::trim) {
        if let Some(section) = ligne.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            courant = section
                .strip_prefix("remote")
                .map(str::trim)
                .and_then(|s| s.strip_prefix('"'))
                .and_then(|s| s.strip_suffix('"'))
                .map(str::to_string);
        } else if let Some(nom) = &courant
            && let Some((cle, valeur)) = ligne.split_once('=')
            && cle.trim().eq_ignore_ascii_case("url")
        {
            depots.push((nom.clone(), valeur.trim().to_string()));
        }
    }
    depots
}

impl Manifeste {
    /// Le texte de `manifeste.toml`.
    pub fn en_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }

    /// Relit un `manifeste.toml`.
    pub fn depuis_toml(texte: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(texte)
    }
}

/// `jdd snapshot` : l'archive, ou `--list`.
pub fn lancer(liste: bool, secrets: bool, sortie: Option<&Path>) -> anyhow::Result<()> {
    let t = crate::textes::t();
    if rustix::process::geteuid().is_root() {
        anyhow::bail!("{}", t.snapshot_en_root());
    }
    // Le dossier de destination se vérifie avant l'inventaire (quelques
    // secondes) : une faute de frappe se voit tout de suite.
    let courant = std::env::current_dir()?;
    let destination = (!liste).then(|| archive::destination(sortie, "", &courant).0);
    if let Some(dossier) = &destination
        && !dossier.is_dir()
    {
        anyhow::bail!(
            "{}",
            t.snapshot_dossier_introuvable(&dossier.display().to_string())
        );
    }
    // La phrase de passe aussi, avant l'inventaire : on ne la demande pas
    // après quelques secondes d'attente, quand on est peut-être parti.
    let chiffrement = if secrets {
        match phrase::demander() {
            Ok(p) => Some(secrets::Chiffrement::nouveau(p)),
            Err(refus) => anyhow::bail!("{}", t.phrase_refus(&refus)),
        }
    } else {
        None
    };
    let env = crate::regles::Environnement::actuel()
        .ok_or_else(|| anyhow::anyhow!("{}", t.dossier_personnel_inconnu()))?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    // `JDD_RACINE_SYSTEME` (essais) : un faux système à la place de `/`
    // (bases de paquets, `/etc`), comme `JDD_RACINE_SCAN` pour le scan.
    let racine = std::env::var_os("JDD_RACINE_SYSTEME")
        .filter(|r| !r.is_empty())
        .map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let sources = Sources {
        racine,
        env: env.clone(),
        path: path.clone(),
    };
    let (regles, _) = Regles::charger(&env, Some(&crate::regles::dossier_utilisateur(&env)));
    let (exclusions, refus) = crate::scan::exclusions_utilisateur(false);
    for refus in &refus {
        eprintln!("{}", t.prefixe_preferences(refus));
    }
    let fichier_index = crate::index::emplacement::destination_utilisateur()?.fichier_index();
    let index = fichier_index
        .exists()
        .then(|| Index::ouvrir(&fichier_index).map_err(|e| crate::erreur::chaine(&e)));
    let variable = |nom: &str| std::env::var(nom).ok();
    // Une table des montages illisible (rare : `/proc` absent) : aucun
    // point de montage connu, le parcours peut alors en franchir.
    let points_de_montage = crate::scan::montages::lire()
        .map(|m| m.into_iter().map(|m| m.point).collect())
        .unwrap_or_default();
    let contexte = Contexte {
        sources: &sources,
        regles: &regles,
        exclusions: &exclusions,
        points_de_montage: &points_de_montage,
        index: index.as_ref().map(|i| i.as_ref().map_err(String::clone)),
        variable: &variable,
        moteur: crate::docker::moteur(&path),
        maintenant: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
    };
    if liste {
        print!("{}", afficher(&inventorier(&contexte)));
        return Ok(());
    }
    eprintln!("{}", t.snapshot_preparation());
    let (mut manifeste, a_prendre) = inventorier_tout(&contexte);
    let base = archive::nom_de_base(
        &manifeste.machine,
        &crate::date::ecrire(manifeste.cree, "%Y-%m-%d"),
    );
    let (dossier, base) = archive::destination(sortie, &base, &courant);
    let ecrite = archive::ecrire(
        &mut manifeste,
        &a_prendre,
        &env.home,
        &dossier,
        &base,
        chiffrement.as_ref(),
    )
    .map_err(|e| {
        anyhow::anyhow!(
            "{}",
            t.snapshot_ecriture_impossible(&dossier.display().to_string(), &crate::erreur::io(&e))
        )
    })?;
    print!("{}", resume(&manifeste, &ecrite, secrets));
    Ok(())
}

/// Ce que dit `jdd snapshot` une fois l'archive écrite ; `secrets` :
/// `--secrets` était demandé.
pub fn resume(m: &Manifeste, ecrite: &archive::Ecrite, secrets: bool) -> String {
    use std::fmt::Write;
    let t = crate::textes::t();
    let mut texte = String::new();
    let _ = writeln!(
        texte,
        "{}",
        t.snapshot_ecrit(
            &ecrite.chemin.display().to_string(),
            &crate::format::taille(ecrite.taille)
        )
    );
    let configs = m.configs.iter().filter(|c| !c.secret).count();
    let fichiers = m
        .fichiers
        .iter()
        .filter(|f| f.genre != Genre::Dossier)
        .count();
    let reinstaller = m.paquets.len()
        + m.depots_git.len()
        + m.outils.len()
        + m.extensions.len()
        + m.crates.len()
        + m.images.len();
    let _ = writeln!(
        texte,
        "{}",
        t.snapshot_contenu(configs, fichiers, reinstaller)
    );
    let nombre = m.configs.iter().filter(|c| c.secret).count();
    if m.secrets_inclus {
        let _ = writeln!(texte, "{}", t.snapshot_secrets_chiffres(nombre));
    } else if secrets {
        let _ = writeln!(texte, "{}", t.snapshot_aucun_secret());
    } else if nombre > 0 {
        let _ = writeln!(texte, "{}", t.snapshot_secrets_absents(nombre));
    }
    if !m.a_decider.is_empty() {
        let _ = writeln!(texte, "{}", t.snapshot_a_decider_absents(m.a_decider.len()));
    }
    if !m.signales.is_empty() {
        let _ = writeln!(
            texte,
            "\n{}",
            t.snapshot_partie(crate::textes::Partie::Signales, m.signales.len())
        );
        for s in &m.signales {
            let _ = writeln!(
                texte,
                "  {}{}{}",
                s.quoi,
                t.deux_points(),
                t.snapshot_raison(&s.raison)
            );
        }
    }
    texte
}

/// Ce que montre `jdd snapshot --list`.
pub fn afficher(m: &Manifeste) -> String {
    use crate::textes::Partie;
    use std::fmt::Write;

    let t = crate::textes::t();
    let mut texte = String::new();
    // `writeln!` dans une `String` ne peut pas échouer : `let _ =`.
    let _ = writeln!(texte, "{}", t.snapshot_entete());
    let _ = writeln!(
        texte,
        "{}",
        t.snapshot_systeme(
            m.systeme.nom.as_deref().unwrap_or(&m.systeme.id),
            &m.systeme.id,
            &m.systeme.architecture,
            &m.machine,
        )
    );
    let partie = |texte: &mut String, quelle: Partie, nombre: usize| {
        let _ = writeln!(texte, "\n{}", t.snapshot_partie(quelle, nombre));
    };
    let mut vide = true;
    // Les configurations, par règle : « Réglages de bash : ~/.bashrc,
    // ~/.profile (4 Ko) ».
    for (secret, quelle) in [(false, Partie::Configs), (true, Partie::Secrets)] {
        let configs: Vec<&Config> = m.configs.iter().filter(|c| c.secret == secret).collect();
        if configs.is_empty() {
            continue;
        }
        vide = false;
        partie(&mut texte, quelle, configs.len());
        if secret {
            let _ = writeln!(texte, "{}", t.snapshot_secrets_a_part());
        }
        let mut regles: Vec<&str> = configs.iter().map(|c| c.regle.as_str()).collect();
        regles.dedup();
        for regle in regles {
            let de_la_regle: Vec<&&Config> = configs.iter().filter(|c| c.regle == regle).collect();
            let chemins: Vec<String> = de_la_regle
                .iter()
                .map(|c| {
                    let mut details = Vec::new();
                    if !c.texte.is_empty() {
                        details.push(t.snapshot_en_texte(&c.texte.join(" ")));
                    }
                    if !c.sauf.is_empty() {
                        details.push(t.snapshot_sauf(c.sauf.len()));
                    }
                    if details.is_empty() {
                        c.chemin.clone()
                    } else {
                        format!("{} ({})", c.chemin, details.join(", "))
                    }
                })
                .collect();
            let taille: u64 = de_la_regle.iter().map(|c| c.taille).sum();
            let _ = writeln!(
                texte,
                "  {}{}{} ({})",
                de_la_regle[0].nom,
                t.deux_points(),
                chemins.join(", "),
                crate::format::taille(taille)
            );
        }
    }
    if m.etc_non_suivis > 0 {
        let _ = writeln!(texte, "\n{}", t.snapshot_etc_non_suivis(m.etc_non_suivis));
    }
    if !m.a_decider.is_empty() {
        partie(&mut texte, Partie::ADecider, m.a_decider.len());
        for c in &m.a_decider {
            let _ = writeln!(
                texte,
                "  {}  ({})",
                c.chemin,
                crate::format::taille(c.taille)
            );
        }
        let _ = writeln!(
            texte,
            "{}",
            t.snapshot_a_decider_aide("~/.config/j-disk-doctor/sauvegarde/")
        );
    }
    if !m.paquets.is_empty() {
        vide = false;
        partie(&mut texte, Partie::Paquets, m.paquets.len());
        let mut gestionnaires: Vec<Gestionnaire> =
            m.paquets.iter().map(|p| p.gestionnaire).collect();
        gestionnaires.dedup();
        for g in gestionnaires {
            let noms: Vec<String> = m
                .paquets
                .iter()
                .filter(|p| p.gestionnaire == g)
                .map(|p| {
                    let mut nom = p.nom.clone();
                    if p.classique {
                        nom.push_str(&format!(" ({})", t.snapshot_classique()));
                    }
                    if p.systeme {
                        nom.push_str(&format!(" ({})", t.snapshot_flatpak_systeme()));
                    }
                    nom
                })
                .collect();
            let _ = writeln!(
                texte,
                "  {} ({}){}{}",
                g.nom(),
                crate::format::nombre(noms.len() as u64),
                t.deux_points(),
                noms.join(", ")
            );
        }
    }
    if !m.depots_flatpak.is_empty() {
        partie(&mut texte, Partie::DepotsFlatpak, m.depots_flatpak.len());
        for d in &m.depots_flatpak {
            let _ = writeln!(texte, "  {}  {}", d.nom, d.url);
        }
    }
    if !m.depots_git.is_empty() {
        vide = false;
        partie(&mut texte, Partie::DepotsGit, m.depots_git.len());
        for d in &m.depots_git {
            let branche = d
                .branche
                .clone()
                .unwrap_or_else(|| t.snapshot_tete_detachee().to_string());
            let _ = writeln!(texte, "  {}  {}  ({branche})", d.chemin, d.distant);
        }
    }
    if !m.outils.is_empty() {
        vide = false;
        partie(&mut texte, Partie::Outils, m.outils.len());
        for o in &m.outils {
            let mut ligne = format!("  {} ({}) {}", o.outil, o.gestionnaire, o.version);
            if o.defaut {
                ligne.push_str(&format!(", {}", t.snapshot_par_defaut()));
            }
            if !o.globaux.is_empty() {
                ligne.push_str(&format!(" ; {}", t.snapshot_globaux(&o.globaux.join(", "))));
            }
            let _ = writeln!(texte, "{ligne}");
        }
    }
    if !m.extensions.is_empty() {
        vide = false;
        partie(&mut texte, Partie::Extensions, m.extensions.len());
        let mut editeurs: Vec<&str> = m.extensions.iter().map(|e| e.editeur.as_str()).collect();
        editeurs.dedup();
        for editeur in editeurs {
            let ids: Vec<&str> = m
                .extensions
                .iter()
                .filter(|e| e.editeur == editeur)
                .map(|e| e.id.as_str())
                .collect();
            let _ = writeln!(texte, "  {editeur}{}{}", t.deux_points(), ids.join(", "));
        }
    }
    if !m.crates.is_empty() {
        vide = false;
        partie(&mut texte, Partie::Crates, m.crates.len());
        for c in &m.crates {
            match &c.git {
                Some(git) => {
                    let _ = writeln!(texte, "  {} ({})", c.nom, t.snapshot_depuis_git(git));
                }
                None => {
                    let _ = writeln!(texte, "  {}", c.nom);
                }
            }
        }
    }
    if !m.images.is_empty() {
        vide = false;
        partie(&mut texte, Partie::Images, m.images.len());
        for i in &m.images {
            let _ = writeln!(texte, "  {}{}{}", i.moteur, t.deux_points(), i.nom);
        }
    }
    if !m.signales.is_empty() {
        partie(&mut texte, Partie::Signales, m.signales.len());
        for s in &m.signales {
            let _ = writeln!(
                texte,
                "  {}{}{}",
                s.quoi,
                t.deux_points(),
                t.snapshot_raison(&s.raison)
            );
        }
    }
    if vide {
        let _ = writeln!(texte, "\n{}", t.snapshot_rien());
    }
    texte
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Manifeste {
        Manifeste {
            format: FORMAT,
            cree: 1_800_000_000,
            machine: "portable-a".into(),
            systeme: Systeme {
                id: "ubuntu".into(),
                id_like: vec!["debian".into()],
                version_id: Some("24.04".into()),
                nom: Some("Ubuntu 24.04 LTS".into()),
                architecture: "x86_64".into(),
            },
            paquets: vec![
                Paquet {
                    gestionnaire: Gestionnaire::Apt,
                    nom: "gimp".into(),
                    classique: false,
                    systeme: false,
                },
                Paquet {
                    gestionnaire: Gestionnaire::Snap,
                    nom: "editeur-a".into(),
                    classique: true,
                    systeme: false,
                },
            ],
            depots_git: vec![DepotGit {
                chemin: "~/projets/projet-a".into(),
                distant: "https://example.invalid/ana/projet-a.git".into(),
                branche: Some("main".into()),
            }],
            signales: vec![
                Signale {
                    quoi: "~/projets/brouillon".into(),
                    raison: Raison::SansDistant,
                },
                Signale {
                    quoi: "~/projets/projet-a".into(),
                    raison: Raison::TravailLocal("2 fichiers non commités".into()),
                },
            ],
            ..Manifeste::default()
        }
    }

    #[test]
    fn le_manifeste_s_ecrit_et_se_relit_a_l_identique() {
        let manifeste = exemple();
        let texte = manifeste.en_toml().unwrap();
        assert_eq!(Manifeste::depuis_toml(&texte).unwrap(), manifeste);
    }

    #[test]
    fn le_manifeste_est_lisible_et_n_ecrit_pas_les_listes_vides() {
        let texte = exemple().en_toml().unwrap();
        assert!(texte.contains("[[paquets]]"), "{texte}");
        assert!(texte.contains("gestionnaire = \"apt\""), "{texte}");
        assert!(texte.contains("classique = true"), "{texte}");
        assert!(texte.contains("raison = \"sans-distant\""), "{texte}");
        assert!(!texte.contains("images"), "{texte}");
        // `classique = false` n'est pas écrit.
        assert_eq!(texte.matches("classique").count(), 1, "{texte}");
    }

    #[test]
    fn un_champ_inconnu_est_refuse() {
        let texte = "format = 1\ncree = 0\nmachine = \"a\"\ninconnu = 2\n\n[systeme]\nid = \"arch\"\narchitecture = \"x86_64\"\n";
        assert!(Manifeste::depuis_toml(texte).is_err());
    }

    #[test]
    fn les_chemins_du_dossier_personnel_s_ecrivent_avec_un_tilde() {
        let home = Path::new("/home/ana");
        assert_eq!(
            relatif_au_home(Path::new("/home/ana/projets/a"), home),
            "~/projets/a"
        );
        assert_eq!(relatif_au_home(home, home), "~");
        assert_eq!(relatif_au_home(Path::new("/srv/a"), home), "/srv/a");
    }
}

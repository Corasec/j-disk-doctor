//! Applications installées (E10, D-25, D-26) : paquets des gestionnaires,
//! jeux des lanceurs, logiciels installés à la main. Lecture seule : rien
//! n'est lancé ni modifié ici. Chaque appli dit **comment elle a été
//! reconnue** et **par quelle méthode** elle s'enlève.
//!
//! Les fichiers du système sont lus sous `Sources::racine` (`/` en vrai,
//! un dossier jetable dans les tests) ; seuls rpm et nix-env sont
//! interrogés par leur ligne de commande, faute de fichiers lisibles.

pub mod bibliotheque;
pub mod homebrew;
pub mod jeux;
pub mod lanceurs;
pub mod macos;
pub mod manuelles;
pub mod paquets;
pub mod plist;
pub mod proprietaires;
pub mod restes;
pub mod vdf;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use crate::regles::Environnement;
use crate::risque::Risque;
use crate::textes::{LanceurJeux, t};

/// D'où vient une appli : décide de la méthode pour l'enlever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origine {
    Dpkg,
    Rpm,
    Pacman,
    Apk,
    /// Gentoo.
    Portage,
    /// Void.
    Xbps,
    /// Un paquet ajouté à l'image d'un système atomique (Fedora
    /// Silverblue, Kinoite, Bazzite…) par `rpm-ostree install`.
    RpmOstree,
    Snap,
    /// `systeme` : installation de tout le système (`/var/lib/flatpak`),
    /// sinon celle de l'utilisateur.
    Flatpak {
        systeme: bool,
    },
    Nix,
    /// Une formule Homebrew (`Cellar`), sur macOS ou Linux (D-112).
    Homebrew,
    /// Un cask Homebrew (`Caskroom`) : souvent une appli `.app` sur macOS.
    HomebrewCask,
    /// Une appli macOS de l'App Store (reçu dans `Contents/_MASReceipt`).
    AppStore,
    /// Une appli macOS sans gestionnaire : glissée dans `/Applications` ou
    /// installée par un paquet `.pkg`.
    AppMac,
    Steam,
    Lutris,
    Heroic,
    Bottles,
    Wine,
    Itch,
    Minecraft,
    /// Installée à la main : dossier, AppImage, exécutable.
    Manuelle,
    /// Ce qu'un jeu Steam désinstallé a laissé : son préfixe Proton
    /// (`compatdata/<id>`) et son cache de shaders (`shadercache/<id>`).
    RestesSteam,
    /// Dossiers de configuration, de cache ou de données qu'aucune appli
    /// installée ne réclame (E3-6, partie C).
    Reste,
}

impl Origine {
    /// Le nom court affiché dans la colonne « Origine » : le nom du
    /// gestionnaire ou du lanceur, ou un mot traduit (« à la main »).
    pub fn nom(self) -> &'static str {
        if let Some(mot) = crate::textes::t().origine(self) {
            return mot;
        }
        match self {
            Origine::Dpkg => "apt",
            Origine::Rpm => "rpm",
            Origine::Pacman => "pacman",
            Origine::Apk => "apk",
            Origine::Portage => "portage",
            Origine::Xbps => "xbps",
            Origine::RpmOstree => "rpm-ostree",
            Origine::Snap => "snap",
            Origine::Flatpak { .. } => "flatpak",
            Origine::Nix => "nix",
            Origine::Homebrew => "brew",
            Origine::HomebrewCask => "brew cask",
            Origine::AppStore => "App Store",
            Origine::Steam => "Steam",
            Origine::Lutris => "Lutris",
            Origine::Heroic => "Heroic",
            Origine::Bottles => "Bottles",
            Origine::Wine => "Wine",
            Origine::Itch => "itch",
            Origine::Minecraft => "Minecraft",
            Origine::Manuelle | Origine::AppMac | Origine::RestesSteam | Origine::Reste => "?",
        }
    }

    /// S'enlève-t-elle par le panier (corbeille), faute de gestionnaire ?
    pub fn par_corbeille(self) -> bool {
        matches!(
            self,
            Origine::Wine
                | Origine::Minecraft
                | Origine::Manuelle
                | Origine::RestesSteam
                | Origine::Reste
        )
    }
}

/// Ce qu'est une trace : se compare comme une clé, s'affiche traduite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nature {
    Configuration,
    Cache,
    Donnees,
    /// Un dossier caché du dossier personnel (`~/.gimp`).
    DossierCache,
    DonneesSnap,
    DonneesFlatpak,
    /// Le fichier `.desktop` de l'utilisateur qui lance l'appli.
    Lanceur,
    CacheShaders,
    /// Le dossier (ou fichier) de l'appli elle-même, au panier.
    DossierAppli,
    /// macOS : l'état des fenêtres rouvertes au lancement
    /// (`~/Library/Saved Application State`).
    EtatFenetres,
    /// macOS : les journaux (`~/Library/Logs`).
    Journaux,
    /// macOS : cookies et stockage des pages web de l'appli
    /// (`HTTPStorages`, `WebKit`).
    DonneesWeb,
    /// macOS : une tâche de fond lancée à l'ouverture de la session
    /// (`~/Library/LaunchAgents`).
    TacheDeFond,
    /// macOS : le conteneur d'une appli isolée, qui garde tout d'elle
    /// (`~/Library/Containers`).
    ConteneurMac,
}

impl Nature {
    pub fn libelle(self) -> &'static str {
        crate::textes::t().nature(self)
    }
}

/// Un fichier ou dossier lié à une appli, hors de son dossier : sa
/// configuration, son cache, ses données, son lanceur (E10-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub chemin: PathBuf,
    pub taille: u64,
    pub risque: Risque,
    /// Ce que c'est : configuration, cache…
    pub nature: Nature,
}

/// Une application, un jeu ou un logiciel installé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appli {
    /// Le nom affiché : celui du lanceur s'il y en a un.
    pub nom: String,
    /// L'identifiant pour le gestionnaire : nom du paquet, du snap,
    /// identifiant flatpak, numéro Steam, dossier…
    pub id: String,
    pub origine: Origine,
    pub version: Option<String>,
    /// Place occupée (déclarée par le gestionnaire, ou mesurée).
    pub taille: u64,
    /// Installation manuelle dont la taille n'est pas encore mesurée
    /// (`taille` vaut alors 0) : la mesure parcourt tout le dossier, et
    /// prend plusieurs secondes à froid pour un gros `/opt` (AUDIT L6-7).
    pub taille_a_venir: bool,
    /// Le dossier (ou fichier) installé, s'il est connu.
    pub chemin: Option<PathBuf>,
    /// Le nom du lanceur du menu, s'il y en a un (sur macOS : le nom de
    /// l'appli `.app`, qui est son propre lanceur).
    pub lanceur: Option<String>,
    /// macOS : l'identifiant du bundle (`com.exemple.lecteur`), qui nomme
    /// ses réglages et ses données dans `~/Library`.
    pub bundle: Option<String>,
    /// Installée à la demande de l'utilisateur (pas comme dépendance).
    /// `true` quand le gestionnaire ne le dit pas.
    pub demande: bool,
    /// Comment elle a été reconnue.
    pub raison: String,
    /// Une précision : anciennes révisions d'un snap, outil de Steam…
    pub note: Option<String>,
    /// Dernière partie (date Unix), quand le lanceur la note (Steam, Lutris).
    pub derniere_partie: Option<i64>,
    /// Pour un reste : la modification la plus récente de son contenu.
    pub modifie: Option<i64>,
    pub traces: Vec<Trace>,
}

impl Appli {
    /// Une appli minimale ; les champs optionnels se remplissent ensuite.
    pub fn nouvelle(nom: &str, id: &str, origine: Origine, raison: String) -> Self {
        Self {
            nom: nom.to_string(),
            id: id.to_string(),
            origine,
            version: None,
            taille: 0,
            taille_a_venir: false,
            chemin: None,
            lanceur: None,
            bundle: None,
            demande: true,
            raison,
            note: None,
            derniere_partie: None,
            modifie: None,
            traces: Vec::new(),
        }
    }

    pub fn taille_traces(&self) -> u64 {
        self.traces.iter().map(|t| t.taille).sum()
    }
}

/// Où lire : la racine du système, le dossier personnel (et les dossiers
/// XDG), le `PATH` pour les rares commandes.
#[derive(Debug, Clone)]
pub struct Sources {
    pub racine: PathBuf,
    pub env: Environnement,
    pub path: OsString,
}

/// La racine du système à lire : `/`, ou le faux système désigné par
/// `JDD_RACINE_SYSTEME` (essais : `scripts/essai-terminal.sh`, snapshot),
/// comme `JDD_RACINE_SCAN` pour le scan.
pub fn racine_systeme() -> PathBuf {
    std::env::var_os("JDD_RACINE_SYSTEME")
        .filter(|r| !r.is_empty())
        .map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

impl Sources {
    /// Un chemin du système, sous la racine.
    pub fn sys(&self, chemin: &str) -> PathBuf {
        self.racine.join(chemin.trim_start_matches('/'))
    }

    /// Le chemin réel correspondant à un chemin lu sous la racine (pour
    /// comparer avec ce que disent les bases des gestionnaires).
    pub fn reel(&self, chemin: &Path) -> PathBuf {
        match chemin.strip_prefix(&self.racine) {
            Ok(reste) if self.racine != Path::new("/") => Path::new("/").join(reste),
            _ => chemin.to_path_buf(),
        }
    }
}

/// Tout l'inventaire, par sous-onglet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventaire {
    pub paquets: Vec<Appli>,
    pub jeux: Vec<Appli>,
    pub manuelles: Vec<Appli>,
    /// Restes d'applis désinstallées (E3-6, partie C).
    pub restes: Vec<Appli>,
    /// Ce qui n'a pas pu être lu (une base illisible…), en clair.
    pub avertissements: Vec<String>,
    /// Les gestionnaires de paquets trouvés sur la machine.
    pub gestionnaires: Vec<&'static str>,
}

/// Lit tout. Peut prendre quelques secondes (tailles mesurées) : à lancer
/// dans un autre fil. Les restes sont jugés avec les règles intégrées.
pub fn inventorier(sources: &Sources) -> Inventaire {
    inventorier_avec(sources, &crate::regles::Regles::integrees(&sources.env))
}

/// Comme [`inventorier`], avec les règles chargées (celles de
/// l'utilisateur comprises) pour écarter des restes ce qu'elles expliquent.
pub fn inventorier_avec(sources: &Sources, regles: &crate::regles::Regles) -> Inventaire {
    let mut inventaire = inventorier_sans_mesure(sources, regles);
    for liste in [&mut inventaire.paquets, &mut inventaire.manuelles] {
        for appli in liste.iter_mut().filter(|a| a.taille_a_venir) {
            appli.taille = mesurer_manuelle(appli);
            appli.taille_a_venir = false;
        }
        trier(liste);
    }
    inventaire
}

/// Comme [`inventorier_avec`], sans mesurer les installations manuelles
/// ni les applis macOS et Homebrew (`taille_a_venir`) : tout le reste est
/// prêt en une fraction de seconde, leur mesure peut durer (AUDIT L6-7).
/// Les mesurer ensuite une à une avec [`mesurer_manuelle`], puis les
/// [`trier`].
pub fn inventorier_sans_mesure(sources: &Sources, regles: &crate::regles::Regles) -> Inventaire {
    let lanceurs = lanceurs::tous(sources);
    let mut inventaire = Inventaire::default();
    let mut installes = restes::Installes::default();
    let bases = paquets::lire(sources, &lanceurs, &mut inventaire, &mut installes);
    for lanceur in &lanceurs {
        installes.ajouter(&lanceur.nom);
        for nom in lanceur.programme.iter().chain(&lanceur.classe) {
            // `Exec=/opt/appli-a/bin/appli-a` : le nom du programme.
            installes.ajouter(
                &Path::new(nom)
                    .file_name()
                    .map_or_else(|| nom.clone(), |n| n.to_string_lossy().into_owned()),
            );
        }
    }
    installes.ajouter_path(&sources.path);
    inventaire.jeux = jeux::lire(sources, &mut inventaire.avertissements);
    inventaire.manuelles = manuelles::lire_sans_mesure(sources, &lanceurs, &bases);
    let repertoire = Repertoire::lire(&sources.env);
    for appli in inventaire
        .paquets
        .iter_mut()
        .chain(&mut inventaire.jeux)
        .chain(&mut inventaire.manuelles)
    {
        let autres = traces(sources, &repertoire, appli);
        appli.traces.extend(autres);
    }
    let applis: Vec<&Appli> = inventaire
        .paquets
        .iter()
        .chain(&inventaire.jeux)
        .chain(&inventaire.manuelles)
        .collect();
    for appli in &applis {
        installes.ajouter(&appli.id);
        installes.ajouter(&appli.nom);
        if let Some(bundle) = &appli.bundle {
            installes.ajouter_bundle(bundle);
        }
    }
    if sources.env.systeme == crate::plateforme::Systeme::Mac {
        macos::installes_du_systeme(sources, &mut installes);
    }
    inventaire.restes = restes::trouver(&repertoire, &applis, &installes, regles);
    for liste in [
        &mut inventaire.paquets,
        &mut inventaire.jeux,
        &mut inventaire.manuelles,
    ] {
        trier(liste);
    }
    inventaire
}

/// Trie une liste d'applis : la plus lourde d'abord, puis par nom.
pub fn trier(liste: &mut [Appli]) {
    liste.sort_by(|a, b| b.taille.cmp(&a.taille).then(a.nom.cmp(&b.nom)));
}

/// La taille d'une installation manuelle, d'une appli macOS ou d'un
/// logiciel Homebrew : tout son dossier (ou son fichier), parcouru. Lent à
/// froid pour un gros dossier.
pub fn mesurer_manuelle(appli: &Appli) -> u64 {
    appli.chemin.as_deref().map_or(0, taille)
}

/// Comment enlever une appli (E10-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Methode {
    /// La commande officielle du gestionnaire (avec `sudo` en tête si elle
    /// demande les droits d'administration).
    Commande(Vec<String>),
    /// Depuis le lanceur du jeu : le texte dit comment.
    Lanceur(String),
    /// Le dossier (ou fichier) à la corbeille, par le panier.
    Corbeille,
    /// macOS : l'appli montrée dans le Finder, à glisser dans la Corbeille
    /// (D-112).
    Finder,
}

impl Methode {
    pub fn texte(&self) -> String {
        match self {
            Methode::Commande(arguments) => crate::commande::texte_shell(arguments),
            Methode::Lanceur(texte) => texte.clone(),
            Methode::Corbeille => crate::textes::t().par_le_panier().into(),
            Methode::Finder => crate::textes::t().par_le_finder().into(),
        }
    }
}

/// La méthode pour enlever cette appli. `path` sert à choisir l'outil
/// présent (apt ou dpkg, dnf, zypper ou yum…).
pub fn methode(appli: &Appli, path: &std::ffi::OsStr) -> Methode {
    let present = |p: &str| crate::commande::trouver(p, path).is_some();
    let commande = |mots: &[&str]| {
        let mut arguments: Vec<String> = mots.iter().map(|m| m.to_string()).collect();
        arguments.push(appli.id.clone());
        Methode::Commande(arguments)
    };
    match appli.origine {
        Origine::Dpkg if present("apt-get") || present("apt") => {
            commande(&["sudo", "apt", "remove"])
        }
        Origine::Dpkg => commande(&["sudo", "dpkg", "--remove"]),
        Origine::Rpm => {
            let outil = ["dnf", "zypper", "yum"].into_iter().find(|o| present(o));
            match outil {
                Some(o) => commande(&["sudo", o, "remove"]),
                None => commande(&["sudo", "rpm", "-e"]),
            }
        }
        Origine::Pacman => commande(&["sudo", "pacman", "-R"]),
        Origine::Apk => commande(&["sudo", "apk", "del"]),
        // `--depclean` refuse de retirer un paquet dont un autre dépend.
        Origine::Portage => commande(&["sudo", "emerge", "--depclean"]),
        Origine::Xbps => commande(&["sudo", "xbps-remove"]),
        Origine::RpmOstree => commande(&["sudo", "rpm-ostree", "uninstall"]),
        Origine::Snap => commande(&["sudo", "snap", "remove"]),
        Origine::Flatpak { systeme: true } => commande(&["flatpak", "uninstall", "--system"]),
        Origine::Flatpak { systeme: false } => commande(&["flatpak", "uninstall", "--user"]),
        Origine::Nix if appli.raison.contains("nix-env") => commande(&["nix-env", "--uninstall"]),
        Origine::Nix => commande(&["nix", "profile", "remove"]),
        // Jamais `sudo` : Homebrew refuse de tourner en root.
        Origine::Homebrew => commande(&["brew", "uninstall"]),
        Origine::HomebrewCask => commande(&["brew", "uninstall", "--cask"]),
        Origine::AppStore | Origine::AppMac => Methode::Finder,
        Origine::Steam => Methode::Lanceur(t().dans_steam(&appli.id)),
        Origine::Lutris => Methode::Lanceur(t().dans_le_lanceur(LanceurJeux::Lutris).into()),
        Origine::Heroic => Methode::Lanceur(t().dans_le_lanceur(LanceurJeux::Heroic).into()),
        Origine::Bottles => Methode::Lanceur(t().dans_le_lanceur(LanceurJeux::Bottles).into()),
        Origine::Itch => Methode::Lanceur(t().dans_le_lanceur(LanceurJeux::Itch).into()),
        Origine::Wine
        | Origine::Minecraft
        | Origine::Manuelle
        | Origine::RestesSteam
        | Origine::Reste => Methode::Corbeille,
    }
}

/// Ce que `x` fait pour une appli (D-35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Desinstallation {
    /// La commande officielle, à confirmer puis lancer dans le terminal.
    Commande(crate::commande::Demande),
    /// Steam s'ouvre sur sa propre demande de confirmation.
    Steam(crate::ouvrir::Ouverture),
    /// Rien à lancer : le texte dit comment faire (autre lanceur).
    Indication(String),
    /// Par le panier : Espace.
    Panier,
    /// macOS : le Finder s'ouvre sur l'appli, à glisser dans la Corbeille.
    Finder(crate::ouvrir::Ouverture),
}

/// Prépare la désinstallation d'une appli, ou dit pourquoi elle ne peut
/// pas être lancée. Mêmes garde-fous que pour les règles (S-10) : pas de
/// shell, un programme trouvé dans le `PATH` ; un identifiant qui pourrait
/// passer pour une option (`-…`) ou contient un caractère de contrôle
/// n'est jamais lancé. `donnees` : `~/.local/share` (où vit un flatpak de
/// l'utilisateur, pour mesurer l'espace rendu).
pub fn desinstallation(
    appli: &Appli,
    path: &std::ffi::OsStr,
    donnees: &Path,
    graphique: bool,
) -> Result<Desinstallation, String> {
    let inhabituel = appli.id.is_empty()
        || appli.id.starts_with('-')
        || crate::commande::caractere_interdit(&appli.id).is_some();
    match methode(appli, path) {
        Methode::Corbeille => Ok(Desinstallation::Panier),
        Methode::Lanceur(_) if appli.origine == Origine::Steam => {
            crate::ouvrir::desinstaller_steam(&appli.id, path, graphique)
                .map(Desinstallation::Steam)
        }
        Methode::Lanceur(texte) => Ok(Desinstallation::Indication(texte)),
        Methode::Finder => {
            let chemin = appli
                .chemin
                .as_deref()
                .ok_or_else(|| t().n_existe_plus_nom(&appli.nom))?;
            crate::ouvrir::preparer(
                chemin,
                crate::ouvrir::Mode::MontrerDansLeDossier,
                path,
                graphique,
            )
            .map(Desinstallation::Finder)
        }
        Methode::Commande(_) if inhabituel => Err(t().identifiant_inhabituel().into()),
        Methode::Commande(arguments) => {
            let programme = crate::commande::verifier_programme(&arguments, Some(path))?;
            // Où mesurer l'espace rendu : la partition du gestionnaire.
            let lieu = match appli.origine {
                Origine::Flatpak { systeme: false } => donnees.join("flatpak"),
                Origine::Nix => PathBuf::from("/nix"),
                // Le dossier Homebrew : `<préfixe>/Cellar/<nom>`.
                Origine::Homebrew => appli
                    .chemin
                    .as_deref()
                    .and_then(|c| c.parent()?.parent())
                    .map_or_else(|| PathBuf::from("/"), Path::to_path_buf),
                _ => PathBuf::from("/"),
            };
            Ok(Desinstallation::Commande(crate::commande::Demande {
                nom: t().desinstaller_appli(&appli.nom),
                programme,
                on_perd: t().on_perd_appli(&appli.nom, &appli.id, appli.origine.nom()),
                arguments,
                chemin: lieu,
                taille_estimee: appli.taille,
                reinstaller: None,
            }))
        }
    }
}

/// Une trace part-elle d'office avec le dossier de l'appli (D-35) ? Oui
/// pour un cache ● et pour le lanceur du menu (inutile sans l'appli) ;
/// jamais pour la configuration ni les données ▲.
pub fn part_d_office(trace: &Trace) -> bool {
    trace.risque == Risque::Regenerable || trace.nature == Nature::Lanceur
}

/// Ce qui part au panier quand on choisit une appli qui s'enlève par la
/// corbeille (D-35) : son dossier, son lanceur du menu et ses caches ●.
/// Configuration et données (▲) ne partent jamais d'office : elles se
/// cochent une à une. Vide pour une appli qui a son gestionnaire.
pub fn d_office(appli: &Appli) -> Vec<Trace> {
    if !appli.origine.par_corbeille() {
        return Vec::new();
    }
    let mut pieces = Vec::new();
    if let Some(chemin) = &appli.chemin {
        // Un reste Steam fait du seul cache de shaders se régénère.
        let shaders = appli.origine == Origine::RestesSteam
            && chemin
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|n| n == "shadercache");
        pieces.push(Trace {
            chemin: chemin.clone(),
            taille: appli.taille,
            risque: if shaders {
                Risque::Regenerable
            } else {
                Risque::AVerifier
            },
            nature: if shaders {
                Nature::CacheShaders
            } else {
                Nature::DossierAppli
            },
        });
    }
    pieces.extend(appli.traces.iter().filter(|t| part_d_office(t)).cloned());
    pieces
}

/// Place occupée par un fichier ou un dossier et tout son contenu, sans
/// suivre de lien ni changer de disque.
pub fn taille(chemin: &Path) -> u64 {
    restes::mesurer(chemin).0
}

/// Un nom réduit à ses lettres et chiffres, en minuscules : `Google
/// Chrome`, `google-chrome` et `GoogleChrome` se rejoignent.
pub(crate) fn reduit(nom: &str) -> String {
    nom.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Les noms (réduits) sous lesquels une appli range ses traces :
/// identifiant, nom affiché, lanceur, dernier morceau d'un identifiant
/// flatpak (`org.gimp.GIMP` → `gimp`). Jamais moins de 3 caractères.
fn noms_de_traces(appli: &Appli) -> Vec<String> {
    let mut noms = vec![appli.id.as_str(), appli.nom.as_str()];
    noms.extend(appli.lanceur.as_deref());
    noms.extend(appli.id.rsplit('.').next());
    let mut tous: Vec<String> = Vec::new();
    for n in noms.into_iter().map(reduit) {
        if n.chars().count() >= 3 && !tous.contains(&n) {
            tous.push(n);
        }
    }
    tous
}

/// Le nom d'un dossier correspond-il à l'un des noms ? Égal (une fois
/// réduit), ou suivi d'un numéro de version (`AndroidStudio2024.2`).
fn correspond(dossier: &str, noms: &[String]) -> bool {
    let d = reduit(dossier);
    noms.iter().any(|n| {
        d == *n
            || dossier
                .to_lowercase()
                .replace([' ', '-', '_'], "")
                .strip_prefix(n.as_str())
                .is_some_and(|reste| {
                    reste.starts_with(|c: char| c.is_ascii_digit())
                        && reste.chars().all(|c| c.is_ascii_digit() || c == '.')
                })
    })
}

/// Les entrées où chercher les traces, lues une fois pour toutes les
/// applis : premier niveau de la configuration, du cache et des données,
/// et le niveau dessous (dossiers d'éditeur : `~/.config/Google/…`) ;
/// dossiers cachés du dossier personnel.
#[derive(Debug, Default)]
pub struct Repertoire {
    /// (chemin, nom, profondeur, risque, nature)
    entrees: Vec<(PathBuf, String, usize, Risque, Nature)>,
    /// macOS : les entrées de `~/Library` (D-113) ; vide ailleurs.
    bibliotheque: Vec<bibliotheque::Entree>,
}

impl Repertoire {
    pub fn lire(env: &Environnement) -> Self {
        let mut entrees = Vec::new();
        let noms = |d: &Path| -> Vec<(PathBuf, String)> {
            fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| (e.path(), e.file_name().to_string_lossy().into_owned()))
                .collect()
        };
        for (base, risque, nature) in [
            (&env.config, Risque::AVerifier, Nature::Configuration),
            (&env.cache, Risque::Regenerable, Nature::Cache),
            (&env.donnees, Risque::AVerifier, Nature::Donnees),
        ] {
            for (chemin, nom) in noms(base) {
                // Un niveau plus bas : seulement dans un vrai dossier.
                if chemin.is_dir() && !chemin.is_symlink() {
                    for (sous, sous_nom) in noms(&chemin) {
                        entrees.push((sous, sous_nom, 2, risque, nature));
                    }
                }
                entrees.push((chemin, nom, 1, risque, nature));
            }
        }
        for (chemin, nom) in noms(&env.home) {
            if let Some(cache) = nom.strip_prefix('.') {
                entrees.push((
                    chemin,
                    cache.to_string(),
                    1,
                    Risque::AVerifier,
                    Nature::DossierCache,
                ));
            }
        }
        let bibliotheque = if env.systeme == crate::plateforme::Systeme::Mac {
            bibliotheque::lire(&env.home)
        } else {
            Vec::new()
        };
        Self {
            entrees,
            bibliotheque,
        }
    }
}

/// Les traces d'une appli : dossiers de configuration, de cache et de
/// données à son nom ; données propres aux snaps et aux flatpaks ; sur
/// macOS, ce que `~/Library` range sous son identifiant ou son nom
/// ([`bibliotheque::appartient`]). Les jeux gardent leurs traces dans leur
/// dossier ou leur préfixe : rien ici.
pub fn traces(sources: &Sources, repertoire: &Repertoire, appli: &Appli) -> Vec<Trace> {
    let env = &sources.env;
    let mut traces: Vec<Trace> = Vec::new();
    let mut ajouter = |chemin: PathBuf, risque: Risque, nature: Nature| {
        let deja = traces.iter().any(|t| t.chemin == chemin);
        let dans_l_appli = appli.chemin.as_ref().is_some_and(|c| chemin.starts_with(c));
        if !deja && !dans_l_appli && chemin.symlink_metadata().is_ok() {
            traces.push(Trace {
                taille: taille(&chemin),
                chemin,
                risque,
                nature,
            });
        }
    };
    match appli.origine {
        Origine::Snap => ajouter(
            env.home.join("snap").join(&appli.id),
            Risque::AVerifier,
            Nature::DonneesSnap,
        ),
        Origine::Flatpak { .. } => ajouter(
            env.home.join(".var/app").join(&appli.id),
            Risque::AVerifier,
            Nature::DonneesFlatpak,
        ),
        _ => {}
    }
    let jeu = matches!(
        appli.origine,
        Origine::Steam
            | Origine::Lutris
            | Origine::Heroic
            | Origine::Bottles
            | Origine::Wine
            | Origine::Itch
            | Origine::Minecraft
            | Origine::RestesSteam
            | Origine::Reste
    );
    if !jeu {
        let noms = noms_de_traces(appli);
        // Plus bas qu'au premier niveau : seulement les noms assez longs
        // pour ne pas se confondre (« code » ne cherche pas partout).
        let longs: Vec<String> = noms
            .iter()
            .filter(|n| n.chars().count() >= 6)
            .cloned()
            .collect();
        for (chemin, nom, profondeur, risque, nature) in &repertoire.entrees {
            let candidats = if *profondeur == 1 { &noms } else { &longs };
            if correspond(nom, candidats) {
                ajouter(chemin.clone(), *risque, *nature);
            }
        }
        for entree in &repertoire.bibliotheque {
            if bibliotheque::appartient(entree, appli) {
                ajouter(entree.chemin.clone(), entree.risque, entree.nature);
            }
        }
    }
    traces
}

/// Le texte d'un fichier, borné : une base ou un manifeste démesuré n'est
/// pas lu en entier.
pub(crate) fn lire_texte(chemin: &Path, maximum: u64) -> Option<String> {
    use std::io::Read;
    let mut texte = String::new();
    fs::File::open(chemin)
        .ok()?
        .take(maximum)
        .read_to_string(&mut texte)
        .ok()?;
    Some(texte)
}

/// Lance un programme sans shell et rend sa sortie, ou `None` s'il échoue
/// ou dépasse 60 secondes (il est alors arrêté).
pub(crate) fn executer(programme: &Path, arguments: &[&str]) -> Option<String> {
    let mut commande = std::process::Command::new(programme);
    commande.args(arguments);
    let s = crate::externe::interroger(&mut commande, std::time::Duration::from_secs(60)).ok()?;
    s.statut
        .success()
        .then(|| String::from_utf8_lossy(&s.sortie).into_owned())
}

//! Les outils de développement installés (E5-3 à E5-7, maquette 6a) : les
//! versions de Node, Python, Java, du SDK Android, de Gradle, Rust, Go,
//! Ruby, Flutter, .NET… posées par leurs gestionnaires de versions.
//!
//! Tout vient de l'index (tailles, dates) : une version installée est un
//! dossier à un emplacement connu (`~/.nvm/versions/node/*`). Seuls quelques
//! petits fichiers sont lus sur le disque pour savoir quelle version est
//! celle **par défaut** (`~/.pyenv/version`…). Rien n'est lancé.
//!
//! La table [`GESTIONNAIRES`] couvre large (D-23) : les gestionnaires que
//! l'utilisateur n'a pas ne trouvent simplement rien. Pour en ajouter un : une
//! entrée de plus, et un test.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use super::projets::Projet;
use super::reperes::Reperes;
use crate::caches::developper;
use crate::index::Index;
use crate::panier::Identite;
use crate::regles::Environnement;
use crate::regles::motif::Motif;

/// Un gestionnaire de versions et l'endroit où il les range.
pub struct Gestionnaire {
    /// L'outil (« Node »). `None` : le premier `*` du motif le donne
    /// (`~/.asdf/installs/*/*` : `nodejs`, `python`…).
    pub outil: Option<&'static str>,
    pub nom: &'static str,
    /// Les dossiers de versions ; chaque `*` restant donne une partie de la
    /// version. `@sdk/` : chaque racine du SDK Android trouvée.
    pub motifs: &'static [&'static str],
    /// Le nom affiché, `{v}` étant la version (`platforms;{v}`).
    pub libelle: &'static str,
    /// La commande officielle de désinstallation, en liste d'arguments
    /// (`{v}` : la version, `{o}` : l'outil tel que le nomme le
    /// gestionnaire). Vide : pas de commande, le dossier peut partir à la
    /// corbeille.
    pub desinstaller: &'static [&'static str],
    /// La commande officielle qui la réinstalle (E5-12), mêmes `{v}` et
    /// `{o}`. Vide : pas de commande sûre (un environnement conda, un
    /// émulateur Android perdent leur contenu).
    pub reinstaller: &'static [&'static str],
    /// Les noms de dossiers qui sont bien des versions.
    pub filtre: fn(&str) -> bool,
    /// Les versions par défaut, lues dans les fichiers du gestionnaire
    /// (`outil` : tel que le nomme le gestionnaire).
    pub defaut: fn(&Environnement, &str) -> Vec<String>,
    /// Installé par le système (paquets de la distribution) : à
    /// désinstaller avec le gestionnaire de paquets, jamais à la corbeille.
    pub systeme: bool,
}

/// Tous les noms sont des versions, sauf les liens habituels (`current`).
fn tout(nom: &str) -> bool {
    !matches!(nom, "current" | "default" | "latest" | "system")
}

/// Les noms qui commencent par un chiffre (`8.5`, pas `modules-2`).
fn chiffre(nom: &str) -> bool {
    nom.starts_with(|c: char| c.is_ascii_digit())
}

fn aucun(_: &Environnement, _: &str) -> Vec<String> {
    Vec::new()
}

/// La première ligne non vide d'un petit fichier.
fn lire_ligne(chemin: &Path) -> Option<String> {
    let texte = std::fs::read_to_string(chemin).ok()?;
    texte
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
}

/// nvm : `alias/default` contient `18`, `v18.20.5` ou `node` ; on renvoie
/// un préfixe (voir [`est_defaut`]).
fn defaut_nvm(env: &Environnement, _: &str) -> Vec<String> {
    [env.home.join(".nvm"), env.config.join("nvm")]
        .iter()
        .filter_map(|d| lire_ligne(&d.join("alias/default")))
        .filter_map(|alias| prefixe_nvm(&alias))
        .collect()
}

/// `18` → `v18.`, `v18.20.5` → `v18.20.5`, `node` / `stable` → `v` (la plus
/// récente). Un alias `lts/*` n'est pas résolu.
pub fn prefixe_nvm(alias: &str) -> Option<String> {
    let alias = alias.trim();
    if matches!(alias, "node" | "stable") {
        return Some("v".into());
    }
    let nu = alias.strip_prefix('v').unwrap_or(alias);
    if nu.is_empty() || !nu.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // `18` couvre `v18.x.y` ; `18.20.5` est exact.
    if nu.matches('.').count() < 2 {
        Some(format!("v{nu}."))
    } else {
        Some(format!("v{nu}"))
    }
}

fn defaut_pyenv(env: &Environnement, _: &str) -> Vec<String> {
    std::fs::read_to_string(env.home.join(".pyenv/version"))
        .map(|t| t.split_whitespace().map(String::from).collect())
        .unwrap_or_default()
}

fn defaut_rustup(env: &Environnement, _: &str) -> Vec<String> {
    let rustup = env
        .outil("RUSTUP_HOME")
        .unwrap_or_else(|| env.home.join(".rustup"));
    let Ok(texte) = std::fs::read_to_string(rustup.join("settings.toml")) else {
        return Vec::new();
    };
    texte
        .lines()
        .filter_map(|l| l.trim().strip_prefix("default_toolchain"))
        .filter_map(|reste| reste.split('"').nth(1))
        .map(String::from)
        .collect()
}

/// SDKMAN : `candidates/<outil>/current` est un lien vers la version.
fn defaut_sdkman(env: &Environnement, outil: &str) -> Vec<String> {
    let lien = env
        .home
        .join(".sdkman/candidates")
        .join(outil)
        .join("current");
    std::fs::read_link(lien)
        .ok()
        .and_then(|cible| cible.file_name().map(|n| n.to_string_lossy().into_owned()))
        .into_iter()
        .collect()
}

/// fnm : `aliases/default` pointe vers `node-versions/<version>/installation`.
fn defaut_fnm(env: &Environnement, _: &str) -> Vec<String> {
    [env.donnees.join("fnm"), env.home.join(".fnm")]
        .iter()
        .filter_map(|d| std::fs::read_link(d.join("aliases/default")).ok())
        .filter_map(|cible| {
            let noms: Vec<String> = cible
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            let i = noms.iter().position(|n| n == "node-versions")?;
            noms.get(i + 1).cloned()
        })
        .collect()
}

/// asdf : `~/.tool-versions`, lignes `nodejs 18.20.5`.
fn defaut_asdf(env: &Environnement, outil: &str) -> Vec<String> {
    let Ok(texte) = std::fs::read_to_string(env.home.join(".tool-versions")) else {
        return Vec::new();
    };
    texte
        .lines()
        .filter_map(|l| {
            let mut mots = l.split_whitespace();
            (mots.next() == Some(outil)).then(|| mots.map(String::from).collect::<Vec<_>>())
        })
        .flatten()
        .collect()
}

/// Les gestionnaires connus. Les motifs couvrent les emplacements par défaut
/// et leurs variantes XDG.
pub const GESTIONNAIRES: &[Gestionnaire] = &[
    // --- Node (E5-3) ---
    Gestionnaire {
        outil: Some("Node"),
        nom: "nvm",
        motifs: &[
            "~/.nvm/versions/node/*",
            "$XDG_CONFIG_HOME/nvm/versions/node/*",
        ],
        libelle: "{v}",
        desinstaller: &["nvm", "uninstall", "{v}"],
        reinstaller: &["nvm", "install", "{v}"],
        filtre: tout,
        defaut: defaut_nvm,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Node"),
        nom: "fnm",
        motifs: &[
            "$XDG_DATA_HOME/fnm/node-versions/*",
            "~/.fnm/node-versions/*",
        ],
        libelle: "{v}",
        desinstaller: &["fnm", "uninstall", "{v}"],
        reinstaller: &["fnm", "install", "{v}"],
        filtre: tout,
        defaut: defaut_fnm,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Node"),
        nom: "volta",
        motifs: &["~/.volta/tools/image/node/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &["volta", "fetch", "node@{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Node"),
        nom: "n",
        motifs: &["~/n/n/versions/node/*", "/usr/local/n/versions/node/*"],
        libelle: "{v}",
        desinstaller: &["n", "rm", "{v}"],
        reinstaller: &["n", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Node"),
        nom: "nodenv",
        motifs: &["~/.nodenv/versions/*"],
        libelle: "{v}",
        desinstaller: &["nodenv", "uninstall", "{v}"],
        reinstaller: &["nodenv", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    // --- Python (E5-6) ---
    Gestionnaire {
        outil: Some("Python"),
        nom: "pyenv",
        motifs: &["~/.pyenv/versions/*"],
        libelle: "{v}",
        desinstaller: &["pyenv", "uninstall", "{v}"],
        reinstaller: &["pyenv", "install", "{v}"],
        filtre: tout,
        defaut: defaut_pyenv,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Python"),
        nom: "uv",
        motifs: &["$XDG_DATA_HOME/uv/python/*"],
        libelle: "{v}",
        desinstaller: &["uv", "python", "uninstall", "{v}"],
        reinstaller: &["uv", "python", "install", "{v}"],
        filtre: |n| n.starts_with("cpython") || n.starts_with("pypy") || n.starts_with("graalpy"),
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Python"),
        nom: "conda",
        motifs: &[
            "~/miniconda3/envs/*",
            "~/anaconda3/envs/*",
            "~/miniforge3/envs/*",
            "~/mambaforge/envs/*",
            "~/.conda/envs/*",
        ],
        libelle: "{v}",
        desinstaller: &["conda", "env", "remove", "-n", "{v}"],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Python"),
        nom: "pipx",
        motifs: &["$XDG_DATA_HOME/pipx/venvs/*", "~/.local/pipx/venvs/*"],
        libelle: "{v}",
        desinstaller: &["pipx", "uninstall", "{v}"],
        reinstaller: &["pipx", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Python"),
        nom: "poetry",
        motifs: &["$XDG_CACHE_HOME/pypoetry/virtualenvs/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Python"),
        nom: "pipenv",
        motifs: &["$XDG_DATA_HOME/virtualenvs/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    // --- Java et la JVM (E5-7) ---
    Gestionnaire {
        outil: None,
        nom: "SDKMAN",
        motifs: &["~/.sdkman/candidates/*/*"],
        libelle: "{v}",
        desinstaller: &["sdk", "uninstall", "{o}", "{v}"],
        reinstaller: &["sdk", "install", "{o}", "{v}"],
        filtre: tout,
        defaut: defaut_sdkman,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Java"),
        nom: "IDE, ~/.jdks",
        motifs: &["~/.jdks/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Java"),
        nom: "système",
        motifs: &["/usr/lib/jvm/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: true,
    },
    // --- Gradle (E5-5) ---
    Gestionnaire {
        outil: Some("Gradle"),
        nom: "wrapper",
        motifs: &["$GRADLE_USER_HOME/wrapper/dists/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Gradle"),
        nom: "caches",
        motifs: &["$GRADLE_USER_HOME/caches/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: chiffre,
        defaut: aucun,
        systeme: false,
    },
    // --- Android (E5-4) ---
    Gestionnaire {
        outil: Some("Android SDK"),
        nom: "sdkmanager",
        motifs: &["@sdk/platforms/*"],
        libelle: "platforms;{v}",
        desinstaller: &["sdkmanager", "--uninstall", "platforms;{v}"],
        reinstaller: &["sdkmanager", "--install", "platforms;{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Android SDK"),
        nom: "sdkmanager",
        motifs: &["@sdk/build-tools/*"],
        libelle: "build-tools;{v}",
        desinstaller: &["sdkmanager", "--uninstall", "build-tools;{v}"],
        reinstaller: &["sdkmanager", "--install", "build-tools;{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Android SDK"),
        nom: "sdkmanager",
        motifs: &["@sdk/system-images/*/*/*"],
        libelle: "system-images;{v}",
        desinstaller: &["sdkmanager", "--uninstall", "system-images;{v}"],
        reinstaller: &["sdkmanager", "--install", "system-images;{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Android SDK"),
        nom: "sdkmanager",
        motifs: &["@sdk/ndk/*"],
        libelle: "ndk;{v}",
        desinstaller: &["sdkmanager", "--uninstall", "ndk;{v}"],
        reinstaller: &["sdkmanager", "--install", "ndk;{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Android SDK"),
        nom: "sdkmanager",
        motifs: &["@sdk/cmake/*"],
        libelle: "cmake;{v}",
        desinstaller: &["sdkmanager", "--uninstall", "cmake;{v}"],
        reinstaller: &["sdkmanager", "--install", "cmake;{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Android SDK"),
        nom: "sdkmanager",
        motifs: &["@sdk/sources/*"],
        libelle: "sources;{v}",
        desinstaller: &["sdkmanager", "--uninstall", "sources;{v}"],
        reinstaller: &["sdkmanager", "--install", "sources;{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Android"),
        nom: "AVD",
        motifs: &["~/.android/avd/*", "$XDG_CONFIG_HOME/.android/avd/*"],
        libelle: "{v}",
        desinstaller: &["avdmanager", "delete", "avd", "-n", "{v}"],
        reinstaller: &[],
        filtre: |n| n.ends_with(".avd"),
        defaut: aucun,
        systeme: false,
    },
    // --- Rust ---
    Gestionnaire {
        outil: Some("Rust"),
        nom: "rustup",
        motifs: &["$RUSTUP_HOME/toolchains/*"],
        libelle: "{v}",
        desinstaller: &["rustup", "toolchain", "uninstall", "{v}"],
        reinstaller: &["rustup", "toolchain", "install", "{v}"],
        filtre: tout,
        defaut: defaut_rustup,
        systeme: false,
    },
    // --- Go ---
    Gestionnaire {
        outil: Some("Go"),
        nom: "golang.org/dl",
        motifs: &["~/sdk/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: |n| n.starts_with("go1"),
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Go"),
        nom: "goenv",
        motifs: &["~/.goenv/versions/*"],
        libelle: "{v}",
        desinstaller: &["goenv", "uninstall", "{v}"],
        reinstaller: &["goenv", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Go"),
        nom: "gvm",
        motifs: &["~/.gvm/gos/*"],
        libelle: "{v}",
        desinstaller: &["gvm", "uninstall", "{v}"],
        reinstaller: &["gvm", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    // --- Ruby ---
    Gestionnaire {
        outil: Some("Ruby"),
        nom: "rbenv",
        motifs: &["~/.rbenv/versions/*"],
        libelle: "{v}",
        desinstaller: &["rbenv", "uninstall", "{v}"],
        reinstaller: &["rbenv", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Ruby"),
        nom: "rvm",
        motifs: &["~/.rvm/rubies/*"],
        libelle: "{v}",
        desinstaller: &["rvm", "remove", "{v}"],
        reinstaller: &["rvm", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some("Ruby"),
        nom: "ruby-install",
        motifs: &["~/.rubies/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    // --- Flutter, .NET ---
    Gestionnaire {
        outil: Some("Flutter"),
        nom: "fvm",
        motifs: &["~/fvm/versions/*", "~/.fvm/versions/*"],
        libelle: "{v}",
        desinstaller: &["fvm", "remove", "{v}"],
        reinstaller: &["fvm", "install", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: Some(".NET"),
        nom: "dotnet",
        motifs: &["~/.dotnet/sdk/*"],
        libelle: "{v}",
        desinstaller: &[],
        reinstaller: &[],
        filtre: chiffre,
        defaut: aucun,
        systeme: false,
    },
    // --- Gestionnaires multi-langages ---
    Gestionnaire {
        outil: None,
        nom: "asdf",
        motifs: &["~/.asdf/installs/*/*"],
        libelle: "{v}",
        desinstaller: &["asdf", "uninstall", "{o}", "{v}"],
        reinstaller: &["asdf", "install", "{o}", "{v}"],
        filtre: tout,
        defaut: defaut_asdf,
        systeme: false,
    },
    Gestionnaire {
        outil: None,
        nom: "mise",
        motifs: &["$XDG_DATA_HOME/mise/installs/*/*"],
        libelle: "{v}",
        desinstaller: &["mise", "uninstall", "{o}@{v}"],
        reinstaller: &["mise", "install", "{o}@{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
    Gestionnaire {
        outil: None,
        nom: "proto",
        motifs: &["~/.proto/tools/*/*"],
        libelle: "{v}",
        desinstaller: &["proto", "uninstall", "{o}", "{v}"],
        reinstaller: &["proto", "install", "{o}", "{v}"],
        filtre: tout,
        defaut: aucun,
        systeme: false,
    },
];

/// Le nom affiché d'un outil tel que le nomme un gestionnaire (`nodejs`).
pub fn nom_outil(nom: &str) -> String {
    let connu = match nom {
        "node" | "nodejs" => "Node",
        "python" => "Python",
        "java" => "Java",
        "go" | "golang" => "Go",
        "ruby" => "Ruby",
        "rust" => "Rust",
        "gradle" => "Gradle",
        "maven" => "Maven",
        "kotlin" => "Kotlin",
        "scala" => "Scala",
        "sbt" => "sbt",
        "groovy" => "Groovy",
        "flutter" => "Flutter",
        "dart" => "Dart",
        "deno" => "Deno",
        "bun" => "Bun",
        "erlang" => "Erlang",
        "elixir" => "Elixir",
        "php" => "PHP",
        "dotnet" | "dotnet-core" => ".NET",
        "pnpm" => "pnpm",
        "yarn" => "Yarn",
        "terraform" => "Terraform",
        _ => "",
    };
    if !connu.is_empty() {
        return connu.into();
    }
    // Inconnu : la première lettre en majuscule.
    let mut lettres = nom.chars();
    match lettres.next() {
        Some(p) => p.to_uppercase().chain(lettres).collect(),
        None => String::new(),
    }
}

/// Les racines possibles du SDK Android : `$ANDROID_HOME`,
/// `$ANDROID_SDK_ROOT` (s'ils sont absolus), puis les emplacements
/// habituels (Android Studio, paquets des distributions).
pub fn racines_android(
    env: &Environnement,
    variable: impl Fn(&str) -> Option<String>,
) -> Vec<PathBuf> {
    let mut racines: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .iter()
        .filter_map(|v| variable(v))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect();
    racines.extend([
        env.home.join("Android/Sdk"),
        env.home.join("Android/sdk"),
        env.home.join(".android/sdk"),
        PathBuf::from("/opt/android-sdk"),
        PathBuf::from("/usr/lib/android-sdk"),
    ]);
    let mut vus = HashSet::new();
    racines.retain(|r| vus.insert(r.clone()));
    racines
}

/// Une version installée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installe {
    /// La version telle que la nomme le gestionnaire (`v18.20.5`).
    pub version: String,
    /// Le nom affiché (`platforms;android-34`).
    pub libelle: String,
    pub chemin: PathBuf,
    pub id: i64,
    pub identite: Identite,
    pub taille_disque: u64,
    pub plus_recent: i64,
    /// La version par défaut du gestionnaire.
    pub defaut: bool,
    /// La commande officielle pour la désinstaller.
    pub desinstaller: Vec<String>,
    /// La commande officielle pour la réinstaller (E5-12) ; vide si aucune.
    pub reinstaller: Vec<String>,
    /// Node : les paquets installés globalement avec cette version.
    pub globaux: Vec<String>,
    /// Les projets (indices dans la liste des projets) qu'elle peut servir
    /// (E5-9, [`super::besoins::croiser`]).
    pub utilisateurs: Vec<usize>,
    /// Image système Android : les émulateurs (AVD) qui l'utilisent.
    pub emulateurs: Vec<String>,
}

/// Un outil vu par un gestionnaire : « Node (nvm) » et ses versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groupe {
    pub outil: String,
    pub gestionnaire: String,
    pub systeme: bool,
    /// De la plus ancienne à la plus récente.
    pub versions: Vec<Installe>,
}

impl Groupe {
    pub fn taille(&self) -> u64 {
        self.versions.iter().map(|v| v.taille_disque).sum()
    }

    /// « Node (nvm) ». Le nom du gestionnaire reste la clé (comparée
    /// ailleurs : `"AVD"`, `"venv isolés"`) ; seul son affichage change de
    /// langue ([`Groupe::gestionnaire_affiche`]).
    pub fn titre(&self) -> String {
        format!("{} ({})", self.outil, self.gestionnaire_affiche())
    }

    /// Le nom du gestionnaire, dans la langue de l'interface.
    pub fn gestionnaire_affiche(&self) -> &str {
        crate::textes::t()
            .gestionnaire(&self.gestionnaire)
            .unwrap_or(&self.gestionnaire)
    }
}

/// L'inventaire : les groupes du plus lourd au plus léger. `android` : les
/// racines possibles du SDK ([`racines_android`]) ; `projets` : leurs venv
/// ne sont pas des venv isolés.
pub fn inventorier(
    index: &Index,
    env: &Environnement,
    android: &[PathBuf],
    projets: &[Projet],
) -> anyhow::Result<Vec<Groupe>> {
    let racines = index.racines()?;
    let mut groupes: Vec<Groupe> = Vec::new();
    let mut vus: HashSet<PathBuf> = HashSet::new();
    for g in GESTIONNAIRES {
        for texte in motifs(g, android) {
            let Ok(motif) = Motif::analyser(&texte, env) else {
                continue;
            };
            for (chemin, ligne) in developper(index, &racines, motif.composants())? {
                let etoiles = etoiles(motif.composants(), &chemin);
                let (outil_brut, parties) = match g.outil {
                    Some(o) => (o.to_string(), etoiles.as_slice()),
                    None => match etoiles.split_first() {
                        Some((o, reste)) => (o.clone(), reste),
                        None => continue,
                    },
                };
                let Some(dernier) = parties.last() else {
                    continue;
                };
                if !(g.filtre)(dernier) || !vus.insert(chemin.clone()) {
                    continue;
                }
                let mut version = parties.join(";");
                if let Some(nu) = version.strip_suffix(".avd") {
                    version = nu.to_string();
                }
                let remplacer =
                    |modele: &str| modele.replace("{v}", &version).replace("{o}", &outil_brut);
                let installe = Installe {
                    libelle: remplacer(g.libelle),
                    desinstaller: g.desinstaller.iter().map(|a| remplacer(a)).collect(),
                    reinstaller: g.reinstaller.iter().map(|a| remplacer(a)).collect(),
                    globaux: if outil_brut == "Node"
                        || outil_brut == "nodejs"
                        || outil_brut == "node"
                    {
                        globaux_node(index, ligne.id)?
                    } else {
                        Vec::new()
                    },
                    defaut: false,
                    utilisateurs: Vec::new(),
                    emulateurs: Vec::new(),
                    version: version.clone(),
                    chemin,
                    id: ligne.id,
                    identite: Identite {
                        peripherique: ligne.peripherique,
                        inode: ligne.inode,
                        naissance: ligne.naissance,
                    },
                    taille_disque: ligne.totaux.taille_disque,
                    plus_recent: ligne.plus_recent,
                };
                let outil = g
                    .outil
                    .map(String::from)
                    .unwrap_or_else(|| nom_outil(&outil_brut));
                let defauts = (g.defaut)(env, &outil_brut);
                let rang = match groupes
                    .iter()
                    .position(|gr| gr.outil == outil && gr.gestionnaire == g.nom)
                {
                    Some(i) => i,
                    None => {
                        groupes.push(Groupe {
                            outil,
                            gestionnaire: g.nom.to_string(),
                            systeme: g.systeme,
                            versions: Vec::new(),
                        });
                        groupes.len() - 1
                    }
                };
                let versions = &mut groupes[rang].versions;
                versions.push(installe);
                marquer_defauts(versions, &defauts);
            }
        }
    }
    if let Some(venvs) = venvs_isoles(index, env, projets, &vus)? {
        groupes.push(venvs);
    }
    relier_emulateurs(&mut groupes);
    for g in &mut groupes {
        g.versions
            .sort_by(|a, b| comparer_versions(&a.libelle, &b.libelle));
    }
    groupes.sort_by(|a, b| {
        b.taille()
            .cmp(&a.taille())
            .then_with(|| a.titre().cmp(&b.titre()))
    });
    Ok(groupes)
}

/// L'image système d'un émulateur, d'après son `config.ini`
/// (`image.sysdir.1=system-images/android-34/google_apis/x86_64/`), au
/// format de sdkmanager (`system-images;android-34;google_apis;x86_64`).
pub fn image_d_emulateur(config: &str) -> Option<String> {
    let valeur = config
        .lines()
        .find_map(|l| l.trim().strip_prefix("image.sysdir.1"))?
        .trim_start()
        .strip_prefix('=')?
        .trim()
        .trim_matches('/');
    valeur
        .starts_with("system-images/")
        .then(|| valeur.replace('/', ";"))
}

/// Note sur chaque image système les émulateurs qui l'utilisent. Un
/// émulateur dont on ne peut pas lire l'image compte pour toutes : sans
/// savoir, aucune n'est libre (E5-10).
fn relier_emulateurs(groupes: &mut [Groupe]) {
    let mut liens: Vec<(String, Option<String>)> = Vec::new();
    for g in groupes
        .iter()
        .filter(|g| g.outil == "Android" && g.gestionnaire == "AVD")
    {
        for avd in &g.versions {
            let image = std::fs::read_to_string(avd.chemin.join("config.ini"))
                .ok()
                .and_then(|c| image_d_emulateur(&c));
            liens.push((avd.version.clone(), image));
        }
    }
    for g in groupes.iter_mut().filter(|g| g.outil == "Android SDK") {
        for v in g
            .versions
            .iter_mut()
            .filter(|v| v.libelle.starts_with("system-images;"))
        {
            v.emulateurs = liens
                .iter()
                .filter(|(_, image)| image.as_ref().is_none_or(|i| *i == v.libelle))
                .map(|(nom, image)| match image {
                    Some(_) => nom.clone(),
                    None => crate::textes::t().image_illisible(nom),
                })
                .collect();
        }
    }
}

/// Les motifs d'un gestionnaire, `@sdk/` remplacé par chaque racine Android.
fn motifs(g: &Gestionnaire, android: &[PathBuf]) -> Vec<String> {
    g.motifs
        .iter()
        .flat_map(|m| match m.strip_prefix("@sdk/") {
            Some(reste) => android
                .iter()
                .map(|r| format!("{}/{reste}", r.display()))
                .collect(),
            None => vec![m.to_string()],
        })
        .collect()
}

/// Les noms du chemin qui correspondent aux composants `*` du motif.
fn etoiles(composants: &[std::ffi::OsString], chemin: &Path) -> Vec<String> {
    let noms = chemin.components().filter_map(|c| match c {
        Component::Normal(n) => Some(n),
        _ => None,
    });
    composants
        .iter()
        .zip(noms)
        .filter(|(motif, _)| motif.as_encoded_bytes().contains(&b'*'))
        .map(|(_, nom)| nom.to_string_lossy().into_owned())
        .collect()
}

/// Marque la version par défaut : un nom exact, ou un préfixe nvm (`v18.`),
/// auquel cas la plus récente qui correspond.
fn marquer_defauts(versions: &mut [Installe], defauts: &[String]) {
    for v in versions.iter_mut() {
        v.defaut = false;
    }
    for d in defauts {
        if let Some(v) = versions.iter_mut().find(|v| v.version == *d) {
            v.defaut = true;
            continue;
        }
        if (d.ends_with('.') || d == "v")
            && let Some(v) = versions
                .iter_mut()
                .filter(|v| v.version.starts_with(d.as_str()))
                .max_by(|a, b| comparer_versions(&a.version, &b.version))
        {
            v.defaut = true;
        }
    }
}

/// Node : les paquets globaux de la version (`lib/node_modules/*`, les
/// paquets à portée `@x/y` compris), hors ceux livrés avec Node.
fn globaux_node(index: &Index, id: i64) -> anyhow::Result<Vec<String>> {
    let Some(lib) = index
        .sous_dossiers(id)?
        .into_iter()
        .find(|d| d.nom == "lib")
    else {
        return Ok(Vec::new());
    };
    let Some(modules) = index
        .sous_dossiers(lib.id)?
        .into_iter()
        .find(|d| d.nom == "node_modules")
    else {
        return Ok(Vec::new());
    };
    let mut paquets = Vec::new();
    for d in index.sous_dossiers(modules.id)? {
        let nom = d.nom.to_string_lossy().into_owned();
        if nom.starts_with('@') {
            for s in index.sous_dossiers(d.id)? {
                paquets.push(format!("{nom}/{}", s.nom.to_string_lossy()));
            }
        } else if !matches!(nom.as_str(), "npm" | "corepack") && !nom.starts_with('.') {
            paquets.push(nom);
        }
    }
    paquets.sort();
    Ok(paquets)
}

/// Les environnements Python isolés (E5-6) : un `pyvenv.cfg`, hors d'un
/// projet (déjà dans l'onglet Projets), hors des emplacements des
/// gestionnaires et des caches (`~/.cache/pre-commit`…), hors du système.
fn venvs_isoles(
    index: &Index,
    env: &Environnement,
    projets: &[Projet],
    deja: &HashSet<PathBuf>,
) -> anyhow::Result<Option<Groupe>> {
    let Some(bit) = Reperes::bit(b"pyvenv.cfg") else {
        return Ok(None);
    };
    let mut versions = Vec::new();
    for ligne in index.dossiers_avec_reperes(bit)? {
        let chemin = index.chemin(ligne.id)?;
        let ecarte = projets.iter().any(|p| chemin.starts_with(&p.chemin))
            || deja.iter().any(|d| chemin.starts_with(d))
            || chemin.starts_with(&env.cache)
            || ["/usr", "/opt", "/snap", "/nix", "/var/lib"]
                .iter()
                .any(|s| chemin.starts_with(s));
        if ecarte {
            continue;
        }
        let libelle = match chemin.strip_prefix(&env.home) {
            Ok(relatif) => format!("~/{}", relatif.display()),
            Err(_) => chemin.display().to_string(),
        };
        versions.push(Installe {
            version: libelle.clone(),
            libelle,
            chemin,
            id: ligne.id,
            identite: Identite {
                peripherique: ligne.peripherique,
                inode: ligne.inode,
                naissance: ligne.naissance,
            },
            taille_disque: ligne.totaux.taille_disque,
            plus_recent: ligne.plus_recent,
            defaut: false,
            desinstaller: Vec::new(),
            reinstaller: Vec::new(),
            globaux: Vec::new(),
            utilisateurs: Vec::new(),
            emulateurs: Vec::new(),
        });
    }
    Ok((!versions.is_empty()).then(|| Groupe {
        outil: "Python".into(),
        gestionnaire: "venv isolés".into(),
        systeme: false,
        versions,
    }))
}

/// Compare deux versions « naturellement » : `9.2` avant `10.1`,
/// `android-9` avant `android-34`.
pub fn comparer_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let morceaux = |s: &str| -> Vec<(bool, String)> {
        let mut v: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let chiffre = c.is_ascii_digit();
            match v.last_mut() {
                Some((est, texte)) if *est == chiffre => texte.push(c),
                _ => v.push((chiffre, c.to_string())),
            }
        }
        v
    };
    let (ma, mb) = (morceaux(a), morceaux(b));
    for (x, y) in ma.iter().zip(&mb) {
        let ordre = match (x, y) {
            ((true, nx), (true, ny)) => {
                let (nx, ny) = (nx.trim_start_matches('0'), ny.trim_start_matches('0'));
                nx.len().cmp(&ny.len()).then_with(|| nx.cmp(ny))
            }
            ((_, tx), (_, ty)) => tx.cmp(ty),
        };
        if ordre.is_ne() {
            return ordre;
        }
    }
    ma.len().cmp(&mb.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_image_d_un_emulateur_se_lit_dans_son_config_ini() {
        assert_eq!(
            image_d_emulateur("avd.ini.encoding=UTF-8\nimage.sysdir.1=system-images/android-34/google_apis/x86_64/\n")
                .as_deref(),
            Some("system-images;android-34;google_apis;x86_64")
        );
        assert_eq!(image_d_emulateur("hw.ramSize=2048"), None);
    }

    #[test]
    fn les_versions_se_comparent_naturellement() {
        // Préparer
        let mut versions = vec!["v18.20.5", "v9.11.2", "v18.3.0", "android-34", "android-9"];

        // Agir
        versions.sort_by(|a, b| comparer_versions(a, b));

        // Vérifier
        assert_eq!(
            versions,
            ["android-9", "android-34", "v9.11.2", "v18.3.0", "v18.20.5"]
        );
    }

    #[test]
    fn l_alias_nvm_donne_un_prefixe_de_version() {
        assert_eq!(prefixe_nvm("18").as_deref(), Some("v18."));
        assert_eq!(prefixe_nvm("v18.20.5").as_deref(), Some("v18.20.5"));
        assert_eq!(prefixe_nvm("node").as_deref(), Some("v"));
        assert_eq!(
            prefixe_nvm("lts/*"),
            None,
            "non résolu : pas de faux défaut"
        );
    }

    #[test]
    fn un_outil_inconnu_garde_son_nom_avec_une_majuscule() {
        assert_eq!(nom_outil("nodejs"), "Node");
        assert_eq!(nom_outil("golang"), "Go");
        assert_eq!(nom_outil("zig"), "Zig");
    }

    #[test]
    fn la_variable_android_home_passe_avant_les_emplacements_habituels() {
        // Préparer
        let env = Environnement::depuis(Path::new("/h"), |_| None);

        // Agir
        let racines = racines_android(&env, |v| (v == "ANDROID_HOME").then(|| "/sdk".to_string()));
        let relative = racines_android(&env, |_| Some("relatif".into()));

        // Vérifier
        assert_eq!(racines[0], PathBuf::from("/sdk"));
        assert!(racines.contains(&PathBuf::from("/h/Android/Sdk")));
        assert_eq!(
            relative[0],
            PathBuf::from("/h/Android/Sdk"),
            "variable relative ignorée"
        );
    }
}

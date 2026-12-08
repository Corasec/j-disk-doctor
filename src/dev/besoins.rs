//! Ce que chaque projet demande comme outils (E5-8), et le croisement avec
//! les outils installés (E5-9) : « Node 16.20.2 (nvm) → utilisé par
//! vieux-site ».
//!
//! On lit, en lecture seule, quelques petits fichiers de configuration à la
//! racine du projet et de ses modules : `.nvmrc`, `package.json` (`engines`,
//! `volta`), `.python-version`, `pyproject.toml`, `rust-toolchain.toml`,
//! `gradle-wrapper.properties`, `build.gradle` (compileSdk, buildTools, NDK,
//! toolchain Java), `pom.xml`, `.tool-versions` (asdf, mise), `.sdkmanrc`.
//!
//! Le croisement penche du côté prudent : une version qui **pourrait**
//! servir à un projet (`>=18` : toutes les 18 et plus) compte comme
//! utilisée.

use std::io::Read;
use std::path::Path;

use super::outils::{Groupe, Installe, nom_outil};
use super::projets::Projet;
use crate::index::Index;

/// Un fichier de configuration plus gros que ça n'est pas lu (ce n'en est
/// sûrement pas un).
const TAILLE_MAX: u64 = 512 * 1024;

/// Une version d'outil demandée par un projet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Besoin {
    /// L'outil, nommé comme dans l'inventaire (`Node`, `Android SDK`…).
    pub outil: String,
    pub demande: Demande,
    /// La demande telle qu'écrite (`>=18`, `34`).
    pub texte: String,
    /// Le fichier, relatif au projet (`app/build.gradle`).
    pub source: String,
}

/// Ce qui satisfait une demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Demande {
    /// Une des plages (`18 || 20`).
    Versions(Vec<Plage>),
    /// Un nom exact de version ou de paquet (`platforms;android-34`,
    /// `17.0.9-tem`).
    Nom(String),
    /// Un canal Rust (`stable`, `nightly-2024-01-01`) : la chaîne d'outils
    /// `stable-x86_64-…` le satisfait.
    Canal(String),
}

/// Une plage de versions, sur leurs nombres (`18.20.5` → `[18, 20, 5]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plage {
    /// `18` : toutes les `18.x.y` ; `18.20.5` : celle-là.
    Prefixe(Vec<u64>),
    /// `>=18`, `>18`.
    AuMoins(Vec<u64>),
    /// `^18.2` : même version majeure, et au moins celle-là.
    MemeMajeure(Vec<u64>),
}

impl Plage {
    fn satisfaite(&self, v: &[u64]) -> bool {
        match self {
            Plage::Prefixe(p) => !p.is_empty() && v.starts_with(p),
            Plage::AuMoins(p) => !p.is_empty() && v >= p.as_slice(),
            Plage::MemeMajeure(p) => !p.is_empty() && v.first() == p.first() && v >= p.as_slice(),
        }
    }
}

/// Les nombres d'une version : la première suite de nombres séparés par des
/// points (`v18.20.5` → 18, 20, 5 ; `cpython-3.11.4-linux` → 3, 11, 4 ;
/// `java-17-openjdk` → 17).
pub fn nombres(texte: &str) -> Vec<u64> {
    let Some(debut) = texte.find(|c: char| c.is_ascii_digit()) else {
        return Vec::new();
    };
    let mut nombres = Vec::new();
    for morceau in texte[debut..].split('.') {
        let chiffres: String = morceau.chars().take_while(char::is_ascii_digit).collect();
        if chiffres.is_empty() {
            break;
        }
        nombres.push(chiffres.parse().unwrap_or(u64::MAX));
        if chiffres.len() < morceau.len() {
            break;
        }
    }
    nombres
}

/// Java : `1.8` est la version 8.
fn nombres_java(texte: &str) -> Vec<u64> {
    let n = nombres(texte);
    if n.first() == Some(&1) && n.len() > 1 {
        n[1..].to_vec()
    } else {
        n
    }
}

/// Une demande de version façon npm, pyenv ou PEP 440 : `18`, `v18.20.5`,
/// `>=18`, `^18.2`, `~3.11`, `18 || 20`, `>=3.10,<4`. `None` si rien n'est
/// compris (`lts/*`, `*`) : mieux vaut ne rien conclure.
pub fn analyser_plages(texte: &str) -> Option<Demande> {
    let mut plages = Vec::new();
    for alternative in texte.split("||") {
        // `>=3.10,<4` ou `>=18 <21` : la borne basse suffit (prudence).
        let premier = alternative
            .split([',', ' '])
            .map(str::trim)
            .find(|m| !m.is_empty() && !m.starts_with('<'))?;
        let (operateur, reste) = premier.split_at(premier.find(|c: char| c.is_ascii_digit())?);
        let n = nombres(reste);
        if n.is_empty() {
            return None;
        }
        let plage = match operateur.trim_start_matches('v').trim() {
            "" | "=" | "==" | "~" | "~=" | "===" => Plage::Prefixe(n),
            ">=" | ">" => Plage::AuMoins(n),
            "^" => Plage::MemeMajeure(n),
            _ => return None,
        };
        plages.push(plage);
    }
    (!plages.is_empty()).then_some(Demande::Versions(plages))
}

impl Besoin {
    /// La version installée `installe`, du groupe `groupe`, satisfait-elle
    /// ce besoin ?
    pub fn satisfait_par(&self, groupe: &Groupe, installe: &Installe) -> bool {
        if groupe.outil != self.outil {
            return false;
        }
        match &self.demande {
            Demande::Nom(nom) => installe.version == *nom || installe.libelle == *nom,
            Demande::Canal(canal) => {
                installe.version == *canal || installe.version.starts_with(&format!("{canal}-"))
            }
            Demande::Versions(plages) => {
                let v = if self.outil == "Java" {
                    nombres_java(&installe.version)
                } else {
                    nombres(&installe.version)
                };
                !v.is_empty() && plages.iter().any(|p| p.satisfaite(&v))
            }
        }
    }
}

/// Lit un petit fichier texte, s'il existe.
fn lire(chemin: &Path) -> Option<String> {
    let fichier = std::fs::File::open(chemin).ok()?;
    if !fichier.metadata().ok()?.is_file() {
        return None;
    }
    let mut texte = String::new();
    fichier.take(TAILLE_MAX).read_to_string(&mut texte).ok()?;
    Some(texte)
}

/// La première ligne utile d'un texte.
fn premiere_ligne(texte: &str) -> Option<&str> {
    texte
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
}

/// La valeur texte d'une clé dans un objet JSON nommé (`"engines": {
/// "node": ">=18" }`), sans lire tout le JSON : on cherche l'objet, puis la
/// clé dans ses accolades.
pub fn valeur_json(json: &str, objet: &str, cle: &str) -> Option<String> {
    let debut = json.find(&format!("\"{objet}\""))?;
    let reste = &json[debut..];
    let ouvrante = reste.find('{')?;
    let fermante = reste[ouvrante..].find('}')? + ouvrante;
    let bloc = &reste[ouvrante + 1..fermante];
    let position = bloc.find(&format!("\"{cle}\""))?;
    let apres = bloc[position + cle.len() + 2..]
        .trim_start()
        .strip_prefix(':')?;
    let apres = apres.trim_start().strip_prefix('"')?;
    Some(apres[..apres.find('"')?].to_string())
}

/// La valeur d'un réglage Gradle (`compileSdk 34`, `compileSdk = 34`,
/// `compileSdkVersion(34)`, `ndkVersion "26.1"`), guillemets ôtés.
pub fn valeur_gradle(texte: &str, cles: &[&str]) -> Option<String> {
    for ligne in texte.lines().map(str::trim) {
        for cle in cles {
            let Some(reste) = ligne.strip_prefix(cle) else {
                continue;
            };
            // `compileSdk` ne doit pas attraper `compileSdkExtension`.
            if reste.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let valeur: String = reste
                .trim_start_matches([' ', '=', '(', '\t'])
                .trim_matches(|c: char| c == '"' || c == '\'' || c == ')' || c.is_whitespace())
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '"' && *c != '\'' && *c != ')')
                .collect();
            if !valeur.is_empty() {
                return Some(valeur);
            }
        }
    }
    None
}

/// Les besoins d'un projet.
pub fn besoins(index: &Index, projet: &Projet) -> anyhow::Result<Vec<Besoin>> {
    let mut trouves = Vec::new();
    let racine = &projet.chemin;
    let mut ajouter = |outil: &str, demande: Option<Demande>, texte: &str, source: &str| {
        if let Some(demande) = demande {
            let besoin = Besoin {
                outil: outil.to_string(),
                demande,
                texte: texte.trim().to_string(),
                source: source.to_string(),
            };
            if !trouves.contains(&besoin) {
                trouves.push(besoin);
            }
        }
    };

    // Node.
    for fichier in [".nvmrc", ".node-version"] {
        if let Some(texte) = lire(&racine.join(fichier))
            && let Some(ligne) = premiere_ligne(&texte)
        {
            ajouter("Node", analyser_plages(ligne), ligne, fichier);
        }
    }
    if let Some(json) = lire(&racine.join("package.json")) {
        if let Some(v) = valeur_json(&json, "engines", "node") {
            ajouter("Node", analyser_plages(&v), &v, "package.json (engines)");
        }
        if let Some(v) = valeur_json(&json, "volta", "node") {
            ajouter("Node", analyser_plages(&v), &v, "package.json (volta)");
        }
    }

    // Python.
    if let Some(texte) = lire(&racine.join(".python-version")) {
        for version in texte.split_whitespace().filter(|v| !v.starts_with('#')) {
            ajouter(
                "Python",
                analyser_plages(version),
                version,
                ".python-version",
            );
        }
    }
    if let Some(texte) = lire(&racine.join("pyproject.toml"))
        && let Ok(table) = texte.parse::<toml::Table>()
    {
        let projet_python = table
            .get("project")
            .and_then(|p| p.get("requires-python"))
            .and_then(|v| v.as_str());
        let poetry = table
            .get("tool")
            .and_then(|t| t.get("poetry"))
            .and_then(|p| p.get("dependencies"))
            .and_then(|d| d.get("python"))
            .and_then(|v| v.as_str());
        for v in [projet_python, poetry].into_iter().flatten() {
            ajouter("Python", analyser_plages(v), v, "pyproject.toml");
        }
    }

    // Rust.
    let canal = lire(&racine.join("rust-toolchain.toml"))
        .and_then(|t| t.parse::<toml::Table>().ok())
        .and_then(|t| {
            t.get("toolchain")?
                .get("channel")?
                .as_str()
                .map(String::from)
        })
        .map(|c| (c, "rust-toolchain.toml"))
        .or_else(|| {
            let texte = lire(&racine.join("rust-toolchain"))?;
            Some((premiere_ligne(&texte)?.to_string(), "rust-toolchain"))
        });
    if let Some((canal, source)) = canal {
        let demande = if canal.starts_with(|c: char| c.is_ascii_digit()) {
            analyser_plages(&canal)
        } else {
            Some(Demande::Canal(canal.clone()))
        };
        ajouter("Rust", demande, &canal, source);
    }

    // Gradle : la distribution du wrapper.
    let proprietes = "gradle/wrapper/gradle-wrapper.properties";
    if let Some(texte) = lire(&racine.join(proprietes))
        && let Some(url) = texte
            .lines()
            .find_map(|l| l.trim().strip_prefix("distributionUrl"))
        && let Some(nom) = url.rsplit('/').next()
    {
        // `gradle-8.5-bin.zip` : la version 8.5 (wrapper, caches, SDKMAN).
        let n = nombres(nom);
        if !n.is_empty() {
            let version = n.iter().map(u64::to_string).collect::<Vec<_>>().join(".");
            ajouter(
                "Gradle",
                Some(Demande::Versions(vec![Plage::Prefixe(n)])),
                &version,
                proprietes,
            );
        }
    }

    // Android et Java : les build.gradle du projet et de ses modules.
    let mut scripts = vec![String::new()];
    for sous in index.sous_dossiers(projet.id)? {
        if sous.reperes.contient("build.gradle") || sous.reperes.contient("build.gradle.kts") {
            scripts.push(sous.nom.to_string_lossy().into_owned());
        }
    }
    for dossier in &scripts {
        for nom in ["build.gradle", "build.gradle.kts"] {
            let relatif = if dossier.is_empty() {
                nom.to_string()
            } else {
                format!("{dossier}/{nom}")
            };
            let Some(texte) = lire(&racine.join(&relatif)) else {
                continue;
            };
            if let Some(v) = valeur_gradle(&texte, &["compileSdkVersion", "compileSdk"])
                && v.chars().all(|c| c.is_ascii_digit())
            {
                let nom = format!("platforms;android-{v}");
                ajouter(
                    "Android SDK",
                    Some(Demande::Nom(nom.clone())),
                    &nom,
                    &relatif,
                );
            }
            if let Some(v) = valeur_gradle(&texte, &["buildToolsVersion"]) {
                let nom = format!("build-tools;{v}");
                ajouter(
                    "Android SDK",
                    Some(Demande::Nom(nom.clone())),
                    &nom,
                    &relatif,
                );
            }
            if let Some(v) = valeur_gradle(&texte, &["ndkVersion"]) {
                let nom = format!("ndk;{v}");
                ajouter(
                    "Android SDK",
                    Some(Demande::Nom(nom.clone())),
                    &nom,
                    &relatif,
                );
            }
            if let Some(v) = version_java_gradle(&texte) {
                ajouter("Java", analyser_plages(&v), &v, &relatif);
            }
        }
    }

    // Java : Maven.
    if let Some(pom) = lire(&racine.join("pom.xml")) {
        for balise in [
            "maven.compiler.release",
            "java.version",
            "maven.compiler.source",
        ] {
            if let Some(v) = balise_xml(&pom, balise) {
                let v = normaliser_java(&v);
                ajouter("Java", analyser_plages(&v), &v, "pom.xml");
                break;
            }
        }
    }

    // asdf et mise : `.tool-versions` (`nodejs 18.20.5`).
    if let Some(texte) = lire(&racine.join(".tool-versions")) {
        for ligne in texte.lines().map(str::trim) {
            let mut mots = ligne.split_whitespace();
            let (Some(outil), Some(version)) = (mots.next(), mots.next()) else {
                continue;
            };
            if outil.starts_with('#') {
                continue;
            }
            let outil = nom_outil(outil);
            let demande = if outil == "Java" {
                Some(Demande::Nom(version.to_string()))
            } else {
                analyser_plages(version).or_else(|| Some(Demande::Nom(version.to_string())))
            };
            ajouter(&outil, demande, version, ".tool-versions");
        }
    }

    // SDKMAN : `.sdkmanrc` (`java=17.0.9-tem`).
    if let Some(texte) = lire(&racine.join(".sdkmanrc")) {
        for ligne in texte.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            if let Some((outil, version)) = ligne.split_once('=') {
                let version = version.trim();
                ajouter(
                    &nom_outil(outil.trim()),
                    Some(Demande::Nom(version.to_string())),
                    version,
                    ".sdkmanrc",
                );
            }
        }
    }
    Ok(trouves)
}

/// `1.8` → `8` ; `17` reste `17`.
fn normaliser_java(v: &str) -> String {
    v.trim().strip_prefix("1.").unwrap_or(v.trim()).to_string()
}

/// La version de Java d'un script Gradle : toolchain
/// (`JavaLanguageVersion.of(17)`, `jvmToolchain(17)`), sinon
/// `sourceCompatibility` (`JavaVersion.VERSION_17`, `'1.8'`).
pub fn version_java_gradle(texte: &str) -> Option<String> {
    for motif in ["JavaLanguageVersion.of(", "jvmToolchain("] {
        if let Some(i) = texte.find(motif) {
            let n = nombres(&texte[i + motif.len()..]);
            if let Some(majeure) = n.first() {
                return Some(majeure.to_string());
            }
        }
    }
    let v = valeur_gradle(texte, &["sourceCompatibility"])?;
    let v = v.rsplit("VERSION_").next().unwrap_or(&v).replace('_', ".");
    let n = nombres_java(&v);
    n.first().map(u64::to_string)
}

/// Le contenu d'une balise XML simple (`<java.version>17</java.version>`).
fn balise_xml(xml: &str, balise: &str) -> Option<String> {
    let ouvrante = format!("<{balise}>");
    let debut = xml.find(&ouvrante)? + ouvrante.len();
    let fin = xml[debut..].find('<')? + debut;
    let valeur = xml[debut..fin].trim();
    // `${java.version}` : une propriété, pas une version.
    (!valeur.is_empty() && !valeur.starts_with('$')).then(|| valeur.to_string())
}

/// Croise l'inventaire et les besoins : chaque version installée reçoit la
/// liste des projets (leurs indices) qu'elle peut servir.
pub fn croiser(groupes: &mut [Groupe], besoins: &[Vec<Besoin>]) {
    for groupe in groupes.iter_mut() {
        // On sort les versions pour les modifier en lisant le groupe.
        let mut versions = std::mem::take(&mut groupe.versions);
        for installe in &mut versions {
            installe.utilisateurs = besoins
                .iter()
                .enumerate()
                .filter(|(_, liste)| liste.iter().any(|b| b.satisfait_par(groupe, installe)))
                .map(|(p, _)| p)
                .collect();
        }
        groupe.versions = versions;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_nombres_d_une_version_se_lisent_dans_tous_les_formats() {
        assert_eq!(nombres("v18.20.5"), [18, 20, 5]);
        assert_eq!(nombres("cpython-3.11.4-linux-x86_64-gnu"), [3, 11, 4]);
        assert_eq!(nombres("java-17-openjdk-amd64"), [17]);
        assert_eq!(nombres("gradle-8.5-bin.zip"), [8, 5]);
        assert!(nombres("stable").is_empty());
        assert_eq!(nombres_java("1.8.0_392"), [8, 0]);
    }

    #[test]
    fn les_plages_npm_et_python_sont_comprises() {
        // Préparer
        let satisfait = |demande: &str, version: &str| match analyser_plages(demande) {
            Some(Demande::Versions(p)) => p.iter().any(|p| p.satisfaite(&nombres(version))),
            _ => false,
        };

        // Vérifier
        assert!(satisfait("18", "v18.20.5"));
        assert!(!satisfait("18", "v20.1.0"));
        assert!(
            satisfait(">=18", "v22.1.0"),
            "prudent : toute version possible compte"
        );
        assert!(satisfait("^18.2", "v18.20.5"));
        assert!(!satisfait("^18.2", "v19.0.0"));
        assert!(satisfait("16 || 20", "v20.1.0"));
        assert!(satisfait(">=3.10,<4", "3.12.1"));
        assert!(satisfait("~3.11", "3.11.4"));
        assert_eq!(
            analyser_plages("lts/*"),
            None,
            "pas compris : rien de conclu"
        );
        assert_eq!(analyser_plages("*"), None);
    }

    #[test]
    fn les_reglages_gradle_se_lisent_en_groovy_et_en_kotlin() {
        assert_eq!(
            valeur_gradle("android {\n  compileSdk 34\n}", &["compileSdk"]).as_deref(),
            Some("34")
        );
        assert_eq!(
            valeur_gradle("compileSdk = 33", &["compileSdk"]).as_deref(),
            Some("33")
        );
        assert_eq!(
            valeur_gradle("compileSdkVersion(31)", &["compileSdkVersion"]).as_deref(),
            Some("31")
        );
        assert_eq!(
            valeur_gradle("ndkVersion \"26.1.10909125\"", &["ndkVersion"]).as_deref(),
            Some("26.1.10909125")
        );
        assert_eq!(
            valeur_gradle("compileSdkExtension 5", &["compileSdk"]),
            None,
            "un autre réglage qui commence pareil"
        );
        assert_eq!(
            version_java_gradle(
                "java { toolchain { languageVersion = JavaLanguageVersion.of(17) } }"
            )
            .as_deref(),
            Some("17")
        );
        assert_eq!(
            version_java_gradle("sourceCompatibility = JavaVersion.VERSION_1_8").as_deref(),
            Some("8")
        );
    }

    #[test]
    fn une_valeur_se_lit_dans_un_objet_json_sans_tout_lire() {
        let json = r#"{ "name": "x", "engines": { "npm": ">=8", "node" : ">=18.0.0" } }"#;
        assert_eq!(
            valeur_json(json, "engines", "node").as_deref(),
            Some(">=18.0.0")
        );
        assert_eq!(valeur_json(json, "volta", "node"), None);
    }
}

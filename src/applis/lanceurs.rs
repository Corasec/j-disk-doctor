//! Lanceurs du menu (fichiers `.desktop`, spécification freedesktop) :
//! le nom qu'une appli montre à l'utilisateur, et la commande qu'ils
//! lancent. Lus seulement : un lanceur n'est jamais exécuté (S-16).

use std::fs;
use std::path::{Path, PathBuf};

use super::{Sources, lire_texte};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lanceur {
    /// Le fichier `.desktop`, tel que lu (sous la racine).
    pub fichier: PathBuf,
    /// `Name=` (sans traduction).
    pub nom: String,
    /// Le programme lancé : premier mot utile de `Exec=` (ou `TryExec=`).
    pub programme: Option<String>,
    /// `StartupWMClass=`, souvent le nom du dossier de configuration.
    pub classe: Option<String>,
    /// `NoDisplay=true` ou `Hidden=true` : absent du menu.
    pub cache: bool,
}

impl Lanceur {
    /// L'identifiant freedesktop : le nom du fichier sans `.desktop`.
    pub fn id(&self) -> String {
        self.fichier
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// Lit un lanceur d'application (`Type=Application`) ; `None` pour un lien,
/// un dossier de menu, ou un fichier illisible.
pub fn lire(fichier: &Path) -> Option<Lanceur> {
    let texte = lire_texte(fichier, 256 * 1024)?;
    let mut dans_entree = false;
    let (mut nom, mut exec, mut essai, mut classe) = (None, None, None, None);
    let mut type_application = false;
    let mut cache = false;
    for ligne in texte.lines() {
        let ligne = ligne.trim();
        if ligne.starts_with('[') {
            // Seule la section principale compte (pas les « Desktop Action »).
            dans_entree = ligne == "[Desktop Entry]";
            continue;
        }
        if !dans_entree {
            continue;
        }
        let Some((cle, valeur)) = ligne.split_once('=') else {
            continue;
        };
        let valeur = valeur.trim().to_string();
        match cle.trim() {
            "Name" => nom = Some(valeur),
            "Exec" => exec = Some(valeur),
            "TryExec" => essai = Some(valeur),
            "StartupWMClass" => classe = Some(valeur),
            "Type" => type_application = valeur == "Application",
            "NoDisplay" | "Hidden" if valeur == "true" => cache = true,
            _ => {}
        }
    }
    if !type_application {
        return None;
    }
    Some(Lanceur {
        fichier: fichier.to_path_buf(),
        nom: nom?,
        programme: exec
            .as_deref()
            .and_then(programme_de)
            .or_else(|| essai.as_deref().and_then(programme_de)),
        classe,
        cache,
    })
}

/// Le programme d'une ligne `Exec=` : sans les guillemets, sans les
/// variables posées par `env VAR=…`, sans les codes `%f`, `%U`…
pub fn programme_de(exec: &str) -> Option<String> {
    let mut mots = mots(exec).into_iter().peekable();
    if mots.peek().map(String::as_str) == Some("env") {
        mots.next();
    }
    mots.find(|m| !m.contains('=') && !m.starts_with('-') && !m.starts_with('%'))
}

/// Découpe une ligne `Exec=` en mots, guillemets doubles compris.
fn mots(exec: &str) -> Vec<String> {
    let mut mots = Vec::new();
    let mut mot = String::new();
    let mut guillemets = false;
    let mut caracteres = exec.chars();
    while let Some(c) = caracteres.next() {
        match c {
            '"' => guillemets = !guillemets,
            '\\' if guillemets => {
                if let Some(suivant) = caracteres.next() {
                    mot.push(suivant);
                }
            }
            c if c.is_whitespace() && !guillemets => {
                if !mot.is_empty() {
                    mots.push(std::mem::take(&mut mot));
                }
            }
            c => mot.push(c),
        }
    }
    if !mot.is_empty() {
        mots.push(mot);
    }
    mots
}

/// Les dossiers de lanceurs : celui de l'utilisateur, ceux du système,
/// ceux exportés par snap et flatpak.
pub fn dossiers(sources: &Sources) -> Vec<PathBuf> {
    vec![
        sources.env.donnees.join("applications"),
        sources.sys("/usr/share/applications"),
        sources.sys("/usr/local/share/applications"),
        sources.sys("/var/lib/snapd/desktop/applications"),
        sources.sys("/var/lib/flatpak/exports/share/applications"),
        sources
            .env
            .donnees
            .join("flatpak/exports/share/applications"),
    ]
}

/// Tous les lanceurs d'application lisibles.
pub fn tous(sources: &Sources) -> Vec<Lanceur> {
    let mut lanceurs = Vec::new();
    for dossier in dossiers(sources) {
        let Ok(entrees) = fs::read_dir(&dossier) else {
            continue;
        };
        let mut fichiers: Vec<PathBuf> = entrees
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
            .collect();
        fichiers.sort();
        lanceurs.extend(fichiers.iter().filter_map(|f| lire(f)));
    }
    lanceurs
}

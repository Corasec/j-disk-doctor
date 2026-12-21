//! Les applications macOS (E9-8, D-112) : les dossiers `.app` de
//! `/Applications` et `~/Applications` (et d'un sous-dossier, comme
//! `/Applications/Suite A/Outil.app`). Lues seulement sur macOS.
//!
//! Chaque appli est décrite par son `Contents/Info.plist` (nom,
//! identifiant `com.exemple.lecteur`, version). Son origine décide de la
//! façon de l'enlever :
//! - installée par un cask Homebrew : `brew uninstall --cask` ;
//! - de l'App Store (reçu `Contents/_MASReceipt/receipt`) ou glissée à la
//!   main, ou installée par un paquet `.pkg` : montrée dans le Finder, à
//!   glisser dans la Corbeille (D-112 : `/Applications` est protégé,
//!   D-111, et les applis de l'App Store appartiennent à root).
//!
//! Les applis d'Apple (`com.apple.*`) font partie du système : écartées.

use std::fs;
use std::path::{Path, PathBuf};

use super::homebrew::Cask;
use super::{Appli, Origine, Sources, plist, reduit};
use crate::textes::t;

/// Un `Info.plist` : quelques Ko, rarement plus ; garde-fou.
const MAXIMUM_PLIST: u64 = 4 * 1024 * 1024;

/// Ce que dit le `Info.plist` d'une appli.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    pub nom: String,
    pub identifiant: Option<String>,
    pub version: Option<String>,
}

/// Lit `Contents/Info.plist` ; à défaut, le nom vient du dossier.
pub fn decrire(app: &Path) -> Description {
    let valeurs = fs::File::open(app.join("Contents/Info.plist"))
        .ok()
        .and_then(|f| {
            use std::io::Read;
            let mut octets = Vec::new();
            f.take(MAXIMUM_PLIST).read_to_end(&mut octets).ok()?;
            plist::dictionnaire(&octets)
        })
        .unwrap_or_default();
    let valeur = |cles: &[&str]| {
        cles.iter()
            .filter_map(|c| valeurs.get(*c))
            .map(|v| v.trim())
            .find(|v| !v.is_empty() && crate::commande::caractere_interdit(v).is_none())
            .map(str::to_string)
    };
    let du_dossier = app
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Description {
        nom: valeur(&["CFBundleDisplayName", "CFBundleName"]).unwrap_or(du_dossier),
        identifiant: valeur(&["CFBundleIdentifier"]),
        version: valeur(&["CFBundleShortVersionString", "CFBundleVersion"]),
    }
}

/// Les dossiers `.app` d'un dossier d'applications, et ceux d'un niveau
/// plus bas (dossiers de suites). Les liens symboliques ne sont pas suivis.
fn bundles(dossier: &Path) -> Vec<PathBuf> {
    let entrees = |d: &Path| -> Vec<PathBuf> {
        let mut liste: Vec<PathBuf> = fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|f| f.is_dir()))
            .map(|e| e.path())
            .collect();
        liste.sort();
        liste
    };
    let est_app = |p: &Path| p.extension().is_some_and(|e| e == "app");
    let mut trouves = Vec::new();
    for entree in entrees(dossier) {
        if est_app(&entree) {
            trouves.push(entree);
        } else {
            trouves.extend(entrees(&entree).into_iter().filter(|p| est_app(p)));
        }
    }
    trouves
}

/// Les applications de `/Applications` et `~/Applications`. Une appli
/// installée par un cask est rattachée à lui (`casks_relies` reçoit son
/// rang) ; les autres casks seront listés pour eux-mêmes.
pub fn applications(
    sources: &Sources,
    casks: &[Cask],
    casks_relies: &mut Vec<usize>,
) -> Vec<Appli> {
    let mut liste = Vec::new();
    for dossier in [
        sources.sys("/Applications"),
        sources.env.home.join("Applications"),
    ] {
        let affiche = sources.reel(&dossier).display().to_string();
        for app in bundles(&dossier) {
            let description = decrire(&app);
            if description
                .identifiant
                .as_deref()
                .is_some_and(|id| id.starts_with("com.apple."))
            {
                continue;
            }
            let nom_dossier = app.file_name().map(|n| n.to_string_lossy().into_owned());
            let cask = casks.iter().position(|c| {
                c.applis.iter().any(|a| Some(a) == nom_dossier.as_ref())
                    // Faute d'artefacts lisibles : le nom du cask, réduit,
                    // est celui de l'appli (`visual-studio-code` ↔
                    // `Visual Studio Code.app`).
                    || (c.applis.is_empty()
                        && nom_dossier.as_deref().is_some_and(|n| {
                            reduit(n.trim_end_matches(".app")) == reduit(&c.nom)
                        }))
            });
            let identifiant = description
                .identifiant
                .clone()
                .unwrap_or_else(|| nom_dossier.clone().unwrap_or_default());
            let (origine, id, raison) = match cask {
                Some(rang) => {
                    if !casks_relies.contains(&rang) {
                        casks_relies.push(rang);
                    }
                    let c = &casks[rang];
                    (
                        Origine::HomebrewCask,
                        c.nom.clone(),
                        t().appli_du_cask(&c.nom),
                    )
                }
                None if app.join("Contents/_MASReceipt/receipt").is_file() => (
                    Origine::AppStore,
                    identifiant.clone(),
                    t().appli_app_store().to_string(),
                ),
                None => (
                    Origine::AppMac,
                    identifiant.clone(),
                    t().appli_macos(&affiche),
                ),
            };
            let mut appli = Appli::nouvelle(&description.nom, &id, origine, raison);
            appli.version = description.version.clone();
            appli.lanceur = Some(description.nom.clone());
            appli.bundle = description.identifiant.clone();
            appli.chemin = Some(app);
            appli.taille_a_venir = true;
            liste.push(appli);
        }
    }
    liste
}

/// Ce que le système installe, pour qu'aucun de ses dossiers ne passe
/// pour un reste (D-113) : les applis de `/Applications`, `~/Applications`,
/// `/System/Applications` et `/System/Library/CoreServices`, celles
/// d'Apple comprises (nom, nom du dossier, identifiant), et les programmes
/// de `/usr/libexec` et `/usr/sbin` (les services du système rangent leurs
/// données sous leur nom : `~/Library/Caches/<service>`).
pub fn installes_du_systeme(sources: &Sources, installes: &mut super::restes::Installes) {
    for dossier in [
        sources.sys("/Applications"),
        sources.env.home.join("Applications"),
        sources.sys("/System/Applications"),
        sources.sys("/System/Library/CoreServices"),
    ] {
        for app in bundles(&dossier) {
            let description = decrire(&app);
            installes.ajouter(&description.nom);
            if let Some(nom) = app.file_stem() {
                installes.ajouter(&nom.to_string_lossy());
            }
            if let Some(id) = &description.identifiant {
                installes.ajouter_bundle(id);
            }
        }
    }
    let programmes = std::env::join_paths([sources.sys("/usr/libexec"), sources.sys("/usr/sbin")])
        .unwrap_or_default();
    installes.ajouter_path(&programmes);
}

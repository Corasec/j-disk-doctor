//! Homebrew (E9-8, D-112), sur macOS comme sous Linux : les formules
//! (`Cellar/<nom>/<version>`) et les casks (`Caskroom/<nom>`), lus dans
//! leurs dossiers, sans lancer `brew` (lent : il charge Ruby).
//!
//! - Formule : `Cellar/<nom>/<version>/INSTALL_RECEIPT.json` dit si elle a
//!   été demandée (`installed_on_request`) ou installée comme dépendance ;
//!   la version utilisée est celle que vise le lien `opt/<nom>`.
//! - Cask : la version est le dossier `Caskroom/<nom>/<version>` ; ce qu'il
//!   a installé (une appli `.app`, des polices…) est dans
//!   `.metadata/INSTALL_RECEIPT.json` (`uninstall_artifacts`) ou dans
//!   `.metadata/<version>/<date>/Casks/<nom>.json` (`artifacts`), son nom
//!   affiché aussi. Formats vérifiés avec un vrai Homebrew sous Linux
//!   (`scripts/essai-homebrew.sh`) ; une appli `.app` de cask, seulement
//!   d'après le code de Homebrew (pas de Mac).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Appli, Origine, Sources, lire_texte};
use crate::textes::t;

/// Un reçu ou une description de cask : quelques Ko ; garde-fou.
const MAXIMUM_JSON: u64 = 4 * 1024 * 1024;

/// Les dossiers d'installation de Homebrew présents : `/opt/homebrew`
/// (Mac à puce Apple), `/usr/local` (Mac Intel), `/home/linuxbrew/.linuxbrew`
/// et `~/.linuxbrew` (Linux). Un dossier compte s'il a un `Cellar` ou un
/// `Caskroom`.
pub fn prefixes(sources: &Sources) -> Vec<PathBuf> {
    let mut trouves: Vec<PathBuf> = Vec::new();
    for candidat in [
        sources.sys("/opt/homebrew"),
        sources.sys("/usr/local"),
        sources.sys("/home/linuxbrew/.linuxbrew"),
        sources.env.home.join(".linuxbrew"),
    ] {
        let present = candidat.join("Cellar").is_dir() || candidat.join("Caskroom").is_dir();
        let reel = fs::canonicalize(&candidat).unwrap_or(candidat);
        if present && !trouves.contains(&reel) {
            trouves.push(reel);
        }
    }
    trouves
}

/// Les sous-dossiers d'un dossier, sans les cachés (`.metadata`…), triés.
fn sous_dossiers(dossier: &Path) -> Vec<(PathBuf, String)> {
    let mut liste: Vec<(PathBuf, String)> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|f| f.is_dir()))
        .map(|e| (e.path(), e.file_name().to_string_lossy().into_owned()))
        .filter(|(_, nom)| !nom.starts_with('.'))
        .collect();
    liste.sort();
    liste
}

fn json(chemin: &Path) -> Option<Value> {
    serde_json::from_str(&lire_texte(chemin, MAXIMUM_JSON)?).ok()
}

/// Les formules d'un dossier Homebrew, dépendances comprises (`demande`).
/// Leur taille est mesurée plus tard (`taille_a_venir`) : un `Cellar`
/// compte souvent des dizaines de milliers de fichiers.
pub fn formules(prefixe: &Path) -> Vec<Appli> {
    let mut liste = Vec::new();
    for (dossier, nom) in sous_dossiers(&prefixe.join("Cellar")) {
        let versions = sous_dossiers(&dossier);
        // La version en service : celle que vise `opt/<nom>`, sinon la
        // dernière (ordre des noms).
        let liee = fs::canonicalize(prefixe.join("opt").join(&nom)).ok();
        let Some((chemin_version, version)) = versions
            .iter()
            .find(|(v, _)| {
                liee.as_ref()
                    .is_some_and(|l| fs::canonicalize(v).ok().as_ref() == Some(l))
            })
            .or(versions.last())
            .cloned()
        else {
            continue;
        };
        let recu = json(&chemin_version.join("INSTALL_RECEIPT.json"));
        let booleen = |cle: &str| {
            recu.as_ref()
                .and_then(|r| r.get(cle))
                .and_then(Value::as_bool)
        };
        // Sans reçu lisible : comptée comme demandée (prudence : elle
        // reste visible).
        let demande = booleen("installed_on_request")
            .or_else(|| booleen("installed_as_dependency").map(|d| !d))
            .unwrap_or(true);
        let mut appli = Appli::nouvelle(
            &nom,
            &nom,
            Origine::Homebrew,
            t().formule_homebrew(demande).to_string(),
        );
        appli.version = Some(version);
        appli.demande = demande;
        appli.chemin = Some(dossier);
        appli.taille_a_venir = true;
        liste.push(appli);
    }
    liste
}

/// Un cask installé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cask {
    /// Son nom pour `brew` (`editeur-b`).
    pub nom: String,
    /// Son nom affiché, s'il est connu (`Éditeur B`).
    pub nom_affiche: Option<String>,
    pub version: Option<String>,
    /// Les applis `.app` qu'il a installées (nom du dossier : `Éditeur B.app`).
    pub applis: Vec<String>,
    /// `Caskroom/<nom>`.
    pub dossier: PathBuf,
}

/// Les applis `.app` d'une liste d'artefacts de cask :
/// `[{"app": ["X.app"], "target": "Y.app"}, {"font": […]}, …]`. La cible
/// (`target`), si elle est donnée, est le nom installé.
fn applis_des_artefacts(artefacts: &Value) -> Vec<String> {
    let mut applis = Vec::new();
    for artefact in artefacts.as_array().into_iter().flatten() {
        let Some(app) = artefact.get("app") else {
            continue;
        };
        let source = app
            .as_array()
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .or_else(|| app.as_str());
        let cible = artefact.get("target").and_then(Value::as_str).or_else(|| {
            app.as_array()
                .and_then(|a| a.get(1))
                .and_then(|o| o.get("target"))
                .and_then(Value::as_str)
        });
        if let Some(nom) = cible
            .or(source)
            .and_then(|c| Path::new(c).file_name())
            .map(|n| n.to_string_lossy().into_owned())
            && !applis.contains(&nom)
        {
            applis.push(nom);
        }
    }
    applis
}

/// Les casks d'un dossier Homebrew.
pub fn casks(prefixe: &Path) -> Vec<Cask> {
    let mut liste = Vec::new();
    for (dossier, nom) in sous_dossiers(&prefixe.join("Caskroom")) {
        let version = sous_dossiers(&dossier).pop().map(|(_, v)| v);
        let metadonnees = dossier.join(".metadata");
        // La description du cask : `.metadata/<version>/<date>/Casks/<nom>.json`,
        // la plus récente.
        let description = version.as_ref().and_then(|v| {
            sous_dossiers(&metadonnees.join(v))
                .into_iter()
                .rev()
                .find_map(|(date, _)| json(&date.join("Casks").join(format!("{nom}.json"))))
        });
        let recu = json(&metadonnees.join("INSTALL_RECEIPT.json"));
        let mut applis = recu
            .as_ref()
            .and_then(|r| r.get("uninstall_artifacts"))
            .map(applis_des_artefacts)
            .unwrap_or_default();
        if applis.is_empty()
            && let Some(artefacts) = description.as_ref().and_then(|d| d.get("artifacts"))
        {
            applis = applis_des_artefacts(artefacts);
        }
        let nom_affiche = description
            .as_ref()
            .and_then(|d| d.get("name"))
            .and_then(|n| n.as_array().and_then(|a| a.first()).or(Some(n)))
            .and_then(Value::as_str)
            .filter(|n| !n.trim().is_empty())
            .map(str::to_string);
        liste.push(Cask {
            nom,
            nom_affiche,
            version,
            applis,
            dossier,
        });
    }
    liste
}

/// Un cask sans appli `.app` retrouvée (polices, outils en ligne de
/// commande…, ou appli déplacée) : listé pour lui-même, avec son dossier
/// `Caskroom`.
pub fn appli_du_cask(cask: &Cask) -> Appli {
    let mut appli = Appli::nouvelle(
        cask.nom_affiche.as_deref().unwrap_or(&cask.nom),
        &cask.nom,
        Origine::HomebrewCask,
        t().cask_homebrew(&cask.nom),
    );
    appli.version = cask.version.clone();
    appli.chemin = Some(cask.dossier.clone());
    appli.taille_a_venir = true;
    appli
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_applis_d_un_cask_viennent_de_ses_artefacts_app() {
        let artefacts: Value = serde_json::from_str(
            r#"[
                {"app": ["Éditeur B.app"]},
                {"app": ["Outil.app", {"target": "Outil C.app"}]},
                {"app": ["Autre.app"], "target": "~/Applications/Autre D.app"},
                {"font": ["ttf/Police.ttf"], "target": "/$HOME/Library/Fonts/Police.ttf"},
                {"zap": []}
            ]"#,
        )
        .unwrap();
        assert_eq!(
            applis_des_artefacts(&artefacts),
            ["Éditeur B.app", "Outil C.app", "Autre D.app"]
        );
        assert!(applis_des_artefacts(&Value::Null).is_empty());
    }
}

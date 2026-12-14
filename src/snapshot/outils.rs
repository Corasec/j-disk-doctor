//! Les outils de développement (E8-3) :
//!
//! - les versions posées par des gestionnaires de versions (nvm, pyenv,
//!   rustup, pipx, sdkmanager…), avec leurs paquets npm globaux, d'après
//!   l'inventaire de l'onglet Dev : il vient de l'index, donc d'un scan ;
//! - les programmes de `cargo install` (`~/.cargo/.crates2.json`) ;
//! - les extensions de VS Code et de ses variantes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{Contexte, Crate, Extension, Manifeste, Outil, Raison, Signale};
use crate::applis::lire_texte;
use crate::dev::{outils, projets};
use crate::index::Index;

/// Remplit `manifeste.outils`, `manifeste.crates` et `manifeste.extensions`.
pub fn lire(contexte: &Contexte, manifeste: &mut Manifeste) {
    match &contexte.index {
        None => manifeste.signales.push(Signale {
            quoi: crate::textes::t().snapshot_versions_d_outils().into(),
            raison: Raison::SansIndex,
        }),
        Some(Err(erreur)) => manifeste.signales.push(Signale {
            quoi: crate::textes::t().snapshot_versions_d_outils().into(),
            raison: Raison::IndexIllisible(erreur.clone()),
        }),
        Some(Ok(index)) => {
            if let Err(erreur) = versions(contexte, index, manifeste) {
                manifeste.signales.push(Signale {
                    quoi: crate::textes::t().snapshot_versions_d_outils().into(),
                    raison: Raison::IndexIllisible(crate::erreur::chaine(&erreur)),
                });
            }
        }
    }
    let home = &contexte.sources.env.home;
    let cargo = (contexte.variable)("CARGO_HOME")
        .map(PathBuf::from)
        .filter(|c| c.is_absolute())
        .unwrap_or_else(|| home.join(".cargo"));
    if let Some(texte) = lire_texte(&cargo.join(".crates2.json"), 16 << 20) {
        let (crates, locales) = crates(&texte);
        manifeste.crates = crates;
        manifeste
            .signales
            .extend(locales.into_iter().map(|nom| Signale {
                quoi: nom,
                raison: Raison::CrateLocale,
            }));
    }
    manifeste.extensions = extensions(home);
}

/// Les versions de l'onglet Dev. Celles installées par le système (paquets
/// de la distribution) n'y sont pas : la liste des paquets s'en charge.
fn versions(contexte: &Contexte, index: &Index, manifeste: &mut Manifeste) -> anyhow::Result<()> {
    let env = &contexte.sources.env;
    let liste = projets::lister(index, Some(&env.home))?;
    let android = outils::racines_android(env, contexte.variable);
    for groupe in outils::inventorier(index, env, &android, &liste)? {
        if groupe.systeme {
            continue;
        }
        for version in &groupe.versions {
            if version.reinstaller.is_empty() {
                manifeste.signales.push(Signale {
                    quoi: format!("{} {}", groupe.titre(), version.libelle),
                    raison: Raison::SansCommande,
                });
                continue;
            }
            manifeste.outils.push(Outil {
                outil: groupe.outil.clone(),
                gestionnaire: groupe.gestionnaire.clone(),
                version: version.version.clone(),
                defaut: version.defaut,
                reinstaller: version.reinstaller.clone(),
                globaux: version.globaux.clone(),
            });
        }
    }
    Ok(())
}

/// Les programmes de `.crates2.json` : `{"installs": {"nom version
/// (source)": {…}}}`. Renvoie ceux qu'on peut réinstaller, et les noms de
/// ceux installés depuis un dossier local (`path+file://…`).
pub fn crates(texte: &str) -> (Vec<Crate>, Vec<String>) {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(texte) else {
        return (Vec::new(), Vec::new());
    };
    let Some(installs) = json["installs"].as_object() else {
        return (Vec::new(), Vec::new());
    };
    let mut crates = Vec::new();
    let mut locales = Vec::new();
    for cle in installs.keys() {
        let Some(nom) = cle.split_whitespace().next() else {
            continue;
        };
        let source = cle
            .rsplit_once('(')
            .and_then(|(_, s)| s.strip_suffix(')'))
            .unwrap_or_default();
        if let Some(git) = source.strip_prefix("git+") {
            // `git+https://…?branch=x#empreinte` : l'adresse seule.
            let adresse = git.split(['?', '#']).next().unwrap_or(git);
            crates.push(Crate {
                nom: nom.to_string(),
                git: Some(super::depots::sans_identifiants(adresse)),
            });
        } else if source.starts_with("path+") {
            locales.push(nom.to_string());
        } else {
            crates.push(Crate {
                nom: nom.to_string(),
                git: None,
            });
        }
    }
    crates.sort();
    locales.sort();
    (crates, locales)
}

/// Les éditeurs de la famille VS Code : leur nom (la commande, ou
/// `flatpak:<identifiant>` pour une installation flatpak, qui range ses
/// extensions dans son bac à sable), leur dossier d'extensions. Le snap de
/// VS Code utilise `~/.vscode`, comme le paquet.
const EDITEURS: &[(&str, &str)] = &[
    ("code", ".vscode/extensions"),
    ("code-insiders", ".vscode-insiders/extensions"),
    ("codium", ".vscode-oss/extensions"),
    (
        "flatpak:com.visualstudio.code",
        ".var/app/com.visualstudio.code/data/vscode/extensions",
    ),
    (
        "flatpak:com.vscodium.codium",
        ".var/app/com.vscodium.codium/data/codium/extensions",
    ),
];

fn extensions(home: &Path) -> Vec<Extension> {
    let mut toutes = Vec::new();
    for (editeur, dossier) in EDITEURS {
        let dossier = home.join(dossier);
        let ids = lire_texte(&dossier.join("extensions.json"), 16 << 20)
            .and_then(|t| ids_du_registre(&t))
            .unwrap_or_else(|| ids_des_dossiers(&dossier));
        toutes.extend(ids.into_iter().map(|id| Extension {
            editeur: editeur.to_string(),
            id,
        }));
    }
    toutes
}

/// `extensions.json` (les versions récentes) : `[{"identifier": {"id":
/// "editeur.nom"}, …}]`.
pub fn ids_du_registre(texte: &str) -> Option<BTreeSet<String>> {
    let json: serde_json::Value = serde_json::from_str(texte).ok()?;
    Some(
        json.as_array()?
            .iter()
            .filter_map(|e| e["identifier"]["id"].as_str())
            .map(str::to_lowercase)
            .collect(),
    )
}

/// Sans `extensions.json` : les noms des dossiers, `editeur.nom-1.2.3`
/// (parfois suivi de la plateforme, `-linux-x64`). Ceux que l'éditeur a
/// marqués à retirer (`.obsolete`) ne comptent pas.
fn ids_des_dossiers(dossier: &Path) -> BTreeSet<String> {
    let obsoletes: serde_json::Value = lire_texte(&dossier.join(".obsolete"), 1 << 20)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return BTreeSet::new();
    };
    entrees
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|nom| obsoletes.get(nom).is_none())
        .filter_map(|nom| id_du_dossier(&nom))
        .collect()
}

/// `editeur.nom-1.2.3-linux-x64` → `editeur.nom`.
pub fn id_du_dossier(nom: &str) -> Option<String> {
    if nom.starts_with('.') || !nom.contains('.') {
        return None;
    }
    let fin = nom
        .char_indices()
        .find(|&(i, c)| {
            c == '-'
                && nom[i + 1..]
                    .chars()
                    .next()
                    .is_some_and(|d| d.is_ascii_digit())
        })
        .map_or(nom.len(), |(i, _)| i);
    Some(nom[..fin].to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_crates_du_registre_et_de_git_se_reinstallent_les_locales_sont_signalees() {
        let texte = r#"{"installs": {
            "outil-a 14.1.0 (registry+https://github.com/rust-lang/crates.io-index)": {},
            "outil-b 0.3.0 (sparse+https://index.crates.io/)": {},
            "outil-c 0.1.0 (git+https://example.invalid/ana/outil-c?branch=main#0123abcd)": {},
            "outil-d 0.1.0 (path+file:///home/ana/projets/outil-d)": {}
        }}"#;
        let (crates, locales) = crates(texte);
        assert_eq!(
            crates,
            vec![
                Crate {
                    nom: "outil-a".into(),
                    git: None
                },
                Crate {
                    nom: "outil-b".into(),
                    git: None
                },
                Crate {
                    nom: "outil-c".into(),
                    git: Some("https://example.invalid/ana/outil-c".into())
                },
            ]
        );
        assert_eq!(locales, vec!["outil-d"]);
    }

    #[test]
    fn un_fichier_de_cargo_abime_ne_donne_rien() {
        assert_eq!(crates("pas du json"), (Vec::new(), Vec::new()));
    }

    #[test]
    fn le_registre_des_extensions_donne_leurs_identifiants() {
        let texte = r#"[
            {"identifier": {"id": "Editeur-A.Extension-Un"}, "version": "1.0.0"},
            {"identifier": {"id": "editeur-b.deux"}, "version": "2.1.0"}
        ]"#;
        let ids: Vec<String> = ids_du_registre(texte).unwrap().into_iter().collect();
        assert_eq!(ids, vec!["editeur-a.extension-un", "editeur-b.deux"]);
    }

    #[test]
    fn le_nom_d_un_dossier_d_extension_perd_sa_version_et_sa_plateforme() {
        assert_eq!(
            id_du_dossier("editeur-a.extension-un-1.2.3").as_deref(),
            Some("editeur-a.extension-un")
        );
        assert_eq!(
            id_du_dossier("editeur-b.deux-2024.1.0-linux-x64").as_deref(),
            Some("editeur-b.deux")
        );
        assert_eq!(id_du_dossier(".obsolete"), None);
        assert_eq!(id_du_dossier("sans-point"), None);
    }

    #[test]
    fn sans_registre_les_dossiers_comptent_sauf_les_obsoletes() {
        let dossier = tempfile::tempdir().unwrap();
        for nom in [
            "editeur-a.un-1.0.0",
            "editeur-a.un-0.9.0",
            "editeur-b.deux-3.0.0",
        ] {
            std::fs::create_dir(dossier.path().join(nom)).unwrap();
        }
        std::fs::write(
            dossier.path().join(".obsolete"),
            r#"{"editeur-b.deux-3.0.0": true}"#,
        )
        .unwrap();
        let ids: Vec<String> = ids_des_dossiers(dossier.path()).into_iter().collect();
        assert_eq!(ids, vec!["editeur-a.un"]);
    }
}

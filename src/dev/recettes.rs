//! Comment recréer un dossier régénérable (E5-12, D-42) : la commande
//! exacte, adaptée au projet, calculée **avant** la suppression (après, un
//! environnement Python n'est plus reconnaissable : son `pyvenv.cfg` est
//! parti avec lui).
//!
//! La sorte du dossier vient de [`Sorte::de`], avec les repères lus sur le
//! disque (lecture seule) ; la commande dépend des fichiers du projet :
//! fichier de verrouillage de Node (`npm ci`, `pnpm install
//! --frozen-lockfile`…), outil Python (`uv sync`, `poetry install`…),
//! wrapper Gradle, Flutter ou Dart. Elle commence par `cd <projet> &&`,
//! chemin échappé pour le shell (S-11), pour être collée n'importe où.

use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::projets::Sorte;
use super::reperes::{REPERES, Reperes};
use crate::commande::texte_shell;

/// La recette d'un dossier régénérable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recette {
    pub sorte: Sorte,
    /// Le dossier où lancer les commandes : celui qui contient le dossier.
    pub projet: PathBuf,
    /// Les commandes, dans l'ordre ; vide : le dossier se recrée seul (à la
    /// prochaine construction).
    pub etapes: Vec<Vec<String>>,
    /// Ce que la commande ne refait pas (des paquets Python inconnus).
    pub note: Option<&'static str>,
}

impl Recette {
    /// Les commandes, sans le `cd` : `npm ci`, ou ce que dit la sorte quand
    /// le dossier se recrée seul.
    pub fn etapes_texte(&self) -> String {
        if self.etapes.is_empty() {
            return self.sorte.recreer().to_string();
        }
        self.etapes
            .iter()
            .map(|e| texte_shell(e))
            .collect::<Vec<_>>()
            .join(" && ")
    }

    /// La commande complète, à coller dans un terminal : `cd '/home/ana/projet-a'
    /// && npm ci`. `None` si le dossier se recrée seul.
    pub fn commande(&self) -> Option<String> {
        if self.etapes.is_empty() {
            return None;
        }
        let projet = self.projet.to_string_lossy().into_owned();
        Some(format!(
            "cd {} && {}",
            texte_shell(&[projet]),
            self.etapes_texte()
        ))
    }
}

/// La recette d'un dossier, s'il est régénérable, d'après le disque.
pub fn pour_dossier(chemin: &Path) -> Option<Recette> {
    let nom = chemin.file_name()?;
    let projet = chemin.parent()?;
    let sorte = Sorte::de(
        nom.as_bytes(),
        reperes_sur_disque(chemin),
        reperes_sur_disque(projet),
    )?;
    Some(recette(sorte, projet, &nom.to_string_lossy()))
}

/// La recette d'un dossier `nom` de sorte connue, dans `projet`.
pub fn recette(sorte: Sorte, projet: &Path, nom: &str) -> Recette {
    let existe = |f: &str| projet.join(f).symlink_metadata().is_ok();
    let mots = |m: &[&str]| m.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let mut note = None;
    let etapes = match sorte {
        Sorte::ModulesNode => vec![mots(if existe("pnpm-lock.yaml") {
            &["pnpm", "install", "--frozen-lockfile"]
        } else if existe("yarn.lock") {
            &["yarn", "install"]
        } else if existe("bun.lock") || existe("bun.lockb") {
            &["bun", "install"]
        } else if existe("package-lock.json") || existe("npm-shrinkwrap.json") {
            &["npm", "ci"]
        } else {
            &["npm", "install"]
        })],
        Sorte::CibleCargo => vec![mots(&["cargo", "build"])],
        Sorte::Gradle => vec![mots(if existe("gradlew") {
            &["./gradlew", "build"]
        } else {
            &["gradle", "build"]
        })],
        Sorte::Dart => vec![mots(if depend_de_flutter(projet) {
            &["flutter", "pub", "get"]
        } else {
            &["dart", "pub", "get"]
        })],
        Sorte::VendorComposer => vec![mots(&["composer", "install"])],
        Sorte::EnvironnementPython => {
            if existe("uv.lock") {
                vec![mots(&["uv", "sync"])]
            } else if existe("poetry.lock") {
                vec![mots(&["poetry", "install"])]
            } else if existe("Pipfile.lock") || existe("Pipfile") {
                vec![mots(&["pipenv", "install"])]
            } else {
                let mut etapes = vec![mots(&["python3", "-m", "venv", nom])];
                if existe("requirements.txt") {
                    etapes.push(vec![
                        format!("{nom}/bin/pip"),
                        "install".into(),
                        "-r".into(),
                        "requirements.txt".into(),
                    ]);
                } else {
                    note = Some("ses paquets ne sont pas connus : à réinstaller à la main");
                }
                etapes
            }
        }
        Sorte::CacheWeb | Sorte::CacheMarque => Vec::new(),
    };
    Recette {
        sorte,
        projet: projet.to_path_buf(),
        etapes,
        note,
    }
}

/// Les repères présents dans un dossier, lus sur le disque (sans suivre
/// les liens symboliques).
fn reperes_sur_disque(dossier: &Path) -> Reperes {
    let mut reperes = Reperes::default();
    for nom in REPERES {
        if dossier.join(nom).symlink_metadata().is_ok() {
            reperes.noter(nom.as_bytes());
        }
    }
    reperes
}

/// `pubspec.yaml` déclare-t-il Flutter (`sdk: flutter`) ? Seul le début
/// du fichier est lu.
fn depend_de_flutter(projet: &Path) -> bool {
    let Ok(fichier) = std::fs::File::open(projet.join("pubspec.yaml")) else {
        return false;
    };
    let mut debut = String::new();
    let _ = fichier.take(64 * 1024).read_to_string(&mut debut);
    debut.contains("sdk: flutter")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Un projet jetable `~/projet-a` avec ces fichiers, et le dossier
    /// régénérable `dossier` (avec ses propres fichiers).
    fn projet(fichiers: &[&str], dossier: &str, dedans: &[&str]) -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let projet = tmp.path().join("projet-a");
        fs::create_dir_all(projet.join(dossier)).unwrap();
        for f in fichiers {
            fs::write(projet.join(f), "").unwrap();
        }
        for f in dedans {
            fs::write(projet.join(dossier).join(f), "").unwrap();
        }
        let chemin = projet.join(dossier);
        (tmp, chemin)
    }

    fn commande(chemin: &Path) -> String {
        pour_dossier(chemin).unwrap().etapes_texte()
    }

    #[test]
    fn node_suit_le_fichier_de_verrouillage() {
        for (verrou, attendu) in [
            ("package-lock.json", "npm ci"),
            ("pnpm-lock.yaml", "pnpm install --frozen-lockfile"),
            ("yarn.lock", "yarn install"),
            ("bun.lock", "bun install"),
        ] {
            let (_tmp, chemin) = projet(&["package.json", verrou], "node_modules", &[]);
            assert_eq!(commande(&chemin), attendu, "{verrou}");
        }
        let (_tmp, chemin) = projet(&["package.json"], "node_modules", &[]);
        assert_eq!(commande(&chemin), "npm install", "sans verrou");
    }

    #[test]
    fn la_commande_complete_commence_par_le_cd_du_projet_echappe() {
        let (tmp, chemin) = projet(&["Cargo.toml"], "target", &[]);
        let recette = pour_dossier(&chemin).unwrap();
        assert_eq!(
            recette.commande().unwrap(),
            format!("cd {}/projet-a && cargo build", tmp.path().display())
        );

        // Un nom de projet piégé reste un seul argument (S-11).
        let piege = tmp.path().join("a; rm -rf ~");
        fs::create_dir_all(piege.join("target")).unwrap();
        fs::write(piege.join("Cargo.toml"), "").unwrap();
        let commande = pour_dossier(&piege.join("target"))
            .unwrap()
            .commande()
            .unwrap();
        assert!(commande.contains("'"), "{commande}");
        assert!(
            commande.ends_with("/a; rm -rf ~' && cargo build"),
            "{commande}"
        );
    }

    #[test]
    fn python_suit_l_outil_du_projet() {
        let venv = |fichiers: &[&str]| {
            let (tmp, chemin) = projet(fichiers, ".venv", &["pyvenv.cfg"]);
            (tmp, pour_dossier(&chemin).unwrap())
        };
        assert_eq!(venv(&["uv.lock"]).1.etapes_texte(), "uv sync");
        assert_eq!(venv(&["poetry.lock"]).1.etapes_texte(), "poetry install");
        assert_eq!(venv(&["Pipfile"]).1.etapes_texte(), "pipenv install");
        let (_tmp, avec_liste) = venv(&["requirements.txt"]);
        assert_eq!(
            avec_liste.etapes_texte(),
            "python3 -m venv .venv && .venv/bin/pip install -r requirements.txt"
        );
        assert_eq!(avec_liste.note, None);
        let (_tmp, sans_liste) = venv(&[]);
        assert_eq!(sans_liste.etapes_texte(), "python3 -m venv .venv");
        assert!(
            sans_liste.note.is_some(),
            "les paquets perdus sont signalés"
        );
    }

    #[test]
    fn gradle_flutter_dart_et_composer() {
        let (_t1, gradle) = projet(&["build.gradle", "gradlew"], "build", &[]);
        assert_eq!(commande(&gradle), "./gradlew build");
        let (_t2, sans_wrapper) = projet(&["build.gradle"], ".gradle", &[]);
        assert_eq!(commande(&sans_wrapper), "gradle build");

        let (t3, flutter) = projet(&["pubspec.yaml"], ".dart_tool", &[]);
        fs::write(
            t3.path().join("projet-a/pubspec.yaml"),
            "dependencies:\n  flutter:\n    sdk: flutter\n",
        )
        .unwrap();
        assert_eq!(commande(&flutter), "flutter pub get");
        let (_t4, dart) = projet(&["pubspec.yaml"], ".dart_tool", &[]);
        assert_eq!(commande(&dart), "dart pub get");

        let (_t5, php) = projet(&["composer.json"], "vendor", &[]);
        assert_eq!(commande(&php), "composer install");
    }

    #[test]
    fn un_cache_se_recree_seul_sans_commande() {
        let (_tmp, chemin) = projet(&["package.json"], ".next", &[]);
        let recette = pour_dossier(&chemin).unwrap();
        assert_eq!(recette.commande(), None);
        assert_eq!(recette.etapes_texte(), Sorte::CacheWeb.recreer());
    }

    #[test]
    fn un_dossier_ordinaire_n_a_pas_de_recette() {
        // `build/` hors d'un projet Gradle ou Dart, `node_modules` sans
        // package.json : rien n'est deviné d'après le nom seul.
        let (_t1, build) = projet(&["README.md"], "build", &[]);
        assert_eq!(pour_dossier(&build), None);
        let (_t2, modules) = projet(&[], "node_modules", &[]);
        assert_eq!(pour_dossier(&modules), None);
    }
}

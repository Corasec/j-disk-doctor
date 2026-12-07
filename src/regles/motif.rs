//! Les chemins des règles : résolution de `~` et des variables XDG, motifs `*`.
//!
//! Dans un fichier de règles, un chemin s'écrit pour toutes les machines
//! (`~/.gradle/caches`, `$XDG_CACHE_HOME/pip`). Au chargement, il devient un
//! chemin absolu propre à la machine, découpé en composants, où chaque
//! composant peut contenir des `*` (`$XDG_CONFIG_HOME/*/Cache`).

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

/// Les dossiers de l'utilisateur, selon la spécification XDG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environnement {
    pub home: PathBuf,
    /// `$XDG_CACHE_HOME`, par défaut `~/.cache`.
    pub cache: PathBuf,
    /// `$XDG_CONFIG_HOME`, par défaut `~/.config`.
    pub config: PathBuf,
    /// `$XDG_DATA_HOME`, par défaut `~/.local/share`.
    pub donnees: PathBuf,
    /// `$XDG_STATE_HOME`, par défaut `~/.local/state`.
    pub etat: PathBuf,
}

impl Environnement {
    /// L'environnement à partir du dossier personnel et d'une fonction qui
    /// lit les variables (pour pouvoir tester sans le vrai environnement).
    pub fn depuis(home: &Path, variable: impl Fn(&str) -> Option<String>) -> Self {
        // Une variable XDG relative ou vide est ignorée, comme le demande la spécification.
        let xdg = |nom: &str, defaut: &str| match variable(nom) {
            Some(v) if Path::new(&v).is_absolute() => PathBuf::from(v),
            _ => home.join(defaut),
        };
        Self {
            home: home.to_path_buf(),
            cache: xdg("XDG_CACHE_HOME", ".cache"),
            config: xdg("XDG_CONFIG_HOME", ".config"),
            donnees: xdg("XDG_DATA_HOME", ".local/share"),
            etat: xdg("XDG_STATE_HOME", ".local/state"),
        }
    }

    /// L'environnement du processus en cours (`None` si `HOME` est absent).
    pub fn actuel() -> Option<Self> {
        let home = std::env::var_os("HOME")?;
        Some(Self::depuis(Path::new(&home), |nom| {
            std::env::var(nom).ok()
        }))
    }
}

/// Un chemin de règle résolu : des composants dont chacun peut contenir des `*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Motif {
    composants: Vec<OsString>,
}

impl Motif {
    /// Résout un chemin écrit dans une règle. Il doit commencer par `~`, par
    /// une variable XDG (`$XDG_CACHE_HOME`…) ou par `/`.
    pub fn analyser(texte: &str, env: &Environnement) -> Result<Self, String> {
        // `split_once` coupe au premier `/` : (`$XDG_CACHE_HOME`, `pip`).
        let (debut, reste) = texte.split_once('/').unwrap_or((texte, ""));
        let base: &Path = match debut {
            "~" => &env.home,
            "$XDG_CACHE_HOME" => &env.cache,
            "$XDG_CONFIG_HOME" => &env.config,
            "$XDG_DATA_HOME" => &env.donnees,
            "$XDG_STATE_HOME" => &env.etat,
            "" => Path::new("/"),
            v if v.starts_with('$') => {
                return Err(format!(
                    "« {texte} » : variable inconnue {v} (seules ~ et les variables XDG sont permises)"
                ));
            }
            _ => {
                return Err(format!(
                    "« {texte} » : un chemin doit commencer par ~, $XDG_… ou /"
                ));
            }
        };

        let mut composants = Vec::new();
        for composant in base.join(reste).components() {
            match composant {
                Component::Normal(nom) => composants.push(nom.to_owned()),
                Component::ParentDir => {
                    return Err(format!("« {texte} » : « .. » est interdit dans un chemin"));
                }
                // La racine et les `.` n'ajoutent rien.
                _ => {}
            }
        }
        if composants.is_empty() {
            return Err(format!(
                "« {texte} » : la racine / ne peut pas être une règle"
            ));
        }
        Ok(Self { composants })
    }

    /// Les noms qui composent le motif (sans la racine), `*` compris.
    pub fn composants(&self) -> &[OsString] {
        &self.composants
    }

    /// Nombre de composants : plus il y en a, plus la règle est précise.
    pub fn profondeur(&self) -> usize {
        self.composants.len()
    }

    /// Le motif couvre-t-il ce chemin (le chemin lui-même ou un de ses
    /// ancêtres correspond au motif) ? `Some(true)` si c'est le chemin
    /// lui-même, `Some(false)` s'il est à l'intérieur, `None` sinon.
    pub fn couvre(&self, chemin: &Path) -> Option<bool> {
        let noms = noms(chemin);
        if noms.len() < self.composants.len() {
            return None;
        }
        // `zip` avance dans les deux listes en même temps ; `all` vérifie
        // que chaque paire correspond.
        let correspond = self
            .composants
            .iter()
            .zip(&noms)
            .all(|(motif, nom)| correspond(motif, nom));
        correspond.then_some(noms.len() == self.composants.len())
    }

    /// Le motif désigne-t-il quelque chose **à l'intérieur** de ce chemin ?
    /// (Pour savoir si un dossier contient un élément protégé.)
    pub fn est_dans(&self, chemin: &Path) -> bool {
        let noms = noms(chemin);
        noms.len() < self.composants.len()
            && noms
                .iter()
                .zip(&self.composants)
                .all(|(nom, motif)| correspond(motif, nom))
    }
}

/// Les noms qui composent un chemin absolu (sans la racine).
fn noms(chemin: &Path) -> Vec<&OsStr> {
    chemin
        .components()
        .filter_map(|c| match c {
            Component::Normal(nom) => Some(nom),
            _ => None,
        })
        .collect()
}

/// Un nom correspond-il à un composant de motif (avec ses éventuelles `*`) ?
pub fn nom_correspond(motif: &OsStr, nom: &OsStr) -> bool {
    correspond(motif, nom)
}

/// Un nom correspond-il à un motif où `*` remplace n'importe quelle suite de
/// caractères (même vide) ? La comparaison se fait sur les octets : un nom
/// non UTF-8 fonctionne aussi.
fn correspond(motif: &OsStr, nom: &OsStr) -> bool {
    let (m, n) = (motif.as_bytes(), nom.as_bytes());
    let (mut i, mut j) = (0, 0);
    // Position de la dernière `*` vue, et position dans le nom à ce moment :
    // en cas d'échec, on revient là en faisant absorber un octet de plus à `*`.
    let mut retour: Option<(usize, usize)> = None;
    while j < n.len() {
        if i < m.len() && m[i] == b'*' {
            retour = Some((i, j));
            i += 1;
        } else if i < m.len() && m[i] == n[j] {
            i += 1;
            j += 1;
        } else if let Some((etoile, position)) = retour {
            i = etoile + 1;
            j = position + 1;
            retour = Some((etoile, position + 1));
        } else {
            return false;
        }
    }
    // Il ne doit rester que des `*` dans le motif.
    m[i..].iter().all(|&c| c == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_test(variables: &[(&str, &str)]) -> Environnement {
        let carte: HashMap<String, String> = variables
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Environnement::depuis(Path::new("/home/ana"), |k| carte.get(k).cloned())
    }

    fn motif(texte: &str) -> Motif {
        Motif::analyser(texte, &env_test(&[])).unwrap()
    }

    fn os(s: &str) -> &OsStr {
        OsStr::new(s)
    }

    #[test]
    fn sans_variables_xdg_les_dossiers_par_defaut_sont_utilises() {
        let env = env_test(&[]);
        assert_eq!(env.cache, Path::new("/home/ana/.cache"));
        assert_eq!(env.config, Path::new("/home/ana/.config"));
        assert_eq!(env.donnees, Path::new("/home/ana/.local/share"));
        assert_eq!(env.etat, Path::new("/home/ana/.local/state"));
    }

    #[test]
    fn une_variable_xdg_absolue_est_respectee_une_relative_ignoree() {
        let env = env_test(&[
            ("XDG_CACHE_HOME", "/tmp/cache"),
            ("XDG_CONFIG_HOME", "conf"),
        ]);
        assert_eq!(env.cache, Path::new("/tmp/cache"));
        assert_eq!(env.config, Path::new("/home/ana/.config"));
    }

    #[test]
    fn le_tilde_et_les_variables_sont_resolus() {
        let env = env_test(&[("XDG_CACHE_HOME", "/data/cache")]);
        let pip = Motif::analyser("$XDG_CACHE_HOME/pip", &env).unwrap();
        let gradle = Motif::analyser("~/.gradle/caches", &env).unwrap();

        assert_eq!(pip.couvre(Path::new("/data/cache/pip")), Some(true));
        assert_eq!(
            gradle.couvre(Path::new("/home/ana/.gradle/caches")),
            Some(true)
        );
    }

    #[test]
    fn les_chemins_dangereux_ou_ambigus_sont_refuses() {
        let env = env_test(&[]);
        for texte in ["relatif/x", "$HOME/x", "~/a/../b", "/", "~user/x"] {
            assert!(Motif::analyser(texte, &env).is_err(), "{texte} accepté");
        }
    }

    #[test]
    fn couvre_distingue_le_chemin_lui_meme_et_son_contenu() {
        let m = motif("~/.cache");

        assert_eq!(m.couvre(Path::new("/home/ana/.cache")), Some(true));
        assert_eq!(m.couvre(Path::new("/home/ana/.cache/pip/x")), Some(false));
        assert_eq!(m.couvre(Path::new("/home/ana")), None);
        assert_eq!(m.couvre(Path::new("/home/ana/.cachette")), None);
    }

    #[test]
    fn l_etoile_remplace_un_seul_niveau() {
        let m = motif("$XDG_CONFIG_HOME/*/Cache");

        assert_eq!(
            m.couvre(Path::new("/home/ana/.config/Slack/Cache")),
            Some(true)
        );
        assert_eq!(m.couvre(Path::new("/home/ana/.config/a/b/Cache")), None);
    }

    #[test]
    fn est_dans_repere_un_element_a_l_interieur() {
        let ssh = motif("~/.ssh");

        assert!(ssh.est_dans(Path::new("/home/ana")));
        assert!(ssh.est_dans(Path::new("/")));
        assert!(!ssh.est_dans(Path::new("/home/ana/.ssh")), "lui-même");
        assert!(!ssh.est_dans(Path::new("/home/bob")));
    }

    #[test]
    fn correspondance_avec_etoiles() {
        assert!(correspond(os("*"), os("n'importe")));
        assert!(correspond(os("Cache*"), os("CacheStorage")));
        assert!(correspond(os("*Cache"), os("GPUCache")));
        assert!(correspond(os("a*b*c"), os("aXXbYYc")));
        assert!(correspond(os("a*b"), os("ab")));
        assert!(!correspond(os("a*b"), os("aXc")));
        assert!(!correspond(os("Cache"), os("cache")), "sensible à la casse");
    }

    #[test]
    fn un_nom_non_utf8_peut_correspondre() {
        use std::os::unix::ffi::OsStrExt;
        assert!(correspond(os("*"), OsStr::from_bytes(b"\xFF\xFE")));
    }
}

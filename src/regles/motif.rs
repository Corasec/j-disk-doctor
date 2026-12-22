//! Les chemins des règles : résolution de `~`, des variables XDG et de
//! celles des outils ([`VARIABLES_OUTILS`]), motifs `*`.
//!
//! Dans un fichier de règles, un chemin s'écrit pour toutes les machines
//! (`~/.gradle/caches`, `$XDG_CACHE_HOME/pip`). Au chargement, il devient un
//! chemin absolu propre à la machine, découpé en composants, où chaque
//! composant peut contenir des `*` (`$XDG_CONFIG_HOME/*/Cache`).
//!
//! Un composant `**` (seul entre deux `/`) remplace **n'importe quel nombre
//! de niveaux**, même aucun : `$XDG_CONFIG_HOME/**/GPUCache` couvre
//! `~/.config/appli-a/GPUCache` comme `~/.config/appli-a/Partitions/b/GPUCache`.
//! Un seul par motif, jamais en dernier, et après au moins deux noms fixes
//! (`/**/Cache` désignerait tout le disque).

use crate::textes::t;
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
    /// Le système : les chemins `chemins_macos` d'une règle ne servent que
    /// sur macOS (D-111). [`plateforme::ICI`](crate::plateforme::ICI) par
    /// défaut ; les tests le changent pour couvrir macOS sous Linux.
    pub systeme: crate::plateforme::Systeme,
    /// Les variables d'outils posées (AUDIT P-11), déjà vérifiées ; les
    /// autres prennent leur place par défaut ([`Environnement::outil`]).
    pub outils: std::collections::BTreeMap<String, PathBuf>,
}

/// Les variables propres aux outils qui déplacent leurs dossiers (AUDIT
/// P-11), et leur place par défaut dans le dossier personnel. Un dossier
/// rangé à la manière de `xdg-ninja` pose `GNUPGHOME=~/.local/share/gnupg`,
/// `CARGO_HOME=~/.local/share/cargo`… : les règles s'écrivent
/// `$GNUPGHOME`, `$CARGO_HOME/registry/cache` et suivent. `GOMODCACHE`
/// vaut par défaut `$GOPATH/pkg/mod` (voir [`Environnement::outil`]).
pub const VARIABLES_OUTILS: [(&str, &str); 7] = [
    ("GNUPGHOME", ".gnupg"),
    ("PASSWORD_STORE_DIR", ".password-store"),
    ("CARGO_HOME", ".cargo"),
    ("RUSTUP_HOME", ".rustup"),
    ("GOPATH", "go"),
    ("GOMODCACHE", "go/pkg/mod"),
    ("GRADLE_USER_HOME", ".gradle"),
];

impl Environnement {
    /// L'environnement à partir du dossier personnel et d'une fonction qui
    /// lit les variables (pour pouvoir tester sans le vrai environnement).
    pub fn depuis(home: &Path, variable: impl Fn(&str) -> Option<String>) -> Self {
        // Une variable XDG relative ou vide est ignorée, comme le demande la
        // spécification ; la racine `/` aussi (AUDIT L8-5) : ce n'est pas un
        // dossier de configuration, et `$XDG_CONFIG_HOME/**/…` y désignerait
        // tout le disque.
        let xdg = |nom: &str, defaut: &str| match variable(nom) {
            Some(v) if Path::new(&v).is_absolute() && Path::new(&v) != Path::new("/") => {
                PathBuf::from(v)
            }
            _ => home.join(defaut),
        };
        // Mêmes exigences pour les variables d'outils. `GOPATH` peut être
        // une liste (`a:b`) : Go range ses modules dans la première.
        let mut outils = std::collections::BTreeMap::new();
        for (nom, _) in VARIABLES_OUTILS {
            let valeur = variable(nom).map(|v| match nom {
                "GOPATH" => v.split(':').next().unwrap_or_default().to_string(),
                _ => v,
            });
            if let Some(v) = valeur
                && Path::new(&v).is_absolute()
                && Path::new(&v) != Path::new("/")
            {
                outils.insert(nom.to_string(), PathBuf::from(v));
            }
        }
        Self {
            home: home.to_path_buf(),
            cache: xdg("XDG_CACHE_HOME", ".cache"),
            config: xdg("XDG_CONFIG_HOME", ".config"),
            donnees: xdg("XDG_DATA_HOME", ".local/share"),
            etat: xdg("XDG_STATE_HOME", ".local/state"),
            systeme: crate::plateforme::ICI,
            outils,
        }
    }

    /// Le dossier désigné par une variable d'outil de [`VARIABLES_OUTILS`] :
    /// sa valeur si elle est posée, sinon sa place par défaut (`GOMODCACHE` :
    /// `$GOPATH/pkg/mod`). `None` pour une autre variable.
    pub fn outil(&self, nom: &str) -> Option<PathBuf> {
        if let Some(valeur) = self.outils.get(nom) {
            return Some(valeur.clone());
        }
        if nom == "GOMODCACHE" {
            return Some(self.outil("GOPATH")?.join("pkg/mod"));
        }
        VARIABLES_OUTILS
            .iter()
            .find(|(n, _)| *n == nom)
            .map(|(_, defaut)| self.home.join(defaut))
    }

    /// L'environnement du processus en cours (`None` si `HOME` est absent).
    pub fn actuel() -> Option<Self> {
        let home = std::env::var_os("HOME")?;
        Some(Self::depuis(Path::new(&home), |nom| {
            std::env::var(nom).ok()
        }))
    }
}

/// Un chemin de règle résolu : des composants dont chacun peut contenir des
/// `*`, et au plus un composant `**`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Motif {
    composants: Vec<OsString>,
    /// Le rang du composant `**`, s'il y en a un.
    joker: Option<usize>,
}

/// Le composant qui remplace n'importe quel nombre de niveaux.
pub const JOKER: &str = "**";

impl Motif {
    /// Le motif qui désigne ce chemin absolu, trouvé sur le disque (AUDIT
    /// P-11). Un `*` dans un nom y garde son sens : il ne peut qu'élargir ce
    /// qui est désigné, jamais le réduire. `None` pour la racine ou un
    /// chemin relatif.
    pub fn exact(chemin: &Path) -> Option<Self> {
        if !chemin.is_absolute() {
            return None;
        }
        let composants: Vec<OsString> = chemin
            .components()
            .filter_map(|c| match c {
                Component::Normal(nom) => Some(nom.to_owned()),
                _ => None,
            })
            .collect();
        (!composants.is_empty()).then_some(Self {
            composants,
            joker: None,
        })
    }

    /// Résout un chemin écrit dans une règle. Il doit commencer par `~`, par
    /// une variable XDG (`$XDG_CACHE_HOME`…) ou d'outil (`$CARGO_HOME`…,
    /// [`VARIABLES_OUTILS`]), ou par `/`.
    pub fn analyser(texte: &str, env: &Environnement) -> Result<Self, String> {
        // `split_once` coupe au premier `/` : (`$XDG_CACHE_HOME`, `pip`).
        let (debut, reste) = texte.split_once('/').unwrap_or((texte, ""));
        let outil;
        let base: &Path = match debut {
            "~" => &env.home,
            "$XDG_CACHE_HOME" => &env.cache,
            "$XDG_CONFIG_HOME" => &env.config,
            "$XDG_DATA_HOME" => &env.donnees,
            "$XDG_STATE_HOME" => &env.etat,
            "" => Path::new("/"),
            v if v.starts_with('$') => match env.outil(&v[1..]) {
                Some(chemin) => {
                    outil = chemin;
                    &outil
                }
                None => return Err(t().variable_inconnue(texte, v)),
            },
            _ => {
                return Err(t().debut_de_chemin(texte));
            }
        };

        let mut composants = Vec::new();
        for composant in base.join(reste).components() {
            match composant {
                Component::Normal(nom) => composants.push(nom.to_owned()),
                Component::ParentDir => {
                    return Err(t().parent_interdit(texte));
                }
                // La racine et les `.` n'ajoutent rien.
                _ => {}
            }
        }
        if composants.is_empty() {
            return Err(t().racine_interdite(texte));
        }
        let mut joker = None;
        for (rang, composant) in composants.iter().enumerate() {
            let octets = composant.as_bytes();
            if octets == JOKER.as_bytes() {
                if joker.is_some() {
                    return Err(t().un_seul_joker(texte));
                }
                joker = Some(rang);
            } else if octets.windows(2).any(|w| w == b"**") {
                return Err(t().joker_seul(texte));
            }
        }
        if let Some(rang) = joker {
            if rang + 1 == composants.len() {
                return Err(t().joker_en_dernier(texte));
            }
            // Écrit en dur, `**` demande deux dossiers avant : `/home/**/Cache`
            // couvrirait les dossiers de tous les comptes. Après `~` ou une
            // variable XDG, le dossier choisi suffit, pourvu qu'il ne soit pas
            // la racine : `XDG_CONFIG_HOME=/cfg` est permis (AUDIT L8-5 :
            // c'était un plantage au lancement, les règles fournies l'utilisant).
            let minimum = if debut.is_empty() { 2 } else { 1 };
            if rang < minimum {
                return Err(t().joker_trop_haut(texte));
            }
        }
        Ok(Self { composants, joker })
    }

    /// Le motif contient-il `**` ?
    pub fn a_joker(&self) -> bool {
        self.joker.is_some()
    }

    /// Le motif vise-t-il `/etc` (les règles de sauvegarde de `/etc`) ?
    pub fn sous_etc(&self) -> bool {
        self.composants.first().is_some_and(|c| c == "etc")
    }

    /// Les noms qui composent le motif (sans la racine), `*` compris.
    pub fn composants(&self) -> &[OsString] {
        &self.composants
    }

    /// Nombre de noms fixes (sans `**`) : plus il y en a, plus la règle est
    /// précise. Un motif sans `**` couvre exactement des chemins de cette
    /// profondeur.
    pub fn profondeur(&self) -> usize {
        self.composants.len() - usize::from(self.joker.is_some())
    }

    /// Le motif couvre-t-il ce chemin (le chemin lui-même ou un de ses
    /// ancêtres correspond au motif) ? `Some(true)` si c'est le chemin
    /// lui-même, `Some(false)` s'il est à l'intérieur, `None` sinon.
    pub fn couvre(&self, chemin: &Path) -> Option<bool> {
        self.couverture(chemin).map(|(exacte, _)| exacte)
    }

    /// Comme [`couvre`](Self::couvre), avec en plus le nombre de niveaux du
    /// dossier qui correspond au motif (le chemin lui-même, ou l'ancêtre le
    /// plus profond qui correspond) : sert à choisir la règle la plus précise.
    pub fn couverture(&self, chemin: &Path) -> Option<(bool, usize)> {
        let noms = noms(chemin);
        let Some(rang) = self.joker else {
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
            return correspond
                .then_some((noms.len() == self.composants.len(), self.composants.len()));
        };
        let (avant, apres) = (&self.composants[..rang], &self.composants[rang + 1..]);
        if noms.len() < avant.len() + apres.len()
            || !avant.iter().zip(&noms).all(|(m, n)| correspond(m, n))
        {
            return None;
        }
        // `**` absorbe de zéro à autant de niveaux qu'il faut : on essaie
        // chaque longueur, du chemin entier vers ses ancêtres. La première
        // qui va est la plus profonde.
        (avant.len() + apres.len()..=noms.len())
            .rev()
            .find(|&fin| {
                apres
                    .iter()
                    .zip(&noms[fin - apres.len()..fin])
                    .all(|(m, n)| correspond(m, n))
            })
            .map(|fin| (fin == noms.len(), fin))
    }

    /// Le motif désigne-t-il quelque chose **à l'intérieur** de ce chemin ?
    /// (Pour savoir si un dossier contient un élément protégé.)
    pub fn est_dans(&self, chemin: &Path) -> bool {
        let noms = noms(chemin);
        let Some(rang) = self.joker else {
            return noms.len() < self.composants.len()
                && noms
                    .iter()
                    .zip(&self.composants)
                    .all(|(nom, motif)| correspond(motif, nom));
        };
        // Avec `**`, tout dossier qui prolonge la partie fixe du début peut
        // contenir l'élément désigné : réponse prudente.
        noms.iter()
            .zip(&self.composants[..rang])
            .all(|(nom, motif)| correspond(motif, nom))
            && self.couvre(chemin) != Some(true)
    }

    /// Ce que le motif désigne à l'intérieur de `chemin` existe-t-il sur le
    /// disque ? À n'appeler que si [`est_dans`](Self::est_dans) répond oui.
    ///
    /// Réponse **prudente** : en cas de doute (dossier illisible, erreur de
    /// lecture, motif avec `**`), on répond oui. Un `*` demande qu'au moins
    /// un nom du dossier lui corresponde ; le dernier élément peut être un
    /// fichier (`/swapfile`) ou un lien, qui n'est pas suivi.
    pub fn existe_dans(&self, chemin: &Path) -> bool {
        if self.joker.is_some() {
            return true;
        }
        let deja = noms(chemin).len();
        let Some(reste) = self.composants.get(deja..) else {
            return true;
        };
        // Les chemins qui correspondent au motif jusqu'au niveau en cours.
        let mut courants = vec![chemin.to_path_buf()];
        for composant in reste {
            let mut suivants = Vec::new();
            for dossier in &courants {
                if composant.as_bytes().contains(&b'*') {
                    let Ok(entrees) = std::fs::read_dir(dossier) else {
                        // Absent : rien dedans. Illisible : on ne sait pas.
                        if dossier.symlink_metadata().is_err() {
                            continue;
                        }
                        return true;
                    };
                    for entree in entrees {
                        let Ok(entree) = entree else { return true };
                        if correspond(composant, &entree.file_name()) {
                            suivants.push(entree.path());
                        }
                    }
                } else {
                    let suivant = dossier.join(composant);
                    match suivant.symlink_metadata() {
                        Ok(_) => suivants.push(suivant),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        // Un fichier à la place d'un dossier du motif : rien
                        // ne peut être dessous.
                        Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => {}
                        Err(_) => return true,
                    }
                }
            }
            if suivants.is_empty() {
                return false;
            }
            courants = suivants;
        }
        true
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
    fn les_variables_d_outils_sont_suivies_avec_leur_place_par_defaut() {
        // Préparer : un dossier rangé à la manière de xdg-ninja, et un
        // GOPATH en liste.
        let range = env_test(&[
            ("GNUPGHOME", "/home/ana/.local/share/gnupg"),
            ("CARGO_HOME", "/home/ana/.local/share/cargo"),
            ("GOPATH", "/home/ana/.local/share/go:/home/ana/autre"),
            ("RUSTUP_HOME", "relatif"),
            ("GRADLE_USER_HOME", "/"),
        ]);
        let defaut = env_test(&[]);

        // Agir, vérifier
        let couvre = |env: &Environnement, texte: &str, chemin: &str| {
            Motif::analyser(texte, env)
                .unwrap()
                .couvre(Path::new(chemin))
                == Some(true)
        };
        assert!(couvre(&range, "$GNUPGHOME", "/home/ana/.local/share/gnupg"));
        assert!(couvre(
            &range,
            "$CARGO_HOME/registry/cache",
            "/home/ana/.local/share/cargo/registry/cache"
        ));
        assert!(couvre(
            &range,
            "$GOMODCACHE",
            "/home/ana/.local/share/go/pkg/mod"
        ));
        // Relative ou `/` : ignorée, la place par défaut reste.
        assert!(couvre(&range, "$RUSTUP_HOME", "/home/ana/.rustup"));
        assert!(couvre(&range, "$GRADLE_USER_HOME", "/home/ana/.gradle"));
        // Sans variable : les places habituelles.
        assert!(couvre(&defaut, "$GNUPGHOME", "/home/ana/.gnupg"));
        assert!(couvre(
            &defaut,
            "$PASSWORD_STORE_DIR",
            "/home/ana/.password-store"
        ));
        assert!(couvre(&defaut, "$GOMODCACHE", "/home/ana/go/pkg/mod"));
        assert!(Motif::analyser("$EDITOR/x", &defaut).is_err());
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
    fn le_double_etoile_remplace_n_importe_quel_nombre_de_niveaux() {
        let m = motif("$XDG_CONFIG_HOME/**/GPUCache");
        let p = |s: &str| PathBuf::from(format!("/home/ana/.config/{s}"));

        assert_eq!(m.couvre(&p("GPUCache")), Some(true), "aucun niveau");
        assert_eq!(m.couvre(&p("appli-a/GPUCache")), Some(true));
        assert_eq!(m.couvre(&p("appli-a/Partitions/b/GPUCache")), Some(true));
        assert_eq!(m.couvre(&p("appli-a/GPUCache/data_0")), Some(false));
        assert_eq!(m.couvre(&p("appli-a/Cache")), None);
        assert_eq!(m.couvre(Path::new("/home/ana/autre/GPUCache")), None);
    }

    #[test]
    fn le_double_etoile_donne_la_profondeur_du_dossier_reconnu() {
        let m = motif("$XDG_CONFIG_HOME/**/Service Worker/CacheStorage");
        let chemin = Path::new("/home/ana/.config/appli-a/Service Worker/CacheStorage/x/y");

        // /home/ana/.config/appli-a/Service Worker/CacheStorage : 6 niveaux.
        assert_eq!(m.couverture(chemin), Some((false, 6)));
        assert_eq!(m.profondeur(), 5, "noms fixes, sans **");
    }

    #[test]
    fn le_double_etoile_mal_place_est_refuse() {
        let env = env_test(&[]);
        for texte in [
            "~/.config/**",        // en dernier
            "/**/Cache",           // trop près de la racine
            "/home/**/Cache",      // idem
            "~/**/a/**/Cache",     // deux fois
            "~/.config/a**/Cache", // collé à un nom
        ] {
            assert!(Motif::analyser(texte, &env).is_err(), "{texte} accepté");
        }
        assert!(Motif::analyser("~/**/node_modules", &env).is_ok());
    }

    #[test]
    fn apres_une_variable_un_seul_dossier_suffit_avant_le_double_etoile() {
        let env = env_test(&[("XDG_CONFIG_HOME", "/cfg")]);
        let m = Motif::analyser("$XDG_CONFIG_HOME/**/GPUCache", &env).unwrap();
        assert!(m.couvre(Path::new("/cfg/appli-a/GPUCache")).is_some());
        assert!(m.couvre(Path::new("/autre/GPUCache")).is_none());

        // Écrit en dur, toujours deux dossiers.
        assert!(Motif::analyser("/cfg/**/GPUCache", &env).is_err());
        // Un dossier personnel à la racine : `**` serait sous `/`, refusé.
        let racine = Environnement::depuis(Path::new("/"), |_| None);
        assert!(Motif::analyser("~/**/node_modules", &racine).is_err());
    }

    #[test]
    fn une_variable_xdg_egale_a_la_racine_est_ignoree() {
        let env = env_test(&[("XDG_CONFIG_HOME", "/")]);
        assert_eq!(env.config, Path::new("/home/ana/.config"));
    }

    #[test]
    fn un_dossier_peut_contenir_ce_que_designe_un_double_etoile() {
        let m = motif("~/.config/**/Cache");
        assert!(m.est_dans(Path::new("/home/ana/.config/appli-a")));
        assert!(m.est_dans(Path::new("/home/ana")));
        assert!(!m.est_dans(Path::new("/home/bob")));
        assert!(
            !m.est_dans(Path::new("/home/ana/.config/appli-a/Cache")),
            "lui-même"
        );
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

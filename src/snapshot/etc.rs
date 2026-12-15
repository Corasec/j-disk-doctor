//! Les fichiers de `/etc` du snapshot (fin de E8-2, docs/SNAPSHOT.md) :
//! ceux qu'on a modifiés, et ceux qu'on a ajoutés là où c'est utile.
//!
//! - **Modifiés** : un fichier livré par un paquet dont le contenu n'est
//!   plus celui d'origine. L'empreinte d'origine est lue dans la base du
//!   gestionnaire (dpkg : `status` et `info/*.md5sums` ; pacman : `mtree` ;
//!   apk : `installed` ; portage : `CONTENTS` ; rpm : `rpm -qa`, en lecture
//!   seule). Ils partent, sauf règle contraire.
//! - **Ajoutés** : un fichier qu'aucun paquet ne livre. Il ne part que si
//!   une règle de sauvegarde couvre son endroit (`/etc/apt/sources.list.d`,
//!   `/etc/udev/rules.d`…) ; les autres sont seulement comptés : la plupart
//!   sont fabriqués par le système (certificats, caches, identité).
//! - **Jamais**, ou **secret**, selon les règles (`fstab`, comptes, clés
//!   d'hôte ; connexions réseau). Seuls les fichiers ordinaires sont vus,
//!   pas les liens (`alternatives`, services activés).
//! - Lu sous le compte de l'utilisateur : un fichier illisible sans root
//!   est signalé, pas sauvegardé.
//!
//! Rien n'est modifié ; à la restauration, rien n'est écrit dans `/etc`
//! (les fichiers sont déposés à part, à comparer : D-17).

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::configs::{APrendre, Contenu, Decision, PLAFOND, ReglesSauvegarde};
use super::{Config, Manifeste, Raison, Signale};
use crate::applis::Sources;
use crate::applis::proprietaires::Proprietaires;

/// L'`id` des fichiers modifiés qu'aucune règle ne couvre.
pub const MODIFIES: &str = "etc-modifies";

/// Un fichier de base a au plus cette taille lue (garde-fou).
const MAXIMUM_BASE: u64 = 256 * 1024 * 1024;

/// Comment est calculée une empreinte d'origine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algo {
    Md5,
    Sha1,
    Sha256,
}

impl Algo {
    /// L'empreinte d'un contenu, en octets.
    pub fn empreinte(self, contenu: &[u8]) -> Vec<u8> {
        use sha2::Digest;
        match self {
            Algo::Md5 => md5::Md5::digest(contenu).to_vec(),
            Algo::Sha1 => sha1::Sha1::digest(contenu).to_vec(),
            Algo::Sha256 => sha2::Sha256::digest(contenu).to_vec(),
        }
    }
}

/// Les empreintes d'origine des fichiers de `/etc` livrés par les paquets
/// (chemin logique `/etc/…`).
#[derive(Debug, Default)]
pub struct Origines {
    pub empreintes: HashMap<String, (Algo, Vec<u8>)>,
    /// Les gestionnaires lus.
    pub lus: Vec<&'static str>,
}

/// De l'hexadécimal en octets ; `None` s'il n'en est pas.
fn hexa(texte: &str) -> Option<Vec<u8>> {
    let texte = texte.trim();
    if texte.is_empty() || !texte.len().is_multiple_of(2) {
        return None;
    }
    (0..texte.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(texte.get(i..i + 2)?, 16).ok())
        .collect()
}

fn lire_base(chemin: &Path) -> Option<Vec<u8>> {
    let mut octets = Vec::new();
    fs::File::open(chemin)
        .ok()?
        .take(MAXIMUM_BASE)
        .read_to_end(&mut octets)
        .ok()?;
    Some(octets)
}

/// Un chemin de base, relatif ou absolu, en chemin logique `/etc/…` ;
/// `None` hors de `/etc`.
fn sous_etc(chemin: &str) -> Option<String> {
    let chemin = chemin.trim_start_matches("./").trim_start_matches('/');
    chemin.starts_with("etc/").then(|| format!("/{chemin}"))
}

impl Origines {
    /// Lit toutes les bases présentes sous la racine.
    pub fn lire(sources: &Sources) -> Self {
        let mut o = Origines::default();
        o.dpkg(sources);
        o.pacman(sources);
        o.apk(sources);
        o.portage(sources);
        o.rpm(sources);
        o
    }

    fn noter(&mut self, chemin: &str, algo: Algo, empreinte: Option<Vec<u8>>) {
        if let (Some(chemin), Some(empreinte)) = (sous_etc(chemin), empreinte) {
            self.empreintes.insert(chemin, (algo, empreinte));
        }
    }

    /// dpkg : les `Conffiles:` de `status` (« /etc/x <md5> »), puis les
    /// `info/*.md5sums` (« <md5>  etc/x ») pour les autres fichiers.
    fn dpkg(&mut self, sources: &Sources) {
        let Some(statut) = lire_base(&sources.sys("/var/lib/dpkg/status")) else {
            return;
        };
        self.lus.push("dpkg");
        if let Ok(dossier) = fs::read_dir(sources.sys("/var/lib/dpkg/info")) {
            for entree in dossier.flatten() {
                let chemin = entree.path();
                if chemin.extension().is_none_or(|e| e != "md5sums") {
                    continue;
                }
                let Some(octets) = lire_base(&chemin) else {
                    continue;
                };
                for ligne in String::from_utf8_lossy(&octets).lines() {
                    if let Some((md5, fichier)) = ligne.split_once("  ") {
                        self.noter(fichier, Algo::Md5, hexa(md5));
                    }
                }
            }
        }
        // Les conffiles en dernier : leur empreinte est celle de la
        // version livrée, celle qui compte.
        let mut dans_conffiles = false;
        for ligne in String::from_utf8_lossy(&statut).lines() {
            if ligne.starts_with("Conffiles:") {
                dans_conffiles = true;
            } else if dans_conffiles && ligne.starts_with(' ') {
                let mut champs = ligne.split_whitespace();
                if let (Some(fichier), Some(md5)) = (champs.next(), champs.next()) {
                    // « newconffile », « obsolete » : pas une empreinte.
                    self.noter(fichier, Algo::Md5, hexa(md5));
                }
            } else {
                dans_conffiles = false;
            }
        }
    }

    /// pacman : `local/<paquet>/mtree` (gzip), lignes
    /// `./etc/x … sha256digest=<hexa>`.
    fn pacman(&mut self, sources: &Sources) {
        let Ok(dossier) = fs::read_dir(sources.sys("/var/lib/pacman/local")) else {
            return;
        };
        self.lus.push("pacman");
        for entree in dossier.flatten() {
            let Some(brut) = lire_base(&entree.path().join("mtree")) else {
                continue;
            };
            let mut texte = String::new();
            if flate2::read::GzDecoder::new(brut.as_slice())
                .take(MAXIMUM_BASE)
                .read_to_string(&mut texte)
                .is_err()
            {
                continue;
            }
            for ligne in texte.lines() {
                let mut champs = ligne.split(' ');
                let Some(fichier) = champs.next() else {
                    continue;
                };
                if let Some(sha) = champs.find_map(|c| c.strip_prefix("sha256digest=")) {
                    self.noter(fichier, Algo::Sha256, hexa(sha));
                }
            }
        }
    }

    /// apk : `installed`, blocs `F:` (dossier), `R:` (fichier), `Z:Q1…`
    /// (SHA-1 en base64 du fichier précédent).
    fn apk(&mut self, sources: &Sources) {
        use base64::Engine;
        let Some(base) = ["/lib/apk/db/installed", "/usr/lib/apk/db/installed"]
            .iter()
            .find_map(|b| lire_base(&sources.sys(b)))
        else {
            return;
        };
        self.lus.push("apk");
        let (mut dossier, mut fichier) = (String::new(), None::<String>);
        for ligne in String::from_utf8_lossy(&base).lines() {
            if let Some(d) = ligne.strip_prefix("F:") {
                dossier = d.to_string();
                fichier = None;
            } else if let Some(f) = ligne.strip_prefix("R:") {
                fichier = Some(format!("{dossier}/{f}"));
            } else if let (Some(z), Some(f)) = (ligne.strip_prefix("Z:Q1"), fichier.take()) {
                let sha = base64::engine::general_purpose::STANDARD.decode(z).ok();
                self.noter(&f, Algo::Sha1, sha);
            }
        }
    }

    /// portage : `CONTENTS`, lignes `obj <chemin> <md5> <date>` (le chemin
    /// peut contenir des espaces : les champs de fin sont retirés).
    fn portage(&mut self, sources: &Sources) {
        let Ok(categories) = fs::read_dir(sources.sys("/var/db/pkg")) else {
            return;
        };
        self.lus.push("portage");
        for categorie in categories.flatten() {
            let Ok(paquets) = fs::read_dir(categorie.path()) else {
                continue;
            };
            for paquet in paquets.flatten() {
                let Some(octets) = lire_base(&paquet.path().join("CONTENTS")) else {
                    continue;
                };
                for ligne in String::from_utf8_lossy(&octets).lines() {
                    let Some(reste) = ligne.strip_prefix("obj ") else {
                        continue;
                    };
                    let mut morceaux = reste.rsplitn(3, ' ');
                    let (_, md5, chemin) = (morceaux.next(), morceaux.next(), morceaux.next());
                    if let (Some(md5), Some(chemin)) = (md5, chemin) {
                        self.noter(chemin, Algo::Md5, hexa(md5));
                    }
                }
            }
        }
    }

    /// rpm : sa base ne se lit pas directement ; `rpm -qa` en lecture
    /// seule, avec un délai. `FILEDIGESTALGO` : 1 = MD5, 8 = SHA-256. Dans
    /// `[…]` (une ligne par fichier), une valeur unique par paquet s'écrit
    /// `%{=…}` : sans `=`, rpm refuse (« array iterator used with different
    /// sized arrays »).
    fn rpm(&mut self, sources: &Sources) {
        let base = ["/var/lib/rpm", "/usr/lib/sysimage/rpm"]
            .iter()
            .any(|d| sources.sys(d).is_dir());
        let Some(programme) = base
            .then(|| crate::commande::trouver("rpm", &sources.path))
            .flatten()
        else {
            return;
        };
        let Some(sortie) = crate::applis::executer(
            &programme,
            &[
                "-qa",
                "--qf",
                "[%{=FILEDIGESTALGO}\\t%{FILEDIGESTS}\\t%{FILENAMES}\\n]",
            ],
        ) else {
            return;
        };
        self.lus.push("rpm");
        for ligne in sortie.lines() {
            let mut champs = ligne.splitn(3, '\t');
            let (Some(algo), Some(empreinte), Some(fichier)) =
                (champs.next(), champs.next(), champs.next())
            else {
                continue;
            };
            let algo = match algo {
                "1" => Algo::Md5,
                "8" => Algo::Sha256,
                _ => continue,
            };
            self.noter(fichier, algo, hexa(empreinte));
        }
    }
}

/// Ce qui est dit de `/etc` dans le manifeste, en plus des fichiers.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Bilan {
    /// Fichiers qu'aucun paquet ne livre, hors des endroits suivis.
    pub non_suivis: u64,
}

/// Les fichiers ordinaires de `racine/etc`, sans suivre les liens, avec
/// leur chemin logique `/etc/…`. Sans récursion (AUDIT L2-3).
fn fichiers(racine_etc: &Path) -> Vec<(PathBuf, String)> {
    let mut trouves = Vec::new();
    let mut a_voir = vec![racine_etc.to_path_buf()];
    while let Some(dossier) = a_voir.pop() {
        let Ok(entrees) = fs::read_dir(&dossier) else {
            continue;
        };
        for entree in entrees.flatten() {
            let chemin = entree.path();
            let Ok(genre) = entree.file_type() else {
                continue;
            };
            if genre.is_dir() {
                a_voir.push(chemin);
            } else if genre.is_file()
                && let Ok(relatif) = chemin.strip_prefix(racine_etc)
                && let Some(relatif) = relatif.to_str()
            {
                trouves.push((chemin.clone(), format!("/etc/{relatif}")));
            }
        }
    }
    trouves.sort_by(|a, b| a.1.cmp(&b.1));
    trouves
}

/// Ce qui part de `/etc` (gardés et secrets) ; note au manifeste les
/// illisibles et les fichiers non suivis. Le manifeste reçoit les
/// configurations ensuite, avec celles du dossier personnel.
pub fn lire(
    sources: &Sources,
    regles: &ReglesSauvegarde,
    manifeste: &mut Manifeste,
) -> Vec<APrendre> {
    let racine_etc = sources.sys("/etc");
    if !racine_etc.is_dir() {
        return Vec::new();
    }
    let origines = Origines::lire(sources);
    if origines.lus.is_empty() {
        manifeste.signales.push(Signale {
            quoi: "/etc".into(),
            raison: Raison::EtcSansBase,
        });
    }
    let proprietaires = Proprietaires::lire(sources);
    let mut a_prendre = Vec::new();
    let mut bilan = Bilan::default();
    let mut illisibles = Vec::new();
    let nom_modifies = crate::textes::t().snapshot_etc_modifies().to_string();
    for (reel, logique) in fichiers(&racine_etc) {
        let regle = regles.pour(Path::new(&logique));
        if regle.is_some_and(|r| r.decision == Decision::Jamais) {
            continue;
        }
        let livre = proprietaires.possession(Path::new(&logique)).is_some()
            || origines.empreintes.contains_key(&logique);
        // Le contenu, lu une fois (sans changer la date d'accès).
        let lire = || -> std::io::Result<Vec<u8>> {
            let mut contenu = Vec::new();
            crate::atime::ouvrir_sans_trace(&reel)?
                .take(MAXIMUM_BASE)
                .read_to_end(&mut contenu)?;
            Ok(contenu)
        };
        let (id, nom, decision, plafond) = if livre {
            let Some((algo, origine)) = origines.empreintes.get(&logique) else {
                // Livré, mais sans empreinte connue : on ne sait pas.
                continue;
            };
            match lire() {
                Ok(contenu) if algo.empreinte(&contenu) == *origine => continue,
                Ok(_) => {}
                Err(e) => {
                    signaler_illisible(manifeste, &mut illisibles, &logique, &e);
                    continue;
                }
            }
            match regle {
                Some(r) => (r.id.clone(), r.nom().to_string(), r.decision, r.plafond),
                None => (
                    MODIFIES.to_string(),
                    nom_modifies.clone(),
                    Decision::Garder,
                    PLAFOND,
                ),
            }
        } else {
            match regle {
                Some(r) => {
                    if let Err(e) = lire() {
                        signaler_illisible(manifeste, &mut illisibles, &logique, &e);
                        continue;
                    }
                    (r.id.clone(), r.nom().to_string(), r.decision, r.plafond)
                }
                None => {
                    bilan.non_suivis += 1;
                    continue;
                }
            }
        };
        let taille = fs::symlink_metadata(&reel).map_or(0, |m| m.len());
        if taille > plafond {
            manifeste.signales.push(Signale {
                quoi: logique,
                raison: Raison::TropGros(taille),
            });
            continue;
        }
        let config = Config {
            regle: id,
            nom,
            chemin: logique.clone(),
            secret: decision == Decision::Secret,
            taille,
            texte: Vec::new(),
            sauf: Vec::new(),
        };
        a_prendre.push(APrendre {
            config,
            contenu: Contenu::Systeme(vec![(reel, logique)]),
        });
    }
    if !illisibles.is_empty() {
        manifeste.signales.push(Signale {
            quoi: "/etc".into(),
            raison: Raison::IllisiblesSansRoot(illisibles),
        });
    }
    manifeste.etc_non_suivis = bilan.non_suivis;
    a_prendre
}

/// Un fichier illisible : faute de droits, il rejoint la liste commune ;
/// sinon il est signalé seul, avec son erreur.
fn signaler_illisible(
    manifeste: &mut Manifeste,
    illisibles: &mut Vec<String>,
    logique: &str,
    e: &std::io::Error,
) {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        illisibles.push(logique.to_string());
    } else {
        manifeste.signales.push(Signale {
            quoi: logique.to_string(),
            raison: Raison::Illisible(crate::erreur::io(e)),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_empreintes_se_lisent_en_hexadecimal() {
        assert_eq!(hexa("00ff10"), Some(vec![0, 255, 16]));
        assert_eq!(hexa("newconffile"), None);
        assert_eq!(hexa(""), None);
        assert_eq!(hexa("abc"), None);
    }

    #[test]
    fn seuls_les_chemins_de_etc_comptent() {
        assert_eq!(sous_etc("etc/a.conf").as_deref(), Some("/etc/a.conf"));
        assert_eq!(sous_etc("/etc/a.conf").as_deref(), Some("/etc/a.conf"));
        assert_eq!(sous_etc("./etc/a.conf").as_deref(), Some("/etc/a.conf"));
        assert_eq!(sous_etc("usr/bin/a"), None);
        assert_eq!(sous_etc("etcetera/a"), None);
    }

    #[test]
    fn les_trois_algorithmes() {
        assert_eq!(
            hexa("900150983cd24fb0d6963f7d28e17f72").unwrap(),
            Algo::Md5.empreinte(b"abc")
        );
        assert_eq!(
            hexa("a9993e364706816aba3e25717850c26c9cd0d89d").unwrap(),
            Algo::Sha1.empreinte(b"abc")
        );
        assert_eq!(
            hexa("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").unwrap(),
            Algo::Sha256.empreinte(b"abc")
        );
    }
}

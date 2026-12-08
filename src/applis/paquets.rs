//! Paquets des gestionnaires (E10-1) : dpkg, pacman et apk par leurs
//! bases (fichiers texte), rpm par sa commande ; snaps et flatpaks par
//! leurs dossiers ; Nix par le manifeste du profil. Seul ce qui est
//! présent sur la machine est lu (D-23).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::lanceurs::Lanceur;
use super::{Appli, Inventaire, Origine, Sources, lire_texte, taille};

/// Une base de paquets a au plus cette taille lue (garde-fou).
const MAXIMUM_BASE: u64 = 256 * 1024 * 1024;

/// Ce que savent les bases : à quel paquet appartient un chemin (seuls
/// les lanceurs et ce qui est sous `/opt` ou `/usr/local` sont retenus).
#[derive(Debug, Default)]
pub struct Bases {
    proprietaires: HashMap<PathBuf, String>,
    /// rpm n'a pas de fichiers lisibles : on l'interroge à la demande.
    rpm: Option<PathBuf>,
}

impl Bases {
    /// Le paquet qui possède ce chemin (réel), ou l'un de ses fichiers.
    pub fn proprietaire(&self, chemin: &Path) -> Option<String> {
        if let Some(p) = self.proprietaires.get(chemin) {
            return Some(p.clone());
        }
        if let Some((_, p)) = self
            .proprietaires
            .iter()
            .find(|(c, _)| c.starts_with(chemin))
        {
            return Some(p.clone());
        }
        let rpm = self.rpm.as_ref()?;
        let sortie = super::executer(
            rpm,
            &["-qf", "--qf", "%{NAME}\\n", "--", &chemin.to_string_lossy()],
        )?;
        let nom = sortie.lines().next()?.trim();
        (!nom.is_empty() && !nom.contains(' ')).then(|| nom.to_string())
    }
}

/// Un chemin de base mérite-t-il d'être retenu ?
fn interessant(chemin: &str) -> bool {
    chemin.starts_with("/opt/") || chemin.starts_with("/usr/local/") || chemin.ends_with(".desktop")
}

/// Lit tous les gestionnaires présents ; remplit `inventaire.paquets` et
/// renvoie ce que savent les bases.
pub fn lire(sources: &Sources, lanceurs: &[Lanceur], inventaire: &mut Inventaire) -> Bases {
    let mut bases = Bases::default();
    let mut paquets = Vec::new();
    if sources.sys("/var/lib/dpkg/status").is_file() {
        inventaire.gestionnaires.push("dpkg");
        paquets.extend(dpkg(sources, &mut bases));
    }
    if sources.sys("/var/lib/pacman/local").is_dir() {
        inventaire.gestionnaires.push("pacman");
        paquets.extend(pacman(sources, &mut bases));
    }
    if sources.sys("/lib/apk/db/installed").is_file() {
        inventaire.gestionnaires.push("apk");
        paquets.extend(apk(sources, &mut bases));
    }
    let base_rpm = ["/var/lib/rpm", "/usr/lib/sysimage/rpm"]
        .iter()
        .any(|d| sources.sys(d).is_dir());
    if base_rpm && let Some(rpm) = crate::commande::trouver("rpm", &sources.path) {
        inventaire.gestionnaires.push("rpm");
        match rpm_lister(&rpm) {
            Some(liste) => paquets.extend(liste),
            None => inventaire
                .avertissements
                .push("rpm n'a pas répondu.".into()),
        }
        bases.rpm = Some(rpm);
    }
    // Les lanceurs des paquets : par les bases, ou par rpm.
    relier_lanceurs(sources, &mut paquets, lanceurs, &bases);
    if sources.sys("/var/lib/snapd/snaps").is_dir() {
        inventaire.gestionnaires.push("snap");
        paquets.extend(snaps(sources, lanceurs));
    }
    let flatpaks = flatpaks(sources, lanceurs);
    if !flatpaks.is_empty() {
        inventaire.gestionnaires.push("flatpak");
    }
    paquets.extend(flatpaks);
    let nix = nix(sources);
    if !nix.is_empty() {
        inventaire.gestionnaires.push("nix");
    }
    paquets.extend(nix);
    // Les dépendances ne sont pas listées : elles partent avec
    // `autoremove` (ou équivalent) quand plus rien n'en dépend.
    inventaire.paquets = paquets.into_iter().filter(|p| p.demande).collect();
    bases
}

/// Des blocs `Clé: valeur` séparés par une ligne vide (dpkg, apt). Les
/// lignes de continuation (commençant par une espace) sont ignorées.
fn blocs(texte: &str) -> Vec<HashMap<&str, &str>> {
    texte
        .split("\n\n")
        .map(|bloc| {
            bloc.lines()
                .filter(|l| !l.starts_with(' ') && !l.starts_with('\t'))
                .filter_map(|l| l.split_once(':'))
                .map(|(c, v)| (c.trim(), v.trim()))
                .collect::<HashMap<_, _>>()
        })
        .filter(|b| !b.is_empty())
        .collect()
}

fn dpkg(sources: &Sources, bases: &mut Bases) -> Vec<Appli> {
    let Some(statut) = lire_texte(&sources.sys("/var/lib/dpkg/status"), MAXIMUM_BASE) else {
        return Vec::new();
    };
    let automatiques: HashSet<String> =
        lire_texte(&sources.sys("/var/lib/apt/extended_states"), MAXIMUM_BASE)
            .map(|t| {
                blocs(&t)
                    .iter()
                    .filter(|b| b.get("Auto-Installed") == Some(&"1"))
                    .filter_map(|b| b.get("Package").map(|p| p.to_string()))
                    .collect()
            })
            .unwrap_or_default();
    // Les fichiers installés : /var/lib/dpkg/info/<paquet>[:<arch>].list
    if let Ok(entrees) = fs::read_dir(sources.sys("/var/lib/dpkg/info")) {
        for entree in entrees.flatten() {
            let chemin = entree.path();
            if chemin.extension().is_none_or(|e| e != "list") {
                continue;
            }
            let nom = chemin.file_stem().unwrap_or_default().to_string_lossy();
            let paquet = nom.split(':').next().unwrap_or_default().to_string();
            let Some(liste) = lire_texte(&chemin, MAXIMUM_BASE) else {
                continue;
            };
            for ligne in liste.lines().filter(|l| interessant(l)) {
                bases
                    .proprietaires
                    .insert(PathBuf::from(ligne), paquet.clone());
            }
        }
    }
    let mut vus = HashSet::new();
    blocs(&statut)
        .into_iter()
        .filter(|b| b.get("Status").is_some_and(|s| s.ends_with(" installed")))
        .filter_map(|b| {
            let nom = *b.get("Package")?;
            // Un paquet de plusieurs architectures : listé une fois.
            if !vus.insert(nom.to_string()) {
                return None;
            }
            let demande = !automatiques.contains(nom);
            let mut appli = Appli::nouvelle(
                nom,
                nom,
                Origine::Dpkg,
                format!(
                    "paquet de la base dpkg, installé {}",
                    if demande {
                        "à la demande"
                    } else {
                        "comme dépendance"
                    }
                ),
            );
            appli.version = b.get("Version").map(|v| v.to_string());
            appli.taille = b
                .get("Installed-Size")
                .and_then(|t| t.parse::<u64>().ok())
                .unwrap_or(0)
                * 1024;
            appli.demande = demande;
            Some(appli)
        })
        .collect()
}

/// Les sections `%NOM%` d'un fichier de la base pacman.
fn sections(texte: &str) -> HashMap<&str, Vec<&str>> {
    let mut sections = HashMap::new();
    let mut courante = None;
    for ligne in texte.lines() {
        if ligne.starts_with('%') && ligne.ends_with('%') && ligne.len() > 2 {
            courante = Some(&ligne[1..ligne.len() - 1]);
            sections.insert(courante.unwrap_or_default(), Vec::new());
        } else if !ligne.is_empty()
            && let Some(c) = courante
            && let Some(valeurs) = sections.get_mut(c)
        {
            valeurs.push(ligne);
        }
    }
    sections
}

fn pacman(sources: &Sources, bases: &mut Bases) -> Vec<Appli> {
    let Ok(entrees) = fs::read_dir(sources.sys("/var/lib/pacman/local")) else {
        return Vec::new();
    };
    let mut paquets = Vec::new();
    for entree in entrees.flatten() {
        let Some(desc) = lire_texte(&entree.path().join("desc"), MAXIMUM_BASE) else {
            continue;
        };
        let s = sections(&desc);
        let Some(nom) = s.get("NAME").and_then(|v| v.first()) else {
            continue;
        };
        // %REASON% 1 : installé comme dépendance ; absent ou 0 : explicite.
        let demande = s.get("REASON").and_then(|v| v.first()) != Some(&"1");
        let mut appli = Appli::nouvelle(
            nom,
            nom,
            Origine::Pacman,
            format!(
                "paquet de la base pacman, installé {}",
                if demande {
                    "explicitement"
                } else {
                    "comme dépendance"
                }
            ),
        );
        appli.version = s
            .get("VERSION")
            .and_then(|v| v.first())
            .map(|v| v.to_string());
        appli.taille = s
            .get("SIZE")
            .and_then(|v| v.first())
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        appli.demande = demande;
        if let Some(fichiers) = lire_texte(&entree.path().join("files"), MAXIMUM_BASE) {
            for f in sections(&fichiers).get("FILES").into_iter().flatten() {
                let chemin = format!("/{}", f.trim_end_matches('/'));
                if interessant(&chemin) {
                    bases
                        .proprietaires
                        .insert(PathBuf::from(chemin), nom.to_string());
                }
            }
        }
        paquets.push(appli);
    }
    paquets
}

fn apk(sources: &Sources, bases: &mut Bases) -> Vec<Appli> {
    let Some(base) = lire_texte(&sources.sys("/lib/apk/db/installed"), MAXIMUM_BASE) else {
        return Vec::new();
    };
    // /etc/apk/world : les paquets demandés, un par ligne (« nom>=1.0 »,
    // « nom@depot » : on garde le nom).
    let monde: HashSet<String> = lire_texte(&sources.sys("/etc/apk/world"), 1024 * 1024)
        .unwrap_or_default()
        .split_whitespace()
        .map(|m| {
            m.split(['<', '>', '=', '~', '@'])
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    let mut paquets = Vec::new();
    for bloc in base.split("\n\n") {
        let (mut nom, mut version, mut taille_installee) = (None, None, 0);
        let mut dossier = String::new();
        for ligne in bloc.lines() {
            let Some((cle, valeur)) = ligne.split_once(':') else {
                continue;
            };
            match cle {
                "P" => nom = Some(valeur.to_string()),
                "V" => version = Some(valeur.to_string()),
                "I" => taille_installee = valeur.parse().unwrap_or(0),
                "F" => dossier = valeur.to_string(),
                "R" => {
                    let chemin = format!("/{dossier}/{valeur}");
                    if interessant(&chemin)
                        && let Some(n) = &nom
                    {
                        bases.proprietaires.insert(PathBuf::from(chemin), n.clone());
                    }
                }
                _ => {}
            }
            if cle == "F"
                && interessant(&format!("/{dossier}/"))
                && let Some(n) = &nom
            {
                bases
                    .proprietaires
                    .insert(PathBuf::from(format!("/{dossier}")), n.clone());
            }
        }
        let Some(nom) = nom else { continue };
        let demande = monde.contains(&nom);
        let mut appli = Appli::nouvelle(
            &nom,
            &nom,
            Origine::Apk,
            format!(
                "paquet de la base apk, {}",
                if demande {
                    "demandé (/etc/apk/world)"
                } else {
                    "installé comme dépendance"
                }
            ),
        );
        appli.version = version;
        appli.taille = taille_installee;
        appli.demande = demande;
        paquets.push(appli);
    }
    paquets
}

fn rpm_lister(rpm: &Path) -> Option<Vec<Appli>> {
    let sortie = super::executer(
        rpm,
        &[
            "-qa",
            "--qf",
            "%{NAME}\\t%{VERSION}-%{RELEASE}\\t%{SIZE}\\n",
        ],
    )?;
    Some(
        sortie
            .lines()
            .filter_map(|l| {
                let mut champs = l.split('\t');
                let nom = champs.next()?.trim();
                if nom.is_empty() || nom == "gpg-pubkey" {
                    return None;
                }
                let mut appli =
                    Appli::nouvelle(nom, nom, Origine::Rpm, "paquet de la base rpm".to_string());
                appli.version = champs.next().map(str::to_string);
                appli.taille = champs
                    .next()
                    .and_then(|t| t.trim().parse().ok())
                    .unwrap_or(0);
                Some(appli)
            })
            .collect(),
    )
}

/// Donne à chaque paquet le nom de son lanceur visible (le premier).
fn relier_lanceurs(sources: &Sources, paquets: &mut [Appli], lanceurs: &[Lanceur], bases: &Bases) {
    let index: HashMap<String, usize> = paquets
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.clone(), i))
        .collect();
    for l in lanceurs.iter().filter(|l| !l.cache) {
        let reel = sources.reel(&l.fichier);
        let proprietaire = match bases.proprietaires.get(&reel) {
            Some(p) => Some(p.clone()),
            None if bases.rpm.is_some() && reel.starts_with("/usr/share/applications") => {
                bases.proprietaire(&reel)
            }
            None => None,
        };
        if let Some(p) = proprietaire
            && let Some(&i) = index.get(&p)
            && paquets[i].lanceur.is_none()
        {
            paquets[i].lanceur = Some(l.nom.clone());
            paquets[i].nom = l.nom.clone();
            paquets[i]
                .raison
                .push_str(&format!(" ; fournit le lanceur « {} »", l.nom));
        }
    }
}

fn snaps(sources: &Sources, lanceurs: &[Lanceur]) -> Vec<Appli> {
    let Ok(entrees) = fs::read_dir(sources.sys("/var/lib/snapd/snaps")) else {
        return Vec::new();
    };
    // nom → [(révision, taille)]
    let mut revisions: HashMap<String, Vec<(String, u64)>> = HashMap::new();
    for entree in entrees.flatten() {
        let fichier = entree.file_name().to_string_lossy().into_owned();
        let Some(base) = fichier.strip_suffix(".snap") else {
            continue;
        };
        let Some((nom, revision)) = base.rsplit_once('_') else {
            continue;
        };
        let taille = entree.metadata().map(|m| m.len()).unwrap_or(0);
        revisions
            .entry(nom.to_string())
            .or_default()
            .push((revision.to_string(), taille));
    }
    let mut snaps = Vec::new();
    for (nom, revs) in revisions {
        let dossier = sources.sys(&format!("/snap/{nom}"));
        let courante = fs::read_link(dossier.join("current"))
            .ok()
            .map(|c| c.to_string_lossy().into_owned());
        let meta =
            lire_texte(&dossier.join("current/meta/snap.yaml"), 1024 * 1024).unwrap_or_default();
        let champ = |cle: &str| {
            meta.lines()
                .find_map(|l| l.strip_prefix(&format!("{cle}:")))
                .map(|v| v.trim().trim_matches(['"', '\'']).to_string())
        };
        // Les snaps de base (core, snapd, thèmes…) ne sont pas des applis.
        let type_snap = champ("type").unwrap_or_else(|| "app".into());
        let lanceur = lanceurs
            .iter()
            .find(|l| !l.cache && l.id().starts_with(&format!("{nom}_")))
            .map(|l| l.nom.clone());
        let mut appli = Appli::nouvelle(
            lanceur
                .as_deref()
                .or(champ("title").as_deref())
                .unwrap_or(&nom),
            &nom,
            Origine::Snap,
            match &courante {
                Some(r) => format!("snap installé par snapd, révision {r} ; type {type_snap}"),
                None => format!("snap installé par snapd ; type {type_snap}"),
            },
        );
        appli.version = champ("version");
        appli.lanceur = lanceur;
        appli.demande = type_snap == "app";
        appli.taille = revs.iter().map(|(_, t)| t).sum();
        let anciennes: Vec<&(String, u64)> = revs
            .iter()
            .filter(|(r, _)| Some(r) != courante.as_ref())
            .collect();
        if !anciennes.is_empty() && courante.is_some() {
            appli.note = Some(format!(
                "dont {} ancienne(s) révision(s) gardée(s) par snapd : {}",
                anciennes.len(),
                crate::format::taille(anciennes.iter().map(|(_, t)| t).sum())
            ));
        }
        appli.chemin = Some(dossier);
        snaps.push(appli);
    }
    snaps
}

fn flatpaks(sources: &Sources, lanceurs: &[Lanceur]) -> Vec<Appli> {
    let mut applis = Vec::new();
    for (installation, systeme) in [
        (sources.sys("/var/lib/flatpak"), true),
        (sources.env.donnees.join("flatpak"), false),
    ] {
        let Ok(entrees) = fs::read_dir(installation.join("app")) else {
            continue;
        };
        for entree in entrees.flatten() {
            let id = entree.file_name().to_string_lossy().into_owned();
            let lanceur = lanceurs
                .iter()
                .find(|l| !l.cache && l.fichier.starts_with(&installation) && l.id() == id)
                .map(|l| l.nom.clone());
            let mut appli = Appli::nouvelle(
                lanceur.as_deref().unwrap_or(&id),
                &id,
                Origine::Flatpak { systeme },
                format!(
                    "flatpak de l'installation {} ({})",
                    if systeme {
                        "du système"
                    } else {
                        "de l'utilisateur"
                    },
                    sources.reel(&installation).display()
                ),
            );
            appli.lanceur = lanceur;
            appli.taille = taille(&entree.path());
            appli.chemin = Some(entree.path());
            appli.note = Some("les environnements partagés (runtimes) ne sont pas comptés".into());
            applis.push(appli);
        }
    }
    applis
}

/// Le nom d'un chemin du magasin Nix : `/nix/store/<hash>-hello-2.12` →
/// `hello-2.12`.
fn nom_nix(chemin: &str) -> Option<String> {
    let base = chemin.rsplit('/').next()?;
    let (_, nom) = base.split_once('-')?;
    Some(nom.to_string())
}

fn nix(sources: &Sources) -> Vec<Appli> {
    let profil = sources.env.home.join(".nix-profile");
    let mut applis = Vec::new();
    // `nix profile` : manifest.json (éléments en liste ou, depuis la v3,
    // en objet nommé).
    if let Some(texte) = lire_texte(&profil.join("manifest.json"), 16 * 1024 * 1024)
        && let Ok(json) = serde_json::from_str::<serde_json::Value>(&texte)
    {
        let elements: Vec<(Option<String>, &serde_json::Value)> = match &json["elements"] {
            serde_json::Value::Array(liste) => liste.iter().map(|e| (None, e)).collect(),
            serde_json::Value::Object(o) => o.iter().map(|(k, e)| (Some(k.clone()), e)).collect(),
            _ => Vec::new(),
        };
        for (cle, element) in elements {
            let Some(chemin) = element["storePaths"].get(0).and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(nom_complet) = nom_nix(chemin) else {
                continue;
            };
            let id = cle
                .or_else(|| {
                    element["attrPath"]
                        .as_str()
                        .and_then(|a| a.rsplit('.').next())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| nom_complet.clone());
            let mut appli = Appli::nouvelle(
                &id,
                &id,
                Origine::Nix,
                "paquet du profil Nix (nix profile)".to_string(),
            );
            appli.version = nom_complet
                .strip_prefix(&format!("{id}-"))
                .map(str::to_string);
            appli.taille = taille(&sources.sys(chemin));
            appli.note = Some("les dépendances partagées du magasin ne sont pas comptées".into());
            applis.push(appli);
        }
        return applis;
    }
    // `nix-env` : le profil classique.
    if profil.symlink_metadata().is_ok()
        && let Some(nix_env) = crate::commande::trouver("nix-env", &sources.path)
        && let Some(sortie) = super::executer(&nix_env, &["-q"])
    {
        for nom in sortie.lines().map(str::trim).filter(|l| !l.is_empty()) {
            applis.push(Appli::nouvelle(
                nom,
                nom,
                Origine::Nix,
                "paquet du profil Nix (nix-env)".to_string(),
            ));
        }
    }
    applis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_nom_d_un_chemin_nix_perd_son_empreinte() {
        assert_eq!(
            nom_nix("/nix/store/abc123-hello-2.12").as_deref(),
            Some("hello-2.12")
        );
    }

    #[test]
    fn les_sections_pacman_se_lisent() {
        let s = sections("%NAME%\nfirefox\n\n%REASON%\n1\n");
        assert_eq!(s["NAME"], ["firefox"]);
        assert_eq!(s["REASON"], ["1"]);
    }
}

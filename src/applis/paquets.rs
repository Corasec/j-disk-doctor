//! Paquets des gestionnaires (E10-1) : dpkg, pacman, apk, portage (Gentoo)
//! et xbps (Void) par leurs bases (fichiers texte), rpm par sa commande, et
//! sur un système atomique (Fedora Silverblue…) les paquets ajoutés à
//! l'image par `rpm-ostree status` ; snaps et flatpaks par leurs dossiers ;
//! Nix par le manifeste du profil ; Homebrew par ses dossiers, et sur macOS
//! les applis `.app` (D-112). Seul ce qui est présent sur la machine est lu
//! (D-23, D-103).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use super::lanceurs::Lanceur;
use super::proprietaires::Proprietaires;
use super::{Appli, Inventaire, Origine, Sources, lire_texte, taille};
use crate::textes::{BasePaquets, t};

/// Une base de paquets a au plus cette taille lue (garde-fou).
const MAXIMUM_BASE: u64 = 256 * 1024 * 1024;

/// Ce que savent les bases : à quel paquet appartient un chemin (tous
/// les fichiers de tous les gestionnaires, S-13).
#[derive(Debug, Default)]
pub struct Bases {
    pub proprietaires: Proprietaires,
}

impl Bases {
    /// Le paquet qui possède ce chemin (réel), ou l'un de ses fichiers.
    pub fn proprietaire(&self, chemin: &Path) -> Option<String> {
        self.proprietaires
            .possession(chemin)
            .and_then(|p| p.paquets.first().map(|p| p.nom.clone()))
    }
}

/// Lit tous les gestionnaires présents ; remplit `inventaire.paquets` et
/// renvoie ce que savent les bases.
pub fn lire(
    sources: &Sources,
    lanceurs: &[Lanceur],
    inventaire: &mut Inventaire,
    installes: &mut super::restes::Installes,
) -> Bases {
    let (bases, paquets) = lire_tous(sources, lanceurs, inventaire);
    // Les dépendances ne sont pas listées : elles partent avec
    // `autoremove` (ou équivalent) quand plus rien n'en dépend.
    // Leurs noms comptent pour les restes : un dossier au nom d'une
    // dépendance installée n'est pas un reste.
    for p in &paquets {
        installes.ajouter(&p.id);
    }
    inventaire.paquets = paquets.into_iter().filter(|p| p.demande).collect();
    bases
}

/// Tous les paquets installés, dépendances comprises (la restauration s'en
/// sert pour n'installer que ce qui manque, D-17).
pub fn lire_tous(
    sources: &Sources,
    lanceurs: &[Lanceur],
    inventaire: &mut Inventaire,
) -> (Bases, Vec<Appli>) {
    let bases = Bases {
        proprietaires: Proprietaires::lire(sources),
    };
    inventaire
        .avertissements
        .extend(bases.proprietaires.avertissements.iter().cloned());
    let mut paquets = Vec::new();
    if sources.sys("/var/lib/dpkg/status").is_file() {
        inventaire.gestionnaires.push("dpkg");
        paquets.extend(dpkg(sources));
    }
    if sources.sys("/var/lib/pacman/local").is_dir() {
        inventaire.gestionnaires.push("pacman");
        paquets.extend(pacman(sources));
    }
    if sources.sys("/lib/apk/db/installed").is_file() {
        inventaire.gestionnaires.push("apk");
        paquets.extend(apk(sources));
    }
    if sources.sys("/var/db/pkg").is_dir() {
        inventaire.gestionnaires.push("portage");
        paquets.extend(portage(sources));
    }
    if sources.sys("/var/db/xbps").is_dir() {
        inventaire.gestionnaires.push("xbps");
        paquets.extend(xbps(sources));
    }
    let base_rpm = ["/var/lib/rpm", "/usr/lib/sysimage/rpm"]
        .iter()
        .any(|d| sources.sys(d).is_dir());
    if base_rpm && let Some(rpm) = crate::commande::trouver("rpm", &sources.path) {
        inventaire.gestionnaires.push("rpm");
        match rpm_lister(&rpm) {
            Some(mut liste) => {
                // Un système atomique : la base rpm est celle de l'image ;
                // seuls les paquets ajoutés par l'utilisateur sont à lui.
                if sources.sys("/run/ostree-booted").exists() {
                    inventaire.gestionnaires.push("rpm-ostree");
                    match ajoutes_rpm_ostree(sources) {
                        Some(ajoutes) => marquer_ostree(&mut liste, &ajoutes),
                        None => {
                            marquer_ostree(&mut liste, &HashSet::new());
                            inventaire.avertissements.push(t().rpm_ostree_muet().into());
                        }
                    }
                }
                paquets.extend(liste);
            }
            None => inventaire.avertissements.push(t().rpm_muet().into()),
        }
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
    // Homebrew (macOS et Linux), puis les applis `.app` de macOS (D-112) ;
    // un cask sans appli retrouvée est listé pour lui-même.
    let prefixes = super::homebrew::prefixes(sources);
    if !prefixes.is_empty() {
        inventaire.gestionnaires.push("brew");
    }
    let mut casks = Vec::new();
    for prefixe in &prefixes {
        paquets.extend(super::homebrew::formules(prefixe));
        casks.extend(super::homebrew::casks(prefixe));
    }
    let mut relies = Vec::new();
    if sources.env.systeme == crate::plateforme::Systeme::Mac {
        paquets.extend(super::macos::applications(sources, &casks, &mut relies));
    }
    for (rang, cask) in casks.iter().enumerate() {
        if !relies.contains(&rang) {
            paquets.push(super::homebrew::appli_du_cask(cask));
        }
    }
    (bases, paquets)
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

fn dpkg(sources: &Sources) -> Vec<Appli> {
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
                t().paquet_de_la_base(BasePaquets::Dpkg, demande),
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

fn pacman(sources: &Sources) -> Vec<Appli> {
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
            t().paquet_de_la_base(BasePaquets::Pacman, demande),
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
        paquets.push(appli);
    }
    paquets
}

fn apk(sources: &Sources) -> Vec<Appli> {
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
        for ligne in bloc.lines() {
            let Some((cle, valeur)) = ligne.split_once(':') else {
                continue;
            };
            match cle {
                "P" => nom = Some(valeur.to_string()),
                "V" => version = Some(valeur.to_string()),
                "I" => taille_installee = valeur.parse().unwrap_or(0),
                _ => {}
            }
        }
        let Some(nom) = nom else { continue };
        let demande = monde.contains(&nom);
        let mut appli = Appli::nouvelle(
            &nom,
            &nom,
            Origine::Apk,
            t().paquet_de_la_base(BasePaquets::Apk, demande),
        );
        appli.version = version;
        appli.taille = taille_installee;
        appli.demande = demande;
        paquets.push(appli);
    }
    paquets
}

/// Portage (Gentoo) : un dossier par paquet installé,
/// `/var/db/pkg/<catégorie>/<nom>-<version>/` (taille dans `SIZE`) ; les
/// paquets demandés sont dans `/var/lib/portage/world` (`catégorie/nom`,
/// parfois suivi de `:emplacement` ou `::dépôt`).
fn portage(sources: &Sources) -> Vec<Appli> {
    let monde: HashSet<String> =
        lire_texte(&sources.sys("/var/lib/portage/world"), 16 * 1024 * 1024)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.split(':').next().unwrap_or_default().to_string())
            .collect();
    let mut paquets = Vec::new();
    let Ok(categories) = fs::read_dir(sources.sys("/var/db/pkg")) else {
        return paquets;
    };
    for categorie in categories.flatten() {
        let Ok(dossiers) = fs::read_dir(categorie.path()) else {
            continue;
        };
        let nom_categorie = categorie.file_name().to_string_lossy().into_owned();
        for dossier in dossiers.flatten() {
            // `-MERGING-…` : une installation en cours, pas un paquet.
            let complet = dossier.file_name().to_string_lossy().into_owned();
            if complet.starts_with('-') || !dossier.path().is_dir() {
                continue;
            }
            let Some((nom, version)) = nom_et_version_portage(&complet) else {
                continue;
            };
            let id = format!("{nom_categorie}/{nom}");
            let demande = monde.contains(&id);
            let mut appli = Appli::nouvelle(
                &id,
                &id,
                Origine::Portage,
                t().paquet_de_la_base(BasePaquets::Portage, demande),
            );
            appli.version = Some(version.to_string());
            appli.taille = lire_texte(&dossier.path().join("SIZE"), 64)
                .and_then(|t| t.trim().parse().ok())
                .unwrap_or(0);
            appli.demande = demande;
            paquets.push(appli);
        }
    }
    paquets
}

/// `gtk+-3.24.41-r1` → (`gtk+`, `3.24.41-r1`) ; `font-adobe-100dpi-1.0.4`
/// → (`font-adobe-100dpi`, `1.0.4`) : la version est après le **dernier**
/// tiret suivi d'un chiffre, une fois la révision `-rN` mise de côté.
pub fn nom_et_version_portage(complet: &str) -> Option<(&str, &str)> {
    let sans_revision = match complet.rsplit_once("-r") {
        Some((avant, n)) if !n.is_empty() && n.bytes().all(|o| o.is_ascii_digit()) => avant,
        _ => complet,
    };
    let (nom, version) = sans_revision.rsplit_once('-')?;
    if nom.is_empty() || !version.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    Some((nom, &complet[nom.len() + 1..]))
}

/// xbps (Void) : `/var/db/xbps/pkgdb-0.38.plist`, un dictionnaire XML
/// (plist) : pour chaque paquet, `pkgver` (`jq-1.7.1_1`), `state`,
/// `installed_size`, et `automatic-install` vrai pour une dépendance.
fn xbps(sources: &Sources) -> Vec<Appli> {
    let Some(texte) = lire_texte(&sources.sys("/var/db/xbps/pkgdb-0.38.plist"), MAXIMUM_BASE)
    else {
        return Vec::new();
    };
    plist_xbps(&texte)
        .into_iter()
        // Une vraie entrée de paquet a sa `pkgver` (la table des
        // alternatives `_XBPS_ALTERNATIVES_` n'en a pas).
        .filter(|p| p.version.is_some() && p.etat.as_deref().is_none_or(|e| e == "installed"))
        .map(|p| {
            let demande = !p.automatique;
            let mut appli = Appli::nouvelle(
                &p.nom,
                &p.nom,
                Origine::Xbps,
                t().paquet_de_la_base(BasePaquets::Xbps, demande),
            );
            appli.version = p
                .version
                .as_deref()
                .and_then(|v| v.strip_prefix(&format!("{}-", p.nom)))
                .map(str::to_string);
            appli.taille = p.taille;
            appli.demande = demande;
            appli
        })
        .collect()
}

/// Un paquet de la base xbps.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PaquetXbps {
    pub nom: String,
    pub version: Option<String>,
    pub etat: Option<String>,
    pub taille: u64,
    pub automatique: bool,
}

/// Lit le dictionnaire de premier niveau d'une plist xbps : chaque clé est
/// un nom de paquet, suivie de son dictionnaire. Les valeurs imbriquées
/// plus profond (listes de dépendances…) sont sautées. Un lecteur réduit,
/// pour ce format seulement : balises `<key>`, `<string>`, `<integer>`,
/// `<true/>`, `<false/>`, `<dict>`, `<array>`.
pub fn plist_xbps(texte: &str) -> Vec<PaquetXbps> {
    let mut paquets = Vec::new();
    let mut profondeur = 0usize;
    let mut cle_haut: Option<String> = None;
    let mut courant: Option<PaquetXbps> = None;
    let mut cle: Option<String> = None;
    let mut reste = texte;
    while let Some(debut) = reste.find('<') {
        let Some(fin) = reste[debut..].find('>') else {
            break;
        };
        let balise = &reste[debut + 1..debut + fin];
        let apres = &reste[debut + fin + 1..];
        // Le texte jusqu'à la balise suivante.
        let contenu = |apres: &str| {
            let t = &apres[..apres.find('<').unwrap_or(apres.len())];
            t.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&")
        };
        match balise {
            "dict" => {
                profondeur += 1;
                if profondeur == 2 {
                    courant = cle_haut.take().map(|nom| PaquetXbps {
                        nom,
                        ..PaquetXbps::default()
                    });
                }
            }
            "/dict" => {
                if profondeur == 2
                    && let Some(p) = courant.take()
                {
                    paquets.push(p);
                }
                profondeur = profondeur.saturating_sub(1);
            }
            "array" => profondeur += 1,
            "/array" => profondeur = profondeur.saturating_sub(1),
            "key" if profondeur == 1 => cle_haut = Some(contenu(apres)),
            "key" if profondeur == 2 => cle = Some(contenu(apres)),
            "string" | "integer" | "true/" | "false/" if profondeur == 2 => {
                if let (Some(c), Some(p)) = (cle.take(), courant.as_mut()) {
                    let valeur = contenu(apres);
                    match (c.as_str(), balise) {
                        ("pkgver", "string") => p.version = Some(valeur),
                        ("state", "string") => p.etat = Some(valeur),
                        ("installed_size", "integer") => {
                            p.taille = valeur.trim().parse().unwrap_or(0)
                        }
                        ("automatic-install", "true/") => p.automatique = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        reste = apres;
    }
    paquets
}

/// `rpm-ostree status --json` : les paquets demandés par l'utilisateur
/// (`requested-packages`) du déploiement en cours (`booted`). `None` si
/// rpm-ostree ne répond pas.
fn ajoutes_rpm_ostree(sources: &Sources) -> Option<HashSet<String>> {
    let programme = crate::commande::trouver("rpm-ostree", &sources.path)?;
    let json = super::executer(&programme, &["status", "--json"])?;
    ajoutes_du_statut(&json)
}

/// Les paquets demandés du déploiement en cours, dans la réponse JSON de
/// `rpm-ostree status --json`.
pub fn ajoutes_du_statut(json: &str) -> Option<HashSet<String>> {
    let statut: serde_json::Value = serde_json::from_str(json).ok()?;
    let deploiement = statut["deployments"]
        .as_array()?
        .iter()
        .find(|d| d["booted"].as_bool() == Some(true))?;
    Some(
        deploiement["requested-packages"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|p| p.as_str())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    )
}

/// Sur un système atomique, les paquets rpm deviennent des paquets
/// rpm-ostree : demandés s'ils ont été ajoutés, sinon de l'image.
fn marquer_ostree(liste: &mut [Appli], ajoutes: &HashSet<String>) {
    for appli in liste {
        let ajoute = ajoutes.contains(&appli.id);
        appli.origine = Origine::RpmOstree;
        appli.demande = ajoute;
        appli.raison = t().paquet_rpm_ostree(ajoute).to_string();
    }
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
                    Appli::nouvelle(nom, nom, Origine::Rpm, t().paquet_rpm().to_string());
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
        if let Some(p) = bases.proprietaire(&reel)
            && let Some(&i) = index.get(&p)
            && paquets[i].lanceur.is_none()
        {
            paquets[i].lanceur = Some(l.nom.clone());
            paquets[i].nom = l.nom.clone();
            paquets[i].raison.push_str(&t().fournit_le_lanceur(&l.nom));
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
            t().snap_installe(courante.as_deref(), &type_snap),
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
            appli.note = Some(t().snap_anciennes_revisions(
                anciennes.len(),
                &crate::format::taille(anciennes.iter().map(|(_, t)| t).sum()),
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
                t().flatpak_installation(
                    systeme,
                    &sources.reel(&installation).display().to_string(),
                ),
            );
            appli.lanceur = lanceur;
            appli.taille = taille(&entree.path());
            appli.chemin = Some(entree.path());
            appli.note = Some(t().runtimes_non_comptes().into());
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
            let mut appli =
                Appli::nouvelle(&id, &id, Origine::Nix, t().paquet_nix(false).to_string());
            appli.version = nom_complet
                .strip_prefix(&format!("{id}-"))
                .map(str::to_string);
            appli.taille = taille(&sources.sys(chemin));
            appli.note = Some(t().magasin_nix_non_compte().into());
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
                t().paquet_nix(true).to_string(),
            ));
        }
    }
    applis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_nom_portage_perd_sa_version_et_sa_revision() {
        assert_eq!(
            nom_et_version_portage("gtk+-3.24.41-r1"),
            Some(("gtk+", "3.24.41-r1"))
        );
        assert_eq!(
            nom_et_version_portage("font-adobe-100dpi-1.0.4"),
            Some(("font-adobe-100dpi", "1.0.4"))
        );
        assert_eq!(
            nom_et_version_portage("jq-1.7.1_p20240101"),
            Some(("jq", "1.7.1_p20240101"))
        );
        assert_eq!(nom_et_version_portage("sans-version"), None);
        assert_eq!(nom_et_version_portage("-1.0"), None);
    }

    #[test]
    fn la_plist_xbps_donne_chaque_paquet_et_s_il_est_automatique() {
        let texte = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>_XBPS_ALTERNATIVES_</key>
	<dict>
		<key>sh</key>
		<array>
			<string>bash</string>
		</array>
	</dict>
	<key>jq</key>
	<dict>
		<key>installed_size</key>
		<integer>1024</integer>
		<key>pkgver</key>
		<string>jq-1.7.1_1</string>
		<key>run_depends</key>
		<array>
			<string>oniguruma&gt;=6.9.9_1</string>
		</array>
		<key>state</key>
		<string>installed</string>
	</dict>
	<key>oniguruma</key>
	<dict>
		<key>automatic-install</key>
		<true/>
		<key>pkgver</key>
		<string>oniguruma-6.9.9_1</string>
		<key>state</key>
		<string>installed</string>
	</dict>
</dict>
</plist>"#;
        let paquets = plist_xbps(texte);
        let jq = paquets.iter().find(|p| p.nom == "jq").unwrap();
        assert_eq!(jq.version.as_deref(), Some("jq-1.7.1_1"));
        assert_eq!(jq.taille, 1024);
        assert!(!jq.automatique);
        let onig = paquets.iter().find(|p| p.nom == "oniguruma").unwrap();
        assert!(onig.automatique);
        // La table des alternatives n'est pas un paquet installé.
        let alternatives = paquets
            .iter()
            .find(|p| p.nom == "_XBPS_ALTERNATIVES_")
            .unwrap();
        assert_eq!(alternatives.etat, None);
    }

    #[test]
    fn rpm_ostree_donne_les_paquets_ajoutes_du_deploiement_en_cours() {
        let json = r#"{"deployments": [
            {"booted": false, "requested-packages": ["ancien"]},
            {"booted": true, "requested-packages": ["jq", "outil-a"], "packages": ["jq", "outil-a"]}
        ]}"#;
        let ajoutes = ajoutes_du_statut(json).unwrap();
        assert_eq!(ajoutes.len(), 2);
        assert!(ajoutes.contains("jq") && ajoutes.contains("outil-a"));
        assert!(ajoutes_du_statut("{}").is_none());
    }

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

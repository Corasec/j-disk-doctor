//! Docker et Podman (E6, maquette 7) : images, conteneurs, volumes et cache
//! de construction, lus auprès du moteur lui-même.
//!
//! **Jamais par les fichiers** : `/var/lib/docker` appartient au moteur (et
//! une règle protégée l'interdit à la corbeille). On demande au moteur, par
//! sa ligne de commande, en une seule fois :
//! `docker system df -v --format '{{json .}}'`. Le compte de l'utilisateur
//! doit avoir accès au démon (groupe `docker`, ou Podman sans root) :
//! l'outil ne passe jamais root (D-11).
//!
//! **Ce qui est proposé** (D-33) : les anciennes images d'un dépôt (le tag le
//! plus récent est gardé), les images sans nom ; les conteneurs arrêtés et
//! les volumes orphelins, toujours « à vérifier ». Jamais une image utilisée
//! par un conteneur ou citée par un projet, ni un conteneur en marche, ni un
//! volume rattaché à un conteneur.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::commande;
use crate::dev::projets::Projet;

/// Délai au-delà duquel le moteur est déclaré muet.
const DELAI: Duration = Duration::from_secs(90);

/// Le moteur de conteneurs trouvé sur la machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moteur {
    /// `docker` ou `podman`.
    pub nom: String,
    /// Son chemin absolu, trouvé dans le `PATH`.
    pub programme: PathBuf,
}

/// Le premier moteur de [`moteurs`] : `docker`, sinon `podman`.
pub fn moteur(path: &OsStr) -> Option<Moteur> {
    moteurs(path).into_iter().next()
}

/// Les moteurs installés, `docker` d'abord (AUDIT P-19 : Docker et Podman
/// peuvent cohabiter, chacun avec ses images). Un `docker` qui n'est que
/// Podman (paquet `podman-docker`, ou lien) compte pour Podman, une fois.
/// `path` : la variable `PATH`.
pub fn moteurs(path: &OsStr) -> Vec<Moteur> {
    let docker = commande::trouver("docker", path);
    let podman = commande::trouver("podman", path);
    let mut liste = Vec::new();
    match docker {
        Some(programme) if est_podman_deguise(&programme) => {
            if podman.is_none() {
                liste.push(Moteur {
                    nom: "podman".into(),
                    programme,
                });
            }
        }
        Some(programme) => liste.push(Moteur {
            nom: "docker".into(),
            programme,
        }),
        None => {}
    }
    if let Some(programme) = podman {
        liste.push(Moteur {
            nom: "podman".into(),
            programme,
        });
    }
    liste
}

/// Ce `docker` est-il Podman ? Un lien vers `podman`, ou le petit script du
/// paquet `podman-docker` (`exec /usr/bin/podman "$@"`). Lu sans le lancer.
fn est_podman_deguise(programme: &Path) -> bool {
    if std::fs::canonicalize(programme)
        .ok()
        .and_then(|c| c.file_name().map(|n| n == "podman"))
        .unwrap_or(false)
    {
        return true;
    }
    let Some(texte) = lire_petit(programme).filter(|t| t.starts_with("#!") && t.len() < 4096)
    else {
        return false;
    };
    texte
        .lines()
        .map(str::trim)
        .any(|l| l.starts_with("exec ") && l.contains("podman"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// L'identifiant court (12 caractères).
    pub id: String,
    /// `postgres`, `ana/appli-web`, ou `<none>`.
    pub depot: String,
    /// `15.3`, `latest`, ou `<none>`.
    pub tag: String,
    pub creee: i64,
    pub taille: u64,
    /// La part qui n'appartient qu'à elle (couches non partagées) : ce que
    /// sa suppression libère vraiment.
    pub unique: u64,
    pub conteneurs: u32,
    /// Pourquoi elle est gardée ; `None` : proposée.
    pub gardee: Option<Garde>,
}

impl Image {
    /// `depot:tag`, ou l'identifiant pour une image sans nom.
    pub fn nom(&self) -> String {
        if self.depot == "<none>" {
            format!("<none> ({})", self.id)
        } else {
            format!("{}:{}", self.depot, self.tag)
        }
    }

    /// La référence à passer à `docker image rm` : le nom (qui retire ce
    /// tag seulement), ou l'identifiant pour une image sans nom.
    pub fn reference(&self) -> String {
        if self.depot == "<none>" || self.tag == "<none>" {
            self.id.clone()
        } else {
            format!("{}:{}", self.depot, self.tag)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conteneur {
    pub id: String,
    pub nom: String,
    pub image: String,
    /// `running`, `exited`, `created`, `paused`…
    pub etat: String,
    /// `Exited (0) 3 days ago`.
    pub statut: String,
    pub cree: i64,
    /// Sa couche inscriptible : ce que sa suppression libère.
    pub taille: u64,
    /// Les volumes qu'il monte (noms).
    pub volumes: Vec<String>,
    pub gardee: Option<Garde>,
}

impl Conteneur {
    pub fn en_marche(&self) -> bool {
        matches!(self.etat.as_str(), "running" | "restarting" | "paused")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub nom: String,
    pub taille: u64,
    /// `false` : le moteur n'a pas dit la taille (Podman ne la donne qu'en
    /// tableau texte) ; `taille` vaut alors 0 et s'affiche « ? ».
    pub taille_connue: bool,
    /// Nombre de conteneurs qui le montent (même arrêtés).
    pub liens: u32,
    /// Créé sans nom par un conteneur (`com.docker.volume.anonymous`).
    pub anonyme: bool,
    /// Le projet docker compose qui l'a créé, s'il est noté.
    pub projet_compose: Option<String>,
    pub gardee: Option<Garde>,
}

/// Un élément du cache de construction (BuildKit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementCache {
    pub taille: u64,
    pub en_usage: bool,
    pub partage: bool,
    /// Dernière utilisation (à défaut, création).
    pub dernier_usage: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventaire {
    pub images: Vec<Image>,
    pub conteneurs: Vec<Conteneur>,
    pub volumes: Vec<Volume>,
    pub cache: Vec<ElementCache>,
    /// Le moteur tourne sur une autre machine (AUDIT P-20) : son nom
    /// d'hôte (vide s'il est inconnu). Rien de l'inventaire n'est alors sur
    /// ce disque. `None` : moteur de cette machine.
    pub distant: Option<String>,
}

impl Inventaire {
    /// La place des images : leurs parts uniques, plus une fois la plus
    /// grosse part partagée (estimation par défaut : le moteur ne dit pas
    /// quelles couches sont partagées entre quelles images).
    pub fn taille_images(&self) -> u64 {
        let mut vus = std::collections::HashSet::new();
        let distinctes: Vec<&Image> = self
            .images
            .iter()
            .filter(|i| vus.insert(i.id.clone()))
            .collect();
        let uniques: u64 = distinctes.iter().map(|i| i.unique).sum();
        let partagee = distinctes
            .iter()
            .map(|i| i.taille.saturating_sub(i.unique))
            .max()
            .unwrap_or(0);
        uniques + partagee
    }

    /// Ce que libère la suppression de l'image `i` : sa part unique, ou
    /// rien si la même image (même identifiant) reste sous un autre tag
    /// gardé (on ne retire alors qu'un nom).
    pub fn gain_image(&self, i: usize) -> u64 {
        let image = &self.images[i];
        let autre_gardee = self
            .images
            .iter()
            .enumerate()
            .any(|(j, autre)| j != i && autre.id == image.id && autre.gardee.is_some());
        if autre_gardee { 0 } else { image.unique }
    }

    pub fn taille_cache(&self) -> u64 {
        self.cache.iter().map(|e| e.taille).sum()
    }

    /// Ce que libérerait « garder ce qui a moins de `jours` jours » : les
    /// éléments hors usage, non utilisés depuis. Estimation : le moteur
    /// tranche.
    pub fn cache_liberable(&self, jours: i64, maintenant: i64) -> u64 {
        let limite = maintenant - jours * 24 * 60 * 60;
        self.cache
            .iter()
            .filter(|e| !e.en_usage && e.dernier_usage < limite)
            .map(|e| e.taille)
            .sum()
    }
}

/// Une taille écrite par le moteur : `478MB`, `80.62MB`, `0B`, `1.2kB`
/// (puissances de 1000) ou `1.5GiB` (de 1024). `None` : `N/A` ou illisible.
pub fn taille(texte: &str) -> Option<u64> {
    let texte = texte.trim();
    let fin = texte
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(texte.len());
    let (nombre, unite) = texte.split_at(fin);
    let nombre: f64 = nombre.parse().ok()?;
    let facteur: f64 = match unite.trim() {
        "" | "B" => 1.0,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        "PB" => 1e15,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        "TiB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    // Une taille est toujours positive et bien en deçà de u64::MAX.
    Some((nombre * facteur).round() as u64)
}

/// Une date écrite par le moteur : `2026-12-04 17:22:02 +0100 WAT` ou
/// `2024-11-12 21:37:55.620541854 +0000 UTC`, en secondes depuis 1970.
pub fn date(texte: &str) -> Option<i64> {
    let mut morceaux = texte.split_whitespace();
    let jour = morceaux.next()?;
    let heure = morceaux.next()?;
    let decalage = morceaux.next().unwrap_or("+0000");
    let mut j = jour.split('-').map(|n| n.parse::<u32>().ok());
    let (a, m, d) = (j.next()??, j.next()??, j.next()??);
    let heure = heure.split('.').next()?;
    let mut h = heure.split(':').map(|n| n.parse::<u32>().ok());
    let (hh, mm, ss) = (h.next()??, h.next()??, h.next()??);
    let utc = crate::date::secondes_utc(i64::from(a), m, d, hh, mm, ss)?;
    let signe = match decalage.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let chiffres = &decalage[1..];
    // Quatre chiffres ASCII : sinon, couper à l'octet 2 pourrait tomber au
    // milieu d'un caractère, et la découpe planterait (AUDIT L2-5).
    if chiffres.len() != 4 || !chiffres.bytes().all(|o| o.is_ascii_digit()) {
        return None;
    }
    let heures: i64 = chiffres[..2].parse().ok()?;
    let minutes: i64 = chiffres[2..].parse().ok()?;
    Some(utc - signe * (heures * 3600 + minutes * 60))
}

/// Un champ texte d'un objet JSON (`Size`, ou `size` chez Podman).
fn champ<'a>(objet: &'a Value, nom: &str) -> &'a str {
    objet
        .get(nom)
        .or_else(|| objet.get(nom.to_lowercase()))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Un champ nombre, écrit en texte (`"2"`) ou en nombre.
fn nombre(objet: &Value, nom: &str) -> u32 {
    match objet.get(nom).or_else(|| objet.get(nom.to_lowercase())) {
        Some(Value::Number(n)) => n.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn octets(objet: &Value, nom: &str) -> u64 {
    match objet.get(nom).or_else(|| objet.get(nom.to_lowercase())) {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
        Some(Value::String(s)) => taille(s).unwrap_or(0),
        _ => 0,
    }
}

/// L'identifiant court : sans `sha256:`, 12 caractères.
fn id_court(id: &str) -> String {
    let id = id.strip_prefix("sha256:").unwrap_or(id);
    id.chars().take(12).collect()
}

/// Lit la réponse de `system df -v --format '{{json .}}'`.
pub fn analyser(json: &str) -> Result<Inventaire, String> {
    let racine: Value = serde_json::from_str(json.trim())
        .map_err(|e| crate::textes::t().reponse_moteur_illisible(&e.to_string()))?;
    let liste = |nom: &str| -> Vec<Value> {
        racine
            .get(nom)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    if racine.get("Images").is_none() && racine.get("images").is_none() {
        return Err(crate::textes::t().reponse_moteur_inattendue().into());
    }
    let images = liste("Images")
        .iter()
        .map(|i| Image {
            id: id_court(champ(i, "ID")),
            depot: champ(i, "Repository").to_string(),
            tag: champ(i, "Tag").to_string(),
            creee: date(champ(i, "CreatedAt")).unwrap_or(0),
            taille: octets(i, "Size"),
            unique: octets(i, "UniqueSize"),
            conteneurs: nombre(i, "Containers"),
            gardee: None,
        })
        .collect();
    let conteneurs = liste("Containers")
        .iter()
        .map(|c| Conteneur {
            id: id_court(champ(c, "ID")),
            nom: champ(c, "Names").to_string(),
            image: champ(c, "Image").to_string(),
            etat: champ(c, "State").to_string(),
            statut: champ(c, "Status").to_string(),
            cree: date(champ(c, "CreatedAt")).unwrap_or(0),
            taille: octets(c, "Size"),
            volumes: champ(c, "Mounts")
                .split(',')
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(String::from)
                .collect(),
            gardee: None,
        })
        .collect();
    let volumes = liste("Volumes")
        .iter()
        .map(|v| {
            let etiquettes = champ(v, "Labels");
            Volume {
                nom: champ(v, "Name").to_string(),
                taille: octets(v, "Size"),
                taille_connue: true,
                liens: nombre(v, "Links"),
                anonyme: etiquettes.contains("com.docker.volume.anonymous"),
                projet_compose: etiquettes
                    .split(',')
                    .find_map(|e| e.trim().strip_prefix("com.docker.compose.project="))
                    .map(String::from),
                gardee: None,
            }
        })
        .collect();
    let cache = liste("BuildCache")
        .iter()
        .map(|e| ElementCache {
            taille: octets(e, "Size"),
            en_usage: champ(e, "InUse") == "true",
            partage: champ(e, "Shared") == "true",
            dernier_usage: date(champ(e, "LastUsedAt"))
                .or_else(|| date(champ(e, "CreatedAt")))
                .unwrap_or(0),
        })
        .collect();
    Ok(Inventaire {
        images,
        conteneurs,
        volumes,
        cache,
        distant: None,
    })
}

/// Interroge le moteur. Bloquant (jusqu'à [`DELAI`]) : à appeler hors de
/// l'interface.
pub fn lire(moteur: &Moteur) -> Result<Inventaire, String> {
    let mut inventaire = if moteur.nom == "podman" {
        lire_podman(moteur)?
    } else {
        analyser(&interroger_moteur(
            moteur,
            &["system", "df", "-v", "--format", "{{json .}}"],
        )?)?
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    inventaire.distant = distant(&moteur.nom, &|nom| std::env::var(nom).ok(), home.as_deref());
    Ok(inventaire)
}

/// Le moteur tourne-t-il sur une autre machine (AUDIT P-20) ? Lu sans le
/// lancer, comme il le lit lui-même :
/// - Docker : `DOCKER_HOST`, sinon le contexte choisi (`DOCKER_CONTEXT`, ou
///   `currentContext` de `config.json`) et son adresse, dans
///   `contexts/meta/<sha256 du nom>/meta.json` du dossier de Docker
///   (`DOCKER_CONFIG`, ou `~/.docker`) ;
/// - Podman : `CONTAINER_HOST`, sinon la connexion de `CONTAINER_CONNECTION`
///   (`~/.config/containers/podman-connections.json`).
///
/// Rend le nom de l'hôte distant (vide : inconnu).
pub fn distant(
    nom: &str,
    variable: &dyn Fn(&str) -> Option<String>,
    home: Option<&Path>,
) -> Option<String> {
    let variable = |n: &str| variable(n).filter(|v| !v.trim().is_empty());
    let adresse = if nom == "podman" {
        variable("CONTAINER_HOST").or_else(|| {
            let connexion = variable("CONTAINER_CONNECTION")?;
            let config = variable("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| home.map(|h| h.join(".config")))?;
            let json: Value = serde_json::from_str(&lire_petit(
                &config.join("containers/podman-connections.json"),
            )?)
            .ok()?;
            let uri = json
                .pointer(&format!("/Connection/Connections/{connexion}/URI"))?
                .as_str()?;
            Some(uri.to_string())
        })?
    } else {
        variable("DOCKER_HOST").or_else(|| {
            let dossier = variable("DOCKER_CONFIG")
                .map(PathBuf::from)
                .or_else(|| home.map(|h| h.join(".docker")))?;
            let contexte = variable("DOCKER_CONTEXT").or_else(|| {
                let config: Value =
                    serde_json::from_str(&lire_petit(&dossier.join("config.json"))?).ok()?;
                Some(config.get("currentContext")?.as_str()?.to_string())
            })?;
            if contexte == "default" {
                return None;
            }
            use sha2::Digest;
            let empreinte: String = sha2::Sha256::digest(contexte.as_bytes())
                .iter()
                .map(|o| format!("{o:02x}"))
                .collect();
            let meta: Value = serde_json::from_str(&lire_petit(
                &dossier
                    .join("contexts/meta")
                    .join(empreinte)
                    .join("meta.json"),
            )?)
            .ok()?;
            Some(
                meta.pointer("/Endpoints/docker/Host")?
                    .as_str()?
                    .to_string(),
            )
        })?
    };
    hote_distant(&adresse)
}

/// L'hôte d'une adresse de moteur, s'il n'est pas cette machine :
/// `ssh://ana@serveur:22` → `serveur` ; `unix://…`, `npipe://…`, `fd://`,
/// `localhost`, `127.0.0.1`, `::1` (une machine virtuelle locale : Podman
/// machine, Colima) → `None`.
pub fn hote_distant(adresse: &str) -> Option<String> {
    let adresse = adresse.trim();
    let (schema, reste) = adresse.split_once("://").unwrap_or(("tcp", adresse));
    if !matches!(schema, "tcp" | "ssh" | "http" | "https") {
        return None;
    }
    let autorite = reste.split('/').next().unwrap_or_default();
    let autorite = autorite.rsplit_once('@').map_or(autorite, |(_, h)| h);
    let hote = if let Some(ipv6) = autorite.strip_prefix('[') {
        ipv6.split(']').next().unwrap_or_default()
    } else {
        autorite.split(':').next().unwrap_or_default()
    };
    let local = hote.is_empty()
        || hote.eq_ignore_ascii_case("localhost")
        || hote == "::1"
        || hote.starts_with("127.");
    (!local).then(|| hote.to_string())
}

/// Podman refuse `system df -v --format` (« cannot combine --format and
/// --verbose flags », AUDIT P-18) : il est lu par ses commandes JSON, et la
/// taille des volumes, qu'il ne donne qu'en tableau, par `system df -v`.
fn lire_podman(moteur: &Moteur) -> Result<Inventaire, String> {
    let images = interroger_moteur(moteur, &["images", "--format", "json"])?;
    let conteneurs = interroger_moteur(moteur, &["ps", "-a", "--size", "--format", "json"])?;
    let ids: Vec<String> = serde_json::from_str::<Vec<Value>>(conteneurs.trim())
        .unwrap_or_default()
        .iter()
        .map(|c| champ(c, "Id").to_string())
        .filter(|id| !id.is_empty())
        .collect();
    let montages = if ids.is_empty() {
        "[]".to_string()
    } else {
        let mut args = vec!["container", "inspect"];
        args.extend(ids.iter().map(String::as_str));
        interroger_moteur(moteur, &args)?
    };
    let volumes = interroger_moteur(moteur, &["volume", "ls", "--format", "json"])?;
    // Les tailles des volumes seulement : un échec ne fait que les taire.
    let tableau = interroger_moteur(moteur, &["system", "df", "-v"]).unwrap_or_default();
    analyser_podman(&images, &conteneurs, &montages, &volumes, &tableau)
}

/// Lance le moteur avec `args` et rend sa sortie, ou l'erreur expliquée.
fn interroger_moteur(moteur: &Moteur, args: &[&str]) -> Result<String, String> {
    use crate::externe::{Echec, interroger};
    let mut commande = Command::new(&moteur.programme);
    commande.args(args);
    let s = match interroger(&mut commande, DELAI) {
        Ok(s) => s,
        Err(Echec::Lancement(e)) => {
            return Err(crate::textes::t().moteur_non_lance(&moteur.nom, &crate::erreur::io(&e)));
        }
        Err(Echec::Delai) => {
            return Err(crate::textes::t().moteur_muet(&moteur.nom, DELAI.as_secs()));
        }
    };
    if !s.statut.success() {
        return Err(expliquer_echec(
            &moteur.nom,
            &String::from_utf8_lossy(&s.erreurs),
        ));
    }
    Ok(String::from_utf8_lossy(&s.sortie).into_owned())
}

/// Lit les réponses de Podman : `images --format json`, `ps -a --size
/// --format json`, `container inspect` (les volumes montés), `volume ls
/// --format json`, et le tableau de `system df -v` (taille des volumes ;
/// vide ou illisible : tailles inconnues).
pub fn analyser_podman(
    images: &str,
    conteneurs: &str,
    montages: &str,
    volumes: &str,
    tableau: &str,
) -> Result<Inventaire, String> {
    let liste = |json: &str| -> Result<Vec<Value>, String> {
        match serde_json::from_str::<Value>(json.trim())
            .map_err(|e| crate::textes::t().reponse_moteur_illisible(&e.to_string()))?
        {
            Value::Array(l) => Ok(l),
            Value::Null => Ok(Vec::new()),
            _ => Err(crate::textes::t().reponse_moteur_inattendue().into()),
        }
    };
    let images = liste(images)?
        .iter()
        .map(|i| {
            let taille = octets(i, "Size");
            let partagee = octets(i, "SharedSize");
            Image {
                id: id_court(champ(i, "Id")),
                depot: non_vide(champ(i, "Repository")),
                tag: non_vide(champ(i, "Tag")),
                creee: entier(i, "Created").unwrap_or(0),
                taille,
                unique: taille.saturating_sub(partagee),
                conteneurs: nombre(i, "Containers"),
                gardee: None,
            }
        })
        .collect();
    // Les volumes montés, par identifiant de conteneur.
    let mut montes: std::collections::HashMap<String, Vec<String>> = Default::default();
    for c in liste(montages)? {
        let noms = c
            .get("Mounts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|m| champ(m, "Type") == "volume")
            .map(|m| champ(m, "Name").to_string())
            .filter(|n| !n.is_empty())
            .collect();
        montes.insert(champ(&c, "Id").to_string(), noms);
    }
    let conteneurs = liste(conteneurs)?
        .iter()
        .map(|c| Conteneur {
            id: id_court(champ(c, "Id")),
            nom: c
                .get("Names")
                .and_then(Value::as_array)
                .and_then(|n| n.first())
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            image: champ(c, "Image").to_string(),
            etat: champ(c, "State").to_string(),
            statut: champ(c, "Status").to_string(),
            cree: entier(c, "Created").unwrap_or(0),
            taille: c
                .get("Size")
                .and_then(|t| t.get("rwSize"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
            volumes: montes.remove(champ(c, "Id")).unwrap_or_default(),
            gardee: None,
        })
        .collect();
    let tailles = tailles_volumes(tableau);
    let volumes = liste(volumes)?
        .iter()
        .map(|v| {
            let nom = champ(v, "Name").to_string();
            let etiquette = |cle: &str| {
                v.get("Labels")
                    .and_then(|l| l.get(cle))
                    .and_then(Value::as_str)
                    .map(String::from)
            };
            let (taille, liens) = tailles.get(&nom).copied().unzip();
            Volume {
                taille: taille.unwrap_or(0),
                taille_connue: taille.is_some(),
                liens: liens.unwrap_or(0),
                anonyme: v.get("Anonymous").and_then(Value::as_bool) == Some(true)
                    || etiquette("com.docker.volume.anonymous").is_some(),
                projet_compose: etiquette("io.podman.compose.project")
                    .or_else(|| etiquette("com.docker.compose.project")),
                nom,
                gardee: None,
            }
        })
        .collect();
    // Pas de cache BuildKit chez Podman (Buildah garde ses couches comme
    // des images).
    Ok(Inventaire {
        images,
        conteneurs,
        volumes,
        cache: Vec::new(),
        distant: None,
    })
}

/// `<none>` pour un champ vide (une image sans nom chez Podman peut n'avoir
/// ni dépôt ni tag).
fn non_vide(texte: &str) -> String {
    if texte.is_empty() {
        "<none>".into()
    } else {
        texte.to_string()
    }
}

/// Un champ entier (date en secondes chez Podman).
fn entier(objet: &Value, nom: &str) -> Option<i64> {
    objet.get(nom).and_then(Value::as_i64)
}

/// Taille et liens de chaque volume, lus dans la section « Local Volumes »
/// du tableau de `podman system df -v` : `NOM  LIENS  TAILLE` (un nom de
/// volume n'a pas d'espace). Une ligne illisible est sautée.
fn tailles_volumes(tableau: &str) -> std::collections::HashMap<String, (u64, u32)> {
    let mut tailles = std::collections::HashMap::new();
    let mut dans_la_section = false;
    for ligne in tableau.lines() {
        if ligne.trim_end().ends_with(':') {
            dans_la_section = ligne.trim_start().starts_with("Local Volumes");
            continue;
        }
        if !dans_la_section {
            continue;
        }
        let mots: Vec<&str> = ligne.split_whitespace().collect();
        if let [nom, liens, taille_texte] = mots.as_slice()
            && let (Ok(liens), Some(taille)) = (liens.parse::<u32>(), taille(taille_texte))
        {
            tailles.insert((*nom).to_string(), (taille, liens));
        }
    }
    tailles
}

/// Une erreur du moteur, dite simplement.
pub fn expliquer_echec(nom: &str, erreurs: &str) -> String {
    let t = crate::textes::t();
    let bas = erreurs.to_lowercase();
    if bas.contains("permission denied") {
        t.demon_acces_refuse(nom)
    } else if bas.contains("cannot connect") || bas.contains("is the docker daemon running") {
        t.demon_muet(nom)
    } else {
        // La ligne du moteur reste telle quelle (D-97 : messages des outils
        // non traduits).
        match erreurs.lines().find(|l| !l.trim().is_empty()) {
            Some(ligne) => t.moteur_echec(nom, ligne.trim()),
            None => t.moteur_echec_inconnu(nom),
        }
    }
}

/// Une image citée par un projet (`FROM` d'un Dockerfile, `image:` d'un
/// fichier compose).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// Normalisée : `postgres:15`, `node:latest`.
    pub image: String,
    /// Indice du projet.
    pub projet: usize,
    pub source: String,
}

/// `docker.io/library/postgres` → `postgres:latest` ; `node:18-alpine`
/// reste tel quel ; `x@sha256:…` perd son empreinte.
pub fn normaliser(image: &str) -> String {
    let image = image.split('@').next().unwrap_or(image).trim();
    let image = image
        .strip_prefix("docker.io/library/")
        .or_else(|| image.strip_prefix("docker.io/"))
        .or_else(|| image.strip_prefix("library/"))
        .unwrap_or(image);
    // Le tag est après le dernier `:` qui suit le dernier `/` (un `:` avant
    // est un port de registre : `localhost:5000/app`).
    let apres_barre = image.rsplit('/').next().unwrap_or(image);
    if apres_barre.contains(':') {
        image.to_string()
    } else {
        format!("{image}:latest")
    }
}

/// Les images citées par les projets, à leur racine : `Dockerfile`,
/// `docker-compose.yml`, `compose.yaml`… Lecture seule, petits fichiers.
pub fn references(projets: &[Projet]) -> Vec<Reference> {
    let mut trouvees = Vec::new();
    for (p, projet) in projets.iter().enumerate() {
        for nom in ["Dockerfile", "dockerfile", "Containerfile"] {
            if let Some(texte) = lire_petit(&projet.chemin.join(nom)) {
                for image in images_dockerfile(&texte) {
                    trouvees.push(Reference {
                        image,
                        projet: p,
                        source: nom.into(),
                    });
                }
            }
        }
        for nom in [
            "docker-compose.yml",
            "docker-compose.yaml",
            "compose.yml",
            "compose.yaml",
        ] {
            if let Some(texte) = lire_petit(&projet.chemin.join(nom)) {
                for image in images_compose(&texte) {
                    trouvees.push(Reference {
                        image,
                        projet: p,
                        source: nom.into(),
                    });
                }
            }
        }
    }
    trouvees
}

fn lire_petit(chemin: &Path) -> Option<String> {
    let fichier = std::fs::File::open(chemin).ok()?;
    if !fichier.metadata().ok()?.is_file() {
        return None;
    }
    let mut texte = String::new();
    fichier.take(512 * 1024).read_to_string(&mut texte).ok()?;
    Some(texte)
}

/// Les images des lignes `FROM` (sans les étapes nommées `AS x`, réutilisées
/// plus bas, ni les images écrites avec une variable `${…}`).
pub fn images_dockerfile(texte: &str) -> Vec<String> {
    let mut etapes: Vec<String> = Vec::new();
    let mut images = Vec::new();
    for ligne in texte.lines().map(str::trim) {
        let mut mots = ligne.split_whitespace();
        if !mots.next().is_some_and(|m| m.eq_ignore_ascii_case("FROM")) {
            continue;
        }
        let mots: Vec<&str> = mots.filter(|m| !m.starts_with("--")).collect();
        let Some(image) = mots.first() else {
            continue;
        };
        if let [_, mot_as, nom, ..] = mots.as_slice()
            && mot_as.eq_ignore_ascii_case("AS")
        {
            etapes.push(nom.to_lowercase());
        }
        if image.contains('$') || etapes.contains(&image.to_lowercase()) || *image == "scratch" {
            continue;
        }
        images.push(normaliser(image));
    }
    images
}

/// Les images des lignes `image:` d'un fichier compose.
pub fn images_compose(texte: &str) -> Vec<String> {
    texte
        .lines()
        .filter_map(|l| l.trim().strip_prefix("image:"))
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\''))
        .filter(|v| !v.is_empty() && !v.contains('$'))
        .map(normaliser)
        .collect()
}

/// Décide ce qui est gardé (et pourquoi) et ce qui est proposé. `garder` :
/// combien de tags les plus récents garder par dépôt ; `projets` : leurs
/// noms, pour les raisons.
pub fn evaluer(
    inventaire: &mut Inventaire,
    references: &[Reference],
    projets: &[String],
    garder: usize,
) {
    // Images utilisées par un conteneur, d'après la liste des conteneurs
    // (en plus du compte du moteur).
    let utilisees: Vec<String> = inventaire
        .conteneurs
        .iter()
        .map(|c| c.image.clone())
        .collect();
    let mut rangs: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut ordre: Vec<usize> = (0..inventaire.images.len()).collect();
    ordre.sort_by_key(|&i| std::cmp::Reverse(inventaire.images[i].creee));
    for i in ordre {
        let image = &inventaire.images[i];
        let nom = image.nom();
        let par_conteneur = image.conteneurs
            + u32::try_from(
                utilisees
                    .iter()
                    .filter(|u| **u == nom || normaliser(u) == normaliser(&nom) || **u == image.id)
                    .count(),
            )
            .unwrap_or(0);
        let citee = (image.depot != "<none>")
            .then(|| references.iter().find(|r| r.image == normaliser(&nom)))
            .flatten();
        let raison = if par_conteneur > 0 {
            Some(Garde::ParConteneur)
        } else if let Some(r) = citee {
            Some(Garde::CiteeParProjet {
                projet: projets.get(r.projet).cloned().unwrap_or_else(|| "?".into()),
                source: r.source.clone(),
            })
        } else if image.depot != "<none>" {
            let rang = rangs.entry(image.depot.clone()).or_insert(0);
            *rang += 1;
            (*rang <= garder).then_some(Garde::PlusRecentes(garder))
        } else {
            None
        };
        inventaire.images[i].gardee = raison;
    }
    for c in &mut inventaire.conteneurs {
        c.gardee = c.en_marche().then(|| Garde::EnMarche(c.statut.clone()));
    }
    let montes: Vec<&String> = inventaire
        .conteneurs
        .iter()
        .flat_map(|c| &c.volumes)
        .collect();
    for v in &mut inventaire.volumes {
        let liens = v
            .liens
            .max(u32::try_from(montes.iter().filter(|m| ***m == v.nom).count()).unwrap_or(0));
        v.gardee = (liens > 0).then_some(Garde::MontePar(liens));
    }
}

/// Pourquoi une image, un conteneur ou un volume est gardé (D-33). Une
/// énumération et non une phrase : la phrase s'écrit à l'affichage, dans la
/// langue du moment ([`Garde::texte`]), et la colonne Statut sait sans la
/// lire si c'est l'étoile des dernières versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Garde {
    /// Image utilisée par un conteneur.
    ParConteneur,
    /// Image citée par un projet (`FROM`, `image:`).
    CiteeParProjet { projet: String, source: String },
    /// Image parmi les `n` plus récentes de son dépôt (★).
    PlusRecentes(usize),
    /// Conteneur en marche, avec le statut donné par le moteur.
    EnMarche(String),
    /// Volume monté par `n` conteneurs.
    MontePar(u32),
}

impl Garde {
    /// L'étoile des dernières versions d'un dépôt ?
    pub fn etoile(&self) -> bool {
        matches!(self, Garde::PlusRecentes(_))
    }

    /// La raison, dans la langue de l'interface (sans l'étoile).
    pub fn texte(&self) -> String {
        crate::textes::t().garde_docker(self)
    }
}

/// Un élément sélectionné pour le nettoyage (E6, D-33). Identifié par ce
/// qui reste stable d'une lecture du moteur à l'autre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choix {
    /// Identifiant court.
    Conteneur(String),
    /// `depot:tag`, ou l'identifiant d'une image sans nom.
    Image(String),
    Volume(String),
    /// Le cache de construction, en gardant ce qui a servi depuis moins de
    /// ce nombre de jours.
    Cache(i64),
}

/// Un nom venu du moteur, passé en argument : jamais s'il pourrait passer
/// pour une option ou contient un caractère de contrôle.
fn argument_sur(nom: &str) -> bool {
    !nom.is_empty() && !nom.starts_with('-') && commande::caractere_interdit(nom).is_none()
}

/// Les commandes qui réalisent la sélection, dans l'ordre sûr : conteneurs,
/// puis images, puis volumes (un conteneur retiré libère ses images et ses
/// volumes), puis le cache. Jamais `--force` sur un conteneur ou une image :
/// le moteur refuse alors de retirer ce qui sert encore. `--` sépare les
/// options des noms. Le cache n'existe qu'avec Docker (BuildKit).
pub fn commandes(nom_moteur: &str, choix: &[Choix]) -> Vec<Vec<String>> {
    let mut conteneurs = Vec::new();
    let mut images = Vec::new();
    let mut volumes = Vec::new();
    let mut cache = None;
    for c in choix {
        match c {
            Choix::Conteneur(id) if argument_sur(id) => conteneurs.push(id.clone()),
            Choix::Image(r) if argument_sur(r) => images.push(r.clone()),
            Choix::Volume(n) if argument_sur(n) => volumes.push(n.clone()),
            Choix::Cache(jours) if nom_moteur == "docker" => cache = Some((*jours).max(0)),
            _ => {}
        }
    }
    let mut lot = Vec::new();
    for (objet, noms) in [
        ("container", conteneurs),
        ("image", images),
        ("volume", volumes),
    ] {
        if !noms.is_empty() {
            let mut arguments = vec![
                nom_moteur.to_string(),
                objet.into(),
                "rm".into(),
                "--".into(),
            ];
            arguments.extend(noms);
            lot.push(arguments);
        }
    }
    if let Some(jours) = cache {
        lot.push(
            [
                nom_moteur,
                "builder",
                "prune",
                "--all",
                "--force",
                "--filter",
                &format!("until={}h", jours * 24),
            ]
            .iter()
            .map(|a| a.to_string())
            .collect(),
        );
    }
    lot
}

/// Où le moteur range ses données, pour mesurer l'espace gagné sur la
/// bonne partition : mode sans root (`~/.local/share/docker`,
/// `~/.local/share/containers`) s'il existe, sinon le dossier du système.
pub fn racine(moteur: &Moteur, donnees_utilisateur: &Path) -> PathBuf {
    let (perso, systeme) = if moteur.nom == "podman" {
        ("containers", "/var/lib/containers")
    } else {
        ("docker", "/var/lib/docker")
    };
    let perso = donnees_utilisateur.join(perso);
    if perso.exists() {
        perso
    } else {
        PathBuf::from(systeme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn le_tableau_des_volumes_de_podman_donne_taille_et_liens() {
        let tableau = "Images space usage:\n\nREPOSITORY  TAG  IMAGE ID  CREATED  SIZE\nx  1  abc  1 day  9MB\n\n\
                       Local Volumes space usage:\n\nVOLUME NAME  LINKS  SIZE\n\
                       donnees      1      3MB\nvide  0  0B\nillisible  ?  1MB\n";
        let tailles = tailles_volumes(tableau);
        assert_eq!(tailles.get("donnees"), Some(&(3_000_000, 1)));
        assert_eq!(tailles.get("vide"), Some(&(0, 0)));
        // Ni la ligne illisible, ni une ligne d'une autre section.
        assert_eq!(tailles.len(), 2);
    }

    fn programme(dossier: &Path, nom: &str, texte: &str) {
        let chemin = dossier.join(nom);
        std::fs::write(&chemin, texte).unwrap();
        std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn l_hote_d_un_moteur_distant_est_reconnu() {
        assert_eq!(
            hote_distant("ssh://ana@serveur:2222"),
            Some("serveur".into())
        );
        assert_eq!(
            hote_distant("tcp://192.0.2.10:2376"),
            Some("192.0.2.10".into())
        );
        assert_eq!(
            hote_distant("tcp://[2001:db8::1]:2375"),
            Some("2001:db8::1".into())
        );
        // Cette machine : socket, ou machine virtuelle locale.
        assert_eq!(
            hote_distant("unix:///run/user/1000/podman/podman.sock"),
            None
        );
        assert_eq!(
            hote_distant("ssh://core@127.0.0.1:50123/run/podman.sock"),
            None
        );
        assert_eq!(hote_distant("tcp://localhost:2375"), None);
        assert_eq!(hote_distant("npipe:////./pipe/docker_engine"), None);
    }

    #[test]
    fn le_contexte_docker_choisi_est_lu_dans_ses_fichiers() {
        // Préparer : le contexte « serveur » choisi, comme l'écrit
        // `docker context create serveur --docker host=ssh://ana@serveur`.
        let home = tempfile::tempdir().unwrap();
        let docker = home.path().join(".docker");
        // sha256("serveur")
        use sha2::Digest;
        let empreinte: String = sha2::Sha256::digest(b"serveur")
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect();
        let meta = docker.join("contexts/meta").join(&empreinte);
        std::fs::create_dir_all(&meta).unwrap();
        std::fs::write(
            meta.join("meta.json"),
            r#"{"Name":"serveur","Metadata":{},"Endpoints":{"docker":{"Host":"ssh://ana@serveur","SkipTLSVerify":false}}}"#,
        )
        .unwrap();
        std::fs::write(
            docker.join("config.json"),
            r#"{"currentContext":"serveur"}"#,
        )
        .unwrap();
        let aucune = |_: &str| None;

        // Vérifier
        assert_eq!(
            distant("docker", &aucune, Some(home.path())),
            Some("serveur".into())
        );
        // DOCKER_CONTEXT=default l'emporte sur config.json.
        let defaut = |n: &str| (n == "DOCKER_CONTEXT").then(|| "default".to_string());
        assert_eq!(distant("docker", &defaut, Some(home.path())), None);
        // DOCKER_HOST l'emporte sur tout.
        let hote =
            |n: &str| (n == "DOCKER_HOST").then(|| "unix:///var/run/docker.sock".to_string());
        assert_eq!(distant("docker", &hote, Some(home.path())), None);
    }

    #[test]
    fn la_connexion_podman_choisie_est_lue() {
        let home = tempfile::tempdir().unwrap();
        let config = home.path().join(".config/containers");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            config.join("podman-connections.json"),
            r#"{"Connection":{"Default":"local","Connections":{"local":{"URI":"ssh://core@127.0.0.1:50123/run/podman/podman.sock"},"serveur":{"URI":"ssh://ana@serveur.example:22/run/user/1000/podman/podman.sock"}}}}"#,
        )
        .unwrap();
        let choisie = |n: &str| (n == "CONTAINER_CONNECTION").then(|| "serveur".to_string());
        assert_eq!(
            distant("podman", &choisie, Some(home.path())),
            Some("serveur.example".into())
        );
        let hote = |n: &str| (n == "CONTAINER_HOST").then(|| "tcp://192.0.2.5:8888".to_string());
        assert_eq!(
            distant("podman", &hote, Some(home.path())),
            Some("192.0.2.5".into())
        );
        assert_eq!(distant("podman", &|_| None, Some(home.path())), None);
    }

    #[test]
    fn docker_et_podman_ensemble_sont_deux_moteurs() {
        let bin = tempfile::tempdir().unwrap();
        programme(bin.path(), "docker", "#!/bin/sh\necho docker\n");
        programme(bin.path(), "podman", "#!/bin/sh\necho podman\n");
        let noms: Vec<String> = moteurs(bin.path().as_os_str())
            .into_iter()
            .map(|m| m.nom)
            .collect();
        assert_eq!(noms, ["docker", "podman"]);
    }

    #[test]
    fn le_docker_de_podman_docker_ne_compte_qu_une_fois() {
        // Le script du paquet podman-docker.
        let script = "#!/bin/sh\n[ -e /etc/containers/nodocker ] || \\\n\
                      echo \"Emulate Docker CLI using podman.\" >&2\nexec /usr/bin/podman \"$@\"\n";
        let bin = tempfile::tempdir().unwrap();
        programme(bin.path(), "docker", script);
        programme(bin.path(), "podman", "#!/bin/sh\n");
        let liste = moteurs(bin.path().as_os_str());
        assert_eq!(liste.len(), 1);
        assert_eq!(liste[0].nom, "podman");
        assert_eq!(liste[0].programme, bin.path().join("podman"));

        // Seul, ce docker est lu comme Podman.
        let seul = tempfile::tempdir().unwrap();
        programme(seul.path(), "docker", script);
        let liste = moteurs(seul.path().as_os_str());
        assert_eq!(liste.len(), 1);
        assert_eq!(liste[0].nom, "podman");

        // Un lien docker → podman de même.
        let lien = tempfile::tempdir().unwrap();
        programme(lien.path(), "podman", "#!/bin/sh\n");
        std::os::unix::fs::symlink(lien.path().join("podman"), lien.path().join("docker")).unwrap();
        assert_eq!(moteurs(lien.path().as_os_str()).len(), 1);
    }

    #[test]
    fn les_commandes_suivent_l_ordre_sur_et_ne_forcent_jamais() {
        // Préparer : dans le désordre.
        let choix = [
            Choix::Volume("vieux-vol".into()),
            Choix::Image("postgres:14".into()),
            Choix::Cache(7),
            Choix::Conteneur("1111aaaa2222".into()),
            Choix::Image("dddd00000000".into()),
        ];

        // Agir
        let lot = commandes("docker", &choix);

        // Vérifier
        let textes: Vec<String> = lot.iter().map(|a| commande::texte_shell(a)).collect();
        assert_eq!(
            textes,
            [
                "docker container rm -- 1111aaaa2222",
                "docker image rm -- postgres:14 dddd00000000",
                "docker volume rm -- vieux-vol",
                "docker builder prune --all --force --filter until=168h",
            ]
        );
    }

    #[test]
    fn un_nom_qui_ressemble_a_une_option_n_est_jamais_passe() {
        let lot = commandes(
            "docker",
            &[Choix::Volume("--all".into()), Choix::Image("a\nb".into())],
        );
        assert!(lot.is_empty(), "{lot:?}");
    }

    #[test]
    fn podman_n_a_pas_de_cache_buildkit() {
        assert!(commandes("podman", &[Choix::Cache(7)]).is_empty());
        assert_eq!(
            commandes("podman", &[Choix::Image("x:1".into())])[0][0],
            "podman"
        );
    }

    #[test]
    fn les_tailles_du_moteur_se_lisent_en_octets() {
        assert_eq!(taille("478MB"), Some(478_000_000));
        assert_eq!(taille("80.62MB"), Some(80_620_000));
        assert_eq!(taille("0B"), Some(0));
        assert_eq!(taille("1.2kB"), Some(1200));
        assert_eq!(taille("12.47GB"), Some(12_470_000_000));
        assert_eq!(taille("1GiB"), Some(1 << 30));
        assert_eq!(taille("N/A"), None);
    }

    #[test]
    fn les_dates_du_moteur_tiennent_compte_du_fuseau() {
        // 17:22:02 à +0100, c'est 16:22:02 UTC.
        let utc = date("2026-12-04 16:22:02 +0000 UTC").unwrap();
        assert_eq!(date("2026-12-04 17:22:02 +0100 WAT"), Some(utc));
        assert_eq!(
            date("2024-11-12 21:37:55.620541854 +0000 UTC"),
            date("2024-11-12 21:37:55 +0000 UTC")
        );
        assert_eq!(date("pas une date"), None);
    }

    #[test]
    fn un_fuseau_mal_forme_donne_aucune_date_sans_planter() {
        // « 1é1 » fait 4 octets : couper à l'octet 2 tomberait dans le « é ».
        assert_eq!(date("2026-12-04 17:22:02 +1é1 X"), None);
        assert_eq!(date("2026-12-04 17:22:02 +01 X"), None);
    }

    #[test]
    fn les_images_des_projets_sont_normalisees() {
        assert_eq!(normaliser("postgres"), "postgres:latest");
        assert_eq!(normaliser("docker.io/library/node:18"), "node:18");
        assert_eq!(
            normaliser("localhost:5000/app"),
            "localhost:5000/app:latest"
        );
        assert_eq!(normaliser("python:3.10@sha256:abc"), "python:3.10");
        assert_eq!(
            images_dockerfile(
                "FROM --platform=linux/amd64 node:18 AS build\nRUN x\nFROM build\nFROM nginx:1.25\nFROM ${BASE}\n"
            ),
            ["node:18", "nginx:1.25"],
            "ni l'étape « build », ni la variable"
        );
        assert_eq!(
            images_compose("services:\n  db:\n    image: \"postgres:15\"\n  web:\n    build: .\n"),
            ["postgres:15"]
        );
    }

    #[test]
    fn un_moteur_refuse_ou_absent_est_explique() {
        assert!(
            expliquer_echec("docker", "permission denied while trying to connect")
                .contains("groupe")
        );
        assert!(
            expliquer_echec("docker", "Cannot connect to the Docker daemon").contains("démarré")
        );
    }
}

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
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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

/// Le moteur à interroger : `docker`, sinon `podman` (même ligne de
/// commande). `path` : la variable `PATH`.
pub fn moteur(path: &OsStr) -> Option<Moteur> {
    ["docker", "podman"].iter().find_map(|nom| {
        commande::trouver(nom, path).map(|programme| Moteur {
            nom: nom.to_string(),
            programme,
        })
    })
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
    pub gardee: Option<String>,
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
    pub gardee: Option<String>,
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
    /// Nombre de conteneurs qui le montent (même arrêtés).
    pub liens: u32,
    /// Créé sans nom par un conteneur (`com.docker.volume.anonymous`).
    pub anonyme: bool,
    /// Le projet docker compose qui l'a créé, s'il est noté.
    pub projet_compose: Option<String>,
    pub gardee: Option<String>,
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
    let naive =
        chrono::NaiveDate::from_ymd_opt(i32::try_from(a).ok()?, m, d)?.and_hms_opt(hh, mm, ss)?;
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
    Some(naive.and_utc().timestamp() - signe * (heures * 3600 + minutes * 60))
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
        .map_err(|e| format!("réponse du moteur illisible ({e})"))?;
    let liste = |nom: &str| -> Vec<Value> {
        racine
            .get(nom)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    if racine.get("Images").is_none() && racine.get("images").is_none() {
        return Err("réponse du moteur inattendue (pas de liste d'images)".into());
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
    })
}

/// Interroge le moteur. Bloquant (jusqu'à [`DELAI`]) : à appeler hors de
/// l'interface.
pub fn lire(moteur: &Moteur) -> Result<Inventaire, String> {
    // « Text file busy » (ETXTBSY) : le programme vient d'être écrit et un
    // autre processus en garde un instant le descripteur (cas des tests, qui
    // écrivent un faux moteur) ; quelques nouvelles tentatives suffisent.
    const ETXTBSY: i32 = 26;
    let mut essais = 0;
    let mut enfant = loop {
        match Command::new(&moteur.programme)
            .args(["system", "df", "-v", "--format", "{{json .}}"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(enfant) => break enfant,
            Err(e) if e.raw_os_error() == Some(ETXTBSY) && essais < 10 => {
                essais += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                return Err(format!(
                    "« {} » n'a pas pu être lancé : {}",
                    moteur.nom,
                    crate::erreur::io(&e)
                ));
            }
        }
    };
    // Les sorties sont lues dans des fils : un moteur bavard ne bloque pas
    // en remplissant le tuyau pendant qu'on attend sa fin.
    let lire_tout = |flux: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut texte = String::new();
            if let Some(mut f) = flux {
                let _ = f.read_to_string(&mut texte);
            }
            texte
        })
    };
    let sortie = lire_tout(
        enfant
            .stdout
            .take()
            .map(|f| Box::new(f) as Box<dyn Read + Send>),
    );
    let erreurs = lire_tout(
        enfant
            .stderr
            .take()
            .map(|f| Box::new(f) as Box<dyn Read + Send>),
    );
    let debut = Instant::now();
    let statut = loop {
        if let Some(statut) = enfant.try_wait().map_err(|e| e.to_string())? {
            break statut;
        }
        if debut.elapsed() > DELAI {
            let _ = enfant.kill();
            let _ = enfant.wait();
            return Err(format!(
                "« {} » ne répond pas (plus de {} s).",
                moteur.nom,
                DELAI.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let sortie = sortie.join().unwrap_or_default();
    let erreurs = erreurs.join().unwrap_or_default();
    if !statut.success() {
        return Err(expliquer_echec(&moteur.nom, &erreurs));
    }
    analyser(&sortie)
}

/// Une erreur du moteur, dite simplement.
pub fn expliquer_echec(nom: &str, erreurs: &str) -> String {
    let bas = erreurs.to_lowercase();
    if bas.contains("permission denied") {
        format!(
            "Accès refusé au démon {nom} : votre compte n'est pas dans le groupe « {nom} » \
             (sudo usermod -aG {nom} $USER, puis se reconnecter). L'outil ne passe jamais root."
        )
    } else if bas.contains("cannot connect") || bas.contains("is the docker daemon running") {
        format!("Le démon {nom} ne répond pas : est-il démarré ?")
    } else {
        let ligne = erreurs
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("erreur inconnue");
        format!("{nom} a échoué : {}", ligne.trim())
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
            Some("utilisée par un conteneur".to_string())
        } else if let Some(r) = citee {
            Some(format!(
                "citée par le projet {} ({})",
                projets.get(r.projet).map(String::as_str).unwrap_or("?"),
                r.source
            ))
        } else if image.depot != "<none>" {
            let rang = rangs.entry(image.depot.clone()).or_insert(0);
            *rang += 1;
            (*rang <= garder).then(|| {
                if garder == 1 {
                    "★ la plus récente du dépôt".to_string()
                } else {
                    format!("★ parmi les {garder} plus récentes du dépôt")
                }
            })
        } else {
            None
        };
        inventaire.images[i].gardee = raison;
    }
    for c in &mut inventaire.conteneurs {
        c.gardee = c.en_marche().then(|| format!("en marche ({})", c.statut));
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
        v.gardee = (liens > 0).then(|| {
            format!(
                "monté par {liens} conteneur{}",
                crate::format::pluriel(liens)
            )
        });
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
    use super::*;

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

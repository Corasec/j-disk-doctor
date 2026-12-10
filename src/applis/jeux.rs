//! Jeux (E10-2) : Steam (manifestes de toutes les bibliothèques), Lutris
//! (sa base), Heroic (Epic et GOG), Bottles, préfixes Wine, itch,
//! Minecraft. Chaque lanceur est cherché aussi dans sa version flatpak et
//! snap. Lecture seule.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::vdf::{self, Vdf};
use super::{Appli, Origine, Sources, Trace, lire_texte, taille};
use crate::risque::Risque;

/// Les jeux de tous les lanceurs trouvés.
pub fn lire(sources: &Sources, avertissements: &mut Vec<String>) -> Vec<Appli> {
    let mut jeux = steam(sources);
    jeux.extend(lutris(sources, avertissements));
    jeux.extend(heroic(sources));
    jeux.extend(bottles(sources));
    jeux.extend(wine(sources));
    jeux.extend(itch(sources));
    jeux.extend(minecraft(sources));
    jeux
}

/// Les dossiers de Steam possibles : natif, lien `~/.steam/steam`,
/// flatpak, snap. Les doublons (liens) sont fusionnés.
fn racines_steam(sources: &Sources) -> Vec<PathBuf> {
    let home = &sources.env.home;
    let mut racines: Vec<PathBuf> = Vec::new();
    for candidat in [
        sources.env.donnees.join("Steam"),
        home.join(".steam/steam"),
        home.join(".steam/debian-installation"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ] {
        if let Ok(reel) = fs::canonicalize(&candidat)
            && reel.join("steamapps").is_dir()
            && !racines.contains(&reel)
        {
            racines.push(reel);
        }
    }
    racines
}

/// Les « outils » de Steam : nécessaires aux jeux, pas des jeux.
fn outil_steam(nom: &str) -> bool {
    [
        "Proton",
        "Steam Linux Runtime",
        "Steamworks Common Redistributables",
    ]
    .iter()
    .any(|o| nom.starts_with(o))
}

fn lire_vdf(chemin: &Path) -> Option<Vdf> {
    vdf::analyser(&lire_texte(chemin, 32 * 1024 * 1024)?)
}

fn steam(sources: &Sources) -> Vec<Appli> {
    let mut jeux = Vec::new();
    let mut bibliotheques_vues: Vec<PathBuf> = Vec::new();
    // Les numéros des jeux installés, toutes bibliothèques confondues, y
    // compris ceux que `libraryfolders.vdf` attribue à une bibliothèque
    // absente (disque débranché) : leurs restes ne sont pas des restes.
    let mut installes: HashSet<String> = HashSet::new();
    for racine in racines_steam(sources) {
        // Dernière partie de chaque jeu, tous comptes confondus.
        let mut parties: HashMap<String, i64> = HashMap::new();
        if let Ok(comptes) = fs::read_dir(racine.join("userdata")) {
            for compte in comptes.flatten() {
                let Some(config) = lire_vdf(&compte.path().join("config/localconfig.vdf")) else {
                    continue;
                };
                let Some(apps) =
                    config.chemin(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])
                else {
                    continue;
                };
                for (id, app) in apps.paires() {
                    if let Some(t) = app
                        .cle("LastPlayed")
                        .and_then(Vdf::texte)
                        .and_then(|t| t.parse::<i64>().ok())
                        && t > 0
                    {
                        let e = parties.entry(id.clone()).or_insert(0);
                        *e = (*e).max(t);
                    }
                }
            }
        }
        // Les bibliothèques : la racine, et celles listées (autres disques).
        let mut bibliotheques = vec![racine.clone()];
        if let Some(liste) = lire_vdf(&racine.join("steamapps/libraryfolders.vdf"))
            && let Some(dossiers) = liste.cle("libraryfolders")
        {
            for (_, b) in dossiers.paires() {
                if let Some(apps) = b.cle("apps") {
                    installes.extend(apps.paires().iter().map(|(id, _)| id.clone()));
                }
                if let Some(p) = b.cle("path").and_then(Vdf::texte) {
                    let p = fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p));
                    if !bibliotheques.contains(&p) {
                        bibliotheques.push(p);
                    }
                }
            }
        }
        for bibliotheque in bibliotheques {
            if bibliotheques_vues.contains(&bibliotheque) {
                continue;
            }
            bibliotheques_vues.push(bibliotheque.clone());
            let steamapps = bibliotheque.join("steamapps");
            let Ok(entrees) = fs::read_dir(&steamapps) else {
                continue;
            };
            let mut manifestes: Vec<PathBuf> = entrees
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy())
                        .is_some_and(|n| n.starts_with("appmanifest_") && n.ends_with(".acf"))
                })
                .collect();
            manifestes.sort();
            for manifeste in manifestes {
                let Some(v) = lire_vdf(&manifeste) else {
                    continue;
                };
                let Some(etat) = v.cle("AppState") else {
                    continue;
                };
                let champ = |c: &str| etat.cle(c).and_then(Vdf::texte).map(str::to_string);
                let (Some(id), Some(nom)) = (champ("appid"), champ("name")) else {
                    continue;
                };
                let mut jeu = Appli::nouvelle(
                    &nom,
                    &id,
                    Origine::Steam,
                    format!(
                        "manifeste Steam {} (bibliothèque {})",
                        manifeste.file_name().unwrap_or_default().to_string_lossy(),
                        bibliotheque.display()
                    ),
                );
                jeu.taille = champ("SizeOnDisk")
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(0);
                if let Some(dossier) = champ("installdir") {
                    // Jamais un nom qui sortirait de `common`.
                    if !dossier.contains('/') && dossier != ".." && !dossier.is_empty() {
                        jeu.chemin = Some(steamapps.join("common").join(dossier));
                    }
                }
                installes.insert(id.clone());
                jeu.derniere_partie = parties.get(&id).copied();
                if outil_steam(&nom) {
                    jeu.note = Some("outil de Steam, utilisé pour lancer des jeux".into());
                }
                jeux.push(jeu);
            }
        }
    }
    jeux.extend(restes_steam(&bibliotheques_vues, &installes));
    jeux
}

/// Les restes des jeux Steam désinstallés (D-35) : dans chaque
/// bibliothèque, un `compatdata/<id>` (préfixe Proton) ou un
/// `shadercache/<id>` dont le jeu n'a plus de manifeste. Les numéros
/// d'au moins 2³¹ sont ceux des raccourcis « jeu hors Steam » (sans
/// manifeste, mais bien présents) : jamais pris. Les liens non plus.
fn restes_steam(bibliotheques: &[PathBuf], installes: &HashSet<String>) -> Vec<Appli> {
    let mut restes = Vec::new();
    for bibliotheque in bibliotheques {
        let steamapps = bibliotheque.join("steamapps");
        // Numéro → (préfixe Proton, cache de shaders).
        let mut trouves: Vec<(String, Option<PathBuf>, Option<PathBuf>)> = Vec::new();
        for (rang, sous) in ["compatdata", "shadercache"].into_iter().enumerate() {
            let Ok(entrees) = fs::read_dir(steamapps.join(sous)) else {
                continue;
            };
            for entree in entrees.flatten() {
                let id = entree.file_name().to_string_lossy().into_owned();
                let numero = id.parse::<u64>().ok().filter(|n| *n > 0 && *n < 1 << 31);
                let dossier = entree
                    .file_type()
                    .is_ok_and(|t| t.is_dir() && !t.is_symlink());
                if numero.is_none() || !dossier || installes.contains(&id) || id.starts_with('0') {
                    continue;
                }
                let i = match trouves.iter().position(|(n, _, _)| *n == id) {
                    Some(i) => i,
                    None => {
                        trouves.push((id.clone(), None, None));
                        trouves.len() - 1
                    }
                };
                if rang == 0 {
                    trouves[i].1 = Some(entree.path());
                } else {
                    trouves[i].2 = Some(entree.path());
                }
            }
        }
        trouves.sort();
        for (id, prefixe, shaders) in trouves {
            let mut reste = Appli::nouvelle(
                &format!("Restes du jeu Steam {id}"),
                &id,
                Origine::RestesSteam,
                format!(
                    "dossier {} de la bibliothèque {} sans manifeste appmanifest_{id}.acf : \
                     le jeu n'est plus installé",
                    if prefixe.is_some() {
                        "compatdata"
                    } else {
                        "shadercache"
                    },
                    bibliotheque.display()
                ),
            );
            reste.chemin = prefixe.clone().or_else(|| shaders.clone());
            reste.taille = reste.chemin.as_deref().map(taille).unwrap_or(0);
            if prefixe.is_some() {
                reste.note = Some(
                    "préfixe Proton : peut contenir des sauvegardes (jeux sans sauvegarde \
                     dans le cloud)"
                        .into(),
                );
                if let Some(s) = shaders {
                    reste.traces.push(Trace {
                        taille: taille(&s),
                        chemin: s,
                        risque: Risque::Regenerable,
                        nature: "cache de shaders",
                    });
                }
            }
            restes.push(reste);
        }
    }
    restes
}

fn lutris(sources: &Sources, avertissements: &mut Vec<String>) -> Vec<Appli> {
    let mut jeux = Vec::new();
    for base in [
        sources.env.donnees.join("lutris/pga.db"),
        sources
            .env
            .home
            .join(".var/app/net.lutris.Lutris/data/lutris/pga.db"),
    ] {
        if !base.is_file() {
            continue;
        }
        // Lecture seule ; Lutris peut tourner en même temps.
        let ouverture = rusqlite::Connection::open_with_flags(
            &base,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        );
        let lus = ouverture.and_then(|c| {
            let mut requete = c.prepare(
                "SELECT name, slug, runner, directory, lastplayed FROM games WHERE installed = 1",
            )?;
            let lignes = requete.query_map([], |l| {
                Ok((
                    l.get::<_, Option<String>>(0)?,
                    l.get::<_, Option<String>>(1)?,
                    l.get::<_, Option<String>>(2)?,
                    l.get::<_, Option<String>>(3)?,
                    l.get::<_, Option<i64>>(4)?,
                ))
            })?;
            lignes.collect::<Result<Vec<_>, _>>()
        });
        match lus {
            Ok(lignes) => {
                for (nom, slug, runner, dossier, derniere) in lignes {
                    let nom = nom.unwrap_or_default();
                    let mut jeu = Appli::nouvelle(
                        &nom,
                        slug.as_deref().unwrap_or(&nom),
                        Origine::Lutris,
                        format!(
                            "base de Lutris ({}), moteur {}",
                            base.display(),
                            runner.as_deref().unwrap_or("?")
                        ),
                    );
                    if let Some(d) = dossier.filter(|d| !d.is_empty()) {
                        let d = PathBuf::from(d);
                        jeu.taille = taille(&d);
                        jeu.chemin = Some(d);
                    }
                    jeu.derniere_partie = derniere.filter(|t| *t > 0);
                    jeux.push(jeu);
                }
            }
            Err(e) => avertissements.push(format!(
                "Base de Lutris illisible ({}) : {}",
                base.display(),
                crate::erreur::sqlite(&e)
            )),
        }
    }
    jeux
}

fn heroic(sources: &Sources) -> Vec<Appli> {
    let mut jeux = Vec::new();
    for config in [
        sources.env.config.join("heroic"),
        sources
            .env
            .home
            .join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ] {
        let json = |chemin: PathBuf| {
            lire_texte(&chemin, 16 * 1024 * 1024)
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        };
        // Epic (legendary) : { appname: { title, install_path, install_size } }
        if let Some(serde_json::Value::Object(installes)) =
            json(config.join("legendaryConfig/legendary/installed.json"))
        {
            for (id, j) in installes {
                let nom = j["title"].as_str().unwrap_or(&id).to_string();
                let mut jeu = Appli::nouvelle(
                    &nom,
                    &id,
                    Origine::Heroic,
                    "jeu Epic installé par Heroic (legendary)".to_string(),
                );
                jeu.chemin = j["install_path"].as_str().map(PathBuf::from);
                jeu.taille = j["install_size"].as_u64().unwrap_or(0);
                jeux.push(jeu);
            }
        }
        // GOG : { installed: [ { appName, install_path, install_size } ] }
        if let Some(j) = json(config.join("gog_store/installed.json"))
            && let Some(liste) = j["installed"].as_array()
        {
            for g in liste {
                let Some(chemin) = g["install_path"].as_str().map(PathBuf::from) else {
                    continue;
                };
                let nom = chemin
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let mut jeu = Appli::nouvelle(
                    &nom,
                    g["appName"].as_str().unwrap_or(&nom),
                    Origine::Heroic,
                    "jeu GOG installé par Heroic".to_string(),
                );
                jeu.taille = taille(&chemin);
                jeu.chemin = Some(chemin);
                jeux.push(jeu);
            }
        }
    }
    jeux
}

/// Les sous-dossiers d'un dossier qui vérifient `condition`.
fn sous_dossiers(dossier: &Path, condition: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut liste: Vec<PathBuf> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && !p.is_symlink() && condition(p))
        .collect();
    liste.sort();
    liste
}

fn nom_de(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Une entrée « dossier entier » (bouteille, préfixe, instance…).
fn dossier_jeu(chemin: PathBuf, nom: String, origine: Origine, raison: String) -> Appli {
    let mut jeu = Appli::nouvelle(&nom, &nom_de(&chemin), origine, raison);
    jeu.taille = taille(&chemin);
    jeu.chemin = Some(chemin);
    jeu
}

fn bottles(sources: &Sources) -> Vec<Appli> {
    let mut jeux = Vec::new();
    for dossier in [
        sources.env.donnees.join("bottles/bottles"),
        sources
            .env
            .home
            .join(".var/app/com.usebottles.bottles/data/bottles/bottles"),
    ] {
        for b in sous_dossiers(&dossier, |p| p.join("bottle.yml").is_file()) {
            let nom = lire_texte(&b.join("bottle.yml"), 1024 * 1024)
                .and_then(|t| {
                    t.lines()
                        .find_map(|l| l.strip_prefix("Name:"))
                        .map(|n| n.trim().trim_matches(['"', '\'']).to_string())
                })
                .unwrap_or_else(|| nom_de(&b));
            jeux.push(dossier_jeu(
                b,
                nom,
                Origine::Bottles,
                "bouteille de Bottles (bottle.yml)".to_string(),
            ));
        }
    }
    jeux
}

fn wine(sources: &Sources) -> Vec<Appli> {
    let est_prefixe = |p: &Path| p.join("system.reg").is_file() && p.join("drive_c").is_dir();
    let mut prefixes = Vec::new();
    let defaut = sources.env.home.join(".wine");
    if est_prefixe(&defaut) {
        prefixes.push(defaut);
    }
    prefixes.extend(sous_dossiers(
        &sources.env.donnees.join("wineprefixes"),
        est_prefixe,
    ));
    prefixes
        .into_iter()
        .map(|p| {
            let nom = format!("Préfixe Wine {}", nom_de(&p));
            dossier_jeu(
                p,
                nom,
                Origine::Wine,
                "préfixe Wine (system.reg et drive_c) : logiciels Windows et leurs données"
                    .to_string(),
            )
        })
        .collect()
}

fn itch(sources: &Sources) -> Vec<Appli> {
    let mut jeux = Vec::new();
    for dossier in [
        sources.env.config.join("itch/apps"),
        sources
            .env
            .home
            .join(".var/app/io.itch.itch/config/itch/apps"),
    ] {
        for j in sous_dossiers(&dossier, |_| true) {
            let nom = nom_de(&j);
            jeux.push(dossier_jeu(
                j,
                nom,
                Origine::Itch,
                "jeu installé par l'application itch".to_string(),
            ));
        }
    }
    jeux
}

fn minecraft(sources: &Sources) -> Vec<Appli> {
    let mut jeux = Vec::new();
    let officiel = sources.env.home.join(".minecraft");
    if officiel.is_dir() && !officiel.is_symlink() {
        let mut jeu = dossier_jeu(
            officiel.clone(),
            "Minecraft".to_string(),
            Origine::Minecraft,
            "dossier du lanceur officiel de Minecraft".to_string(),
        );
        if officiel.join("saves").is_dir() {
            jeu.note = Some("contient vos mondes (saves)".into());
        }
        jeux.push(jeu);
    }
    for (dossier, lanceur) in [
        (
            sources.env.donnees.join("PrismLauncher/instances"),
            "Prism Launcher",
        ),
        (sources.env.donnees.join("multimc/instances"), "MultiMC"),
        (
            sources
                .env
                .home
                .join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"),
            "Prism Launcher",
        ),
    ] {
        for i in sous_dossiers(&dossier, |p| p.join("instance.cfg").is_file()) {
            let nom = lire_texte(&i.join("instance.cfg"), 1024 * 1024)
                .and_then(|t| {
                    t.lines()
                        .find_map(|l| l.strip_prefix("name="))
                        .map(str::to_string)
                })
                .unwrap_or_else(|| nom_de(&i));
            let mut jeu = dossier_jeu(
                i.clone(),
                format!("Minecraft · {nom}"),
                Origine::Minecraft,
                format!("instance de {lanceur} (instance.cfg)"),
            );
            if i.join(".minecraft/saves").is_dir() || i.join("minecraft/saves").is_dir() {
                jeu.note = Some("contient vos mondes (saves)".into());
            }
            jeux.push(jeu);
        }
    }
    jeux
}

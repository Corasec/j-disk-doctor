//! Logiciels installés à la main (E10-3) : dossiers de `/opt` et
//! `~/Applications`, AppImage, programmes visés par un lanceur du menu
//! qu'aucun paquet ne possède. Toujours une déduction : la raison est
//! donnée (SCOPE module 9).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::lanceurs::Lanceur;
use super::paquets::Bases;
use super::{Appli, Origine, Sources, Trace, taille};
use crate::risque::Risque;

/// Un fichier AppImage : son nom, ou sa signature (ELF, puis « AI » et le
/// type 1 ou 2 à l'octet 8).
pub fn est_appimage(chemin: &Path) -> bool {
    if chemin
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("appimage"))
    {
        return chemin.is_file();
    }
    let mut entete = [0u8; 11];
    fs::File::open(chemin)
        .and_then(|mut f| f.read_exact(&mut entete))
        .is_ok()
        && entete[..4] == *b"\x7fELF"
        && entete[8..10] == *b"AI"
        && matches!(entete[10], 1 | 2)
}

/// Un fichier exécutable (`+x`) dans les 4 premiers niveaux du dossier.
fn contient_un_programme(dossier: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let mut pile = vec![(dossier.to_path_buf(), 0)];
    while let Some((d, niveau)) = pile.pop() {
        let Ok(entrees) = fs::read_dir(&d) else {
            continue;
        };
        for e in entrees.flatten() {
            let Ok(m) = e.path().symlink_metadata() else {
                continue;
            };
            if m.is_file() && m.permissions().mode() & 0o111 != 0 {
                return true;
            }
            if m.is_dir() && niveau < 4 {
                pile.push((e.path(), niveau + 1));
            }
        }
    }
    false
}

/// Un candidat : le dossier (ou fichier) et pourquoi il est retenu.
struct Candidat {
    chemin: PathBuf,
    raisons: Vec<String>,
    lanceurs: Vec<(String, PathBuf)>,
}

/// Les dossiers où l'on installe à la main, chacun avec son nom affiché.
fn dossiers_d_installation(sources: &Sources) -> Vec<(PathBuf, String)> {
    let home = &sources.env.home;
    vec![
        (sources.sys("/opt"), "/opt".to_string()),
        (home.join("Applications"), "~/Applications".to_string()),
        (home.join(".local/opt"), "~/.local/opt".to_string()),
        (home.join("opt"), "~/opt".to_string()),
    ]
}

/// Là où traînent souvent des AppImage.
fn dossiers_appimage(sources: &Sources) -> Vec<PathBuf> {
    let home = &sources.env.home;
    vec![
        home.join("Applications"),
        home.join(".local/bin"),
        home.join("bin"),
        home.join("Téléchargements"),
        home.join("Downloads"),
        home.clone(),
    ]
}

/// La racine d'installation d'un programme : le premier niveau sous un
/// dossier d'installation ; sinon son dossier (en remontant d'un `bin`),
/// ou le fichier seul s'il est rangé dans un dossier de programmes.
fn racine_de(sources: &Sources, programme: &Path) -> Option<PathBuf> {
    for (dossier, _) in dossiers_d_installation(sources) {
        if let Ok(reste) = programme.strip_prefix(&dossier)
            && let Some(premier) = reste.components().next()
        {
            return Some(dossier.join(premier));
        }
    }
    let home = &sources.env.home;
    if !programme.starts_with(home) {
        return None;
    }
    let parent = programme.parent()?;
    let rangement = [home.clone(), home.join(".local/bin"), home.join("bin")];
    if rangement.iter().any(|r| r == parent) {
        return Some(programme.to_path_buf());
    }
    let racine = if parent.file_name().is_some_and(|n| n == "bin") {
        parent.parent()?
    } else {
        parent
    };
    // Jamais le dossier personnel ni un dossier caché de premier niveau
    // (~/.local, ~/.config : ils appartiennent à beaucoup d'outils).
    let profondeur = racine.strip_prefix(home).ok()?.components().count();
    let cache = racine
        .strip_prefix(home)
        .ok()?
        .components()
        .next()
        .is_some_and(|c| c.as_os_str().to_string_lossy().starts_with('.'));
    (profondeur >= 1 && !cache).then(|| racine.to_path_buf())
}

/// Le programme visé par un lanceur, en chemin absolu existant : tel quel,
/// ou cherché dans `~/.local/bin` et `~/bin` (souvent un lien vers `/opt`).
fn programme_reel(sources: &Sources, lanceur: &Lanceur) -> Option<PathBuf> {
    let programme = lanceur.programme.as_deref()?;
    let chemin = if programme.starts_with('/') {
        sources.sys(programme)
    } else {
        let home = &sources.env.home;
        [home.join(".local/bin"), home.join("bin")]
            .into_iter()
            .map(|d| d.join(programme))
            .find(|p| p.exists())?
    };
    let reel = fs::canonicalize(&chemin).ok()?;
    reel.is_file().then_some(reel)
}

/// Les installations manuelles, sans mesurer leur dossier
/// (`taille_a_venir`, voir [`super::mesurer_manuelle`]).
pub fn lire_sans_mesure(sources: &Sources, lanceurs: &[Lanceur], bases: &Bases) -> Vec<Appli> {
    let mut candidats: Vec<Candidat> = Vec::new();
    let mut ajouter = |chemin: PathBuf, raison: String, lanceur: Option<(String, PathBuf)>| {
        if let Some(c) = candidats.iter_mut().find(|c| c.chemin == chemin) {
            if !c.raisons.contains(&raison) {
                c.raisons.push(raison);
            }
            c.lanceurs.extend(lanceur);
        } else {
            candidats.push(Candidat {
                chemin,
                raisons: vec![raison],
                lanceurs: lanceur.into_iter().collect(),
            });
        }
    };
    for (dossier, nom) in dossiers_d_installation(sources) {
        let Ok(entrees) = fs::read_dir(&dossier) else {
            continue;
        };
        for entree in entrees.flatten() {
            let p = entree.path();
            if p.is_symlink() {
                continue;
            }
            // Un dossier n'est une appli que s'il contient un programme.
            if (p.is_dir() && contient_un_programme(&p)) || est_appimage(&p) {
                ajouter(p, format!("rangé dans {nom}"), None);
            }
        }
    }
    for dossier in dossiers_appimage(sources) {
        let Ok(entrees) = fs::read_dir(&dossier) else {
            continue;
        };
        for entree in entrees.flatten() {
            let p = entree.path();
            if !p.is_symlink() && p.is_file() && est_appimage(&p) {
                ajouter(p, "fichier AppImage".to_string(), None);
            }
        }
    }
    // Les lanceurs qu'aucun paquet ne fournit, hors snap et flatpak.
    let exportes = [
        sources.sys("/var/lib/snapd"),
        sources.sys("/var/lib/flatpak"),
        sources.env.donnees.join("flatpak"),
    ];
    for l in lanceurs {
        if exportes.iter().any(|e| l.fichier.starts_with(e))
            || bases.proprietaire(&sources.reel(&l.fichier)).is_some()
        {
            continue;
        }
        let Some(programme) = programme_reel(sources, l) else {
            continue;
        };
        let geres = [
            "/usr",
            "/snap",
            "/var/lib/flatpak",
            "/nix",
            "/bin",
            "/sbin",
            "/lib",
        ];
        let reel = sources.reel(&programme);
        if geres.iter().any(|g| reel.starts_with(g)) && !reel.starts_with("/usr/local") {
            continue;
        }
        if let Some(racine) = racine_de(sources, &programme) {
            ajouter(
                racine,
                format!("le lanceur « {} » pointe dessus", l.nom),
                Some((l.nom.clone(), l.fichier.clone())),
            );
        }
    }
    // Un candidat contenu dans un autre lui est rattaché.
    candidats.sort_by_key(|c| c.chemin.components().count());
    let mut retenus: Vec<Candidat> = Vec::new();
    for c in candidats {
        if let Some(parent) = retenus.iter_mut().find(|r| c.chemin.starts_with(&r.chemin)) {
            for r in c.raisons {
                if !parent.raisons.contains(&r) {
                    parent.raisons.push(r);
                }
            }
            parent.lanceurs.extend(c.lanceurs);
        } else {
            retenus.push(c);
        }
    }
    retenus
        .into_iter()
        .filter_map(|c| {
            let reel = sources.reel(&c.chemin);
            // Ce qu'un paquet possède s'enlève par le paquet (S-13).
            if bases.proprietaire(&reel).is_some() {
                return None;
            }
            let fichier = c
                .chemin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let lanceur = c.lanceurs.first().map(|(n, _)| n.clone());
            let mut raisons = c.raisons;
            raisons.push("n'appartient à aucun paquet".to_string());
            let mut appli = Appli::nouvelle(
                lanceur.as_deref().unwrap_or(&fichier),
                &fichier,
                Origine::Manuelle,
                raisons.join(" ; "),
            );
            appli.lanceur = lanceur;
            appli.taille_a_venir = true;
            if est_appimage(&c.chemin) {
                appli.note = Some("AppImage : un seul fichier, rien d'installé ailleurs".into());
            }
            appli.chemin = Some(c.chemin);
            // Les lanceurs de l'utilisateur partent avec l'appli.
            for (_, fichier) in c.lanceurs {
                if fichier.starts_with(&sources.env.donnees)
                    && !appli.traces.iter().any(|t| t.chemin == fichier)
                {
                    appli.traces.push(Trace {
                        taille: taille(&fichier),
                        chemin: fichier,
                        risque: Risque::AVerifier,
                        nature: super::NATURE_LANCEUR,
                    });
                }
            }
            Some(appli)
        })
        .collect()
}

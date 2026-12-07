//! Scanner du disque.
//!
//! - `montages` : quelles partitions scanner (D-20) ;
//! - `parcours` : le parcours parallèle d'une arborescence (D-19) ;
//! - `arbre` : le résultat en mémoire ;
//! - `progression` : les compteurs partagés pendant le scan ;
//! - `resume` : le résumé affiché à la fin de `jdd scan`.

pub mod arbre;
pub mod montages;
pub mod parcours;
pub mod progression;
mod resume;

use std::collections::HashSet;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};

use crate::format;
use crate::index::{self, emplacement};
use parcours::{Options, Rapport};
use progression::Progression;

/// Lance un scan sans interface et affiche un résumé.
///
/// - `chemin` donné : scanne ce dossier seulement, sans franchir de montage ;
/// - sinon : scanne toutes les partitions locales (D-20).
pub fn lancer(chemin: Option<PathBuf>, privilegie: bool) -> anyhow::Result<()> {
    verifier_droits(privilegie, rustix::process::geteuid().is_root())?;

    let tous_les_montages = montages::lire().unwrap_or_else(|erreur| {
        eprintln!("Attention : table des montages illisible ({erreur}).");
        Vec::new()
    });
    let points_de_montage: HashSet<PathBuf> =
        tous_les_montages.iter().map(|m| m.point.clone()).collect();

    // Le plan : les racines à parcourir, et la sélection des montages (scan complet).
    let scan_complet = chemin.is_none();
    let (racines, selection) = match chemin {
        Some(chemin) => {
            let racine = std::fs::canonicalize(&chemin)
                .with_context(|| format!("impossible d'accéder à {}", chemin.display()))?;
            (vec![racine], None)
        }
        None => {
            let selection = montages::selectionner(&tous_les_montages);
            let mut racines: Vec<PathBuf> = selection
                .a_scanner
                .iter()
                .map(|m| m.point.clone())
                .collect();
            if racines.is_empty() {
                // Table des montages indisponible (conteneur minimal…) : on scanne `/`.
                racines.push(PathBuf::from("/"));
            }
            (racines, Some(selection))
        }
    };

    let progression = Progression::default();
    let debut = Instant::now();
    let fini = AtomicBool::new(false);

    // `thread::scope` : les fils créés ici peuvent emprunter `progression` et
    // `fini`, car Rust garantit qu'ils sont terminés à la fin du bloc.
    let rapports = std::thread::scope(|portee| {
        portee.spawn(|| afficher_progression(&progression, &fini));
        let resultat = scanner_racines(&racines, &points_de_montage, &progression);
        fini.store(true, Ordering::Relaxed);
        resultat
    })?;

    let duree = debut.elapsed();
    resume::afficher(&rapports, selection.as_ref(), duree, privilegie);

    if !scan_complet {
        println!("\nScan d'un seul dossier : l'index du disque n'est pas modifié.");
    } else if rapports.iter().any(|r| r.interrompu) {
        println!("\nScan interrompu : l'index précédent est conservé.");
    } else {
        enregistrer_index(&rapports, selection.as_ref(), duree, privilegie)?;
    }
    Ok(())
}

/// Enregistre le scan complet dans l'index, chez le bon utilisateur (D-22).
fn enregistrer_index(
    rapports: &[Rapport],
    selection: Option<&montages::Selection>,
    duree: Duration,
    privilegie: bool,
) -> anyhow::Result<()> {
    let destination = if privilegie {
        emplacement::destination_privilegiee()?
    } else {
        emplacement::destination_utilisateur()?
    };
    emplacement::creer_dossier(&destination.dossier, destination.proprietaire)?;

    let fichier = destination.fichier_index();
    let debut = Instant::now();
    let scan = index::Scan {
        rapports,
        selection,
        duree,
        privilegie,
        seuil_gros_fichier: parcours::SEUIL_GROS_FICHIER,
    };
    let taille = index::enregistrer(&fichier, &scan, destination.proprietaire)
        .context("enregistrement de l'index impossible")?;

    println!(
        "\nIndex enregistré : {} ({}, écrit en {})",
        fichier.display(),
        format::taille(taille),
        format::duree(debut.elapsed())
    );
    Ok(())
}

/// Le mode privilégié exige root, et root exige le mode privilégié : l'intention
/// doit toujours être explicite (D-11).
fn verifier_droits(privilegie: bool, est_root: bool) -> anyhow::Result<()> {
    match (privilegie, est_root) {
        (true, false) => bail!(
            "--privileged demande les droits root. Relancez avec : sudo jdd scan --privileged"
        ),
        (false, true) => bail!(
            "jdd est lancé en root. Pour un scan complet en lecture seule, ajoutez \
             explicitement --privileged ; sinon, relancez sans sudo."
        ),
        _ => Ok(()),
    }
}

fn scanner_racines(
    racines: &[PathBuf],
    points_de_montage: &HashSet<PathBuf>,
    progression: &Progression,
) -> anyhow::Result<Vec<Rapport>> {
    let mut rapports = Vec::with_capacity(racines.len());
    for racine in racines {
        let options = Options {
            // On s'arrête à tous les points de montage, sauf la racine elle-même.
            points_de_montage: points_de_montage
                .iter()
                .filter(|p| p.as_path() != racine.as_path())
                .cloned()
                .collect(),
            ..Options::default()
        };
        let rapport = parcours::scanner(racine, &options, progression)
            .with_context(|| format!("scan de {} impossible", racine.display()))?;
        rapports.push(rapport);
    }
    Ok(rapports)
}

/// Affiche la progression sur une seule ligne, tant que le scan n'est pas fini.
/// Rien n'est affiché si la sortie n'est pas un terminal (redirection vers un fichier).
fn afficher_progression(progression: &Progression, fini: &AtomicBool) {
    let mut sortie = std::io::stderr();
    if !sortie.is_terminal() {
        return;
    }
    while !fini.load(Ordering::Relaxed) {
        let etat = progression.etat();
        let courant = progression
            .dossier_courant
            .lock()
            .map(|c| raccourcir(&c, 50))
            .unwrap_or_default();
        // `\r` revient en début de ligne, `\x1b[2K` efface la ligne.
        let _ = write!(
            sortie,
            "\r\x1b[2K  {} fichiers · {} · {courant}",
            format::nombre(etat.fichiers),
            format::taille(etat.taille_disque),
        );
        let _ = sortie.flush();
        std::thread::sleep(Duration::from_millis(150));
    }
    let _ = write!(sortie, "\r\x1b[2K");
}

/// Raccourcit un chemin par la gauche pour qu'il tienne en `max` caractères.
fn raccourcir(chemin: &Path, max: usize) -> String {
    let texte = chemin.to_string_lossy();
    let nb = texte.chars().count();
    if nb <= max {
        texte.into_owned()
    } else {
        let fin: String = texte.chars().skip(nb - (max - 1)).collect();
        format!("…{fin}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_mode_privilegie_sans_root_est_refuse() {
        assert!(verifier_droits(true, false).is_err());
    }

    #[test]
    fn root_sans_mode_privilegie_est_refuse() {
        assert!(verifier_droits(false, true).is_err());
    }

    #[test]
    fn utilisateur_normal_et_root_explicite_sont_acceptes() {
        assert!(verifier_droits(false, false).is_ok());
        assert!(verifier_droits(true, true).is_ok());
    }

    #[test]
    fn un_chemin_long_est_raccourci_par_la_gauche() {
        let court = raccourcir(Path::new("/home/a/b"), 50);
        let long = raccourcir(
            Path::new("/home/utilisateur/projets/tres/profond/dossier"),
            20,
        );

        assert_eq!(court, "/home/a/b");
        assert_eq!(long.chars().count(), 20);
        assert!(long.starts_with('…') && long.ends_with("dossier"));
    }
}

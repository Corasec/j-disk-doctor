//! Les caches présents sur le disque : les règles « régénérables », retrouvées
//! dans l'index du dernier scan (onglet Caches).
//!
//! Une règle peut désigner plusieurs dossiers : un motif avec `*`
//! (`$XDG_CONFIG_HOME/*/Cache`) en trouve un par application. On les cherche
//! dans l'index, sans toucher au disque.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use crate::index::Index;
use crate::index::lecture::{LigneDossier, Racine};
use crate::regles::motif::nom_correspond;
use crate::regles::{Regle, Regles};
use crate::risque::Risque;

/// Un dossier trouvé pour une règle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emplacement {
    pub chemin: PathBuf,
    pub dossier: LigneDossier,
}

/// Un cache : une règle et les dossiers qu'elle désigne sur ce disque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    pub regle: Regle,
    pub emplacements: Vec<Emplacement>,
}

impl Cache {
    pub fn taille(&self) -> u64 {
        self.emplacements
            .iter()
            .map(|e| e.dossier.totaux.taille_disque)
            .sum()
    }
}

/// Les caches présents dans l'index, groupés par famille (la plus lourde
/// d'abord), puis du plus gros au plus petit.
pub fn detecter(index: &Index, regles: &Regles) -> anyhow::Result<Vec<Cache>> {
    let racines = index.racines()?;
    let mut caches = Vec::new();
    for regle in regles.iter().filter(|r| r.risque == Risque::Regenerable) {
        let mut emplacements = Vec::new();
        for motif in regle.motifs() {
            for (chemin, dossier) in developper(index, &racines, motif.composants())? {
                // Seulement si c'est bien cette règle qui s'applique ici (une
                // règle protégée ou plus précise passe avant).
                let a_nous = regles
                    .pour(&chemin)
                    .is_some_and(|c| c.exacte && c.regle.id == regle.id);
                let deja = emplacements
                    .iter()
                    .any(|e: &Emplacement| e.chemin == chemin);
                if a_nous && !deja {
                    emplacements.push(Emplacement { chemin, dossier });
                }
            }
        }
        if !emplacements.is_empty() {
            emplacements.sort_by_key(|e| std::cmp::Reverse(e.dossier.totaux.taille_disque));
            caches.push(Cache {
                regle: regle.clone(),
                emplacements,
            });
        }
    }

    // Poids de chaque famille, pour les ranger de la plus lourde à la plus légère.
    let mut poids: HashMap<String, u64> = HashMap::new();
    for cache in &caches {
        *poids.entry(cache.regle.famille.clone()).or_default() += cache.taille();
    }
    // Famille la plus lourde d'abord (à poids égal, par nom), puis plus gros cache d'abord.
    caches.sort_by(|a, b| {
        let (fa, fb) = (&a.regle.famille, &b.regle.famille);
        poids[fb]
            .cmp(&poids[fa])
            .then(fa.cmp(fb))
            .then(b.taille().cmp(&a.taille()))
    });
    Ok(caches)
}

/// Le total récupérable, sans compter deux fois un dossier qui est dans un
/// autre (les miniatures sont dans `~/.cache`, lui-même listé).
pub fn total(caches: &[Cache]) -> u64 {
    let tous: Vec<&Emplacement> = caches.iter().flat_map(|c| &c.emplacements).collect();
    tous.iter()
        .filter(|e| {
            !tous
                .iter()
                .any(|autre| autre.chemin != e.chemin && e.chemin.starts_with(&autre.chemin))
        })
        .map(|e| e.dossier.totaux.taille_disque)
        .sum()
}

/// Le dossier de cet emplacement qui le contient dans la liste, s'il y en a un.
pub fn contenu_dans<'a>(caches: &'a [Cache], chemin: &Path) -> Option<&'a Path> {
    caches
        .iter()
        .flat_map(|c| &c.emplacements)
        .map(|e| e.chemin.as_path())
        .find(|autre| *autre != chemin && chemin.starts_with(autre))
}

/// Les dossiers de l'index qui correspondent à un motif.
///
/// On part de la partition dont le point de montage est le plus profond
/// préfixe du motif (`/home` plutôt que `/` pour `~/.cache`), puis on descend
/// composant par composant.
pub(crate) fn developper(
    index: &Index,
    racines: &[Racine],
    composants: &[OsString],
) -> anyhow::Result<Vec<(PathBuf, LigneDossier)>> {
    let depart = racines
        .iter()
        .filter_map(|r| {
            let noms: Vec<&std::ffi::OsStr> = r
                .chemin
                .components()
                .filter_map(|c| match c {
                    Component::Normal(n) => Some(n),
                    _ => None,
                })
                .collect();
            let correspond = noms.len() <= composants.len()
                && noms
                    .iter()
                    .zip(composants)
                    .all(|(nom, motif)| nom_correspond(motif, nom));
            correspond.then_some((r, noms.len()))
        })
        .max_by_key(|(_, profondeur)| *profondeur);
    let Some((racine, profondeur)) = depart else {
        return Ok(Vec::new());
    };

    let mut courants = vec![(racine.chemin.clone(), racine.dossier.clone())];
    for motif in &composants[profondeur..] {
        let mut suivants = Vec::new();
        for (chemin, dossier) in &courants {
            for sous in index.sous_dossiers(dossier.id)? {
                if nom_correspond(motif, &sous.nom) {
                    suivants.push((chemin.join(&sous.nom), sous));
                }
            }
        }
        courants = suivants;
        if courants.is_empty() {
            break;
        }
    }
    Ok(courants)
}

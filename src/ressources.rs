//! Ressources que le système accorde à `jdd` (AUDIT P-21).
//!
//! **Fichiers ouverts.** La plupart des distributions limitent un programme
//! à 1024 fichiers ouverts à la fois (limite « souple » par défaut de
//! systemd et des conteneurs), en lui permettant de monter bien plus haut
//! lui-même (limite « dure », 524 288 avec systemd). Le vidage de la
//! corbeille garde un dossier ouvert par niveau de profondeur (pour ne
//! jamais suivre un lien ni changer de disque en chemin) : à 1024, une
//! arborescence de plus d'un millier de niveaux ne se vidait pas. Au
//! lancement, `jdd` relève donc sa limite souple, comme le font Go et
//! beaucoup d'outils, jusqu'à [`PLAFOND_FICHIERS`] au plus : les programmes
//! qu'il lance (git, docker, gestionnaires de paquets) en héritent, et
//! certains ferment au démarrage tous les numéros jusqu'à la limite, ce qui
//! les ralentit quand elle vaut un million.

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

/// La limite souple visée : assez pour des dizaines de milliers de niveaux.
pub const PLAFOND_FICHIERS: u64 = 65_536;

/// Sur macOS, un programme ne peut pas dépasser `OPEN_MAX` (10 240), même
/// quand la limite dure est « illimitée ».
const PLAFOND_MACOS: u64 = 10_240;

/// La limite souple à demander, ou `None` s'il n'y a rien à faire.
/// `None` dans une limite veut dire « illimitée ».
pub fn limite_visee(courante: Option<u64>, maximum: Option<u64>) -> Option<u64> {
    let visee = maximum.map_or(PLAFOND_FICHIERS, |m| m.min(PLAFOND_FICHIERS));
    match courante {
        None => None,
        Some(c) if c >= visee => None,
        Some(_) => Some(visee),
    }
}

/// Relève la limite souple des fichiers ouverts (voir le module). Sans
/// effet si elle est déjà assez haute ; un refus du système n'empêche rien :
/// seul le vidage d'une arborescence très profonde le remarquera, avec un
/// message qui le dit.
pub fn relever_fichiers_ouverts() {
    let actuelle = getrlimit(Resource::Nofile);
    let Some(visee) = limite_visee(actuelle.current, actuelle.maximum) else {
        return;
    };
    for essai in [visee, visee.min(PLAFOND_MACOS)] {
        let nouvelle = Rlimit {
            current: Some(essai),
            maximum: actuelle.maximum,
        };
        if setrlimit(Resource::Nofile, nouvelle).is_ok() {
            return;
        }
    }
}

/// La limite souple actuelle des fichiers ouverts (`None` : illimitée).
pub fn fichiers_ouverts() -> Option<u64> {
    getrlimit(Resource::Nofile).current
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_limite_souple_monte_jusqu_au_plafond_sans_depasser_la_dure() {
        // Le cas courant : 1024, dure à 524 288 (systemd).
        assert_eq!(
            limite_visee(Some(1024), Some(524_288)),
            Some(PLAFOND_FICHIERS)
        );
        // Une limite dure basse (OpenRC : 4096) : jusqu'à elle.
        assert_eq!(limite_visee(Some(1024), Some(4096)), Some(4096));
        // Dure illimitée : le plafond.
        assert_eq!(limite_visee(Some(256), None), Some(PLAFOND_FICHIERS));
        // Déjà assez haute (machine réglée à la main) : rien.
        assert_eq!(limite_visee(Some(1_048_576), Some(1_048_576)), None);
        assert_eq!(limite_visee(None, None), None);
        // Déjà à la dure : rien.
        assert_eq!(limite_visee(Some(4096), Some(4096)), None);
    }
}

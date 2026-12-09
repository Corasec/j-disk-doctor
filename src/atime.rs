//! La date d'ouverture des fichiers (`atime`) et sa fiabilité (E1-10, D-49).
//!
//! Linux note en principe la dernière lecture de chaque fichier, mais le
//! montage de la partition en décide :
//!
//! - `relatime` (le défaut presque partout) : mise à jour au plus une fois
//!   par jour, donc juste **à un jour près** ;
//! - `strictatime` : à chaque lecture (exacte) ;
//! - `noatime` (fréquent sur SSD et btrfs) : **jamais** mise à jour, la date
//!   ne veut rien dire ;
//! - FAT, exFAT : la date seulement, sans l'heure.
//!
//! Partout, une sauvegarde, un antivirus ou un indexeur qui lit le fichier
//! compte comme une ouverture.
//!
//! Et jdd ne doit pas être une de ces fausses ouvertures : quand il lit un
//! fichier (doublons, images), il l'ouvre avec `O_NOATIME`, qui laisse la
//! date telle quelle. Le noyau ne l'accepte que pour son propriétaire (ou
//! root) ; sinon, la lecture se fait normalement.

use std::fs::File;
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use rustix::fs::OFlags;

use crate::scan::montages::Montage;

/// Ce que vaut la date d'ouverture sur une partition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fiabilite {
    /// `strictatime` : à chaque lecture.
    Exacte,
    /// `relatime`, ou FAT/exFAT (la date sans l'heure).
    AUnJourPres,
    /// `noatime` : jamais mise à jour.
    Jamais,
    /// Montage inconnu.
    Inconnue,
}

impl Fiabilite {
    /// D'après les options d'un montage (`rw,noatime,…`) et son système de
    /// fichiers. Le noyau écrit `relatime` ou `noatime` ; sans l'un ni
    /// l'autre, c'est `strictatime`.
    pub fn depuis(options: &str, type_fs: &str) -> Self {
        let a = |nom: &str| options.split(',').any(|o| o == nom);
        if a("noatime") {
            Fiabilite::Jamais
        } else if matches!(type_fs, "vfat" | "msdos" | "exfat") || a("relatime") {
            Fiabilite::AUnJourPres
        } else {
            Fiabilite::Exacte
        }
    }

    /// Le texte d'une fiche : `il y a 3 mois (à un jour près)`.
    pub fn texte(self, date: &str) -> String {
        match self {
            Fiabilite::Exacte => date.to_string(),
            Fiabilite::AUnJourPres => format!("{date} (à un jour près)"),
            Fiabilite::Jamais => "inconnu (partition en noatime)".to_string(),
            Fiabilite::Inconnue => format!("{date} (peu fiable)"),
        }
    }
}

/// La fiabilité de la date d'ouverture, partition par partition.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Montages {
    /// Point de montage et fiabilité ; le dernier monté d'abord en cas de
    /// points identiques (c'est lui qui est visible).
    points: Vec<(PathBuf, Fiabilite)>,
}

impl Montages {
    pub fn depuis(montages: &[Montage]) -> Self {
        Self {
            points: montages
                .iter()
                .rev()
                .map(|m| (m.point.clone(), Fiabilite::depuis(&m.options, &m.type_fs)))
                .collect(),
        }
    }

    /// D'après la table des montages du noyau ; vide si illisible.
    pub fn actuels() -> Self {
        Self::depuis(&crate::scan::montages::lire().unwrap_or_default())
    }

    /// La fiabilité pour ce chemin : celle du montage le plus profond qui
    /// le contient.
    pub fn pour(&self, chemin: &Path) -> Fiabilite {
        self.points
            .iter()
            .filter(|(point, _)| chemin.starts_with(point))
            .max_by_key(|(point, _)| point.components().count())
            .map_or(Fiabilite::Inconnue, |&(_, f)| f)
    }
}

/// Ouvre un fichier en lecture sans suivre de lien et, si le noyau le
/// permet, sans changer sa date d'ouverture.
pub fn ouvrir_sans_trace(chemin: &Path) -> io::Result<File> {
    let ouvrir = |drapeaux: OFlags| {
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(drapeaux.bits() as i32)
            .open(chemin)
    };
    match ouvrir(OFlags::NOFOLLOW | OFlags::NOATIME) {
        // `EPERM` : nous ne sommes pas propriétaires du fichier ; on le lit
        // quand même, la date d'ouverture changera.
        Err(e) if e.raw_os_error() == Some(rustix::io::Errno::PERM.raw_os_error()) => {
            ouvrir(OFlags::NOFOLLOW)
        }
        resultat => resultat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fiabilite_suit_les_options_du_montage() {
        assert_eq!(
            Fiabilite::depuis("rw,relatime", "ext4"),
            Fiabilite::AUnJourPres
        );
        assert_eq!(
            Fiabilite::depuis("rw,noatime,lazytime", "btrfs"),
            Fiabilite::Jamais
        );
        assert_eq!(Fiabilite::depuis("rw,nosuid", "xfs"), Fiabilite::Exacte);
        assert_eq!(
            Fiabilite::depuis("rw,relatime", "vfat"),
            Fiabilite::AUnJourPres
        );
        assert_eq!(Fiabilite::depuis("rw", "exfat"), Fiabilite::AUnJourPres);
        // `nodiratime` ne concerne que les dossiers.
        assert_eq!(
            Fiabilite::depuis("rw,nodiratime,relatime", "ext4"),
            Fiabilite::AUnJourPres
        );
    }

    #[test]
    fn le_montage_le_plus_profond_decide() {
        let m = Montages {
            points: vec![
                (PathBuf::from("/home"), Fiabilite::Jamais),
                (PathBuf::from("/"), Fiabilite::AUnJourPres),
            ],
        };
        assert_eq!(m.pour(Path::new("/home/ana/film.mkv")), Fiabilite::Jamais);
        assert_eq!(m.pour(Path::new("/var/log/syslog")), Fiabilite::AUnJourPres);
        assert_eq!(
            m.pour(Path::new("/homes/x")),
            Fiabilite::AUnJourPres,
            "par composants"
        );
        assert_eq!(
            Montages::default().pour(Path::new("/x")),
            Fiabilite::Inconnue
        );
    }

    #[test]
    fn le_texte_ne_montre_pas_une_date_fausse() {
        assert_eq!(
            Fiabilite::Jamais.texte("il y a 2 ans"),
            "inconnu (partition en noatime)"
        );
        assert_eq!(
            Fiabilite::AUnJourPres.texte("il y a 3 mois"),
            "il y a 3 mois (à un jour près)"
        );
    }

    #[test]
    fn lire_un_de_ses_fichiers_ne_change_pas_sa_date_d_ouverture() {
        use std::io::Read;
        use std::os::unix::fs::MetadataExt;
        // Préparer : un fichier à nous, avec une date d'ouverture ancienne
        let dossier = tempfile::TempDir::new().unwrap();
        let chemin = dossier.path().join("a.bin");
        std::fs::write(&chemin, b"contenu").unwrap();
        let ancienne = rustix::fs::Timestamps {
            last_access: rustix::fs::Timespec {
                tv_sec: 1_000_000_000,
                tv_nsec: 0,
            },
            last_modification: rustix::fs::Timespec {
                tv_sec: 1_000_000_000,
                tv_nsec: 0,
            },
        };
        rustix::fs::utimensat(
            rustix::fs::CWD,
            &chemin,
            &ancienne,
            rustix::fs::AtFlags::empty(),
        )
        .unwrap();

        // Agir : le lire en entier
        let mut contenu = Vec::new();
        ouvrir_sans_trace(&chemin)
            .unwrap()
            .read_to_end(&mut contenu)
            .unwrap();

        // Vérifier : la date n'a pas bougé (avec strictatime ou relatime,
        // une lecture ordinaire l'aurait mise à aujourd'hui)
        assert_eq!(contenu, b"contenu");
        assert_eq!(std::fs::metadata(&chemin).unwrap().atime(), 1_000_000_000);
    }

    #[test]
    fn un_lien_symbolique_n_est_pas_suivi() {
        let dossier = tempfile::TempDir::new().unwrap();
        std::fs::write(dossier.path().join("cible"), b"x").unwrap();
        std::os::unix::fs::symlink("cible", dossier.path().join("lien")).unwrap();

        assert!(ouvrir_sans_trace(&dossier.path().join("lien")).is_err());
    }
}

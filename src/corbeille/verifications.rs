//! Les vérifications faites juste avant de déplacer un élément.
//!
//! Entre le scan (ou l'ajout au panier) et l'exécution, le disque a pu changer.
//! On revérifie donc au dernier moment :
//!
//! - **S-4** : c'est bien le même élément (même système de fichiers, même
//!   inode, même nature), pas un autre mis à sa place ;
//! - **S-5** : aucun système de fichiers n'est monté dedans (on emporterait
//!   un autre disque, une clé USB, un partage réseau…) ;
//! - **S-9** : aucun programme n'y a de fichier ouvert, et les programmes que
//!   la règle demande de fermer (« fermer avant ») ne tournent pas.

use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::scan::montages::Montage;

/// Un programme en cours d'exécution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Processus {
    pub pid: u32,
    /// Nom court donné par le noyau (`/proc/<pid>/comm`, 15 caractères au plus).
    pub nom: String,
}

/// Les points de montage situés dans `chemin` (ou `chemin` lui-même).
pub fn montages_dedans(chemin: &Path, montages: &[Montage]) -> Vec<PathBuf> {
    montages
        .iter()
        .filter(|m| m.point.starts_with(chemin))
        .map(|m| m.point.clone())
        .collect()
}

/// Les programmes qui ont un fichier ouvert dans `chemin`, ou qui y ont leur
/// dossier de travail.
///
/// On lit `/proc/<pid>/fd/*` et `/proc/<pid>/cwd`. Sans droits root, on ne
/// voit que nos propres programmes : ce sont justement ceux qui utilisent nos
/// fichiers. Un programme qu'on ne peut pas lire est ignoré.
pub fn programmes_utilisant(chemin: &Path) -> Vec<Processus> {
    let mut trouves = Vec::new();
    let moi = std::process::id();
    for (pid, dossier) in processus() {
        // Notre propre programme (l'outil lui-même) ne compte pas.
        if pid == moi {
            continue;
        }
        let dedans =
            |lien: &Path| std::fs::read_link(lien).is_ok_and(|cible| cible.starts_with(chemin));
        let mut utilise = dedans(&dossier.join("cwd"));
        if !utilise && let Ok(fds) = std::fs::read_dir(dossier.join("fd")) {
            utilise = fds.flatten().any(|fd| dedans(&fd.path()));
        }
        if utilise {
            trouves.push(Processus {
                pid,
                nom: nom_du_processus(&dossier),
            });
        }
    }
    trouves
}

/// Parmi `noms`, ceux qui correspondent à un programme en cours.
///
/// Le noyau tronque les noms à 15 octets : « thunderbird-bin » vaut pour
/// « thunderbird-bin-esr ». On compare donc les 15 premiers octets.
pub fn programmes_lances(noms: &[String]) -> Vec<String> {
    if noms.is_empty() {
        return Vec::new();
    }
    let en_cours: Vec<String> = processus()
        .map(|(_, dossier)| nom_du_processus(&dossier))
        .collect();
    noms.iter()
        .filter(|nom| {
            let court = tronquer(nom);
            en_cours.iter().any(|c| c == court)
        })
        .cloned()
        .collect()
}

fn tronquer(nom: &str) -> &str {
    let mut fin = nom.len().min(15);
    while !nom.is_char_boundary(fin) {
        fin -= 1;
    }
    &nom[..fin]
}

/// Les dossiers `/proc/<pid>` des programmes en cours.
fn processus() -> impl Iterator<Item = (u32, PathBuf)> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entree| {
            let nom = entree.file_name();
            // Seuls les dossiers au nom numérique sont des programmes.
            let pid = std::str::from_utf8(nom.as_bytes()).ok()?.parse().ok()?;
            Some((pid, entree.path()))
        })
}

fn nom_du_processus(dossier: &Path) -> String {
    std::fs::read_to_string(dossier.join("comm"))
        .map(|s| s.trim_end().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    fn montage(point: &str) -> Montage {
        Montage {
            peripherique: "8:1".into(),
            racine: "/".into(),
            point: point.into(),
            type_fs: "ext4".into(),
            source: "/dev/sda1".into(),
            options: "rw,relatime".into(),
        }
    }

    #[test]
    fn un_montage_a_l_interieur_est_trouve() {
        let montages = [
            montage("/"),
            montage("/home/ana/cle-usb"),
            montage("/home/anabelle"),
        ];

        assert_eq!(
            montages_dedans(Path::new("/home/ana"), &montages),
            vec![PathBuf::from("/home/ana/cle-usb")]
        );
        assert!(montages_dedans(Path::new("/home/ana/Documents"), &montages).is_empty());
    }

    #[test]
    fn l_element_qui_est_lui_meme_un_point_de_montage_est_trouve() {
        let montages = [montage("/mnt/disque")];

        assert_eq!(
            montages_dedans(Path::new("/mnt/disque"), &montages).len(),
            1
        );
    }

    #[test]
    fn un_programme_dont_le_dossier_de_travail_est_dedans_est_trouve() {
        // Préparer : un programme qui « travaille » dans le dossier
        let tmp = TempDir::new().unwrap();
        let mut enfant = Command::new("sleep")
            .arg("30")
            .current_dir(tmp.path())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let pid = enfant.id();

        // Agir
        let trouves = programmes_utilisant(tmp.path());

        // Nettoyer avant de vérifier (le programme ne doit pas survivre au test)
        enfant.kill().unwrap();
        enfant.wait().unwrap();
        assert!(
            trouves.iter().any(|p| p.pid == pid && p.nom == "sleep"),
            "{trouves:?}"
        );
    }

    #[test]
    fn un_programme_qui_a_un_fichier_ouvert_dedans_est_trouve() {
        let tmp = TempDir::new().unwrap();
        let fichier = tmp.path().join("ouvert.txt");
        std::fs::write(&fichier, "x").unwrap();
        // `tail -f` garde le fichier ouvert tant qu'il tourne.
        let mut enfant = Command::new("tail")
            .arg("-f")
            .arg(&fichier)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let pid = enfant.id();
        // Laisser à `tail` le temps d'ouvrir le fichier.
        let mut trouves = Vec::new();
        for _ in 0..50 {
            trouves = programmes_utilisant(tmp.path());
            if trouves.iter().any(|p| p.pid == pid) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        enfant.kill().unwrap();
        enfant.wait().unwrap();
        assert!(trouves.iter().any(|p| p.pid == pid), "{trouves:?}");
    }

    #[test]
    fn un_dossier_que_personne_n_utilise_est_libre() {
        let tmp = TempDir::new().unwrap();

        assert!(programmes_utilisant(tmp.path()).is_empty());
    }

    #[test]
    fn un_programme_a_fermer_qui_tourne_est_signale() {
        let mut enfant = Command::new("sleep").arg("30").spawn().unwrap();

        let lances = programmes_lances(&["sleep".into(), "programme-qui-n-existe-pas".into()]);

        enfant.kill().unwrap();
        enfant.wait().unwrap();
        assert_eq!(lances, vec!["sleep".to_string()]);
    }

    #[test]
    fn les_noms_longs_sont_compares_sur_15_octets() {
        assert_eq!(tronquer("thunderbird-bin-esr"), "thunderbird-bin");
        assert_eq!(tronquer("code"), "code");
        // Pas de coupure au milieu d'un caractère accentué.
        assert_eq!(tronquer("ééééééééé"), "ééééééé");
    }
}

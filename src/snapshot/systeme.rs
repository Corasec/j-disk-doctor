//! Le système d'origine : distribution (`/etc/os-release`), architecture,
//! nom de la machine. La restauration s'en sert pour savoir si la nouvelle
//! machine est de la même famille (D-17).

use super::Systeme;
use crate::applis::{Sources, lire_texte};

/// Lit `/etc/os-release` (sinon `/usr/lib/os-release`, comme le prévoit sa
/// spécification). Un système sans ce fichier a `id = "linux"`, la valeur
/// par défaut de la spécification.
pub fn lire(sources: &Sources) -> Systeme {
    let texte = ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|f| lire_texte(&sources.sys(f), 64 * 1024))
        .unwrap_or_default();
    let mut systeme = analyser(&texte);
    systeme.architecture = std::env::consts::ARCH.to_string();
    systeme
}

/// Les champs utiles d'un `os-release` : lignes `CLÉ=valeur`, valeur
/// éventuellement entre guillemets.
pub fn analyser(texte: &str) -> Systeme {
    let mut systeme = Systeme {
        id: "linux".into(),
        ..Systeme::default()
    };
    for ligne in texte.lines() {
        let Some((cle, valeur)) = ligne.trim().split_once('=') else {
            continue;
        };
        let valeur = valeur.trim().trim_matches(['"', '\'']).to_string();
        if valeur.is_empty() {
            continue;
        }
        match cle {
            "ID" => systeme.id = valeur.to_lowercase(),
            "ID_LIKE" => {
                systeme.id_like = valeur.split_whitespace().map(str::to_lowercase).collect();
            }
            "VERSION_ID" => systeme.version_id = Some(valeur),
            "PRETTY_NAME" => systeme.nom = Some(valeur),
            _ => {}
        }
    }
    systeme
}

/// Le nom de la machine (noyau, sinon `/etc/hostname`).
pub fn machine(sources: &Sources) -> String {
    ["/proc/sys/kernel/hostname", "/etc/hostname"]
        .iter()
        .find_map(|f| {
            lire_texte(&sources.sys(f), 4096)
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
        })
        .unwrap_or_else(|| "machine".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_release_est_lu_avec_ou_sans_guillemets() {
        let systeme = analyser(
            "NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nID=ubuntu\nID_LIKE=debian\n\
             PRETTY_NAME=\"Ubuntu 24.04 LTS\"\n# commentaire\n",
        );
        assert_eq!(systeme.id, "ubuntu");
        assert_eq!(systeme.id_like, vec!["debian"]);
        assert_eq!(systeme.version_id.as_deref(), Some("24.04"));
        assert_eq!(systeme.nom.as_deref(), Some("Ubuntu 24.04 LTS"));
    }

    #[test]
    fn plusieurs_parents_sont_gardes() {
        let systeme = analyser("ID=\"almalinux\"\nID_LIKE=\"rhel centos fedora\"\n");
        assert_eq!(systeme.id, "almalinux");
        assert_eq!(systeme.id_like, vec!["rhel", "centos", "fedora"]);
    }

    #[test]
    fn sans_os_release_le_systeme_est_linux() {
        let systeme = analyser("");
        assert_eq!(systeme.id, "linux");
        assert!(systeme.id_like.is_empty());
        assert_eq!(systeme.version_id, None);
    }
}

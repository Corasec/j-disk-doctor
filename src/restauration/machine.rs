//! La nouvelle machine (E8-5, D-17) : sa distribution (`/etc/os-release`),
//! sa famille, son architecture, ce qui y est déjà installé et les
//! programmes présents. Tout est lu, rien n'est modifié.

use std::collections::HashSet;

use crate::applis::{self, Origine, Sources};
use crate::snapshot::{Gestionnaire, Systeme, systeme};

/// Une famille de distributions : celles qui partagent un gestionnaire de
/// paquets et ses noms de paquets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Famille {
    /// Debian, Ubuntu, Mint… (apt).
    Debian,
    /// Fedora, RHEL, Alma, Rocky, CentOS (dnf).
    Fedora,
    /// openSUSE, SLES (zypper).
    Suse,
    /// Arch, Manjaro, EndeavourOS (pacman).
    Arch,
    Alpine,
    Gentoo,
    Void,
    /// Fedora Silverblue, Kinoite, Bazzite… : paquets ajoutés à l'image.
    Atomique,
}

impl Famille {
    /// Le gestionnaire qui installe les paquets de cette famille.
    pub fn gestionnaire(self) -> Gestionnaire {
        match self {
            Famille::Debian => Gestionnaire::Apt,
            Famille::Fedora => Gestionnaire::Dnf,
            Famille::Suse => Gestionnaire::Zypper,
            Famille::Arch => Gestionnaire::Pacman,
            Famille::Alpine => Gestionnaire::Apk,
            Famille::Gentoo => Gestionnaire::Portage,
            Famille::Void => Gestionnaire::Xbps,
            Famille::Atomique => Gestionnaire::RpmOstree,
        }
    }

    /// La famille d'un `ID` d'`os-release`.
    fn de_l_id(id: &str) -> Option<Famille> {
        Some(match id {
            "debian" | "ubuntu" | "linuxmint" | "pop" | "elementary" | "zorin" | "kali"
            | "raspbian" | "neon" | "devuan" => Famille::Debian,
            "fedora" | "rhel" | "centos" | "almalinux" | "rocky" | "ol" | "nobara" => {
                Famille::Fedora
            }
            "suse" | "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" | "sles" | "sled" => {
                Famille::Suse
            }
            "arch" | "manjaro" | "endeavouros" | "garuda" | "artix" | "cachyos" => Famille::Arch,
            "alpine" | "postmarketos" => Famille::Alpine,
            "gentoo" | "funtoo" => Famille::Gentoo,
            "void" => Famille::Void,
            _ => return None,
        })
    }

    /// La famille d'un système : son `ID`, sinon ses parents (`ID_LIKE`,
    /// dans l'ordre). `atomique` : `/run/ostree-booted` existe.
    pub fn de(systeme: &Systeme, atomique: bool) -> Option<Famille> {
        let famille = std::iter::once(&systeme.id)
            .chain(&systeme.id_like)
            .find_map(|id| Famille::de_l_id(id))?;
        Some(if atomique && famille == Famille::Fedora {
            Famille::Atomique
        } else {
            famille
        })
    }

    /// Le nom du paquet d'un programme dans cette famille, quand il est sûr
    /// (`flatpak`, `snapd`) ; `None` : à installer à la main.
    pub fn paquet_de(self, programme: &str) -> Option<&'static str> {
        match (programme, self) {
            ("flatpak", Famille::Gentoo) => Some("sys-apps/flatpak"),
            ("flatpak", Famille::Atomique) => None,
            ("flatpak", _) => Some("flatpak"),
            ("snap", Famille::Debian | Famille::Fedora) => Some("snapd"),
            ("git", Famille::Gentoo) => Some("dev-vcs/git"),
            ("git", _) => Some("git"),
            ("age", Famille::Debian | Famille::Fedora | Famille::Arch | Famille::Alpine) => {
                Some("age")
            }
            _ => None,
        }
    }
}

/// Ce qu'on sait de la nouvelle machine.
#[derive(Debug, Clone)]
pub struct Machine {
    pub systeme: Systeme,
    pub famille: Option<Famille>,
    /// Paquets déjà installés, dépendances comprises : (gestionnaire, nom).
    pub installes: HashSet<(Gestionnaire, String)>,
    /// Les programmes trouvés dans le `PATH` parmi ceux qui servent.
    pub programmes: HashSet<&'static str>,
}

/// Les programmes dont dépend une étape du plan.
pub const PROGRAMMES: &[&str] = &[
    "sudo",
    "doas",
    "flatpak",
    "snap",
    "git",
    "age",
    "dconf",
    "crontab",
    "cargo",
    "code",
    "code-insiders",
    "codium",
    "docker",
    "podman",
    "nix",
];

impl Machine {
    /// Lit la machine : `sources.racine` vaut `/` en vrai, un faux système
    /// dans les tests.
    pub fn lire(sources: &Sources) -> Machine {
        let systeme = systeme::lire(sources);
        let atomique = sources.sys("/run/ostree-booted").exists();
        let famille = Famille::de(&systeme, atomique);
        let lanceurs = applis::lanceurs::tous(sources);
        let mut inventaire = applis::Inventaire::default();
        let (_, paquets) = applis::paquets::lire_tous(sources, &lanceurs, &mut inventaire);
        let rpm = famille.map_or(Gestionnaire::Rpm, |f| match f {
            Famille::Suse => Gestionnaire::Zypper,
            Famille::Atomique => Gestionnaire::RpmOstree,
            _ => Gestionnaire::Dnf,
        });
        let installes = paquets
            .iter()
            .filter_map(|p| {
                let g = match p.origine {
                    Origine::Dpkg => Gestionnaire::Apt,
                    Origine::Rpm | Origine::RpmOstree => rpm,
                    Origine::Pacman => Gestionnaire::Pacman,
                    Origine::Apk => Gestionnaire::Apk,
                    Origine::Portage => Gestionnaire::Portage,
                    Origine::Xbps => Gestionnaire::Xbps,
                    Origine::Snap => Gestionnaire::Snap,
                    Origine::Flatpak { .. } => Gestionnaire::Flatpak,
                    Origine::Nix => Gestionnaire::Nix,
                    _ => return None,
                };
                Some((g, p.id.clone()))
            })
            .collect();
        let programmes = PROGRAMMES
            .iter()
            .copied()
            .filter(|p| crate::commande::trouver(p, &sources.path).is_some())
            .collect();
        Machine {
            systeme,
            famille,
            installes,
            programmes,
        }
    }

    pub fn a(&self, programme: &str) -> bool {
        self.programmes.contains(programme)
    }

    pub fn installe(&self, gestionnaire: Gestionnaire, nom: &str) -> bool {
        self.installes.contains(&(gestionnaire, nom.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn systeme(id: &str, id_like: &[&str]) -> Systeme {
        Systeme {
            id: id.into(),
            id_like: id_like.iter().map(|s| s.to_string()).collect(),
            ..Systeme::default()
        }
    }

    #[test]
    fn la_famille_vient_de_l_id_ou_des_parents() {
        assert_eq!(
            Famille::de(&systeme("ubuntu", &["debian"]), false),
            Some(Famille::Debian)
        );
        assert_eq!(
            Famille::de(&systeme("almalinux", &["rhel", "centos", "fedora"]), false),
            Some(Famille::Fedora)
        );
        assert_eq!(
            Famille::de(
                &systeme("opensuse-tumbleweed", &["opensuse", "suse"]),
                false
            ),
            Some(Famille::Suse)
        );
        // Une dérivée inconnue : par ses parents.
        assert_eq!(
            Famille::de(&systeme("derivee-a", &["ubuntu", "debian"]), false),
            Some(Famille::Debian)
        );
        assert_eq!(Famille::de(&systeme("nixos", &[]), false), None);
        assert_eq!(Famille::de(&systeme("linux", &[]), false), None);
    }

    #[test]
    fn fedora_atomique_installe_par_rpm_ostree() {
        let f = Famille::de(&systeme("fedora", &[]), true).unwrap();
        assert_eq!(f, Famille::Atomique);
        assert_eq!(f.gestionnaire(), Gestionnaire::RpmOstree);
    }

    #[test]
    fn le_paquet_d_un_programme_seulement_quand_il_est_sur() {
        assert_eq!(Famille::Debian.paquet_de("snap"), Some("snapd"));
        assert_eq!(Famille::Arch.paquet_de("snap"), None);
        assert_eq!(
            Famille::Gentoo.paquet_de("flatpak"),
            Some("sys-apps/flatpak")
        );
        assert_eq!(Famille::Void.paquet_de("age"), None);
    }
}

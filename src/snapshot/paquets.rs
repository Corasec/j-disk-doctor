//! Les paquets installés à la main (E8-3), d'après la lecture des bases de
//! l'onglet Applis (E10-1) : seuls ceux demandés par l'utilisateur, pas
//! leurs dépendances. À la restauration, seuls ceux qui manquent sur la
//! nouvelle machine seront installés (D-17).
//!
//! rpm ne sépare pas les deux : on demande à zypper (son fichier
//! `AutoInstalled`) ou à dnf (`repoquery --userinstalled`, depuis son cache,
//! sans réseau). Sans eux, tous les paquets rpm sont notés, et c'est
//! signalé. Sur un système atomique, l'onglet Applis a déjà gardé les seuls
//! paquets ajoutés à l'image (rpm-ostree).

use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{DepotFlatpak, Gestionnaire, Manifeste, Paquet, Raison, Signale};
use crate::applis::{self, Appli, Origine, Sources, lire_texte};

/// dnf lit sa base et son cache : quelques secondes au plus d'habitude.
const DELAI_DNF: Duration = Duration::from_secs(60);

/// Remplit `manifeste.paquets` et `manifeste.depots_flatpak`.
pub fn lire(sources: &Sources, manifeste: &mut Manifeste) {
    let lanceurs = applis::lanceurs::tous(sources);
    let mut inventaire = applis::Inventaire::default();
    let mut installes = applis::restes::Installes::default();
    applis::paquets::lire(sources, &lanceurs, &mut inventaire, &mut installes);
    for avertissement in inventaire.avertissements {
        manifeste.signales.push(Signale {
            quoi: "paquets".into(),
            raison: Raison::Illisible(avertissement),
        });
    }
    let rpm: Vec<&Appli> = inventaire
        .paquets
        .iter()
        .filter(|a| a.origine == Origine::Rpm)
        .collect();
    let (gestionnaire_rpm, manuels_rpm) = if rpm.is_empty() {
        (Gestionnaire::Rpm, None)
    } else {
        manuels_rpm(sources)
    };
    if !rpm.is_empty() && manuels_rpm.is_none() {
        manifeste.signales.push(Signale {
            quoi: gestionnaire_rpm.nom().into(),
            raison: Raison::PaquetsSansDistinction,
        });
    }
    let mut paquets = Vec::new();
    for appli in &inventaire.paquets {
        let (gestionnaire, classique, systeme) = match appli.origine {
            Origine::Dpkg => (Gestionnaire::Apt, false, false),
            Origine::Rpm => {
                if manuels_rpm
                    .as_ref()
                    .is_some_and(|tri| !tri.demande(&appli.id))
                {
                    continue;
                }
                (gestionnaire_rpm, false, false)
            }
            Origine::Pacman => (Gestionnaire::Pacman, false, false),
            Origine::Apk => (Gestionnaire::Apk, false, false),
            Origine::Portage => (Gestionnaire::Portage, false, false),
            Origine::Xbps => (Gestionnaire::Xbps, false, false),
            Origine::RpmOstree => (Gestionnaire::RpmOstree, false, false),
            Origine::Snap => (
                Gestionnaire::Snap,
                snap_classique(sources, &appli.id),
                false,
            ),
            Origine::Flatpak { systeme } => (Gestionnaire::Flatpak, false, systeme),
            Origine::Nix => (Gestionnaire::Nix, false, false),
            _ => continue,
        };
        paquets.push(Paquet {
            gestionnaire,
            nom: appli.id.clone(),
            classique,
            systeme,
        });
    }
    paquets.sort();
    paquets.dedup();
    manifeste.paquets = paquets;
    if manifeste
        .paquets
        .iter()
        .any(|p| p.gestionnaire == Gestionnaire::Flatpak)
    {
        manifeste.depots_flatpak = depots_flatpak(sources);
    }
}

/// Comment séparer les paquets rpm installés à la main des dépendances.
enum TriRpm {
    /// La liste des paquets demandés (dnf).
    Demandes(HashSet<String>),
    /// La liste des dépendances (zypper) : tous les autres sont demandés.
    Automatiques(HashSet<String>),
}

impl TriRpm {
    fn demande(&self, nom: &str) -> bool {
        match self {
            TriRpm::Demandes(noms) => noms.contains(nom),
            TriRpm::Automatiques(noms) => !noms.contains(nom),
        }
    }
}

/// Le gestionnaire des paquets rpm, et comment trier ses paquets (`None` :
/// on ne sait pas les séparer des dépendances).
fn manuels_rpm(sources: &Sources) -> (Gestionnaire, Option<TriRpm>) {
    // zypper note les paquets installés comme dépendance, un par ligne.
    if let Some(texte) = lire_texte(&sources.sys("/var/lib/zypp/AutoInstalled"), 16 << 20) {
        let automatiques = texte
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect();
        return (
            Gestionnaire::Zypper,
            Some(TriRpm::Automatiques(automatiques)),
        );
    }
    let dnf = ["dnf5", "dnf"]
        .iter()
        .find_map(|n| crate::commande::trouver(n, &sources.path));
    match dnf {
        Some(dnf) => (Gestionnaire::Dnf, demandes_dnf(&dnf).map(TriRpm::Demandes)),
        None => (Gestionnaire::Rpm, None),
    }
}

/// `dnf repoquery --userinstalled` : les paquets demandés par
/// l'utilisateur. `-C` : depuis le cache, jamais de téléchargement (D-95).
fn demandes_dnf(dnf: &Path) -> Option<HashSet<String>> {
    let mut commande = Command::new(dnf);
    commande.args([
        "-C",
        "-q",
        "repoquery",
        "--userinstalled",
        "--qf",
        "%{name}\\n",
    ]);
    let sortie = crate::externe::interroger(&mut commande, DELAI_DNF).ok()?;
    if !sortie.statut.success() {
        return None;
    }
    // dnf 4 ajoute lui-même le retour à la ligne et écrit `\n` tel quel.
    let texte = String::from_utf8_lossy(&sortie.sortie).replace("\\n", "\n");
    let noms: HashSet<String> = texte.split_whitespace().map(str::to_string).collect();
    (!noms.is_empty()).then_some(noms)
}

/// Un snap en confinement classique s'installe avec `--classic`.
fn snap_classique(sources: &Sources, nom: &str) -> bool {
    lire_texte(
        &sources.sys(&format!("/snap/{nom}/current/meta/snap.yaml")),
        1 << 20,
    )
    .is_some_and(|meta| {
        meta.lines().any(|l| {
            l.strip_prefix("confinement:")
                .is_some_and(|v| v.trim().trim_matches(['"', '\'']) == "classic")
        })
    })
}

/// Les dépôts des deux installations flatpak (`repo/config`).
fn depots_flatpak(sources: &Sources) -> Vec<DepotFlatpak> {
    let mut depots = Vec::new();
    for (installation, systeme) in [
        (sources.sys("/var/lib/flatpak"), true),
        (sources.env.donnees.join("flatpak"), false),
    ] {
        if let Some(config) = lire_texte(&installation.join("repo/config"), 1 << 20) {
            depots.extend(
                super::depots_ini(&config)
                    .into_iter()
                    .map(|(nom, url)| DepotFlatpak { nom, url, systeme }),
            );
        }
    }
    depots
}

#[cfg(test)]
mod tests {
    use crate::snapshot::depots_ini;

    #[test]
    fn les_depots_flatpak_sont_lus_dans_repo_config() {
        let config = "[core]\nrepo_version=1\nmode=bare-user-only\n\n\
                      [remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\nxa.title=Flathub\n\n\
                      [remote \"depot-a\"]\nurl = https://example.invalid/repo\n";
        assert_eq!(
            depots_ini(config),
            vec![
                (
                    "flathub".to_string(),
                    "https://dl.flathub.org/repo/".to_string()
                ),
                (
                    "depot-a".to_string(),
                    "https://example.invalid/repo".to_string()
                ),
            ]
        );
    }

    #[test]
    fn une_section_qui_n_est_pas_un_depot_n_est_pas_lue() {
        assert!(depots_ini("[core]\nurl=https://example.invalid\n").is_empty());
    }
}

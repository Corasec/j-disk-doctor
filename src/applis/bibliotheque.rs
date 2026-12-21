//! La bibliothèque de l'utilisateur sur macOS (`~/Library`, E9-8, D-113) :
//! là où les applis rangent leurs traces, sous leur **identifiant de
//! bundle** (`com.exemple.lecteur`) ou, dans quelques dossiers, sous leur
//! nom. Lue seulement sur macOS ; sous Linux, les traces sont dans les
//! dossiers XDG (`super::Repertoire`).
//!
//! Chaque entrée du premier niveau de ces dossiers est relevée une fois,
//! puis comparée à chaque appli ([`appartient`]) et, pour les restes, à ce
//! qui est installé (`restes::trouver`). `Group Containers` n'est jamais lu :
//! partagé entre plusieurs applis d'un même éditeur, et protégé (D-111).

use std::fs;
use std::path::{Path, PathBuf};

use super::{Appli, Nature, reduit};
use crate::risque::Risque;

/// Un dossier de `~/Library` où chercher : son nom, le suffixe retiré des
/// noms de ses entrées (`com.exemple.lecteur.plist`), le risque et la
/// nature de ce qu'il contient, et si une entrée peut y porter le **nom**
/// de l'appli (`Application Support/Lecteur A`) et pas seulement son
/// identifiant.
struct Lieu {
    dossier: &'static str,
    suffixe: &'static str,
    risque: Risque,
    nature: Nature,
    par_nom: bool,
}

const LIEUX: &[Lieu] = &[
    Lieu {
        dossier: "Caches",
        suffixe: "",
        risque: Risque::Regenerable,
        nature: Nature::Cache,
        par_nom: true,
    },
    Lieu {
        dossier: "Saved Application State",
        suffixe: ".savedState",
        risque: Risque::Regenerable,
        nature: Nature::EtatFenetres,
        par_nom: false,
    },
    Lieu {
        dossier: "Logs",
        suffixe: "",
        risque: Risque::Regenerable,
        nature: Nature::Journaux,
        par_nom: true,
    },
    Lieu {
        dossier: "Preferences",
        suffixe: ".plist",
        risque: Risque::AVerifier,
        nature: Nature::Configuration,
        par_nom: false,
    },
    Lieu {
        dossier: "Application Support",
        suffixe: "",
        risque: Risque::AVerifier,
        nature: Nature::Donnees,
        par_nom: true,
    },
    Lieu {
        dossier: "Containers",
        suffixe: "",
        risque: Risque::AVerifier,
        nature: Nature::ConteneurMac,
        par_nom: false,
    },
    // Cookies et sessions des pages ouvertes dans l'appli : ▲, les perdre
    // déconnecte.
    Lieu {
        dossier: "HTTPStorages",
        suffixe: "",
        risque: Risque::AVerifier,
        nature: Nature::DonneesWeb,
        par_nom: false,
    },
    Lieu {
        dossier: "WebKit",
        suffixe: "",
        risque: Risque::AVerifier,
        nature: Nature::DonneesWeb,
        par_nom: false,
    },
    Lieu {
        dossier: "LaunchAgents",
        suffixe: ".plist",
        risque: Risque::AVerifier,
        nature: Nature::TacheDeFond,
        par_nom: false,
    },
];

/// Une entrée du premier niveau d'un dossier de `~/Library`.
#[derive(Debug, Clone)]
pub struct Entree {
    pub chemin: PathBuf,
    /// Le nom, suffixe retiré (`com.exemple.lecteur`).
    pub nom: String,
    pub risque: Risque,
    pub nature: Nature,
    /// Peut porter le nom de l'appli, pas seulement son identifiant.
    pub par_nom: bool,
}

/// Les entrées de `~/Library` où chercher les traces. Les noms cachés
/// (`.localized`) et les liens symboliques sont sautés.
pub fn lire(home: &Path) -> Vec<Entree> {
    let mut entrees = Vec::new();
    for lieu in LIEUX {
        let dossier = home.join("Library").join(lieu.dossier);
        let mut liste: Vec<(PathBuf, String)> = fs::read_dir(&dossier)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|f| !f.is_symlink()))
            .map(|e| (e.path(), e.file_name().to_string_lossy().into_owned()))
            .filter(|(_, nom)| !nom.starts_with('.'))
            .collect();
        liste.sort();
        for (chemin, nom) in liste {
            let nom = nom.strip_suffix(lieu.suffixe).unwrap_or(&nom).to_string();
            entrees.push(Entree {
                chemin,
                nom,
                risque: lieu.risque,
                nature: lieu.nature,
                par_nom: lieu.par_nom,
            });
        }
    }
    entrees
}

/// `a` est-il `b`, ou un de ses sous-identifiants (`com.exemple.lecteur`
/// et `com.exemple.lecteur.assistant`), sans tenir compte de la casse ?
pub fn meme_famille(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let sous = |long: &str, court: &str| {
        long.strip_prefix(court)
            .is_some_and(|reste| reste.starts_with('.'))
    };
    a == b || sous(&a, &b) || sous(&b, &a)
}

/// Un nom en forme d'identifiant de bundle : au moins trois morceaux
/// séparés par des points (`com.exemple.lecteur`), sans espace.
pub fn est_identifiant(nom: &str) -> bool {
    nom.split('.').filter(|m| !m.is_empty()).count() >= 3 && !nom.contains(' ')
}

/// L'entrée appartient-elle à l'appli ? Par son identifiant de bundle (lui
/// ou un sous-identifiant : `com.exemple.lecteur.assistant` pour un
/// programme d'aide) ; ou, dans `Caches`, `Logs` et `Application Support`
/// seulement, par son nom affiché, réduit (voir [`reduit`]).
pub fn appartient(entree: &Entree, appli: &Appli) -> bool {
    if let Some(id) = &appli.bundle
        && est_identifiant(id)
        && meme_famille(&entree.nom, id)
    {
        return true;
    }
    if !entree.par_nom {
        return false;
    }
    let n = reduit(&entree.nom);
    n.chars().count() >= 3
        && [Some(appli.nom.as_str()), appli.lanceur.as_deref()]
            .into_iter()
            .flatten()
            .any(|nom| reduit(nom) == n)
}

/// Des entrées de `~/Library` qui appartiennent au système, ou à jdd
/// lui-même, sans porter d'identifiant `com.apple.*` : jamais des restes.
/// Comparés sans tenir compte de la casse ; un `*` final couvre toute une
/// famille. **Liste écrite sans Mac** (D-113), à compléter d'après
/// l'essai d'un contributeur (docs/ESSAI-MACOS.md § 9).
const DU_SYSTEME: &[&str] = &[
    "accounts",
    "addressbook",
    "animoji",
    "app store",
    "byhost",
    "callhistory*",
    "clouddocs",
    "cloudkit",
    "crashreporter",
    "diagnosticreports",
    "diskimages",
    "dock",
    "facetime",
    "familycircle*",
    "fileprovider",
    "geoservices",
    "icloud*",
    "knowledge",
    "metadata",
    "mobile documents",
    "mobilesync",
    "passkit",
    "quick look",
    "siri*",
    "speech*",
    "spotlight",
    "syncservices",
    // J Disk Doctor lui-même : ses données, ses tâches launchd.
    "j-disk-doctor",
    "jdd.*",
];

/// L'entrée est-elle au système (`com.apple.*`, [`DU_SYSTEME`]) ?
pub fn du_systeme(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    nom.starts_with("com.apple.")
        || DU_SYSTEME
            .iter()
            .any(|motif| match motif.strip_suffix('*') {
                Some(debut) => nom.starts_with(debut),
                None => nom == *motif,
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_sous_identifiant_est_de_la_meme_famille_un_voisin_non() {
        assert!(meme_famille("com.exemple.lecteur", "com.exemple.lecteur"));
        assert!(meme_famille(
            "COM.Exemple.Lecteur.assistant",
            "com.exemple.lecteur"
        ));
        assert!(meme_famille(
            "com.exemple.lecteur",
            "com.exemple.lecteur.app"
        ));
        assert!(!meme_famille("com.exemple.lecteurs", "com.exemple.lecteur"));
        assert!(!meme_famille("com.exemple.editeur", "com.exemple.lecteur"));
    }

    #[test]
    fn un_identifiant_a_trois_morceaux_sans_espace() {
        assert!(est_identifiant("com.exemple.lecteur"));
        assert!(est_identifiant("org.exemple.outil-b.assistant"));
        assert!(!est_identifiant("Lecteur A"));
        assert!(!est_identifiant("outil.d"));
        assert!(!est_identifiant("Lecteur 2.4.1"));
    }

    #[test]
    fn le_systeme_et_jdd_ne_sont_pas_des_restes() {
        for nom in [
            "com.apple.Safari",
            "AddressBook",
            "CallHistoryDB",
            "jdd.check",
            "J-Disk-Doctor",
        ] {
            assert!(du_systeme(nom), "{nom}");
        }
        for nom in ["com.exemple.lecteur", "Lecteur A", "jddx"] {
            assert!(!du_systeme(nom), "{nom}");
        }
    }
}

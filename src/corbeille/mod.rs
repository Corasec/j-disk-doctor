//! La mise à la corbeille (principe 1 de docs/SCOPE.md : jamais de
//! suppression directe).
//!
//! Un élément est **renommé** dans la corbeille freedesktop du même système de
//! fichiers, avec son fichier `.trashinfo` : il se restaure depuis le
//! gestionnaire de fichiers (Nautilus, Dolphin, Thunar…) ou `gio trash`.
//!
//! - `emplacement` : quelle corbeille (S-8), ouverte sans suivre les liens ;
//! - `verifications` : identité, montages, fichiers ouverts (S-4, S-5, S-9).

pub mod contenu;
pub mod emplacement;
pub mod execution;
pub mod verifications;
pub mod vidage;

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, RenameFlags};
use rustix::io::Errno;

use crate::panier::Element;
use crate::panier::admissibilite::{self, Refus};
use crate::scan::montages::Montage;
use emplacement::Corbeille;
use verifications::Processus;

/// Ce qui vaut pour toute une exécution.
#[derive(Debug, Clone)]
pub struct Contexte {
    /// La corbeille personnelle, `$XDG_DATA_HOME/Trash`.
    pub personnelle: PathBuf,
    /// La table des montages, lue au début de l'exécution.
    pub montages: Vec<Montage>,
    /// Les règles : un dossier qui contient désormais un élément protégé
    /// (apparu depuis l'ajout au panier) ne part pas (S-6, AUDIT A-4).
    pub regles: crate::regles::Regles,
}

impl Contexte {
    /// Le contexte de l'utilisateur courant.
    pub fn actuel() -> anyhow::Result<Self> {
        let env = crate::regles::Environnement::actuel()
            .ok_or_else(|| anyhow::anyhow!("dossier personnel introuvable (HOME)"))?;
        Ok(Self {
            personnelle: env.donnees.join("Trash"),
            montages: crate::scan::montages::lire()?,
            regles: crate::regles::Regles::integrees(&env),
        })
    }
}

/// Pourquoi un élément n'a pas été mis à la corbeille. Dans tous les cas,
/// **rien n'a bougé**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocage {
    /// L'élément n'existe plus.
    Disparu,
    /// Ce n'est plus le même élément qu'au scan (S-4).
    Change(String),
    /// Un système de fichiers est monté dedans (S-5).
    Montage(PathBuf),
    /// Des programmes y ont des fichiers ouverts (S-9).
    FichiersOuverts(Vec<Processus>),
    /// Des programmes à fermer d'abord tournent encore (S-9).
    ProgrammesLances(Vec<String>),
    /// Une vérification du panier ne passe plus (dépôt git modifié depuis…).
    Panier(Refus),
    /// L'élément contient la corbeille, ou est dedans.
    DansLaCorbeille,
    /// Copie d'un doublon : l'exemplaire gardé a disparu ou n'est plus
    /// identique (S-14). Dossier presque identique (E7-9) : l'autre version
    /// a disparu ou changé, ou le dossier contient du nouveau.
    Doublon(String),
    /// La corbeille et l'élément ne sont pas sur le même système de fichiers :
    /// on ne copie jamais (S-8).
    AutrePartition,
    /// Pas de corbeille utilisable.
    Corbeille(String),
    Erreur(String),
}

impl Blocage {
    pub fn explication(&self) -> String {
        match self {
            Blocage::Disparu => "il n'existe plus".into(),
            Blocage::Change(detail) => format!("il a changé depuis le scan ({detail}) : relancez un scan"),
            Blocage::Montage(point) => format!(
                "un disque est monté à l'intérieur ({}) : démontez-le d'abord",
                crate::format::nom_affichable(&point.display().to_string())
            ),
            Blocage::FichiersOuverts(programmes) => {
                let noms: Vec<String> = programmes
                    .iter()
                    .map(|p| format!("{} ({})", p.nom, p.pid))
                    .collect();
                format!("des programmes l'utilisent : {}", noms.join(", "))
            }
            Blocage::ProgrammesLances(noms) => {
                format!("fermez d'abord : {}", noms.join(", "))
            }
            Blocage::Panier(refus) => refus.explication(),
            Blocage::DansLaCorbeille => "il contient la corbeille ou il est dedans".into(),
            Blocage::Doublon(detail) => format!("laissé en place par sécurité : {detail}"),
            Blocage::AutrePartition => {
                "pas de corbeille sur sa partition : il faudrait le copier, ce que l'outil ne fait jamais"
                    .into()
            }
            Blocage::Corbeille(detail) => format!("corbeille inutilisable : {detail}"),
            Blocage::Erreur(detail) => detail.clone(),
        }
    }
}

/// Met un élément du panier à la corbeille, après les vérifications de
/// dernière minute. Renvoie où il se trouve maintenant.
pub fn mettre(element: &Element, ctx: &Contexte) -> Result<PathBuf, Blocage> {
    let verifie = verifier(element, ctx)?;
    let corbeille = emplacement::pour(&element.chemin, verifie.peripherique, &ctx.personnelle)
        .map_err(|e| Blocage::Corbeille(format!("{e:#}")))?;
    hors_de_la_corbeille(&element.chemin, &corbeille.dossier)?;
    deplacer(
        &verifie.fd_parent,
        &verifie.nom,
        &element.chemin,
        &corbeille,
    )
}

/// Ce que ferait [`mettre`] (E4-8, mode simulation) : **les mêmes
/// vérifications**, puis la corbeille qui le recevrait, cherchée sans rien
/// créer. Rien n'est écrit, rien ne bouge.
pub fn simuler(element: &Element, ctx: &Contexte) -> Result<emplacement::Prevue, Blocage> {
    let verifie = verifier(element, ctx)?;
    let prevue = emplacement::prevoir(&element.chemin, verifie.peripherique, &ctx.personnelle)
        .map_err(|e| Blocage::Corbeille(format!("{e:#}")))?;
    hors_de_la_corbeille(&element.chemin, &prevue.dossier)?;
    Ok(prevue)
}

/// Un élément vérifié : son dossier parent ouvert, son nom, son système de
/// fichiers.
struct Verifie {
    fd_parent: OwnedFd,
    nom: OsString,
    peripherique: u64,
}

/// Les vérifications de dernière minute, communes à l'exécution et à la
/// simulation : identité (S-4), montages (S-5), programmes (S-9), dépôts
/// git, doublons (S-14). Ne modifie rien.
fn verifier(element: &Element, ctx: &Contexte) -> Result<Verifie, Blocage> {
    let chemin = &element.chemin;
    let (Some(parent), Some(nom)) = (chemin.parent(), chemin.file_name()) else {
        return Err(Blocage::Erreur("chemin sans dossier parent".into()));
    };

    // S-4, chemin : aucun dossier au-dessus ne doit être devenu un lien
    // symbolique (sinon on agirait ailleurs que prévu).
    match std::fs::canonicalize(parent) {
        Ok(reel) if reel == parent => {}
        Ok(_) => {
            return Err(Blocage::Change(
                "un dossier du chemin est devenu un lien".into(),
            ));
        }
        Err(_) => return Err(Blocage::Disparu),
    }
    let fd_parent = rustix::fs::open(
        parent,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| Blocage::Disparu)?;

    // S-4, élément : même système de fichiers, même inode, même nature.
    let infos = match rustix::fs::statat(&fd_parent, nom, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(infos) => infos,
        Err(Errno::NOENT) => return Err(Blocage::Disparu),
        Err(e) => return Err(Blocage::Erreur(format!("lecture impossible : {e}"))),
    };
    let est_dossier = FileType::from_raw_mode(infos.st_mode) == FileType::Directory;
    if (infos.st_dev, infos.st_ino) != (element.identite.peripherique, element.identite.inode) {
        return Err(Blocage::Change("ce n'est plus le même élément".into()));
    }
    if est_dossier != element.est_dossier {
        return Err(Blocage::Change("sa nature a changé".into()));
    }

    // S-6 : un élément protégé apparu dedans depuis l'ajout (Firefox
    // flatpak installé entre-temps dans ~/.var, par exemple).
    if est_dossier && let Some(regle) = ctx.regles.protege_present_dedans(chemin) {
        return Err(Blocage::Panier(Refus::ContientProtege {
            regle: regle.nom.clone(),
        }));
    }
    // S-5
    if let Some(point) = verifications::montages_dedans(chemin, &ctx.montages)
        .into_iter()
        .next()
    {
        return Err(Blocage::Montage(point));
    }
    // S-9
    let lances = verifications::programmes_lances(&element.fermer_avant);
    if !lances.is_empty() {
        return Err(Blocage::ProgrammesLances(lances));
    }
    let utilisateurs = verifications::programmes_utilisant(chemin);
    if !utilisateurs.is_empty() {
        return Err(Blocage::FichiersOuverts(utilisateurs));
    }
    // Les dépôts git vus à l'ajout : ont-ils changé depuis ?
    if let Some(refus) = element
        .depots
        .iter()
        .find_map(|d| admissibilite::probleme_depot(d))
    {
        return Err(Blocage::Panier(refus));
    }
    // Ignoré par git à l'ajout (AUDIT D-1) : s'il ne l'est plus (fichiers
    // commités dedans entre-temps), la règle ordinaire s'applique, le dépôt
    // doit être propre et poussé.
    if let Some(depot) = &element.ignore_dans {
        let toujours = admissibilite::ignore_sans_suivi(depot, chemin).map_err(Blocage::Panier)?;
        if !toujours && let Some(refus) = admissibilite::probleme_depot(depot) {
            return Err(Blocage::Panier(refus));
        }
    }
    // S-14 : la copie d'un doublon ne part que si l'exemplaire gardé est
    // toujours là et identique, octet par octet.
    if let Some(garde) = &element.doublon {
        crate::doublons::verifier_avant_corbeille(chemin, element.identite, garde)
            .map_err(Blocage::Doublon)?;
    }
    Ok(Verifie {
        fd_parent,
        nom: nom.to_os_string(),
        peripherique: infos.st_dev,
    })
}

/// L'élément ne doit ni contenir la corbeille ni être dedans.
fn hors_de_la_corbeille(chemin: &Path, corbeille: &Path) -> Result<(), Blocage> {
    if chemin.starts_with(corbeille) || corbeille.starts_with(chemin) {
        return Err(Blocage::DansLaCorbeille);
    }
    Ok(())
}

/// Écrit le `.trashinfo` puis renomme l'élément dans `files/`, sous un nom
/// libre (`nom`, `nom.2`, `nom.3`…).
fn deplacer(
    fd_parent: &OwnedFd,
    nom: &OsStr,
    chemin: &Path,
    corbeille: &Corbeille,
) -> Result<PathBuf, Blocage> {
    let info = contenu_trashinfo(chemin, corbeille.racine.as_deref(), &date_locale());
    for n in 1..10_000 {
        let candidat = nom_candidat(nom, n);
        let mut nom_info = candidat.clone();
        nom_info.push(".trashinfo");

        // `O_EXCL` : réserve le nom. Si un autre programme met en même temps
        // un élément du même nom à la corbeille, l'un des deux passe au suivant.
        let fd_info = match rustix::fs::openat(
            &corbeille.infos,
            &nom_info,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        ) {
            Ok(fd) => fd,
            Err(Errno::EXIST) => continue,
            Err(e) => {
                return Err(Blocage::Corbeille(format!(
                    "écriture de l'info impossible : {e}"
                )));
            }
        };
        let mut fichier_info = std::fs::File::from(fd_info);
        let ecrit = fichier_info
            .write_all(info.as_bytes())
            .and_then(|()| fichier_info.sync_all());
        let annuler_info = || {
            let _ = rustix::fs::unlinkat(&corbeille.infos, &nom_info, AtFlags::empty());
        };
        if let Err(e) = ecrit {
            annuler_info();
            return Err(Blocage::Corbeille(format!(
                "écriture de l'info impossible : {e}"
            )));
        }

        match renommer(fd_parent, nom, &corbeille.fichiers, &candidat) {
            Ok(()) => return Ok(corbeille.dossier.join("files").join(&candidat)),
            Err(Errno::EXIST) => {
                annuler_info();
                continue;
            }
            Err(e) => {
                annuler_info();
                return Err(match e {
                    Errno::XDEV => Blocage::AutrePartition,
                    Errno::ACCESS | Errno::PERM => Blocage::Panier(Refus::PasLesDroits {
                        raison: "le système refuse de le déplacer".into(),
                    }),
                    Errno::BUSY => Blocage::Erreur("élément occupé (point de montage ?)".into()),
                    e => Blocage::Erreur(format!("déplacement impossible : {e}")),
                });
            }
        }
    }
    Err(Blocage::Corbeille(
        "aucun nom libre dans la corbeille".into(),
    ))
}

/// Renomme sans jamais écraser (`RENAME_NOREPLACE`). Certains systèmes de
/// fichiers (anciens NFS, FUSE…) ne connaissent pas cette option : on vérifie
/// alors que la place est libre avant un renommage ordinaire. La corbeille
/// est à nous seuls, le risque d'y être devancé est négligeable.
pub(super) fn renommer(
    fd_source: &OwnedFd,
    nom: &OsStr,
    fd_cible: &OwnedFd,
    candidat: &OsStr,
) -> Result<(), Errno> {
    match rustix::fs::renameat_with(fd_source, nom, fd_cible, candidat, RenameFlags::NOREPLACE) {
        Err(Errno::INVAL | Errno::NOSYS) => {
            match rustix::fs::statat(fd_cible, candidat, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(_) => Err(Errno::EXIST),
                Err(Errno::NOENT) => rustix::fs::renameat(fd_source, nom, fd_cible, candidat),
                Err(e) => Err(e),
            }
        }
        resultat => resultat,
    }
}

fn nom_candidat(nom: &OsStr, n: u32) -> OsString {
    if n == 1 {
        return nom.to_os_string();
    }
    let mut octets = nom.as_bytes().to_vec();
    octets.extend_from_slice(format!(".{n}").as_bytes());
    OsString::from_vec(octets)
}

/// Le contenu du `.trashinfo` : chemin d'origine (encodé comme dans une URL)
/// et date de suppression, en heure locale comme le veut la norme.
fn contenu_trashinfo(chemin: &Path, racine: Option<&Path>, date: &str) -> String {
    let chemin = match racine.and_then(|r| chemin.strip_prefix(r).ok()) {
        Some(relatif) => relatif,
        None => chemin,
    };
    format!(
        "[Trash Info]\nPath={}\nDeletionDate={date}\n",
        encoder(chemin.as_os_str().as_bytes())
    )
}

fn date_locale() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Encode les octets d'un chemin « à la manière d'une URL » : lettres,
/// chiffres, `-_.~` et `/` tels quels, tout le reste en `%XX`. Les noms non
/// UTF-8, les espaces et les retours à la ligne passent ainsi sans ambiguïté.
pub(crate) fn encoder(octets: &[u8]) -> String {
    let mut sortie = String::with_capacity(octets.len());
    for &o in octets {
        if o.is_ascii_alphanumeric() || b"-_.~/".contains(&o) {
            sortie.push(char::from(o));
        } else {
            sortie.push_str(&format!("%{o:02X}"));
        }
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_caracteres_speciaux_sont_encodes() {
        assert_eq!(encoder(b"/home/ana/Mes photos"), "/home/ana/Mes%20photos");
        assert_eq!(encoder("/été".as_bytes()), "/%C3%A9t%C3%A9");
        assert_eq!(encoder(b"/a\nb%"), "/a%0Ab%25");
        assert_eq!(encoder(b"/x\xff"), "/x%FF", "nom non UTF-8");
    }

    #[test]
    fn le_trashinfo_suit_la_norme() {
        let info = contenu_trashinfo(Path::new("/home/ana/a b"), None, "2026-12-07T10:00:00");

        assert_eq!(
            info,
            "[Trash Info]\nPath=/home/ana/a%20b\nDeletionDate=2026-12-07T10:00:00\n"
        );
    }

    #[test]
    fn sur_une_autre_partition_le_chemin_est_relatif_a_sa_racine() {
        let info = contenu_trashinfo(
            Path::new("/mnt/data/films/x.mkv"),
            Some(Path::new("/mnt/data")),
            "2026-12-07T10:00:00",
        );

        assert!(info.contains("\nPath=films/x.mkv\n"), "{info}");
    }

    #[test]
    fn les_noms_suivants_sont_numerotes() {
        assert_eq!(nom_candidat(OsStr::new("pip"), 1), "pip");
        assert_eq!(nom_candidat(OsStr::new("pip"), 2), "pip.2");
    }
}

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

use crate::erreur::Traduite;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, RenameFlags};
use rustix::io::Errno;

use crate::panier::admissibilite::{self, Refus};
use crate::panier::{Element, Identite};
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
            .ok_or_else(|| anyhow::anyhow!(crate::textes::t().home_introuvable()))?;
        Ok(Self {
            personnelle: corbeille_personnelle(crate::plateforme::ICI, &env),
            montages: crate::scan::montages::lire()?,
            regles: crate::regles::Regles::integrees(&env),
        })
    }
}

/// La corbeille personnelle : `$XDG_DATA_HOME/Trash` sous Linux, celle du
/// Finder (`~/.Trash`) sur macOS.
pub fn corbeille_personnelle(
    systeme: crate::plateforme::Systeme,
    env: &crate::regles::Environnement,
) -> PathBuf {
    match systeme {
        crate::plateforme::Systeme::Linux => env.donnees.join("Trash"),
        crate::plateforme::Systeme::Mac => env.home.join(".Trash"),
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
    /// Numéro différent sur un système de fichiers qui en redonne de
    /// nouveaux à chaque montage (vfat, exFAT : clé USB débranchée puis
    /// rebranchée, redémarrage) : peut-être le même fichier, mais on ne peut
    /// plus le prouver (S-4, AUDIT L4-2).
    Remonte,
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
    /// L'élément est la racine d'un sous-volume btrfs non monté à part
    /// (AUDIT P-9) : sa corbeille serait en lui.
    RacineDeSousVolume,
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
    /// Pourquoi l'élément reste en place, dans la langue de l'interface.
    /// Pour `Change`, le message dit aussi le geste qui débloque : le panier
    /// garde l'identité vue à l'ajout, même après un rescan, et ne suit
    /// jamais en silence un autre fichier (S-4).
    pub fn explication(&self) -> String {
        let t = crate::textes::t();
        match self {
            Blocage::Disparu => t.il_n_existe_plus().into(),
            Blocage::Change(detail) => t.il_a_change(detail),
            Blocage::Remonte => t.cle_usb_remontee(),
            Blocage::Montage(point) => {
                t.disque_monte_dedans(&crate::format::nom_affichable(&point.display().to_string()))
            }
            Blocage::FichiersOuverts(programmes) => {
                let noms: Vec<String> = programmes
                    .iter()
                    .map(|p| format!("{} ({})", p.nom, p.pid))
                    .collect();
                t.programmes_l_utilisent(&noms.join(", "))
            }
            Blocage::ProgrammesLances(noms) => t.fermez_d_abord(&noms.join(", ")),
            Blocage::Panier(refus) => refus.explication(),
            Blocage::DansLaCorbeille => t.dans_la_corbeille().into(),
            Blocage::RacineDeSousVolume => t.racine_de_sous_volume().into(),
            Blocage::Doublon(detail) => t.laisse_par_securite(detail),
            Blocage::AutrePartition => t.autre_partition().into(),
            Blocage::Corbeille(detail) => t.corbeille_inutilisable(detail),
            Blocage::Erreur(detail) => detail.clone(),
        }
    }
}

/// La corbeille marche-t-elle sur ce système ? Refus avant tout le reste
/// sinon (macOS, D-105 : jamais de suppression par du code qui n'a pas
/// tourné sur le système). Mettre, simuler, restaurer et vider passent par
/// ici.
pub(crate) fn disponible(sur_ce_systeme: bool) -> Result<(), String> {
    if sur_ce_systeme {
        Ok(())
    } else {
        Err(crate::textes::t().corbeille_pas_sur_ce_systeme().into())
    }
}

/// Met un élément du panier à la corbeille, après les vérifications de
/// dernière minute. Renvoie où il se trouve maintenant.
pub fn mettre(element: &Element, ctx: &Contexte) -> Result<PathBuf, Blocage> {
    let verifie = verifier(element, ctx)?;
    pas_une_racine(&element.chemin, &verifie)?;
    let corbeille = emplacement::pour(&element.chemin, verifie.peripherique, &ctx.personnelle)
        .map_err(|e| Blocage::Corbeille(crate::erreur::chaine(&e)))?;
    hors_de_la_corbeille(&element.chemin, &corbeille.dossier)?;
    // L'identité vérifiée, avec le numéro de périphérique d'aujourd'hui :
    // btrfs a pu en changer depuis le scan (AUDIT P-4).
    let identite = Identite {
        peripherique: verifie.peripherique,
        ..element.identite
    };
    deplacer(
        &verifie.fd_parent,
        &verifie.nom,
        &element.chemin,
        identite,
        &corbeille,
    )
}

/// Ce que ferait [`mettre`] (E4-8, mode simulation) : **les mêmes
/// vérifications**, puis la corbeille qui le recevrait, cherchée sans rien
/// créer. Rien n'est écrit, rien ne bouge.
pub fn simuler(element: &Element, ctx: &Contexte) -> Result<emplacement::Prevue, Blocage> {
    let verifie = verifier(element, ctx)?;
    pas_une_racine(&element.chemin, &verifie)?;
    let prevue = emplacement::prevoir(&element.chemin, verifie.peripherique, &ctx.personnelle)
        .map_err(|e| Blocage::Corbeille(crate::erreur::chaine(&e)))?;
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

/// Numéros (`statfs`) de vfat et d'exFAT.
#[cfg(not(target_os = "macos"))]
const MSDOS: u32 = 0x4d44;
#[cfg(not(target_os = "macos"))]
const EXFAT: u32 = 0x2011_bab0;

/// Ce système de fichiers redonne-t-il de nouveaux numéros d'inode à chaque
/// montage ? vfat et exFAT n'en stockent pas : le noyau en invente tant que
/// le disque est monté. (exFAT par FUSE se présente comme « fuseblk », comme
/// NTFS dont les numéros sont stables : on ne peut pas les distinguer, le
/// message général reste alors.) Les 32 bits bas suffisent (voir
/// `vidage::a_instantanes`).
#[cfg(not(target_os = "macos"))]
fn numeros_instables(type_fs: u32) -> bool {
    matches!(type_fs, MSDOS | EXFAT)
}

/// Le disque du dossier ouvert redonne-t-il de nouveaux numéros à chaque
/// montage ?
#[cfg(not(target_os = "macos"))]
fn numeros_instables_ici(fd: &OwnedFd) -> bool {
    // `i64::from` : `f_type` est `i64` ici, `i32` ou `u32` ailleurs (D-23).
    #[allow(clippy::useless_conversion)]
    rustix::fs::fstatfs(fd).is_ok_and(|s| numeros_instables(i64::from(s.f_type) as u32))
}

/// macOS : d'après le nom du type, les numéros étant propres à Linux.
#[cfg(target_os = "macos")]
fn numeros_instables_ici(fd: &OwnedFd) -> bool {
    rustix::fs::fstatfs(fd).is_ok_and(|s| {
        let nom: String = s
            .f_fstypename
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| *c as u8 as char)
            .collect();
        matches!(nom.as_str(), "msdos" | "exfat")
    })
}

/// Les vérifications de dernière minute, communes à l'exécution et à la
/// simulation : identité (S-4), montages (S-5), programmes (S-9), dépôts
/// git, doublons (S-14). Ne modifie rien.
fn verifier(element: &Element, ctx: &Contexte) -> Result<Verifie, Blocage> {
    disponible(crate::plateforme::corbeille_disponible()).map_err(Blocage::Corbeille)?;
    let chemin = &element.chemin;
    let (Some(parent), Some(nom)) = (chemin.parent(), chemin.file_name()) else {
        return Err(Blocage::Erreur(
            crate::textes::t().chemin_sans_parent().into(),
        ));
    };

    // S-4, chemin : aucun dossier au-dessus ne doit être devenu un lien
    // symbolique (sinon on agirait ailleurs que prévu). Ouvert dossier par
    // dossier : rien ne peut changer entre la vérification et l'ouverture.
    let fd_parent = ouvrir_sans_lien(parent).map_err(|e| match e {
        Errno::NOENT => Blocage::Disparu,
        Errno::NOTDIR | Errno::LOOP => {
            Blocage::Change(crate::textes::t().dossier_du_chemin_lien().into())
        }
        e => Blocage::Erreur(crate::textes::t().ouverture_dossier_impossible(&e.texte())),
    })?;

    // S-4, élément : même système de fichiers, même inode, même nature.
    let infos = match rustix::fs::statat(&fd_parent, nom, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(infos) => infos,
        Err(Errno::NOENT) => return Err(Blocage::Disparu),
        Err(e) => {
            return Err(Blocage::Erreur(
                crate::textes::t().lecture_impossible(&e.texte()),
            ));
        }
    };
    let est_dossier = FileType::from_raw_mode(infos.st_mode) == FileType::Directory;
    if !element.identite.designe(
        crate::plateforme::peripherique(&infos),
        infos.st_ino,
        naissance_lue(&fd_parent, nom),
        || crate::panier::sur_btrfs(&fd_parent),
    ) {
        return Err(if numeros_instables_ici(&fd_parent) {
            Blocage::Remonte
        } else {
            Blocage::Change(crate::textes::t().plus_le_meme_element().into())
        });
    }
    // S-4 renforcé (E4-17) : un inode libéré peut avoir été redonné à un
    // nouvel élément ; sa date de naissance, elle, serait autre.
    if !meme_naissance(&fd_parent, nom, &element.identite) {
        return Err(Blocage::Change(
            crate::textes::t().plus_le_meme_element().into(),
        ));
    }
    if est_dossier != element.est_dossier {
        return Err(Blocage::Change(crate::textes::t().nature_changee().into()));
    }

    // S-6 : un élément protégé apparu dedans depuis l'ajout (Firefox
    // flatpak installé entre-temps dans ~/.var, par exemple).
    if est_dossier && let Some(regle) = ctx.regles.protege_present_dedans(chemin) {
        return Err(Blocage::Panier(Refus::ContientProtege {
            regle: regle.nom().to_string(),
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
    // Une vérification impossible (macOS : `ps` ou `lsof` muet) laisse
    // l'élément en place (choix 4 de D-110).
    let lances =
        verifications::programmes_lances(&element.fermer_avant).map_err(Blocage::Erreur)?;
    if !lances.is_empty() {
        return Err(Blocage::ProgrammesLances(lances));
    }
    let utilisateurs = verifications::programmes_utilisant(chemin).map_err(Blocage::Erreur)?;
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
        peripherique: crate::plateforme::peripherique(&infos),
    })
}

/// Ouvre le dossier `chemin` (absolu) **sans suivre aucun lien** : chaque
/// dossier est ouvert depuis le précédent avec `O_NOFOLLOW`. Un lien dans le
/// chemin donne `NOTDIR` (ou `LOOP`) ; `.` ou `..` aussi, refusés d'office
/// (un chemin d'origine anormal).
///
/// Les dossiers intermédiaires sont ouverts en `O_PATH` (« seulement pour
/// s'y repérer ») : il suffit de pouvoir les traverser, pas de les lire.
pub(crate) fn ouvrir_sans_lien(chemin: &Path) -> Result<OwnedFd, Errno> {
    use std::path::Component;
    let mut composants = chemin.components();
    if composants.next() != Some(Component::RootDir) {
        return Err(Errno::INVAL);
    }
    let mut noms = Vec::new();
    for composant in composants {
        let Component::Normal(nom) = composant else {
            return Err(Errno::NOTDIR);
        };
        noms.push(nom);
    }
    // Le dernier dossier est ouvert en lecture : on y lira et renommera.
    let mode = |dernier: bool| {
        if dernier {
            OFlags::RDONLY
        } else {
            crate::plateforme::REPERE_SEUL
        }
    };
    let mut fd = rustix::fs::open(
        "/",
        mode(noms.is_empty()) | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    for (i, nom) in noms.iter().enumerate() {
        fd = rustix::fs::openat(
            &fd,
            *nom,
            mode(i + 1 == noms.len()) | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
    }
    Ok(fd)
}

/// Un élément sur un autre système de fichiers que son dossier parent en
/// est la racine. Un point de montage est déjà refusé par la table (S-5) :
/// reste la racine d'un sous-volume btrfs non monté à part (AUDIT P-9),
/// dont la corbeille serait en lui. Refusé avant de rien créer ; ce que le
/// noyau ne reconnaît pas comme sous-volume l'est comme un montage.
fn pas_une_racine(chemin: &Path, verifie: &Verifie) -> Result<(), Blocage> {
    use crate::scan::instantanes::{SousVolume, sous_volume};
    let parent = rustix::fs::fstat(&verifie.fd_parent).map_err(|e| Blocage::Erreur(e.texte()))?;
    if crate::plateforme::peripherique(&parent) == verifie.peripherique {
        return Ok(());
    }
    let reconnu = rustix::fs::openat(
        &verifie.fd_parent,
        &verifie.nom,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()
    .and_then(|fd| {
        let infos = rustix::fs::fstat(&fd).ok()?;
        Some(sous_volume(&fd, infos.st_ino))
    });
    Err(match reconnu {
        Some(SousVolume::Ordinaire | SousVolume::Instantane) => Blocage::RacineDeSousVolume,
        _ => Blocage::Montage(chemin.to_path_buf()),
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
///
/// Les vérifications ont pu durer (comparaison octet par octet d'un gros
/// doublon) : l'identité est **revérifiée juste avant le renommage**, et
/// celle de ce qui est arrivé dans la corbeille juste après (AUDIT L1-2).
fn deplacer(
    fd_parent: &OwnedFd,
    nom: &OsStr,
    chemin: &Path,
    identite: Identite,
    corbeille: &Corbeille,
) -> Result<PathBuf, Blocage> {
    let remplace = || Blocage::Change(crate::textes::t().remplace_pendant_verifications().into());
    let mut info = contenu_trashinfo(
        chemin,
        corbeille.racine.as_deref(),
        &crate::date::maintenant_trashinfo(),
    );
    // macOS : l'identité, pour ne jamais prendre pour le sien un élément du
    // Finder arrivé sous le même nom (un renommage garde l'inode).
    if corbeille.seulement_decrits {
        info.push_str(&ligne_identite(identite));
    }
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
                return Err(Blocage::Corbeille(
                    crate::textes::t().ecriture_info_impossible(&e.texte()),
                ));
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
            return Err(Blocage::Corbeille(
                crate::textes::t().ecriture_info_impossible(&e.texte()),
            ));
        }

        if !a_l_identite(fd_parent, nom, identite) {
            annuler_info();
            return Err(remplace());
        }
        match renommer(fd_parent, nom, &corbeille.fichiers, &candidat) {
            Ok(()) if a_l_identite(&corbeille.fichiers, &candidat, identite) => {
                return Ok(corbeille.chemin_fichiers.join(&candidat));
            }
            Ok(()) => {
                // Remplacé dans l'instant entre les deux : on le remet en
                // place. Si c'est impossible, il reste dans la corbeille
                // avec son `.trashinfo`, donc restaurable.
                if renommer(&corbeille.fichiers, &candidat, fd_parent, nom).is_ok() {
                    annuler_info();
                }
                return Err(remplace());
            }
            Err(Errno::EXIST) => {
                annuler_info();
                continue;
            }
            Err(e) => {
                annuler_info();
                return Err(match e {
                    Errno::XDEV => Blocage::AutrePartition,
                    // La raison précise (quel dossier, AUDIT L3-6) : le même
                    // contrôle qu'à la mise au panier, refait maintenant.
                    Errno::ACCESS | Errno::PERM => {
                        let est_dossier = chemin.symlink_metadata().is_ok_and(|m| m.is_dir());
                        Blocage::Panier(
                            crate::panier::admissibilite::verifier_droits(chemin, est_dossier)
                                .unwrap_or_else(|| Refus::PasLesDroits {
                                    raison: crate::textes::t().systeme_refuse_deplacer(
                                        &chemin.parent().unwrap_or(chemin).display().to_string(),
                                    ),
                                }),
                        )
                    }
                    Errno::BUSY => Blocage::Erreur(crate::textes::t().element_occupe().into()),
                    e => Blocage::Erreur(crate::textes::t().deplacement_impossible(&e.texte())),
                });
            }
        }
    }
    Err(Blocage::Corbeille(
        crate::textes::t().aucun_nom_libre().into(),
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

/// La date de naissance de l'entrée `nom` de `parent` est-elle celle de
/// `identite` (E4-17) ? `true` aussi quand on ne peut pas le savoir (D-99,
/// repli) : naissance inconnue au scan, système de fichiers ou noyau qui ne
/// la donne pas maintenant, `statx` absent ; le disque et l'inode, déjà
/// vérifiés, restent alors la garde. `false` si l'entrée a changé d'inode
/// entre les deux lectures.
#[cfg(target_os = "linux")]
pub(super) fn meme_naissance(parent: &OwnedFd, nom: &OsStr, identite: &Identite) -> bool {
    use rustix::fs::StatxFlags;
    let Some(attendue) = identite.naissance else {
        return true;
    };
    let Ok(infos) = rustix::fs::statx(
        parent,
        nom,
        AtFlags::SYMLINK_NOFOLLOW | crate::plateforme::SANS_AUTOMONTAGE,
        StatxFlags::INO | StatxFlags::BTIME,
    ) else {
        return true;
    };
    if infos.stx_ino != identite.inode {
        return false;
    }
    if infos.stx_mask & StatxFlags::BTIME.bits() == 0 {
        return true;
    }
    // Même calcul que `panier::naissance` : secondes × 10⁹ + nanosecondes.
    let lue =
        i128::from(infos.stx_btime.tv_sec) * 1_000_000_000 + i128::from(infos.stx_btime.tv_nsec);
    i64::try_from(lue).ok() == Some(attendue)
}

/// macOS : `stat` donne la date de naissance (`st_birthtime`). Même repli
/// que sous Linux si elle manque.
#[cfg(target_os = "macos")]
pub(super) fn meme_naissance(parent: &OwnedFd, nom: &OsStr, identite: &Identite) -> bool {
    let Some(attendue) = identite.naissance else {
        return true;
    };
    let Ok(infos) = rustix::fs::statat(parent, nom, AtFlags::SYMLINK_NOFOLLOW) else {
        return true;
    };
    if infos.st_ino != identite.inode {
        return false;
    }
    // Même calcul que `panier::naissance` : secondes × 10⁹ + nanosecondes.
    let lue = i128::from(infos.st_birthtime) * 1_000_000_000 + i128::from(infos.st_birthtime_nsec);
    i64::try_from(lue).ok() == Some(attendue)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn meme_naissance(_parent: &OwnedFd, _nom: &OsStr, _identite: &Identite) -> bool {
    true
}

/// La date de naissance de l'entrée `nom`, si le système la donne (même
/// calcul que `panier::naissance`). Sert à reconnaître un élément dont btrfs
/// a changé le numéro de périphérique (AUDIT P-4).
#[cfg(target_os = "linux")]
fn naissance_lue(parent: &OwnedFd, nom: &OsStr) -> Option<i64> {
    use rustix::fs::StatxFlags;
    let infos = rustix::fs::statx(
        parent,
        nom,
        AtFlags::SYMLINK_NOFOLLOW | crate::plateforme::SANS_AUTOMONTAGE,
        StatxFlags::BTIME,
    )
    .ok()?;
    if infos.stx_mask & StatxFlags::BTIME.bits() == 0 {
        return None;
    }
    let lue =
        i128::from(infos.stx_btime.tv_sec) * 1_000_000_000 + i128::from(infos.stx_btime.tv_nsec);
    i64::try_from(lue).ok()
}

/// Ailleurs : seul btrfs (Linux) change de numéro, la naissance ne sert pas.
#[cfg(not(target_os = "linux"))]
fn naissance_lue(_parent: &OwnedFd, _nom: &OsStr) -> Option<i64> {
    None
}

/// L'entrée `nom` de `dossier` a-t-elle cette identité (disque, inode) ?
fn a_l_identite(dossier: &OwnedFd, nom: &OsStr, identite: Identite) -> bool {
    rustix::fs::statat(dossier, nom, AtFlags::SYMLINK_NOFOLLOW).is_ok_and(|i| {
        (crate::plateforme::peripherique(&i), i.st_ino) == (identite.peripherique, identite.inode)
    })
}

/// Longueur maximale d'un nom dans `files/` : `nom.trashinfo` doit tenir
/// dans les 255 octets d'un nom de fichier.
const NOM_MAX: usize = 255 - ".trashinfo".len();

/// Le `n`-ième nom essayé dans la corbeille : `nom`, puis `nom.2`, `nom.3`…
///
/// Un nom trop long (AUDIT L1-7) est raccourci : début du nom, `~`, numéro
/// éventuel, puis l'extension gardée (`très-long-début~.pdf`). Le
/// `.trashinfo` garde le chemin complet : la restauration rend le vrai nom.
fn nom_candidat(nom: &OsStr, n: u32) -> OsString {
    let octets = nom.as_bytes();
    let numero = if n == 1 {
        String::new()
    } else {
        format!(".{n}")
    };
    if octets.len() + numero.len() <= NOM_MAX {
        let mut candidat = octets.to_vec();
        candidat.extend_from_slice(numero.as_bytes());
        return OsString::from_vec(candidat);
    }
    // L'extension : après le dernier point, si elle est courte.
    let extension = match octets.iter().rposition(|&o| o == b'.') {
        Some(i) if i > 0 && octets.len() - i <= 16 => &octets[i..],
        _ => &[][..],
    };
    let place = NOM_MAX - 1 - numero.len() - extension.len();
    let mut fin = place.min(octets.len());
    // Ne pas couper un caractère UTF-8 en deux : on recule tant que l'octet
    // suivant est une « suite » de caractère (10xxxxxx).
    while fin > 0
        && octets
            .get(fin)
            .is_some_and(|&o| o & 0b1100_0000 == 0b1000_0000)
    {
        fin -= 1;
    }
    let mut candidat = octets[..fin].to_vec();
    candidat.push(b'~');
    candidat.extend_from_slice(numero.as_bytes());
    candidat.extend_from_slice(extension);
    OsString::from_vec(candidat)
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

/// La ligne d'identité d'une description macOS :
/// `X-Jdd-Identite=<disque>:<inode>[:<naissance>]` (les clés `X-` sont
/// libres dans ce format). La naissance compte : un inode libéré est vite
/// redonné à un autre fichier (E4-17).
fn ligne_identite(identite: Identite) -> String {
    match identite.naissance {
        Some(n) => format!(
            "X-Jdd-Identite={}:{}:{n}\n",
            identite.peripherique, identite.inode
        ),
        None => format!(
            "X-Jdd-Identite={}:{}\n",
            identite.peripherique, identite.inode
        ),
    }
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
    fn la_corbeille_est_refusee_sur_un_systeme_ou_elle_n_est_pas_ecrite() {
        let _fr = crate::textes::pour_ce_test(crate::textes::Langue::Francais);
        let refus = disponible(false).unwrap_err();
        assert!(refus.contains("macOS"), "{refus}");
        assert!(refus.contains("rien n'a été déplacé"), "{refus}");
        assert_eq!(disponible(true), Ok(()));
    }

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

    use std::os::unix::fs::MetadataExt;
    use tempfile::TempDir;

    #[test]
    fn un_chemin_ordinaire_s_ouvre_sans_lien() {
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir_all(tmp.path().join("a/b")).unwrap();
        let reel = std::fs::canonicalize(tmp.path().join("a/b")).unwrap();

        let fd = ouvrir_sans_lien(&reel).unwrap();

        let attendu = std::fs::metadata(&reel).unwrap();
        assert_eq!(rustix::fs::fstat(&fd).unwrap().st_ino, attendu.ino());
    }

    #[test]
    fn un_lien_dans_le_chemin_est_refuse() {
        let tmp = TempDir::new().unwrap();
        let reel = std::fs::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir(reel.join("vrai")).unwrap();
        std::os::unix::fs::symlink(reel.join("vrai"), reel.join("lien")).unwrap();
        std::fs::create_dir(reel.join("vrai/sous")).unwrap();

        assert_eq!(
            ouvrir_sans_lien(&reel.join("lien")).unwrap_err(),
            Errno::NOTDIR
        );
        assert_eq!(
            ouvrir_sans_lien(&reel.join("lien/sous")).unwrap_err(),
            Errno::NOTDIR
        );
    }

    #[test]
    fn point_point_et_chemin_relatif_sont_refuses() {
        assert!(ouvrir_sans_lien(Path::new("/tmp/../tmp")).is_err());
        assert!(ouvrir_sans_lien(Path::new("tmp")).is_err());
    }

    #[test]
    fn un_element_remplace_pendant_les_verifications_reste_en_place() {
        // L'élément vérifié est remplacé par un autre du même nom avant le
        // renommage (pendant une longue comparaison de doublon, par
        // exemple) : rien ne part, aucun `.trashinfo` ne reste.
        let arbre = TempDir::new().unwrap();
        let donnees = TempDir::new().unwrap();
        let racine = std::fs::canonicalize(arbre.path()).unwrap();
        let chemin = racine.join("video.mkv");
        std::fs::write(&chemin, "vérifiée").unwrap();
        let meta = std::fs::metadata(&chemin).unwrap();
        let identite = Identite::de(&meta);
        let fd_parent = ouvrir_sans_lien(&racine).unwrap();
        let corbeille = emplacement::ouvrir_personnelle(&donnees.path().join("Trash")).unwrap();
        std::fs::rename(&chemin, racine.join("ailleurs.mkv")).unwrap();
        std::fs::write(&chemin, "remplaçante").unwrap();

        let resultat = deplacer(
            &fd_parent,
            OsStr::new("video.mkv"),
            &chemin,
            identite,
            &corbeille,
        );

        assert!(matches!(resultat, Err(Blocage::Change(_))), "{resultat:?}");
        assert_eq!(std::fs::read_to_string(&chemin).unwrap(), "remplaçante");
        let infos: Vec<_> = std::fs::read_dir(donnees.path().join("Trash/info"))
            .unwrap()
            .collect();
        assert!(infos.is_empty(), "pas de .trashinfo orphelin");
    }

    #[test]
    fn les_noms_suivants_sont_numerotes() {
        assert_eq!(nom_candidat(OsStr::new("pip"), 1), "pip");
        assert_eq!(nom_candidat(OsStr::new("pip"), 2), "pip.2");
    }

    #[test]
    fn un_nom_trop_long_est_raccourci_en_gardant_son_extension() {
        let nom = format!("{}.pdf", "r".repeat(250));

        let premier = nom_candidat(OsStr::new(&nom), 1);
        let second = nom_candidat(OsStr::new(&nom), 2);

        assert_eq!(premier.len(), NOM_MAX);
        assert!(premier.to_str().unwrap().ends_with("r~.pdf"));
        assert!(second.len() <= NOM_MAX);
        assert!(second.to_str().unwrap().ends_with("r~.2.pdf"));
    }

    #[test]
    fn un_nom_trop_long_n_est_jamais_coupe_au_milieu_d_un_caractere() {
        // « é » fait deux octets : la coupe tombe forcément sur l'un d'eux.
        for longueur in [130, 131] {
            let nom = "é".repeat(longueur);

            let candidat = nom_candidat(OsStr::new(&nom), 1);

            assert!(candidat.to_str().is_some(), "UTF-8 valide");
            assert!(candidat.len() <= NOM_MAX);
        }
    }

    // Numéros de Linux (macOS reconnaît ces systèmes par leur nom).
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn vfat_et_exfat_redonnent_de_nouveaux_numeros_les_autres_non() {
        assert!(numeros_instables(0x4d44)); // vfat, msdos
        assert!(numeros_instables(0x2011_bab0)); // exFAT
        assert!(!numeros_instables(0xef53)); // ext4
        assert!(!numeros_instables(0x9123_683e)); // btrfs
        assert!(!numeros_instables(0x6573_5546)); // fuseblk (NTFS, exFAT par FUSE)
    }

    #[test]
    fn apres_un_remontage_le_message_dit_quoi_faire() {
        let texte = Blocage::Remonte.explication();

        assert!(texte.contains("clé USB"), "{texte}");
        assert!(
            texte.contains("retirez-le du panier, rescannez son dossier (R"),
            "{texte}"
        );
        assert!(!texte.contains("a changé"), "{texte}");
    }

    // --- macOS, joué sous Linux (D-110) --------------------------------------

    /// Une corbeille « à la macOS » dans un dossier jetable : `.Trash` du
    /// Finder, avec un élément du Finder dedans, et le dossier des
    /// descriptions de jdd.
    struct CorbeilleMac {
        _tmp: TempDir,
        racine: PathBuf,
        trash: PathBuf,
        descriptions: PathBuf,
    }

    impl CorbeilleMac {
        fn nouvelle() -> Self {
            let tmp = TempDir::new().unwrap();
            let racine = std::fs::canonicalize(tmp.path()).unwrap();
            let trash = racine.join("Users/ana/.Trash");
            std::fs::create_dir_all(&trash).unwrap();
            std::fs::write(trash.join("vieux.txt"), "du Finder").unwrap();
            let descriptions = racine.join("donnees/jdd/corbeille-macos");
            let d =
                emplacement::disposition(crate::plateforme::Systeme::Mac, &trash, &descriptions);
            std::fs::create_dir_all(&d.infos).unwrap();
            CorbeilleMac {
                _tmp: tmp,
                racine,
                trash,
                descriptions,
            }
        }

        fn ouvrir(&self) -> Corbeille {
            emplacement::ouvrir_existante_sur(
                crate::plateforme::Systeme::Mac,
                &self.descriptions,
                &self.trash,
                None,
            )
            .unwrap()
        }

        fn lister(&self) -> Vec<contenu::EntreeCorbeille> {
            contenu::lister_sur(
                crate::plateforme::Systeme::Mac,
                &self.descriptions,
                &[contenu::Emplacement {
                    dossier: self.trash.clone(),
                    racine: None,
                }],
            )
        }

        /// Met `nom` (créé dans `Documents/`) à la corbeille.
        fn mettre(&self, nom: &str) -> (PathBuf, Identite, PathBuf) {
            let dossier = self.racine.join("Users/ana/Documents");
            std::fs::create_dir_all(&dossier).unwrap();
            let chemin = dossier.join(nom);
            std::fs::write(&chemin, "à jeter").unwrap();
            let identite = Identite::de(&std::fs::metadata(&chemin).unwrap());
            let arrivee = deplacer(
                &ouvrir_sans_lien(&dossier).unwrap(),
                OsStr::new(nom),
                &chemin,
                identite,
                &self.ouvrir(),
            )
            .unwrap();
            (chemin, identite, arrivee)
        }
    }

    #[test]
    fn macos_l_element_va_dans_la_corbeille_du_finder_avec_son_identite() {
        let mac = CorbeilleMac::nouvelle();

        let (origine, identite, arrivee) = mac.mettre("rapport.pdf");

        // Directement dans `.Trash` (pas de `files/`), visible du Finder.
        assert_eq!(arrivee, mac.trash.join("rapport.pdf"));
        assert!(!origine.exists());
        let entrees = mac.lister();
        assert_eq!(entrees.len(), 1, "l'élément du Finder n'est pas listé");
        assert_eq!(entrees[0].nom, OsStr::new("rapport.pdf"));
        assert_eq!(entrees[0].origine.as_deref(), Some(origine.as_path()));
        assert_eq!(entrees[0].identite.inode, identite.inode);
    }

    #[test]
    fn macos_la_restauration_remet_l_element_et_retire_sa_description() {
        let mac = CorbeilleMac::nouvelle();
        let (origine, _, _) = mac.mettre("rapport.pdf");
        let entree = mac.lister().remove(0);

        let remis =
            contenu::restaurer_sur(crate::plateforme::Systeme::Mac, &mac.descriptions, &entree)
                .unwrap();

        assert_eq!(remis, origine);
        assert_eq!(std::fs::read_to_string(&origine).unwrap(), "à jeter");
        assert!(mac.lister().is_empty());
        assert!(
            mac.trash.join("vieux.txt").exists(),
            "le Finder garde le sien"
        );
    }

    #[test]
    fn macos_un_element_du_finder_arrive_sous_le_meme_nom_n_est_jamais_pris() {
        // Le Finder a vidé la corbeille (la description de jdd reste), puis
        // y a mis un autre « rapport.pdf ».
        let mac = CorbeilleMac::nouvelle();
        let (origine, identite, arrivee) = mac.mettre("rapport.pdf");
        if identite.naissance.is_none() {
            // Sans date de naissance (vieux tmpfs…), un inode redonné tout
            // de suite ne se distingue pas : limite connue (D-99).
            eprintln!("sauté : pas de date de naissance sur ce système de fichiers");
            return;
        }
        let entree = mac.lister().remove(0);
        std::fs::remove_file(&arrivee).unwrap();
        std::fs::write(&arrivee, "celui du Finder").unwrap();

        assert!(mac.lister().is_empty());
        assert!(
            contenu::restaurer_sur(crate::plateforme::Systeme::Mac, &mac.descriptions, &entree)
                .is_err()
        );
        assert!(!origine.exists());
        assert_eq!(
            std::fs::read_to_string(&arrivee).unwrap(),
            "celui du Finder"
        );
    }

    #[test]
    fn macos_vider_ne_supprime_que_l_element_de_jdd() {
        let mac = CorbeilleMac::nouvelle();
        let (_, identite, arrivee) = mac.mettre("rapport.pdf");
        let corbeille = mac.ouvrir();

        vidage::supprimer_selon(&corbeille, OsStr::new("rapport.pdf"), Some(identite), &[])
            .unwrap_or_else(|e| {
                // Hors de l'essai Mac, la corbeille n'est disponible que
                // sous Linux : ce test tourne sous Linux.
                panic!("{e}")
            });

        assert!(!arrivee.exists());
        assert!(mac.lister().is_empty());
        assert_eq!(
            std::fs::read_to_string(mac.trash.join("vieux.txt")).unwrap(),
            "du Finder"
        );
    }
}

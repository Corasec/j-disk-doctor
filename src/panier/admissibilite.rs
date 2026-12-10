//! Ce qui peut entrer dans le panier, et sinon pourquoi.
//!
//! Deux niveaux de vérification :
//! - `refus_immediat` : ce que disent les règles et l'index, sans lire aucun
//!   contenu (seulement, pour un dossier, l'existence des éléments protégés
//!   qu'il pourrait contenir). Assez rapide pour décider à chaque affichage
//!   si une ligne a une case à cocher.
//! - `verifier_droits` et `probleme_depot` : interrogent le disque et `git`,
//!   au moment de l'ajout seulement.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::Identite;
use crate::regles::{Correspondance, Methode, Regle, Regles};
use crate::risque::Risque;

/// La raison pour laquelle un élément ne peut pas aller au panier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    /// Couvert par une règle protégée.
    Protege { regle: String },
    /// Contient un élément protégé (règle S-6).
    ContientProtege { regle: String },
    /// Une partie de l'historique d'un dépôt git (`.git/objects`…) : la
    /// retirer abîmerait le dépôt (AUDIT A-2). `.git` entier reste possible.
    DansHistoriqueGit,
    /// Une partition entière.
    Partition,
    /// Le résumé des petits fichiers d'un dossier.
    PetitsFichiers,
    /// La règle impose sa commande officielle (`x` la lance).
    CommandeOfficielle { commande: String },
    /// Une zone tenue par un gestionnaire de logiciels (Flatpak, Nix…) :
    /// on désinstalle par lui, jamais à la main (S-13).
    ADesinstaller { regle: String },
    /// Des fichiers d'un paquet installé (S-13) : le chemin lui-même
    /// (`dossier` faux) ou des fichiers à l'intérieur. `paquets` : leurs
    /// noms, en clair.
    Paquet { paquets: String, dossier: bool },
    /// Vous n'avez pas les droits pour le déplacer.
    PasLesDroits { raison: String },
    /// Il n'existe plus sur le disque.
    Disparu,
    /// Le dépôt git qui le contient, ou un dépôt à l'intérieur, a du travail
    /// qui n'existe nulle part ailleurs (E4-4, AUDIT D-1).
    DepotGit { depot: PathBuf, raison: String },
    /// `git` n'est pas installé : les dépôts ne peuvent pas être vérifiés.
    GitIntrouvable,
    /// L'index n'a pas pu être lu.
    Index(String),
}

impl Refus {
    /// Une phrase pour l'utilisateur.
    pub fn explication(&self) -> String {
        match self {
            Refus::Protege { regle } => format!("protégé ({regle}) : jamais proposé au nettoyage"),
            Refus::ContientProtege { regle } => {
                format!(
                    "contient un élément protégé ({regle}) : choisissez plutôt ses sous-dossiers"
                )
            }
            Refus::DansHistoriqueGit => "fait partie de l'historique d'un dépôt git : en retirer \
                 une partie abîmerait le dépôt (git gc le compacte ; .git entier peut partir)"
                .into(),
            Refus::Partition => "une partition entière ne va pas au panier".into(),
            Refus::PetitsFichiers => {
                "les petits fichiers ne se choisissent pas un par un : prenez leur dossier".into()
            }
            Refus::CommandeOfficielle { commande } => {
                format!("se nettoie avec sa commande officielle ({commande}) : touche x")
            }
            Refus::ADesinstaller { regle } => format!(
                "tenu par un gestionnaire de logiciels ({regle}) : on désinstalle par lui, \
                 jamais à la main"
            ),
            Refus::Paquet {
                paquets,
                dossier: false,
            } => format!(
                "appartient au paquet {paquets} : se désinstalle par l'onglet 9 Applis, jamais \
                 à la main"
            ),
            Refus::Paquet {
                paquets,
                dossier: true,
            } => format!(
                "contient des fichiers du paquet {paquets} : un paquet se désinstalle par \
                 l'onglet 9 Applis, jamais à la main"
            ),
            Refus::PasLesDroits { raison } => format!("droits insuffisants : {raison}"),
            Refus::Disparu => "n'existe plus sur le disque : relancez un scan".into(),
            Refus::DepotGit { depot, raison } => {
                let home = crate::regles::Environnement::actuel().map(|e| e.home);
                format!(
                    "dépôt git {} : {raison}",
                    crate::format::abreger(depot, home.as_deref())
                )
            }
            Refus::GitIntrouvable => {
                "dans un dépôt git ou en contient un, mais git est introuvable pour le vérifier"
                    .into()
            }
            Refus::Index(erreur) => format!("lecture de l'index impossible : {erreur}"),
        }
    }
}

/// Ce qu'on sait d'un élément sans toucher au disque.
#[derive(Debug, Clone, Copy)]
pub struct Contexte<'a> {
    pub est_partition: bool,
    pub est_petits_fichiers: bool,
    /// La règle qui s'applique (exacte ou héritée).
    pub regle: Option<Correspondance<'a>>,
    /// Une règle protégée qui désigne quelque chose à l'intérieur.
    pub protege_dedans: Option<&'a Regle>,
    /// À l'intérieur d'un dossier `.git` (pas `.git` lui-même).
    pub dans_git: bool,
}

/// Ce qu'on propose d'ajouter au panier, quel que soit l'onglet d'où on vient
/// (Explorateur, Gros fichiers, Caches).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidat {
    pub chemin: PathBuf,
    /// Identité notée au scan ; absente pour la ligne des petits fichiers.
    pub identite: Option<Identite>,
    pub taille: u64,
    pub est_dossier: bool,
    /// Identifiant du dossier dans l'index, pour y chercher les dépôts git.
    pub id_dossier: Option<i64>,
    pub est_partition: bool,
    pub est_petits_fichiers: bool,
}

impl Candidat {
    /// Le refus qui se décide sans lire de contenu (règles, nature, et un
    /// élément protégé présent dedans, AUDIT A-4).
    pub fn refus_immediat(&self, regles: &Regles) -> Option<Refus> {
        refus_immediat(&Contexte {
            est_partition: self.est_partition,
            est_petits_fichiers: self.est_petits_fichiers,
            regle: regles.pour(&self.chemin),
            protege_dedans: if self.est_dossier {
                regles.protege_present_dedans(&self.chemin)
            } else {
                None
            },
            dans_git: crate::dev::projets::dans_historique_git(&self.chemin)
                .is_some_and(|(_, exact)| !exact),
        })
    }
}

/// Le refus qui se décide sans lire de contenu, s'il y en a un.
pub fn refus_immediat(c: &Contexte) -> Option<Refus> {
    if c.est_partition {
        return Some(Refus::Partition);
    }
    if c.est_petits_fichiers {
        return Some(Refus::PetitsFichiers);
    }
    if c.dans_git {
        return Some(Refus::DansHistoriqueGit);
    }
    if let Some(correspondance) = c.regle {
        let regle = correspondance.regle;
        // Avant « protégé » : une zone à désinstaller l'est souvent aussi,
        // et ce message dit quoi faire.
        if regle.methode == Methode::Desinstaller {
            return Some(Refus::ADesinstaller {
                regle: regle.nom.clone(),
            });
        }
        if regle.risque == Risque::Protege {
            return Some(Refus::Protege {
                regle: regle.nom.clone(),
            });
        }
        // Une règle à commande s'applique aussi à son contenu : les modules Go,
        // par exemple, sont en lecture seule jusque dans leurs sous-dossiers.
        match regle.methode {
            Methode::Commande => {
                return Some(Refus::CommandeOfficielle {
                    commande: crate::commande::texte_shell(&regle.commande),
                });
            }
            Methode::Desinstaller | Methode::Corbeille => {}
        }
    }
    c.protege_dedans.map(|regle| Refus::ContientProtege {
        regle: regle.nom.clone(),
    })
}

/// Vérifie qu'on a le droit de déplacer cet élément vers la corbeille.
///
/// Déplacer demande de pouvoir modifier le dossier parent. Pour un dossier
/// déplacé ailleurs, il faut aussi pouvoir le modifier lui-même (son entrée
/// `..` change). Un dossier parent « collant » (sticky bit, comme `/tmp`)
/// n'autorise à déplacer que ce qui nous appartient.
pub fn verifier_droits(chemin: &Path, est_dossier: bool) -> Option<Refus> {
    use rustix::fs::Access;
    use std::os::unix::fs::MetadataExt;

    let Ok(infos) = std::fs::symlink_metadata(chemin) else {
        return Some(Refus::Disparu);
    };
    let Some(parent) = chemin.parent() else {
        return Some(Refus::Partition);
    };
    let refus = |raison: String| Some(Refus::PasLesDroits { raison });

    if rustix::fs::access(parent, Access::WRITE_OK | Access::EXEC_OK).is_err() {
        return refus(format!(
            "le dossier {} n'est pas modifiable par vous",
            parent.display()
        ));
    }
    let moi = rustix::process::geteuid().as_raw();
    if let Ok(infos_parent) = std::fs::metadata(parent)
        && infos_parent.mode() & 0o1000 != 0
        && infos.uid() != moi
        && infos_parent.uid() != moi
    {
        return refus(format!(
            "{} est un dossier partagé : seul le propriétaire peut déplacer cet élément",
            parent.display()
        ));
    }
    if est_dossier && infos.is_dir() && rustix::fs::access(chemin, Access::WRITE_OK).is_err() {
        return refus("ce dossier n'est pas modifiable par vous".into());
    }
    None
}

/// Vérifie qu'un dépôt git n'a pas de travail qui n'existe nulle part ailleurs :
/// modifications non commitées, fichiers non suivis, stash, branche jamais
/// poussée, commits non poussés.
///
/// `git` est lancé en lecture seule (`--no-optional-locks`) et sans
/// surveillance de fichiers (`core.fsmonitor=false`, qui peut lancer une
/// commande définie dans la configuration du dépôt). Un dépôt qui appartient
/// à quelqu'un d'autre n'est pas examiné du tout : il est refusé.
pub fn probleme_depot(depot: &Path) -> Option<Refus> {
    if let Err(refus) = verifier_proprietaire(depot) {
        return Some(refus);
    }
    // `examiner` renvoie `Ok(Some(raison))` s'il y a du travail à perdre,
    // `Ok(None)` si tout est en sécurité, `Err` si git n'a pas pu répondre.
    match examiner(depot) {
        Ok(None) => None,
        Ok(Some(raison)) => Some(Refus::DepotGit {
            depot: depot.to_path_buf(),
            raison,
        }),
        Err(refus) => Some(refus),
    }
}

/// Un dépôt qui appartient à quelqu'un d'autre n'est pas examiné : git
/// pourrait y lancer des commandes de sa configuration.
fn verifier_proprietaire(depot: &Path) -> Result<(), Refus> {
    use std::os::unix::fs::MetadataExt;

    match std::fs::metadata(depot) {
        Ok(infos) if infos.uid() == rustix::process::geteuid().as_raw() => Ok(()),
        Ok(_) => Err(Refus::DepotGit {
            depot: depot.to_path_buf(),
            raison: "appartient à un autre utilisateur, impossible à vérifier".into(),
        }),
        Err(_) => Err(Refus::Disparu),
    }
}

/// Le dépôt git qui contient `chemin` : le plus proche de ses dossiers
/// parents qui a une entrée `.git` (dossier, ou fichier pour un worktree ou
/// un sous-module). `chemin` lui-même ne compte pas : un dépôt *dans*
/// l'élément se cherche dans l'index (`Index::depots_git`).
pub fn depot_contenant(chemin: &Path) -> Option<PathBuf> {
    // `skip(1)` : `ancestors` commence par le chemin lui-même.
    chemin
        .ancestors()
        .skip(1)
        .find(|parent| std::fs::symlink_metadata(parent.join(".git")).is_ok())
        .map(Path::to_path_buf)
}

/// Ce que permet le dépôt qui contient un élément (AUDIT D-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepotContenant {
    /// Aucun dépôt au-dessus de l'élément.
    Aucun,
    /// Ignoré par git, sans fichier suivi dedans : il part quel que soit
    /// l'état du dépôt, car il ne contient aucun travail. `avertissement` :
    /// le dépôt a du travail non poussé (le code, lui, reste en place).
    Ignore {
        depot: PathBuf,
        avertissement: Option<String>,
    },
    /// Le dépôt est propre et poussé ; à revérifier avant la corbeille.
    Propre(PathBuf),
}

/// La règle git unique du panier, pour le dépôt qui contient `chemin` :
/// un élément ignoré par git et sans fichier suivi passe toujours ; sinon,
/// le dépôt doit être propre et poussé. Git muet, ou dépôt d'un autre
/// utilisateur : refusé.
pub fn verifier_depot_contenant(chemin: &Path) -> Result<DepotContenant, Refus> {
    let Some(depot) = depot_contenant(chemin) else {
        return Ok(DepotContenant::Aucun);
    };
    verifier_proprietaire(&depot)?;
    if ignore_sans_suivi(&depot, chemin)? {
        // L'état du dépôt ne décide plus rien : il sert seulement à prévenir.
        // `.ok().flatten()` : `Result<Option<_>>` vers `Option<_>`, une
        // erreur de git comptant comme « rien à signaler ».
        let avertissement = examiner(&depot).ok().flatten().map(|raison| {
            format!(
                "Ignoré par git dans {} ({raison}) : le code reste",
                crate::format::nom_affichable(
                    &depot.file_name().unwrap_or_default().to_string_lossy()
                )
            )
        });
        return Ok(DepotContenant::Ignore {
            depot,
            avertissement,
        });
    }
    match probleme_depot(&depot) {
        Some(refus) => Err(refus),
        None => Ok(DepotContenant::Propre(depot)),
    }
}

/// `chemin`, dans `depot`, est-il ignoré par git (`git check-ignore`) sans
/// contenir aucun fichier suivi (`git ls-files`) ? Un fichier suivi reste
/// suivi même s'il correspond à une règle d'ignorance (ajouté avec `-f`).
pub fn ignore_sans_suivi(depot: &Path, chemin: &Path) -> Result<bool, Refus> {
    let Ok(relatif) = chemin.strip_prefix(depot) else {
        return Ok(false);
    };
    let relatif = relatif.to_string_lossy();
    let sortie = lancer_git(depot, &["check-ignore", "-q", "--", &relatif])?;
    // `check-ignore` : 0 ignoré, 1 pas ignoré, autre chose une erreur.
    match sortie.status.code() {
        Some(0) => {}
        Some(1) => return Ok(false),
        _ => return Err(echec_git(depot, &sortie)),
    }
    let suivis = git(depot, &["ls-files", "--", &relatif])?;
    Ok(suivis.trim().is_empty())
}

/// Interroge git sur le dépôt. L'opérateur `?` arrête la fonction à la
/// première commande qui échoue.
fn examiner(depot: &Path) -> Result<Option<String>, Refus> {
    let pluriel = |n: usize| crate::format::pluriel(n);

    let modifies = git(depot, &["status", "--porcelain"])?.lines().count();
    if modifies > 0 {
        let s = pluriel(modifies);
        return Ok(Some(format!(
            "{modifies} fichier{s} modifié{s} ou non suivi{s}, non commité{s}"
        )));
    }
    let stash = git(depot, &["stash", "list"])?.lines().count();
    if stash > 0 {
        return Ok(Some(format!(
            "{stash} modification{s} mise{s} de côté (stash)",
            s = pluriel(stash)
        )));
    }
    let branches = git(
        depot,
        &[
            "for-each-ref",
            "--format=%(refname:short)\t%(upstream:short)\t%(upstream:track)",
            "refs/heads",
        ],
    )?;
    for ligne in branches.lines() {
        let mut champs = ligne.split('\t');
        let branche = champs.next().unwrap_or_default();
        let amont = champs.next().unwrap_or_default();
        let suivi = champs.next().unwrap_or_default();
        if amont.is_empty() {
            return Ok(Some(format!("branche « {branche} » jamais poussée")));
        }
        if suivi.contains("ahead") {
            return Ok(Some(format!("branche « {branche} » : commits non poussés")));
        }
    }
    Ok(None)
}

/// Lance une commande git en lecture seule dans le dépôt et renvoie sa sortie.
pub(crate) fn git(depot: &Path, arguments: &[&str]) -> Result<String, Refus> {
    let sortie = lancer_git(depot, arguments)?;
    if !sortie.status.success() {
        return Err(echec_git(depot, &sortie));
    }
    Ok(String::from_utf8_lossy(&sortie.stdout).into_owned())
}

/// Lance git en lecture seule, sans juger son code de sortie (certaines
/// commandes, comme `check-ignore`, répondent par lui).
///
/// Avec un délai ([`DELAI_GIT`], AUDIT L8-2) : un dépôt immense ou un disque
/// réseau coupé ne fige plus l'interface, qui attend git pendant l'ajout au
/// panier.
fn lancer_git(depot: &Path, arguments: &[&str]) -> Result<std::process::Output, Refus> {
    lancer_git_avec(Path::new("git"), DELAI_GIT, depot, arguments)
}

/// [`lancer_git`], avec le programme et le délai (pour les tests).
fn lancer_git_avec(
    programme: &Path,
    delai: std::time::Duration,
    depot: &Path,
    arguments: &[&str],
) -> Result<std::process::Output, Refus> {
    use crate::externe::{Echec, interroger};
    let mut commande = Command::new(programme);
    commande
        .arg("-C")
        .arg(depot)
        .args(["-c", "core.fsmonitor=false", "--no-optional-locks"])
        .args(arguments)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C");
    match interroger(&mut commande, delai) {
        Ok(s) => Ok(std::process::Output {
            status: s.statut,
            stdout: s.sortie,
            stderr: s.erreurs,
        }),
        Err(Echec::Lancement(erreur)) if erreur.kind() == std::io::ErrorKind::NotFound => {
            Err(Refus::GitIntrouvable)
        }
        Err(Echec::Lancement(erreur)) => Err(Refus::DepotGit {
            depot: depot.to_path_buf(),
            raison: format!("git n'a pas pu être lancé ({})", crate::erreur::io(&erreur)),
        }),
        Err(Echec::Delai) => Err(Refus::DepotGit {
            depot: depot.to_path_buf(),
            raison: format!(
                "git ne répond pas après {} s (dépôt très gros, ou disque réseau lent ?) : \
                 impossible à vérifier, laissé de côté",
                delai.as_secs()
            ),
        }),
    }
}

/// Le temps laissé à chaque commande git (D-L8 : 30 s ; un `git status`
/// d'un très gros dépôt peut prendre une dizaine de secondes).
const DELAI_GIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Le refus quand git a répondu par une erreur : sa première ligne.
fn echec_git(depot: &Path, sortie: &std::process::Output) -> Refus {
    let message = String::from_utf8_lossy(&sortie.stderr);
    Refus::DepotGit {
        depot: depot.to_path_buf(),
        raison: format!(
            "vérification impossible ({})",
            message.lines().next().unwrap_or("erreur de git")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regles::{Environnement, Regles, analyser};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn un_git_qui_ne_repond_pas_est_abandonne_avec_un_refus_clair() {
        // Préparer : un faux git qui ne rend pas la main
        let dossier = TempDir::new().unwrap();
        let faux = dossier.path().join("git");
        fs::write(&faux, "#!/bin/sh\nexec sleep 30\n").unwrap();
        fs::set_permissions(&faux, fs::Permissions::from_mode(0o755)).unwrap();
        let debut = std::time::Instant::now();

        // Agir
        let refus = lancer_git_avec(
            &faux,
            std::time::Duration::from_secs(1),
            dossier.path(),
            &["status", "--porcelain"],
        )
        .unwrap_err();

        // Vérifier : abandonné au bout du délai, et le refus le dit
        assert!(debut.elapsed() < std::time::Duration::from_secs(10));
        let explication = refus.explication();
        assert!(
            explication.contains("git ne répond pas après 1 s"),
            "{explication}"
        );
    }

    fn regles(texte: &str) -> Regles {
        let env = Environnement::depuis(Path::new("/home/ana"), |_| None);
        let mut r = Regles::default();
        r.ajouter(analyser(texte, "test.toml", &env).unwrap());
        r
    }

    const REGLES: &str = r#"
[[regle]]
id = "cles"
nom = "Clés SSH"
famille = "Perso"
chemins = ["~/.ssh"]
risque = "protege"
c_est_quoi = "x"

[[regle]]
id = "go"
nom = "Modules Go"
famille = "Dev"
chemins = ["~/go/pkg/mod"]
risque = "regenerable"
c_est_quoi = "x"
methode = "commande"
commande = ["go", "clean", "-modcache"]
"#;

    fn contexte<'a>(r: &'a Regles, chemin: &str) -> Contexte<'a> {
        Contexte {
            est_partition: false,
            est_petits_fichiers: false,
            regle: r.pour(Path::new(chemin)),
            protege_dedans: r.protege_a_l_interieur(Path::new(chemin)),
            dans_git: false,
        }
    }

    // --- Refus sans toucher au disque ---------------------------------------------

    #[test]
    fn un_element_protege_ou_son_contenu_est_refuse() {
        let r = regles(REGLES);
        assert!(matches!(
            refus_immediat(&contexte(&r, "/home/ana/.ssh")),
            Some(Refus::Protege { .. })
        ));
        assert!(matches!(
            refus_immediat(&contexte(&r, "/home/ana/.ssh/id_ed25519")),
            Some(Refus::Protege { .. })
        ));
    }

    #[test]
    fn un_dossier_qui_contient_un_protege_est_refuse() {
        let r = regles(REGLES);
        let refus = refus_immediat(&contexte(&r, "/home/ana")).unwrap();
        assert_eq!(
            refus,
            Refus::ContientProtege {
                regle: "Clés SSH".into()
            }
        );
    }

    #[test]
    fn une_regle_a_commande_officielle_est_refusee_jusque_dans_son_contenu() {
        let r = regles(REGLES);
        for chemin in ["/home/ana/go/pkg/mod", "/home/ana/go/pkg/mod/github.com/x"] {
            assert!(
                matches!(
                    refus_immediat(&contexte(&r, chemin)),
                    Some(Refus::CommandeOfficielle { .. })
                ),
                "{chemin}"
            );
        }
    }

    #[test]
    fn partition_et_petits_fichiers_sont_refuses() {
        let r = Regles::default();
        let mut c = contexte(&r, "/data");
        c.est_partition = true;
        assert_eq!(refus_immediat(&c), Some(Refus::Partition));

        let mut c = contexte(&r, "/data/x");
        c.est_petits_fichiers = true;
        assert_eq!(refus_immediat(&c), Some(Refus::PetitsFichiers));
    }

    #[test]
    fn un_element_ordinaire_est_accepte() {
        let r = regles(REGLES);
        assert_eq!(refus_immediat(&contexte(&r, "/home/ana/Videos")), None);
    }

    // --- Droits sur le disque ---------------------------------------------------------

    /// Remet les droits d'origine à la fin du test, même s'il échoue
    /// (sinon le dossier temporaire ne pourrait pas être supprimé).
    struct RestaurerDroits(PathBuf);
    impl Drop for RestaurerDroits {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    #[test]
    fn un_element_de_mon_dossier_peut_etre_deplace() {
        let tmp = TempDir::new().unwrap();
        let dossier = tmp.path().join("a");
        fs::create_dir(&dossier).unwrap();

        assert_eq!(verifier_droits(&dossier, true), None);
    }

    #[test]
    fn un_element_dans_un_dossier_en_lecture_seule_est_refuse() {
        let tmp = TempDir::new().unwrap();
        let parent = tmp.path().join("lecture-seule");
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join("f"), b"x").unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).unwrap();
        let _garde = RestaurerDroits(parent.clone());

        let refus = verifier_droits(&parent.join("f"), false);

        assert!(
            matches!(refus, Some(Refus::PasLesDroits { .. })),
            "{refus:?}"
        );
    }

    #[test]
    fn un_dossier_en_lecture_seule_ne_peut_pas_etre_deplace() {
        let tmp = TempDir::new().unwrap();
        let dossier = tmp.path().join("verrouille");
        fs::create_dir(&dossier).unwrap();
        fs::set_permissions(&dossier, fs::Permissions::from_mode(0o555)).unwrap();
        let _garde = RestaurerDroits(dossier.clone());

        assert!(matches!(
            verifier_droits(&dossier, true),
            Some(Refus::PasLesDroits { .. })
        ));
    }

    #[test]
    fn un_element_disparu_est_signale() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(
            verifier_droits(&tmp.path().join("absent"), false),
            Some(Refus::Disparu)
        );
    }

    // --- Dépôts git -------------------------------------------------------------------

    /// Lance git dans un dossier de test (avec une identité de test).
    fn git(dossier: &Path, arguments: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dossier)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(["-c", "init.defaultBranch=main"])
            .args(arguments)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {arguments:?}");
    }

    fn git_present() -> bool {
        Command::new("git").arg("--version").output().is_ok()
    }

    /// Un dépôt avec un commit, poussé vers un dépôt « distant » local.
    fn depot_pousse(tmp: &TempDir) -> PathBuf {
        let distant = tmp.path().join("distant.git");
        let depot = tmp.path().join("depot");
        fs::create_dir(&distant).unwrap();
        fs::create_dir(&depot).unwrap();
        git(&distant, &["init", "--bare"]);
        git(&depot, &["init"]);
        fs::write(depot.join("a.txt"), "a").unwrap();
        git(&depot, &["add", "."]);
        git(&depot, &["commit", "-m", "premier"]);
        git(
            &depot,
            &["remote", "add", "origin", distant.to_str().unwrap()],
        );
        git(&depot, &["push", "-u", "origin", "main"]);
        depot
    }

    #[test]
    fn un_depot_propre_et_pousse_est_accepte() {
        if !git_present() {
            return;
        }
        let tmp = TempDir::new().unwrap();
        let depot = depot_pousse(&tmp);

        assert_eq!(probleme_depot(&depot), None);
    }

    #[test]
    fn un_depot_avec_des_modifications_non_commitees_est_refuse() {
        if !git_present() {
            return;
        }
        let tmp = TempDir::new().unwrap();
        let depot = depot_pousse(&tmp);
        fs::write(depot.join("nouveau.txt"), "travail en cours").unwrap();

        let refus = probleme_depot(&depot).unwrap();

        assert!(refus.explication().contains("non commité"), "{refus:?}");
    }

    #[test]
    fn un_depot_avec_des_commits_non_pousses_est_refuse() {
        if !git_present() {
            return;
        }
        let tmp = TempDir::new().unwrap();
        let depot = depot_pousse(&tmp);
        fs::write(depot.join("a.txt"), "modifié").unwrap();
        git(&depot, &["commit", "-am", "local seulement"]);

        let refus = probleme_depot(&depot).unwrap();

        assert!(refus.explication().contains("non poussés"), "{refus:?}");
    }

    #[test]
    fn un_depot_sans_distant_est_refuse() {
        if !git_present() {
            return;
        }
        let tmp = TempDir::new().unwrap();
        let depot = tmp.path().join("local");
        fs::create_dir(&depot).unwrap();
        git(&depot, &["init"]);
        fs::write(depot.join("a.txt"), "a").unwrap();
        git(&depot, &["add", "."]);
        git(&depot, &["commit", "-m", "premier"]);

        let refus = probleme_depot(&depot).unwrap();

        assert!(refus.explication().contains("jamais poussée"), "{refus:?}");
    }

    #[test]
    fn un_depot_avec_un_stash_est_refuse() {
        if !git_present() {
            return;
        }
        let tmp = TempDir::new().unwrap();
        let depot = depot_pousse(&tmp);
        fs::write(depot.join("a.txt"), "de côté").unwrap();
        git(&depot, &["stash"]);

        let refus = probleme_depot(&depot).unwrap();

        assert!(refus.explication().contains("stash"), "{refus:?}");
    }

    // --- Le dépôt qui contient un élément (AUDIT D-1) ---------------------------------

    #[test]
    fn le_depot_le_plus_proche_au_dessus_de_l_element_le_contient() {
        // Un dépôt rangé dans un autre (sous-module) : le plus proche compte.
        let tmp = TempDir::new().unwrap();
        let externe = tmp.path().join("projet-a");
        let interne = externe.join("vendor/lib");
        fs::create_dir_all(externe.join(".git")).unwrap();
        fs::create_dir_all(interne.join("src")).unwrap();
        // Un sous-module ou un worktree a un fichier `.git`, pas un dossier.
        fs::write(interne.join(".git"), "gitdir: ../../.git/modules/lib").unwrap();

        assert_eq!(depot_contenant(&interne.join("src")), Some(interne.clone()));
        assert_eq!(depot_contenant(&interne), Some(externe.clone()));
        assert_eq!(depot_contenant(&externe), None, "lui-même ne compte pas");
    }

    #[test]
    fn hors_de_tout_depot_rien_ne_le_contient() {
        let tmp = TempDir::new().unwrap();
        let dossier = tmp.path().join("Documents");
        fs::create_dir(&dossier).unwrap();

        assert_eq!(
            verifier_depot_contenant(&dossier),
            Ok(DepotContenant::Aucun)
        );
    }
}

//! Parcours d'une arborescence en parallèle (décision D-19).
//!
//! Principe : `scanner_dossier` lit un dossier, compte ses fichiers, puis se
//! rappelle elle-même sur chaque sous-dossier. Ces appels sont confiés à
//! `rayon`, qui les répartit sur tous les cœurs : un cœur libre « vole » le
//! travail en attente d'un autre. Chaque appel renvoie l'arbre complet de son
//! sous-dossier, donc les totaux remontent naturellement, sans verrou.
//!
//! Garanties :
//! - **lecture seule** : on liste des dossiers et on lit des métadonnées,
//!   on n'ouvre aucun fichier et on n'écrit rien ;
//! - les **liens symboliques ne sont jamais suivis** (pas de boucle possible) ;
//! - un **point de montage n'est jamais franchi** : on le note et on s'arrête ;
//! - un fichier à plusieurs noms (**lien physique**) n'est compté qu'une fois.

use super::exclusions::Exclusions;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rayon::prelude::*;

use super::arbre::{Dossier, Fichier, SEUIL_TYPES, Totaux};
use super::progression::Progression;
use crate::types::TypeFichier;

/// Seuil par défaut à partir duquel un fichier est enregistré individuellement.
pub const SEUIL_GROS_FICHIER: u64 = 1024 * 1024;

/// Taille de pile des fils de travail. Le parcours est récursif : une pile
/// généreuse permet de descendre dans des arborescences très profondes.
const PILE_PAR_FIL: usize = 64 * 1024 * 1024;

/// Réglages d'un parcours.
#[derive(Debug, Clone)]
pub struct Options {
    /// Taille sur disque à partir de laquelle un fichier est « gros ».
    pub seuil_gros_fichier: u64,
    /// Points de montage où le parcours doit s'arrêter.
    pub points_de_montage: HashSet<PathBuf>,
    /// Dossiers à ne pas parcourir (E1-9).
    pub exclusions: Exclusions,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seuil_gros_fichier: SEUIL_GROS_FICHIER,
            points_de_montage: HashSet::new(),
            exclusions: Exclusions::default(),
        }
    }
}

/// Un endroit qui n'a pas pu être lu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Illisible {
    pub chemin: PathBuf,
    pub raison: String,
}

/// Le résultat d'un parcours.
#[derive(Debug)]
pub struct Rapport {
    pub chemin: PathBuf,
    pub racine: Dossier,
    pub illisibles: Vec<Illisible>,
    /// Points de montage rencontrés et non franchis.
    pub montages_croises: Vec<PathBuf>,
    /// Dossiers exclus rencontrés, donc non parcourus (E1-9).
    pub exclus: Vec<PathBuf>,
    /// Instantanés non montés rencontrés, non parcourus (AUDIT P-3).
    pub instantanes: Vec<PathBuf>,
    /// Le parcours a été arrêté avant la fin : les totaux sont incomplets.
    pub interrompu: bool,
}

impl Rapport {
    /// Le rapport d'une racine qu'on n'a pas pu parcourir du tout : un
    /// dossier vide marqué illisible, avec la raison. Son identité (0, 0) ne
    /// correspond à rien sur le disque : aucune action ne pourra le viser
    /// (règle S-4).
    pub fn illisible(racine: &Path, erreur: &io::Error) -> Self {
        Rapport {
            chemin: racine.to_path_buf(),
            racine: Dossier {
                nom: racine.as_os_str().into(),
                illisible: true,
                ..Dossier::default()
            },
            illisibles: vec![Illisible {
                chemin: racine.to_path_buf(),
                raison: raison(erreur),
            }],
            montages_croises: Vec::new(),
            exclus: Vec::new(),
            instantanes: Vec::new(),
            interrompu: false,
        }
    }
}

/// La raison d'une lecture impossible, en clair.
fn raison(erreur: &io::Error) -> String {
    match erreur.kind() {
        io::ErrorKind::PermissionDenied => crate::textes::t().acces_refuse().to_string(),
        _ => crate::erreur::io(erreur),
    }
}

/// Ce que partagent tous les fils pendant un parcours.
struct Contexte<'a> {
    options: &'a Options,
    progression: &'a Progression,
    /// Fichiers à plusieurs noms déjà comptés : (périphérique, inode).
    deja_comptes: Mutex<HashSet<(u64, u64)>>,
    illisibles: Mutex<Vec<Illisible>>,
    montages_croises: Mutex<Vec<PathBuf>>,
    exclus: Mutex<Vec<PathBuf>>,
    instantanes: Mutex<Vec<PathBuf>>,
}

/// Parcourt `racine` et tout ce qu'elle contient.
pub fn scanner(racine: &Path, options: &Options, progression: &Progression) -> io::Result<Rapport> {
    // `symlink_metadata` lit les informations du chemin lui-même, sans suivre
    // un éventuel lien symbolique.
    let meta = fs::symlink_metadata(racine)?;
    if !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            crate::textes::t().pas_un_dossier(&racine.display().to_string()),
        ));
    }

    let ctx = Contexte {
        options,
        progression,
        deja_comptes: Mutex::new(HashSet::new()),
        illisibles: Mutex::new(Vec::new()),
        montages_croises: Mutex::new(Vec::new()),
        exclus: Mutex::new(Vec::new()),
        instantanes: Mutex::new(Vec::new()),
    };

    let pool = rayon::ThreadPoolBuilder::new()
        .stack_size(PILE_PAR_FIL)
        .build()
        .map_err(io::Error::other)?;
    let racine_scannee =
        pool.install(|| scanner_dossier(racine, racine.as_os_str().into(), &meta, &ctx));

    // `into_inner` récupère le contenu du `Mutex` : plus personne ne l'utilise.
    // `unwrap_or_else(|e| e.into_inner())` : même si un fil avait planté en
    // tenant le verrou, on récupère quand même les données.
    let mut illisibles = ctx
        .illisibles
        .into_inner()
        .unwrap_or_else(|e| e.into_inner());
    let mut montages_croises = ctx
        .montages_croises
        .into_inner()
        .unwrap_or_else(|e| e.into_inner());
    let mut exclus = ctx.exclus.into_inner().unwrap_or_else(|e| e.into_inner());
    let mut instantanes = ctx
        .instantanes
        .into_inner()
        .unwrap_or_else(|e| e.into_inner());
    illisibles.sort_by(|a, b| a.chemin.cmp(&b.chemin));
    montages_croises.sort();
    exclus.sort();
    instantanes.sort();

    Ok(Rapport {
        chemin: racine.to_path_buf(),
        racine: racine_scannee,
        illisibles,
        montages_croises,
        exclus,
        instantanes,
        interrompu: progression.est_annule(),
    })
}

/// Lit un dossier et, en parallèle, tous ses sous-dossiers.
fn scanner_dossier(chemin: &Path, nom: OsString, meta: &Metadata, ctx: &Contexte) -> Dossier {
    let mut dossier = Dossier {
        nom,
        peripherique: meta.dev(),
        inode: meta.ino(),
        naissance: crate::panier::naissance(meta),
        plus_recent: meta.mtime(),
        // Le dossier lui-même occupe un peu de place sur le disque (comme le
        // compte `du`). Sa taille apparente, elle, n'est pas comptée : elle
        // dépend du système de fichiers (4 096 sur ext4, longueur des noms sur
        // btrfs…) et GNU `du --apparent-size` la compte aussi pour 0.
        totaux: Totaux {
            taille_disque: taille_sur_disque(meta),
            ..Totaux::default()
        },
        ..Dossier::default()
    };

    if ctx.progression.est_annule() {
        return dossier;
    }
    ctx.progression.noter_dossier(chemin);

    let lecture = match fs::read_dir(chemin) {
        Ok(lecture) => lecture,
        Err(erreur) => {
            // Disparu entre-temps : rien à signaler. Sinon, on le note.
            if erreur.kind() != io::ErrorKind::NotFound {
                dossier.illisible = true;
                ctx.noter_illisible(chemin, &erreur);
            }
            return dossier;
        }
    };

    let mut a_explorer: Vec<(PathBuf, OsString, Metadata)> = Vec::new();
    // Les sous-dossiers exclus : notés, mais leur contenu n'est pas lu.
    let mut exclus: Vec<Dossier> = Vec::new();

    for entree in lecture {
        let entree = match entree {
            Ok(entree) => entree,
            Err(erreur) => {
                ctx.noter_illisible(chemin, &erreur);
                continue;
            }
        };
        // Sous Linux, `DirEntry::metadata` ne suit pas les liens symboliques.
        let meta = match entree.metadata() {
            Ok(meta) => meta,
            Err(erreur) => {
                if erreur.kind() != io::ErrorKind::NotFound {
                    ctx.noter_illisible(&entree.path(), &erreur);
                }
                continue;
            }
        };

        if meta.is_dir() {
            let chemin_enfant = entree.path();
            let instantane = !ctx.options.points_de_montage.contains(&chemin_enfant)
                && super::instantanes::est_instantane(&chemin_enfant, &meta, dossier.peripherique);
            if ctx.options.points_de_montage.contains(&chemin_enfant) {
                ctx.noter_montage(chemin_enfant);
            } else if instantane || ctx.options.exclusions.exclut(&chemin_enfant) {
                exclus.push(Dossier {
                    nom: entree.file_name(),
                    peripherique: meta.dev(),
                    inode: meta.ino(),
                    naissance: crate::panier::naissance(&meta),
                    plus_recent: meta.mtime(),
                    totaux: Totaux {
                        taille_disque: taille_sur_disque(&meta),
                        ..Totaux::default()
                    },
                    exclu: true,
                    instantane,
                    ..Dossier::default()
                });
                if instantane {
                    ctx.noter_instantane(chemin_enfant);
                } else {
                    ctx.noter_exclu(chemin_enfant);
                }
            } else {
                a_explorer.push((chemin_enfant, entree.file_name(), meta));
            }
        } else {
            dossier.ajouter_fichier(entree.file_name(), &meta, ctx);
        }
    }

    ctx.progression
        .ajouter(dossier.totaux.fichiers, 1, dossier.totaux.taille_disque);

    // Les sous-dossiers, en parallèle. `into_par_iter` est la version
    // parallèle de `into_iter` : rayon distribue les éléments aux cœurs libres.
    let mut sous_dossiers: Vec<Dossier> = a_explorer
        .into_par_iter()
        .map(|(chemin_enfant, nom, meta)| scanner_dossier(&chemin_enfant, nom, &meta, ctx))
        .collect();
    sous_dossiers.append(&mut exclus);

    for sous in &mut sous_dossiers {
        dossier.totaux += sous.totaux;
        dossier.totaux.dossiers += 1;
        dossier.plus_recent = dossier.plus_recent.max(sous.plus_recent);
        if let Some(types) = &sous.types {
            **dossier.types.get_or_insert_with(Default::default) += &**types;
            // Comptés chez le parent : un petit dossier n'a plus besoin des siens.
            if sous.totaux.taille_disque < SEUIL_TYPES {
                sous.types = None;
            }
        }
    }
    dossier.sous_dossiers = sous_dossiers;

    // Du plus lourd au plus léger : l'ordre utile pour l'affichage.
    dossier
        .sous_dossiers
        .sort_by_key(|d| std::cmp::Reverse(d.totaux.taille_disque));
    dossier
        .gros_fichiers
        .sort_by_key(|f| std::cmp::Reverse(f.taille_disque));

    dossier
}

impl Dossier {
    /// Compte un fichier (tout ce qui n'est pas un dossier) de ce dossier.
    fn ajouter_fichier(&mut self, nom: OsString, meta: &Metadata, ctx: &Contexte) {
        // Un lien nommé `package.json` ne compte pas : seul un vrai fichier
        // fait d'un dossier un projet.
        if meta.is_file() {
            self.reperes.noter(nom.as_bytes());
        }
        let (taille_apparente, taille_disque) = ctx.tailles_a_compter(meta);
        let totaux = Totaux {
            // Seuls les vrais fichiers se comptent : un lien symbolique, un
            // tube nommé ou une socket ajoutent leur taille (presque nulle)
            // sans gonfler « (2 petits fichiers) 0 o » (AUDIT C-4).
            fichiers: u64::from(meta.is_file()),
            dossiers: 0,
            taille_apparente,
            taille_disque,
        };

        self.totaux += totaux;
        self.plus_recent = self.plus_recent.max(meta.mtime());
        if taille_disque > 0 {
            self.types
                .get_or_insert_with(Default::default)
                .ajouter(TypeFichier::de_octets(nom.as_bytes()), taille_disque);
        }

        if taille_disque >= ctx.options.seuil_gros_fichier {
            self.gros_fichiers.push(Fichier {
                nom,
                taille_apparente,
                taille_disque,
                modifie: meta.mtime(),
                accede: meta.atime(),
                proprietaire: meta.uid(),
                inode: meta.ino(),
                peripherique: meta.dev(),
                naissance: crate::panier::naissance(meta),
                liens: meta.nlink(),
            });
        } else {
            self.petits_fichiers += totaux;
        }
    }
}

impl Contexte<'_> {
    /// Les tailles à ajouter pour ce fichier. Un fichier à plusieurs noms
    /// (liens physiques) ne compte qu'à la première rencontre ; ensuite, 0.
    fn tailles_a_compter(&self, meta: &Metadata) -> (u64, u64) {
        if meta.nlink() > 1 {
            let mut deja = self.deja_comptes.lock().unwrap_or_else(|e| e.into_inner());
            // `insert` renvoie `false` si la valeur était déjà présente.
            if !deja.insert((meta.dev(), meta.ino())) {
                return (0, 0);
            }
        }
        (meta.size(), taille_sur_disque(meta))
    }

    fn noter_illisible(&self, chemin: &Path, erreur: &io::Error) {
        let raison = raison(erreur);
        self.illisibles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Illisible {
                chemin: chemin.to_path_buf(),
                raison,
            });
    }

    fn noter_exclu(&self, chemin: PathBuf) {
        self.exclus
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(chemin);
    }

    fn noter_instantane(&self, chemin: PathBuf) {
        self.instantanes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(chemin);
    }

    fn noter_montage(&self, chemin: PathBuf) {
        self.montages_croises
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(chemin);
    }
}

/// Place réellement occupée : le noyau la donne en blocs de 512 octets,
/// quelle que soit la taille de bloc du système de fichiers.
fn taille_sur_disque(meta: &Metadata) -> u64 {
    meta.blocks() * 512
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_zone_illisible_dit_sa_raison_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let refus = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(raison(&refus), "access denied");
    }
}

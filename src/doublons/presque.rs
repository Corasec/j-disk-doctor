//! Dossiers presque identiques (E7-9) : deux versions d'un même ensemble
//! (ancien et nouveau site, sauvegarde un peu vieillie, album retouché…).
//!
//! Rien ne garantit qu'on puisse en supprimer un : la décision reste à
//! l'utilisateur, qui voit ce qui est commun et ce qui serait perdu.
//!
//! 1. **Alignement** ([`aligner`]) : les gros fichiers de même nom et de même
//!    taille désignent des paires de dossiers qui se correspondent. Pour deux
//!    fichiers `A/x/y/photo.jpg` et `B/y/photo.jpg`, la fin de chemin commune
//!    est `y/photo.jpg` : les racines correspondantes sont `A/x` et `B`.
//!    Chaque paire de fichiers vote pour sa paire de racines, d'un poids égal
//!    à sa taille. Rien n'est lu sur le disque : l'index suffit.
//! 2. **Mesure** ([`mesurer`]) : les deux arborescences sont relevées et
//!    chaque fichier classé (identique, déplacé, modifié, propre). Un
//!    plafond calculé sur les seules tailles écarte d'abord, sans rien lire,
//!    les paires qui ne peuvent pas atteindre le seuil ; ensuite seuls les
//!    fichiers de même taille que l'un de l'autre côté sont lus.
//! 3. **Sélection** ([`rechercher`]) : les paires d'au moins
//!    [`RECOUVREMENT_MIN`] % de contenu commun, de la plus grande à la plus
//!    petite ; une paire contenue dans une paire retenue n'est pas proposée
//!    en plus.

use crate::erreur::Traduite;
use crate::textes::t;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::dossiers::{self, Genre};
use super::{Avancement, Projets, comparer, empreinte_fichier, exclu, ouvrir_verifie, zone_exclue};
use crate::index::Index;
use crate::panier::{ExemplaireGarde, Identite};
use crate::partage::{self, Blocs, Exemplaire, Mesure};
use crate::regles::Regles;
use crate::risque::Risque;

/// Part minimale du contenu commune aux deux dossiers, en pour cent, exigée
/// **de chaque côté** (validé par l'utilisateur le 2026-12-08).
pub const RECOUVREMENT_MIN: u64 = 60;

/// Au-delà de ce nombre d'exemplaires d'un même fichier (même nom, même
/// taille), il ne vote pas : un fichier présent partout (bibliothèque
/// courante, licence…) ne dit rien de la correspondance entre deux dossiers,
/// et comparer tous ses exemplaires deux à deux coûterait cher.
const EXEMPLAIRES_MAX: usize = 16;

/// Deux dossiers qui se correspondent, d'après les gros fichiers qu'ils ont en
/// commun au même chemin relatif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alignement {
    pub a: PathBuf,
    pub b: PathBuf,
    /// Taille cumulée des fichiers qui ont voté pour cette paire.
    pub octets_votants: u64,
    /// Nombre de paires de fichiers qui ont voté.
    pub votes: usize,
    /// La fin de chemin commune de chaque paire de fichiers votante, avec sa
    /// taille, triée : de quoi descendre d'un niveau si la paire ne convient
    /// pas ([`Alignement::sous_alignements`]).
    pub suffixes: Vec<(PathBuf, u64)>,
}

impl Alignement {
    /// Les paires un niveau plus bas, le long des fins de chemin communes :
    /// pour `Photos ↔ Downloads` avec des votes `album/x.jpg`, la paire
    /// `Photos/album ↔ Downloads/album`. Deux dossiers de même nom ne sont
    /// sinon jamais comparés entre eux : leurs fichiers votent pour leurs
    /// parents.
    pub fn sous_alignements(&self) -> Vec<Alignement> {
        let mut par_dossier: HashMap<OsString, Vec<(PathBuf, u64)>> = HashMap::new();
        for (suffixe, taille) in &self.suffixes {
            let mut composants = suffixe.components();
            if let Some(premier) = composants.next() {
                let reste = composants.as_path();
                if !reste.as_os_str().is_empty() {
                    par_dossier
                        .entry(premier.as_os_str().to_os_string())
                        .or_default()
                        .push((reste.to_path_buf(), *taille));
                }
            }
        }
        let mut sous: Vec<Alignement> = par_dossier
            .into_iter()
            .map(|(nom, suffixes)| Alignement {
                a: self.a.join(&nom),
                b: self.b.join(&nom),
                octets_votants: suffixes.iter().map(|s| s.1).sum(),
                votes: suffixes.len(),
                suffixes,
            })
            .collect();
        sous.sort_by(|x, y| (&x.a, &x.b).cmp(&(&y.a, &y.b)));
        sous
    }
}

/// Les paires de racines qui se correspondent, de la plus soutenue à la moins
/// soutenue. `fichiers` : chemin complet et taille des gros fichiers.
///
/// Ne sont jamais proposées : une paire dont une racine contient l'autre
/// (comparer un dossier à son propre contenu n'a pas de sens, et supprimer
/// l'un emporterait l'autre), ni une paire réduite à deux fichiers (la fin
/// commune doit laisser au moins un dossier de chaque côté).
pub fn aligner(fichiers: &[(PathBuf, u64)]) -> Vec<Alignement> {
    // Clé : (nom, taille). `OsString` : un nom de fichier Linux n'est pas
    // forcément de l'UTF-8 valide.
    let mut par_nom_et_taille: HashMap<(OsString, u64), Vec<&Path>> = HashMap::new();
    for (chemin, taille) in fichiers {
        if let Some(nom) = chemin.file_name() {
            par_nom_et_taille
                .entry((nom.to_os_string(), *taille))
                .or_default()
                .push(chemin);
        }
    }
    let mut urne: HashMap<(PathBuf, PathBuf), Vec<(PathBuf, u64)>> = HashMap::new();
    for ((_, taille), chemins) in &par_nom_et_taille {
        if chemins.len() < 2 || chemins.len() > EXEMPLAIRES_MAX {
            continue;
        }
        for (i, a) in chemins.iter().enumerate() {
            for b in &chemins[i + 1..] {
                if let Some((ra, rb, suffixe)) = racines(a, b) {
                    urne.entry((ra, rb)).or_default().push((suffixe, *taille));
                }
            }
        }
    }
    let mut alignements: Vec<Alignement> = urne
        .into_iter()
        .map(|((a, b), mut suffixes)| {
            suffixes.sort();
            Alignement {
                a,
                b,
                octets_votants: suffixes.iter().map(|s| s.1).sum(),
                votes: suffixes.len(),
                suffixes,
            }
        })
        .collect();
    // Tri complet (votes, puis chemins) : le résultat ne dépend pas de l'ordre
    // de parcours d'une `HashMap`, qui change d'une exécution à l'autre.
    alignements.sort_by(|x, y| {
        y.octets_votants
            .cmp(&x.octets_votants)
            .then_with(|| (&x.a, &x.b).cmp(&(&y.a, &y.b)))
    });
    alignements
}

/// Les racines désignées par deux fichiers : on retire leur fin de chemin
/// commune (renvoyée aussi). La paire est rangée dans un ordre fixe
/// (`a` < `b`) pour que `(A, B)` et `(B, A)` comptent comme une seule paire.
fn racines(a: &Path, b: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let ca: Vec<_> = a.components().collect();
    let cb: Vec<_> = b.components().collect();
    // `zip` sur les deux listes prises à l'envers : on avance tant que les
    // composants sont égaux.
    let commun = ca
        .iter()
        .rev()
        .zip(cb.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    if commun == 0 || commun >= ca.len() || commun >= cb.len() {
        return None;
    }
    let ra: PathBuf = ca[..ca.len() - commun].iter().collect();
    let rb: PathBuf = cb[..cb.len() - commun].iter().collect();
    if ra.starts_with(&rb) || rb.starts_with(&ra) {
        return None;
    }
    let suffixe: PathBuf = ca[ca.len() - commun..].iter().collect();
    Some(if ra < rb {
        (ra, rb, suffixe)
    } else {
        (rb, ra, suffixe)
    })
}

// --- Mesure ---------------------------------------------------------------------

/// Ce que devient un fichier d'un dossier si l'on supprime ce dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Etat {
    /// Même chemin relatif et même contenu dans l'autre dossier.
    Identique,
    /// Même contenu ailleurs dans l'autre dossier (déplacé ou renommé).
    Deplace,
    /// Même chemin relatif dans l'autre dossier, mais contenu différent :
    /// cette version-ci serait perdue.
    Modifie,
    /// N'existe nulle part dans l'autre dossier : serait perdu.
    Propre,
}

impl Etat {
    /// Le contenu se retrouve-t-il dans l'autre dossier ?
    pub fn conserve(self) -> bool {
        matches!(self, Etat::Identique | Etat::Deplace)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FichierCompare {
    /// Chemin relatif au dossier.
    pub relatif: PathBuf,
    pub taille: u64,
    pub etat: Etat,
    /// Pour un fichier conservé : son chemin relatif dans l'autre dossier.
    pub correspondant: Option<PathBuf>,
}

/// Un des deux dossiers, avec le classement de tous ses fichiers. Les liens
/// symboliques et dossiers vides ne sont pas comptés : seul le contenu des
/// fichiers l'est.
#[derive(Debug, Clone)]
pub struct Cote {
    pub chemin: PathBuf,
    pub identite: Identite,
    pub fichiers: Vec<FichierCompare>,
    /// Ce que libère sa suppression, l'autre dossier gardé : ses fichiers
    /// peuvent partager leurs blocs avec ceux de l'autre (copie « reflink »
    /// d'un dossier puis retouchée, D-105).
    pub partage: Mesure,
}

impl Cote {
    pub fn total(&self) -> u64 {
        self.fichiers.iter().map(|f| f.taille).sum()
    }

    /// Ce que sa suppression libère vraiment.
    pub fn liberable(&self) -> u64 {
        self.total().saturating_sub(self.partage.commun)
    }

    /// Taille du contenu qui se retrouve dans l'autre dossier.
    pub fn commun(&self) -> u64 {
        self.fichiers
            .iter()
            .filter(|f| f.etat.conserve())
            .map(|f| f.taille)
            .sum()
    }

    /// Les fichiers perdus si l'on supprime ce dossier : propres et modifiés.
    pub fn a_perdre(&self) -> impl Iterator<Item = &FichierCompare> {
        self.fichiers.iter().filter(|f| !f.etat.conserve())
    }
}

/// Deux dossiers presque identiques.
#[derive(Debug, Clone)]
pub struct Rapprochement {
    pub a: Cote,
    pub b: Cote,
}

impl Rapprochement {
    /// Part du contenu commune, en pour cent, du **moins couvert** des deux
    /// dossiers : chacun doit se retrouver en bonne partie dans l'autre. Un
    /// dossier fourre-tout (Téléchargements, disque de sauvegarde) qui
    /// contient tout un autre dossier parmi bien d'autres choses ne forme
    /// donc pas une paire avec lui.
    pub fn recouvrement(&self) -> u64 {
        pourcentage(self.a.commun(), self.a.total())
            .min(pourcentage(self.b.commun(), self.b.total()))
    }
}

fn pourcentage(partie: u64, total: u64) -> u64 {
    if total == 0 {
        0
    } else {
        // En `u128` : `partie * 100` ne peut pas déborder.
        (partie as u128 * 100 / total as u128) as u64
    }
}

/// Les fichiers d'un dossier, avec de quoi les retrouver par chemin ou par
/// taille, et les empreintes déjà calculées (chaque fichier est lu au plus
/// une fois).
struct Arbre {
    racine: PathBuf,
    fichiers: Vec<(PathBuf, u64, Identite)>,
    par_chemin: HashMap<PathBuf, usize>,
    par_taille: HashMap<u64, Vec<usize>>,
    empreintes: Vec<Option<u128>>,
}

impl Arbre {
    fn relever(racine: &Path) -> io::Result<Self> {
        let fichiers: Vec<_> = dossiers::inventaire(racine)?
            .into_iter()
            .filter_map(|e| match e.genre {
                Genre::Fichier { taille } => Some((e.relatif, taille, e.identite)),
                _ => None,
            })
            .collect();
        let mut par_chemin = HashMap::new();
        let mut par_taille: HashMap<u64, Vec<usize>> = HashMap::new();
        for (i, (relatif, taille, _)) in fichiers.iter().enumerate() {
            par_chemin.insert(relatif.clone(), i);
            par_taille.entry(*taille).or_default().push(i);
        }
        Ok(Arbre {
            racine: racine.to_path_buf(),
            empreintes: vec![None; fichiers.len()],
            fichiers,
            par_chemin,
            par_taille,
        })
    }

    fn total(&self) -> u64 {
        self.fichiers.iter().map(|f| f.1).sum()
    }

    /// Les blocs de tous ses fichiers (D-105).
    fn blocs(&self) -> Blocs {
        if !partage::possible(&self.racine) {
            return Blocs::Prives;
        }
        Blocs::reunir(self.fichiers.iter().map(|(relatif, taille, identite)| {
            ouvrir_verifie(&self.racine.join(relatif), *identite, *taille)
                .map_or(Blocs::NonVerifiables, |f| partage::relever(&f))
        }))
    }

    /// Plafond du contenu commun, sans rien lire : les fichiers dont la
    /// taille existe de l'autre côté.
    fn plafond(&self, autre: &Arbre) -> u64 {
        self.fichiers
            .iter()
            .filter(|f| autre.par_taille.contains_key(&f.1))
            .map(|f| f.1)
            .sum()
    }

    fn empreinte(&mut self, i: usize, avancement: &Avancement) -> io::Result<u128> {
        if let Some(e) = self.empreintes[i] {
            return Ok(e);
        }
        let (relatif, taille, identite) = &self.fichiers[i];
        let e = empreinte_fichier(&self.racine.join(relatif), *identite, *taille, avancement)?;
        self.empreintes[i] = Some(e);
        Ok(e)
    }
}

/// Le fichier `i` de `x` et le fichier `j` de `y` ont-ils le même contenu ?
/// Deux noms du même fichier (lien physique) : oui, sans rien lire.
fn meme_contenu(
    x: &mut Arbre,
    i: usize,
    y: &mut Arbre,
    j: usize,
    avancement: &Avancement,
) -> io::Result<bool> {
    let (fx, fy) = (&x.fichiers[i], &y.fichiers[j]);
    if fx.1 != fy.1 {
        return Ok(false);
    }
    if fx.2 == fy.2 || fx.1 == 0 {
        return Ok(true);
    }
    Ok(x.empreinte(i, avancement)? == y.empreinte(j, avancement)?)
}

/// Classe chaque fichier de `x` par rapport à `y`.
fn classer(
    x: &mut Arbre,
    y: &mut Arbre,
    avancement: &Avancement,
) -> io::Result<Vec<FichierCompare>> {
    let mut resultat = Vec::with_capacity(x.fichiers.len());
    for i in 0..x.fichiers.len() {
        let (relatif, taille) = (x.fichiers[i].0.clone(), x.fichiers[i].1);
        let meme_chemin = y.par_chemin.get(&relatif).copied();
        let (etat, correspondant) = if let Some(j) = meme_chemin
            && meme_contenu(x, i, y, j, avancement)?
        {
            (Etat::Identique, Some(relatif.clone()))
        } else {
            let memes_tailles = y.par_taille.get(&taille).cloned().unwrap_or_default();
            let mut ailleurs = None;
            for j in memes_tailles {
                if meme_contenu(x, i, y, j, avancement)? {
                    ailleurs = Some(y.fichiers[j].0.clone());
                    break;
                }
            }
            match (ailleurs, meme_chemin) {
                (Some(autre), _) => (Etat::Deplace, Some(autre)),
                (None, Some(_)) => (Etat::Modifie, None),
                (None, None) => (Etat::Propre, None),
            }
        };
        resultat.push(FichierCompare {
            relatif,
            taille,
            etat,
            correspondant,
        });
    }
    Ok(resultat)
}

/// Identité d'un dossier (jamais d'un lien vers un dossier).
fn identite_dossier(chemin: &Path) -> io::Result<Identite> {
    let m = std::fs::symlink_metadata(chemin)?;
    if !m.is_dir() {
        return Err(io::Error::other(t().pas_un_dossier_doublon()));
    }
    Ok(Identite::de(&m))
}

/// Mesure le recouvrement de deux dossiers. `Ok(None)` : la paire ne compte
/// pas (un dossier de moins de `taille_min` octets de fichiers — en pratique
/// [`dossiers::SEUIL`] —, ou moins de
/// [`RECOUVREMENT_MIN`] % de contenu commun). Une erreur (élément illisible,
/// fichier modifié pendant la lecture, recherche annulée) écarte la paire.
pub fn mesurer(
    a: &Path,
    b: &Path,
    taille_min: u64,
    avancement: &Avancement,
) -> io::Result<Option<Rapprochement>> {
    let (identite_a, identite_b) = (identite_dossier(a)?, identite_dossier(b)?);
    if identite_a == identite_b {
        // Deux noms du même dossier (montage lié) : rien à comparer.
        return Ok(None);
    }
    let (mut x, mut y) = (Arbre::relever(a)?, Arbre::relever(b)?);
    let (tx, ty) = (x.total(), y.total());
    if tx.min(ty) < taille_min {
        return Ok(None);
    }
    let plafond = pourcentage(x.plafond(&y), tx).min(pourcentage(y.plafond(&x), ty));
    if plafond < RECOUVREMENT_MIN {
        return Ok(None);
    }
    let fichiers_a = classer(&mut x, &mut y, avancement)?;
    let fichiers_b = classer(&mut y, &mut x, avancement)?;
    let (blocs_x, blocs_y) = (x.blocs(), y.blocs());
    let (ex, ey) = (
        Exemplaire {
            disque: tx,
            blocs: &blocs_x,
        },
        Exemplaire {
            disque: ty,
            blocs: &blocs_y,
        },
    );
    let rapprochement = Rapprochement {
        a: Cote {
            chemin: a.to_path_buf(),
            identite: identite_a,
            fichiers: fichiers_a,
            partage: partage::mesurer(&[ex], &[ey]),
        },
        b: Cote {
            chemin: b.to_path_buf(),
            identite: identite_b,
            fichiers: fichiers_b,
            partage: partage::mesurer(&[ey], &[ex]),
        },
    };
    Ok((rapprochement.recouvrement() >= RECOUVREMENT_MIN).then_some(rapprochement))
}

// --- Sélection ------------------------------------------------------------------

/// Les dossiers presque identiques parmi les paires alignées, des plus gros
/// aux plus petits.
///
/// Les paires sont examinées de la plus haute à la plus profonde. Une paire
/// dont les deux dossiers sont contenus dans ceux d'une paire retenue n'est
/// pas proposée en plus (les deux dossiers `plugins` de deux versions d'un
/// site déjà proposées, par exemple). Une paire écartée (refusée par
/// `admissible`, trop petite, pas assez de contenu commun, illisible) laisse
/// place à ses [sous-alignements](Alignement::sous_alignements).
pub fn rechercher(
    alignements: Vec<Alignement>,
    taille_min: u64,
    admissible: &mut dyn FnMut(&Path) -> bool,
    avancement: &Avancement,
) -> Vec<Rapprochement> {
    let profondeur = |al: &Alignement| al.a.components().count() + al.b.components().count();
    let mut a_examiner = alignements;
    let mut retenus: Vec<Rapprochement> = Vec::new();
    let mut deja_vues = HashSet::new();
    loop {
        // La moins profonde à la fin, pour la prendre avec `pop`. Trier à
        // chaque tour reste bon marché : la liste est courte.
        a_examiner.sort_by_key(|al| std::cmp::Reverse(profondeur(al)));
        let Some(al) = a_examiner.pop() else { break };
        if avancement.est_annule() {
            break;
        }
        let contenue = retenus.iter().any(|r| {
            let (x, y) = (&r.a.chemin, &r.b.chemin);
            (al.a.starts_with(x) && al.b.starts_with(y))
                || (al.a.starts_with(y) && al.b.starts_with(x))
        });
        if contenue || !deja_vues.insert((al.a.clone(), al.b.clone())) {
            continue;
        }
        let mesure = if admissible(&al.a) && admissible(&al.b) {
            avancement.paires_mesurees.fetch_add(1, Ordering::Relaxed);
            mesurer(&al.a, &al.b, taille_min, avancement).ok().flatten()
        } else {
            None
        };
        match mesure {
            Some(r) => {
                avancement.paires_trouvees.fetch_add(1, Ordering::Relaxed);
                retenus.push(r);
            }
            None => a_examiner.extend(al.sous_alignements()),
        }
    }
    retenus.sort_by_key(|r| std::cmp::Reverse(r.a.total().max(r.b.total())));
    retenus
}

// --- Panier et corbeille --------------------------------------------------------

/// Ce que le panier garde d'un dossier presque identique, pour le revérifier
/// juste avant la corbeille : ses fichiers tels que mesurés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verification {
    pub fichiers: Vec<FichierCompare>,
}

impl Verification {
    /// Ce qui serait perdu : nombre de fichiers et octets.
    pub fn perdus(&self) -> (usize, u64) {
        self.fichiers
            .iter()
            .filter(|f| !f.etat.conserve())
            .fold((0, 0), |(n, o), f| (n + 1, o + f.taille))
    }
}

impl Rapprochement {
    /// Les deux côtés : celui qui part, puis celui qui reste.
    pub fn cotes(&self, part_a: bool) -> (&Cote, &Cote) {
        if part_a {
            (&self.a, &self.b)
        } else {
            (&self.b, &self.a)
        }
    }

    /// Le renseignement que le panier garde pour le dossier qui part :
    /// l'autre dossier, qui doit rester (le panier refuse donc de prendre les
    /// deux), et de quoi tout revérifier avant la corbeille.
    pub fn pour_le_panier(&self, part_a: bool) -> ExemplaireGarde {
        let (part, reste) = self.cotes(part_a);
        ExemplaireGarde {
            chemin: reste.chemin.clone(),
            identite: reste.identite,
            presque: Some(Arc::new(Verification {
                fichiers: part.fichiers.clone(),
            })),
            image: false,
        }
    }
}

/// Ouvre un fichier ordinaire de `taille` octets, sans suivre de lien ni
/// changer sa date d'ouverture quand c'est permis (E1-10).
fn ouvrir_fichier(chemin: &Path, taille: u64) -> io::Result<std::fs::File> {
    let fichier = crate::atime::ouvrir_sans_trace(chemin)?;
    let infos = fichier.metadata()?;
    if !infos.is_file() || infos.len() != taille {
        return Err(io::Error::other(t().fichier_a_change()));
    }
    Ok(fichier)
}

/// Juste avant de mettre à la corbeille un dossier presque identique :
/// - les deux dossiers sont toujours ceux de la recherche ;
/// - le dossier ne contient aucun fichier apparu ou changé de taille depuis
///   la mesure (il serait perdu sans avoir été annoncé) ;
/// - chaque fichier annoncé comme conservé existe toujours dans l'autre
///   dossier et lui est identique **octet par octet**.
///
/// Les fichiers annoncés comme perdus, eux, partent : l'utilisateur les a vus
/// dans la confirmation. Sinon, le dossier reste en place.
pub fn verifier_avant_corbeille(
    dossier: &Path,
    identite: Identite,
    autre: &ExemplaireGarde,
    verification: &Verification,
) -> Result<(), String> {
    if identite_dossier(dossier).ok() != Some(identite) {
        return Err(crate::textes::t().plus_le_dossier_trouve().into());
    }
    if identite_dossier(&autre.chemin).ok() != Some(autre.identite) {
        return Err(crate::textes::t().autre_version_remplacee().into());
    }
    let annonces: HashMap<&Path, &FichierCompare> = verification
        .fichiers
        .iter()
        .map(|f| (f.relatif.as_path(), f))
        .collect();
    let actuels = dossiers::inventaire(dossier)
        .map_err(|e| crate::textes::t().arborescence_illisible(&e.texte()))?;
    for e in &actuels {
        if let Genre::Fichier { taille } = e.genre
            && annonces.get(e.relatif.as_path()).map(|f| f.taille) != Some(taille)
        {
            return Err(crate::textes::t().apparu_ou_change(&e.relatif.display().to_string()));
        }
    }
    for f in &verification.fichiers {
        let Some(correspondant) = &f.correspondant else {
            continue;
        };
        let manquant =
            |_| crate::textes::t().plus_dans_l_autre_version(&correspondant.display().to_string());
        let mut x = match ouvrir_fichier(&dossier.join(&f.relatif), f.taille) {
            Ok(x) => x,
            // Disparu de ce dossier depuis : il n'y a plus rien à perdre.
            Err(_) if !dossier.join(&f.relatif).exists() => continue,
            Err(e) => {
                return Err(crate::textes::t()
                    .fichier_illisible(&f.relatif.display().to_string(), &crate::erreur::io(&e)));
            }
        };
        let mut y =
            ouvrir_fichier(&autre.chemin.join(correspondant), f.taille).map_err(manquant)?;
        comparer(&mut x, &mut y).map_err(|_| {
            crate::textes::t().plus_identique_dans_l_autre(&correspondant.display().to_string())
        })?;
    }
    Ok(())
}

// --- Depuis l'index -------------------------------------------------------------

/// Les paires alignées d'après les gros fichiers de l'index. Les fichiers des
/// zones jamais examinées (système, dossiers cachés, caches décrits par une
/// règle…) ne votent pas ; ceux des projets, si : deux versions d'un site
/// sont justement deux projets.
pub fn candidats(
    index: &Index,
    regles: &Regles,
    home: Option<&Path>,
) -> anyhow::Result<Vec<Alignement>> {
    let mut chemins_dossiers: HashMap<i64, PathBuf> = HashMap::new();
    let mut fichiers = Vec::new();
    for (dossier, f) in index.fichiers_de_meme_taille()? {
        let parent = match chemins_dossiers.get(&dossier) {
            Some(p) => p.clone(),
            None => {
                let p = index.chemin(dossier)?;
                chemins_dossiers.insert(dossier, p.clone());
                p
            }
        };
        let chemin = parent.join(&f.nom);
        if !exclu(&chemin, regles, home) {
            fichiers.push((chemin, f.taille_apparente));
        }
    }
    Ok(aligner(&fichiers))
}

/// Les dossiers qui peuvent faire partie d'une paire proposée.
pub struct Filtre<'a> {
    regles: &'a Regles,
    home: Option<PathBuf>,
    depots: Vec<PathBuf>,
    projets: Projets,
}

impl<'a> Filtre<'a> {
    pub fn nouveau(
        index: &Index,
        regles: &'a Regles,
        home: Option<PathBuf>,
    ) -> anyhow::Result<Self> {
        Ok(Filtre {
            regles,
            depots: index.tous_les_depots_git()?,
            projets: Projets {
                home: home.clone(),
                ..Projets::default()
            },
            home,
        })
    }

    /// Refusés : le dossier personnel et ses parents (jamais à la corbeille
    /// d'un bloc), les zones jamais examinées, un dossier situé **dans** un
    /// projet ou un dépôt git (le retirer casserait le projet ; un projet
    /// entier reste comparable, comme en E7-4), un dossier décrit par une
    /// règle qui n'est pas « protégé » (il relève de son onglet).
    pub fn accepte(&mut self, dossier: &Path) -> bool {
        let personnel_ou_parent = self.home.as_deref().is_some_and(|h| h.starts_with(dossier))
            || dossier.parent().is_none();
        !(personnel_ou_parent
            || zone_exclue(dossier, self.home.as_deref())
            || self
                .depots
                .iter()
                .any(|d| dossier.starts_with(d) && dossier != d)
            || self.projets.contient(dossier)
            || self
                .regles
                .pour(dossier)
                .is_some_and(|c| c.regle.risque != Risque::Protege))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MO: u64 = 1_000_000;

    fn f(chemin: &str, taille: u64) -> (PathBuf, u64) {
        (PathBuf::from(chemin), taille)
    }

    fn paire(al: &Alignement) -> (&str, &str) {
        (al.a.to_str().unwrap(), al.b.to_str().unwrap())
    }

    #[test]
    fn deux_versions_d_un_site_a_des_profondeurs_differentes_sont_alignees() {
        // Préparer : l'ancien site est rangé un niveau plus bas que le nouveau.
        let fichiers = [
            f("/h/old/site_old/wp-content/uploads/bg.png", 2 * MO),
            f("/h/site/wp-content/uploads/bg.png", 2 * MO),
            f("/h/old/site_old/wp-includes/js/editor.js", MO),
            f("/h/site/wp-includes/js/editor.js", MO),
        ];

        // Agir
        let alignements = aligner(&fichiers);

        // Vérifier
        assert_eq!(alignements.len(), 1, "{alignements:#?}");
        assert_eq!(paire(&alignements[0]), ("/h/old/site_old", "/h/site"));
        assert_eq!(alignements[0].octets_votants, 3 * MO);
        assert_eq!(alignements[0].votes, 2);
    }

    #[test]
    fn la_paire_la_plus_soutenue_vient_en_premier() {
        // Préparer : la vraie correspondance (gros fichiers au même chemin
        // relatif) et une coïncidence (même nom, même taille, ailleurs).
        let fichiers = [
            f("/h/a/photos/ete.jpg", 5 * MO),
            f("/h/b/photos/ete.jpg", 5 * MO),
            f("/h/a/plugins/x/lib.php", MO),
            f("/h/b/plugins/y/lib.php", MO),
        ];

        // Agir
        let alignements = aligner(&fichiers);

        // Vérifier
        assert_eq!(paire(&alignements[0]), ("/h/a", "/h/b"));
        assert_eq!(paire(&alignements[1]), ("/h/a/plugins/x", "/h/b/plugins/y"));
    }

    #[test]
    fn l_ordre_des_fichiers_ne_change_pas_la_paire() {
        // Préparer : le même couple de fichiers, donné dans les deux ordres.
        let un_sens = [f("/h/b/d/x.bin", MO), f("/h/a/d/x.bin", MO)];
        let autre_sens = [f("/h/a/d/x.bin", MO), f("/h/b/d/x.bin", MO)];

        // Agir
        let (x, y) = (aligner(&un_sens), aligner(&autre_sens));

        // Vérifier
        assert_eq!(x, y);
        assert_eq!(paire(&x[0]), ("/h/a", "/h/b"));
    }

    #[test]
    fn des_fichiers_de_tailles_differentes_ne_votent_pas() {
        // Préparer : même nom, tailles différentes (fichier modifié).
        let fichiers = [f("/h/a/style.css", MO), f("/h/b/style.css", MO + 1)];

        // Agir
        let alignements = aligner(&fichiers);

        // Vérifier
        assert!(alignements.is_empty(), "{alignements:#?}");
    }

    #[test]
    fn un_dossier_n_est_jamais_aligne_avec_son_propre_contenu() {
        // Préparer : une copie rangée à l'intérieur de l'original.
        let fichiers = [
            f("/h/a/film.mkv", 5 * MO),
            f("/h/a/sauvegarde/film.mkv", 5 * MO),
        ];

        // Agir
        let alignements = aligner(&fichiers);

        // Vérifier
        assert!(
            alignements.is_empty(),
            "un dossier et son sous-dossier ne forment pas une paire : {alignements:#?}"
        );
    }

    #[test]
    fn un_fichier_present_partout_ne_vote_pas() {
        // Préparer : le même fichier dans 17 dossiers (au-delà de la limite).
        let fichiers: Vec<_> = (0..=EXEMPLAIRES_MAX)
            .map(|i| f(&format!("/h/projet{i}/lib/commun.js"), MO))
            .collect();

        // Agir
        let alignements = aligner(&fichiers);

        // Vérifier
        assert!(
            alignements.is_empty(),
            "{} paires formées par un fichier trop répandu",
            alignements.len()
        );
    }

    #[test]
    fn trois_copies_donnent_trois_paires() {
        // Préparer
        let fichiers = [
            f("/h/v1/data.bin", MO),
            f("/h/v2/data.bin", MO),
            f("/h/v3/data.bin", MO),
        ];

        // Agir
        let alignements = aligner(&fichiers);

        // Vérifier
        let paires: Vec<_> = alignements.iter().map(paire).collect();
        assert_eq!(
            paires,
            [("/h/v1", "/h/v2"), ("/h/v1", "/h/v3"), ("/h/v2", "/h/v3")]
        );
    }
    // --- Mesure -----------------------------------------------------------------

    use std::fs;
    use tempfile::TempDir;

    fn ecrire(chemin: &Path, contenu: &[u8]) {
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, contenu).unwrap();
    }

    /// Un contenu de `taille` octets, différent pour chaque `graine`.
    fn contenu(taille: usize, graine: u8) -> Vec<u8> {
        (0..taille)
            .map(|i| (i as u8).wrapping_mul(31) ^ graine)
            .collect()
    }

    fn etat(cote: &Cote, relatif: &str) -> Etat {
        cote.fichiers
            .iter()
            .find(|f| f.relatif == Path::new(relatif))
            .unwrap_or_else(|| panic!("{relatif} absent du relevé"))
            .etat
    }

    fn mesurer_sans_seuil(a: &Path, b: &Path) -> Option<Rapprochement> {
        mesurer(a, b, 0, &Avancement::default()).unwrap()
    }

    /// Deux versions d'un site : 900 octets communs au même chemin, 100
    /// déplacés, plus des différences selon le test.
    fn deux_versions(tmp: &TempDir) -> (PathBuf, PathBuf) {
        let (a, b) = (tmp.path().join("ancien"), tmp.path().join("nouveau"));
        for d in [&a, &b] {
            ecrire(&d.join("images/logo.png"), &contenu(900, 1));
        }
        ecrire(&a.join("js/app.js"), &contenu(100, 2));
        ecrire(&b.join("assets/app.js"), &contenu(100, 2));
        (a, b)
    }

    #[test]
    fn chaque_fichier_est_classe_identique_deplace_modifie_ou_propre() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        ecrire(&a.join("style.css"), &contenu(50, 3));
        ecrire(&b.join("style.css"), &contenu(50, 4));
        ecrire(&a.join("sauvegarde.sql"), &contenu(40, 5));

        // Agir
        let r = mesurer_sans_seuil(&a, &b).expect("paire attendue");

        // Vérifier
        assert_eq!(etat(&r.a, "images/logo.png"), Etat::Identique);
        assert_eq!(etat(&r.a, "js/app.js"), Etat::Deplace);
        assert_eq!(etat(&r.a, "style.css"), Etat::Modifie);
        assert_eq!(etat(&r.a, "sauvegarde.sql"), Etat::Propre);
        assert_eq!(etat(&r.b, "assets/app.js"), Etat::Deplace);
    }

    #[test]
    fn les_fichiers_modifies_et_propres_sont_comptes_comme_perdus() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        ecrire(&a.join("style.css"), &contenu(50, 3));
        ecrire(&b.join("style.css"), &contenu(50, 4));
        ecrire(&a.join("sauvegarde.sql"), &contenu(40, 5));

        // Agir
        let r = mesurer_sans_seuil(&a, &b).unwrap();

        // Vérifier
        let mut perdus: Vec<_> = r.a.a_perdre().map(|f| f.relatif.clone()).collect();
        perdus.sort();
        assert_eq!(
            perdus,
            [PathBuf::from("sauvegarde.sql"), PathBuf::from("style.css")]
        );
        assert_eq!(r.a.commun(), 1000);
    }

    #[test]
    fn le_recouvrement_est_celui_du_dossier_le_moins_couvert() {
        // Préparer : le nouveau contient tout l'ancien, plus 500 octets.
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        ecrire(&b.join("nouveautes.bin"), &contenu(500, 6));

        // Agir
        let r = mesurer_sans_seuil(&a, &b).unwrap();

        // Vérifier : l'ancien est couvert à 100 %, le nouveau à 66 %.
        assert_eq!(r.recouvrement(), 66);
    }

    #[test]
    fn un_dossier_fourre_tout_ne_forme_pas_de_paire_avec_ce_qu_il_contient() {
        // Préparer : tout `a` est dans `b`, mais ce n'est qu'un tiers de `b`.
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        ecrire(&b.join("divers/film.mkv"), &contenu(2000, 6));

        // Agir
        let r = mesurer_sans_seuil(&a, &b);

        // Vérifier
        assert!(r.is_none(), "paire proposée avec un fourre-tout : {r:#?}");
    }

    #[test]
    fn sous_soixante_pour_cent_de_contenu_commun_la_paire_n_est_pas_proposee() {
        // Préparer : 1000 octets communs ; côté ancien, 700 octets propres
        // (58 % de commun), puis 600 (62 %).
        let cas = [(700, false), (600, true)];
        for (propres, proposee) in cas {
            let tmp = TempDir::new().unwrap();
            let (a, b) = deux_versions(&tmp);
            ecrire(&a.join("propre.bin"), &contenu(propres, 7));

            // Agir
            let r = mesurer_sans_seuil(&a, &b);

            // Vérifier
            assert_eq!(r.is_some(), proposee, "{propres} octets propres");
        }
    }

    #[test]
    fn sans_tailles_communes_rien_n_est_lu() {
        // Préparer : aucune taille de fichier en commun.
        let tmp = TempDir::new().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        ecrire(&a.join("x.bin"), &contenu(1000, 1));
        ecrire(&b.join("x.bin"), &contenu(1001, 1));
        let avancement = Avancement::default();

        // Agir
        let r = mesurer(&a, &b, 0, &avancement).unwrap();

        // Vérifier
        assert!(r.is_none());
        assert_eq!(
            avancement.octets_lus.load(Ordering::Relaxed),
            0,
            "lecture inutile"
        );
    }

    #[test]
    fn deux_noms_du_meme_fichier_sont_identiques_sans_lecture() {
        // Préparer : la copie est faite de liens physiques (sauvegarde
        // incrémentale, par exemple).
        let tmp = TempDir::new().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        ecrire(&a.join("photo.jpg"), &contenu(2000, 1));
        fs::create_dir_all(&b).unwrap();
        fs::hard_link(a.join("photo.jpg"), b.join("photo.jpg")).unwrap();
        let avancement = Avancement::default();

        // Agir
        let r = mesurer(&a, &b, 0, &avancement).unwrap().unwrap();

        // Vérifier
        assert_eq!(etat(&r.a, "photo.jpg"), Etat::Identique);
        assert_eq!(avancement.octets_lus.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn un_dossier_trop_petit_n_est_pas_propose() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);

        // Agir : 1000 octets de fichiers, sous un seuil de 1001.
        let r = mesurer(&a, &b, 1001, &Avancement::default()).unwrap();

        // Vérifier
        assert!(r.is_none());
    }

    // --- Sélection ----------------------------------------------------------------

    fn al(a: &Path, b: &Path) -> Alignement {
        Alignement {
            a: a.to_path_buf(),
            b: b.to_path_buf(),
            octets_votants: 0,
            votes: 0,
            suffixes: Vec::new(),
        }
    }

    #[test]
    fn une_paire_contenue_dans_une_paire_retenue_n_est_pas_proposee_en_plus() {
        // Préparer : les sous-dossiers `images` se correspondent aussi.
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        let alignements = [al(&a.join("images"), &b.join("images")), al(&a, &b)];

        // Agir
        let r = rechercher(
            alignements.to_vec(),
            0,
            &mut |_| true,
            &Avancement::default(),
        );

        // Vérifier
        assert_eq!(r.len(), 1);
        assert_eq!(
            (r[0].a.chemin.as_path(), r[0].b.chemin.as_path()),
            (a.as_path(), b.as_path())
        );
    }

    #[test]
    fn une_sous_paire_est_proposee_si_les_dossiers_parents_different_trop() {
        // Préparer : les parents ne partagent que `images` (moins de 60 %).
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        ecrire(&a.join("video.mkv"), &contenu(5000, 9));
        ecrire(&b.join("archive.zip"), &contenu(6000, 10));
        let alignements = [al(&a, &b), al(&a.join("images"), &b.join("images"))];

        // Agir
        let r = rechercher(
            alignements.to_vec(),
            0,
            &mut |_| true,
            &Avancement::default(),
        );

        // Vérifier
        assert_eq!(r.len(), 1, "{r:#?}");
        assert_eq!(r[0].a.chemin, a.join("images"));
    }
    #[test]
    fn deux_dossiers_de_meme_nom_sont_atteints_en_descendant_d_un_niveau() {
        // Préparer : les deux `album` ont le même nom ; leurs fichiers votent
        // pour les parents, qui diffèrent trop (gros fichier propre à `b`).
        let tmp = TempDir::new().unwrap();
        let (a, b) = (tmp.path().join("Photos"), tmp.path().join("Downloads"));
        for d in [&a, &b] {
            ecrire(&d.join("album/ete.jpg"), &contenu(1000, 1));
        }
        ecrire(&b.join("film.mkv"), &contenu(9000, 2));
        let fichiers = [
            (a.join("album/ete.jpg"), 1000),
            (b.join("album/ete.jpg"), 1000),
        ];
        let alignements = aligner(&fichiers);

        // Agir
        let r = rechercher(alignements, 0, &mut |_| true, &Avancement::default());

        // Vérifier
        assert_eq!(r.len(), 1, "{r:#?}");
        assert_eq!(r[0].a.chemin.file_name().unwrap(), "album");
        assert_eq!(r[0].b.chemin.file_name().unwrap(), "album");
    }

    #[test]
    fn un_dossier_refuse_n_est_jamais_mesure() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        let avancement = Avancement::default();

        // Agir
        let r = rechercher(
            vec![al(&a, &b)],
            0,
            &mut |d: &Path| d != b.as_path(),
            &avancement,
        );

        // Vérifier
        assert!(r.is_empty());
        assert_eq!(avancement.paires_mesurees.load(Ordering::Relaxed), 0);
    }
    // --- Avant la corbeille -----------------------------------------------------------

    /// Deux versions mesurées, avec un fichier propre à l'ancienne ; renvoie
    /// la mesure et ce que le panier garderait pour l'ancienne.
    fn preparer_depart(tmp: &TempDir) -> (PathBuf, PathBuf, Rapprochement, ExemplaireGarde) {
        let (a, b) = deux_versions(tmp);
        ecrire(&a.join("notes.txt"), &contenu(30, 9));
        let r = mesurer_sans_seuil(&a, &b).unwrap();
        let part_a = r.a.chemin == a;
        let garde = r.pour_le_panier(part_a);
        (a, b, r, garde)
    }

    fn verifier(a: &Path, r: &Rapprochement, garde: &ExemplaireGarde) -> Result<(), String> {
        let identite = if r.a.chemin == a {
            r.a.identite
        } else {
            r.b.identite
        };
        verifier_avant_corbeille(a, identite, garde, garde.presque.as_ref().unwrap())
    }

    #[test]
    fn un_dossier_inchange_peut_partir_avec_ses_fichiers_annonces_perdus() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, _, r, garde) = preparer_depart(&tmp);

        // Agir
        let verdict = verifier(&a, &r, &garde);

        // Vérifier
        assert_eq!(verdict, Ok(()));
        assert_eq!(garde.presque.unwrap().perdus(), (1, 30));
    }

    #[test]
    fn rien_ne_part_si_un_fichier_commun_a_change_dans_l_autre_version() {
        // Préparer : même taille, contenu différent.
        let tmp = TempDir::new().unwrap();
        let (a, b, r, garde) = preparer_depart(&tmp);
        ecrire(&b.join("images/logo.png"), &contenu(900, 42));

        // Agir
        let verdict = verifier(&a, &r, &garde).unwrap_err();

        // Vérifier
        assert!(verdict.contains("n'est plus identique"), "{verdict}");
    }

    #[test]
    fn rien_ne_part_si_un_fichier_deplace_a_disparu_de_l_autre_version() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, b, r, garde) = preparer_depart(&tmp);
        fs::remove_file(b.join("assets/app.js")).unwrap();

        // Agir
        let verdict = verifier(&a, &r, &garde).unwrap_err();

        // Vérifier
        assert!(
            verdict.contains("n'est plus dans l'autre version"),
            "{verdict}"
        );
    }

    #[test]
    fn rien_ne_part_si_un_fichier_est_apparu_depuis_la_recherche() {
        // Préparer : il serait perdu sans avoir été annoncé.
        let tmp = TempDir::new().unwrap();
        let (a, _, r, garde) = preparer_depart(&tmp);
        ecrire(&a.join("nouveau.doc"), b"travail du jour");

        // Agir
        let verdict = verifier(&a, &r, &garde).unwrap_err();

        // Vérifier
        assert!(verdict.contains("nouveau.doc"), "{verdict}");
    }

    #[test]
    fn rien_ne_part_si_un_fichier_perdu_a_change_de_taille_depuis() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, _, r, garde) = preparer_depart(&tmp);
        ecrire(&a.join("notes.txt"), &contenu(31, 9));

        // Agir
        let verdict = verifier(&a, &r, &garde).unwrap_err();

        // Vérifier
        assert!(verdict.contains("notes.txt"), "{verdict}");
    }

    #[test]
    fn rien_ne_part_si_l_autre_version_n_existe_plus() {
        // Préparer
        let tmp = TempDir::new().unwrap();
        let (a, b, r, garde) = preparer_depart(&tmp);
        fs::remove_dir_all(&b).unwrap();

        // Agir
        let verdict = verifier(&a, &r, &garde).unwrap_err();

        // Vérifier
        assert!(
            verdict.contains("l'autre version n'existe plus"),
            "{verdict}"
        );
    }
}

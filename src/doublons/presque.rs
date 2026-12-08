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

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use super::dossiers::{self, Genre};
use super::{Avancement, empreinte_fichier};
use crate::panier::Identite;

/// Part minimale du contenu commune aux deux dossiers, en pour cent, mesurée
/// sur le plus petit des deux (validé par l'utilisateur le 2026-12-08).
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
    let mut urne: HashMap<(PathBuf, PathBuf), (u64, usize)> = HashMap::new();
    for ((_, taille), chemins) in &par_nom_et_taille {
        if chemins.len() < 2 || chemins.len() > EXEMPLAIRES_MAX {
            continue;
        }
        for (i, a) in chemins.iter().enumerate() {
            for b in &chemins[i + 1..] {
                if let Some(paire) = racines(a, b) {
                    let voix = urne.entry(paire).or_default();
                    voix.0 += taille;
                    voix.1 += 1;
                }
            }
        }
    }
    let mut alignements: Vec<Alignement> = urne
        .into_iter()
        .map(|((a, b), (octets_votants, votes))| Alignement {
            a,
            b,
            octets_votants,
            votes,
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
/// commune. La paire est rangée dans un ordre fixe (`a` < `b`) pour que
/// `(A, B)` et `(B, A)` comptent comme une seule paire.
fn racines(a: &Path, b: &Path) -> Option<(PathBuf, PathBuf)> {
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
    Some(if ra < rb { (ra, rb) } else { (rb, ra) })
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
}

/// Un des deux dossiers, avec le classement de tous ses fichiers. Les liens
/// symboliques et dossiers vides ne sont pas comptés : seul le contenu des
/// fichiers l'est.
#[derive(Debug, Clone)]
pub struct Cote {
    pub chemin: PathBuf,
    pub identite: Identite,
    pub fichiers: Vec<FichierCompare>,
}

impl Cote {
    pub fn total(&self) -> u64 {
        self.fichiers.iter().map(|f| f.taille).sum()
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
    /// Part du contenu commune, en pour cent, mesurée sur le plus petit des
    /// deux dossiers.
    pub fn recouvrement(&self) -> u64 {
        let petit = if self.a.total() <= self.b.total() {
            &self.a
        } else {
            &self.b
        };
        pourcentage(petit.commun(), petit.total())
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
        let etat = if let Some(j) = meme_chemin
            && meme_contenu(x, i, y, j, avancement)?
        {
            Etat::Identique
        } else {
            let memes_tailles = y.par_taille.get(&taille).cloned().unwrap_or_default();
            let mut ailleurs = false;
            for j in memes_tailles {
                if meme_contenu(x, i, y, j, avancement)? {
                    ailleurs = true;
                    break;
                }
            }
            match (ailleurs, meme_chemin) {
                (true, _) => Etat::Deplace,
                (false, Some(_)) => Etat::Modifie,
                (false, None) => Etat::Propre,
            }
        };
        resultat.push(FichierCompare {
            relatif,
            taille,
            etat,
        });
    }
    Ok(resultat)
}

/// Identité d'un dossier (jamais d'un lien vers un dossier).
fn identite_dossier(chemin: &Path) -> io::Result<Identite> {
    let m = std::fs::symlink_metadata(chemin)?;
    if !m.is_dir() {
        return Err(io::Error::other("ce n'est pas un dossier"));
    }
    Ok(Identite {
        peripherique: m.dev(),
        inode: m.ino(),
    })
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
    let plafond = if tx <= ty {
        pourcentage(x.plafond(&y), tx)
    } else {
        pourcentage(y.plafond(&x), ty)
    };
    if plafond < RECOUVREMENT_MIN {
        return Ok(None);
    }
    let fichiers_a = classer(&mut x, &mut y, avancement)?;
    let fichiers_b = classer(&mut y, &mut x, avancement)?;
    let rapprochement = Rapprochement {
        a: Cote {
            chemin: a.to_path_buf(),
            identite: identite_a,
            fichiers: fichiers_a,
        },
        b: Cote {
            chemin: b.to_path_buf(),
            identite: identite_b,
            fichiers: fichiers_b,
        },
    };
    Ok((rapprochement.recouvrement() >= RECOUVREMENT_MIN).then_some(rapprochement))
}

// --- Sélection ------------------------------------------------------------------

/// Les dossiers presque identiques parmi les paires alignées, des plus gros
/// aux plus petits. Une paire dont les deux dossiers sont contenus dans ceux
/// d'une paire retenue n'est pas proposée en plus (les deux dossiers
/// `plugins` de deux versions d'un site déjà proposées, par exemple).
pub fn rechercher(
    alignements: &[Alignement],
    taille_min: u64,
    avancement: &Avancement,
) -> Vec<Rapprochement> {
    // Les plus courts chemins d'abord : un dossier passe avant ses
    // sous-dossiers, donc une paire avant les paires qu'elle contient.
    let mut ordre: Vec<&Alignement> = alignements.iter().collect();
    ordre.sort_by_key(|al| al.a.components().count() + al.b.components().count());
    let mut retenus: Vec<Rapprochement> = Vec::new();
    let mut deja_mesurees = HashSet::new();
    for al in ordre {
        if avancement.est_annule() {
            break;
        }
        let contenue = retenus.iter().any(|r| {
            let (x, y) = (&r.a.chemin, &r.b.chemin);
            (al.a.starts_with(x) && al.b.starts_with(y))
                || (al.a.starts_with(y) && al.b.starts_with(x))
        });
        if contenue || !deja_mesurees.insert((al.a.clone(), al.b.clone())) {
            continue;
        }
        if let Ok(Some(r)) = mesurer(&al.a, &al.b, taille_min, avancement) {
            avancement.groupes.fetch_add(1, Ordering::Relaxed);
            retenus.push(r);
        }
    }
    retenus.sort_by_key(|r| std::cmp::Reverse(r.a.total().max(r.b.total())));
    retenus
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
    fn le_recouvrement_se_mesure_sur_le_plus_petit_dossier() {
        // Préparer : le nouveau contient tout l'ancien et autant en plus.
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        ecrire(&b.join("nouveautes.bin"), &contenu(1000, 6));

        // Agir
        let r = mesurer_sans_seuil(&a, &b).unwrap();

        // Vérifier : l'ancien (le plus petit) est entièrement dans le nouveau.
        assert_eq!(r.recouvrement(), 100);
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
            ecrire(&b.join("autre.bin"), &contenu(5000, 8));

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
        }
    }

    #[test]
    fn une_paire_contenue_dans_une_paire_retenue_n_est_pas_proposee_en_plus() {
        // Préparer : les sous-dossiers `images` se correspondent aussi.
        let tmp = TempDir::new().unwrap();
        let (a, b) = deux_versions(&tmp);
        let alignements = [al(&a.join("images"), &b.join("images")), al(&a, &b)];

        // Agir
        let r = rechercher(&alignements, 0, &Avancement::default());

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
        let r = rechercher(&alignements, 0, &Avancement::default());

        // Vérifier
        assert_eq!(r.len(), 1, "{r:#?}");
        assert_eq!(r[0].a.chemin, a.join("images"));
    }
}

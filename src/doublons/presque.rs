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
//! 2. **Mesure** du recouvrement (à venir).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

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
}

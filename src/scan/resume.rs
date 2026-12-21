//! Résumé affiché à la fin de `jdd scan`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::arbre::{Dossier, Totaux};
use super::montages::{Categorie, Selection};
use super::parcours::Rapport;
use crate::format::{duree, nombre, taille};

/// Nombre de lignes dans chaque palmarès.
const TOP: usize = 10;
/// Profondeur maximale des « plus gros dossiers » sous chaque racine.
const PROFONDEUR_DOSSIERS: usize = 3;

/// Affiche le résumé sur la sortie standard.
pub fn afficher(
    rapports: &[Rapport],
    selection: Option<&Selection>,
    duree_scan: Duration,
    privilegie: bool,
) {
    print!("{}", rediger(rapports, selection, duree_scan, privilegie));
}

/// Rédige le résumé (séparé de l'affichage pour être testable).
pub fn rediger(
    rapports: &[Rapport],
    selection: Option<&Selection>,
    duree_scan: Duration,
    privilegie: bool,
) -> String {
    // `write!` dans une `String` ne peut pas échouer : on ignore le résultat avec `let _`.
    let mut s = String::new();
    let interrompu = rapports.iter().any(|r| r.interrompu);
    let t = crate::textes::t();
    let _ = writeln!(s, "{}\n", t.scan_fini(interrompu, &duree(duree_scan)));

    // Total général
    let mut total = Totaux::default();
    for r in rapports {
        total += r.racine.totaux;
    }
    let _ = writeln!(
        s,
        "{}\n",
        t.total_scan(
            total.fichiers,
            total.dossiers,
            &taille(total.taille_disque),
            &taille(total.taille_apparente),
        )
    );

    // Partitions
    if let Some(selection) = selection {
        let _ = writeln!(s, "{}", t.partitions_scannees());
        for (m, r) in selection.a_scanner.iter().zip(rapports) {
            let _ = writeln!(
                s,
                "  {:<14} {:<8} {:<22} {:>10}   {}",
                m.point.display(),
                m.type_fs,
                m.source,
                taille(r.racine.totaux.taille_disque),
                t.n_fichiers(r.racine.totaux.fichiers),
            );
        }
        if selection.a_scanner.is_empty() {
            // Aucune partition de disque reconnue (conteneur, système
            // minimal) : `/` a été parcouru tel quel.
            for r in rapports {
                let _ = writeln!(
                    s,
                    "  {:<14} {:>10}   {}   {}",
                    r.chemin.display(),
                    taille(r.racine.totaux.taille_disque),
                    t.n_fichiers(r.racine.totaux.fichiers),
                    t.aucune_partition_reconnue(),
                );
            }
        }
        let ignores = resumer_ignores(selection);
        if !ignores.is_empty() {
            let _ = writeln!(s, "  {}", t.ignores(&ignores));
        }
        let _ = writeln!(s);
    }

    // Plus gros dossiers
    let dossiers = plus_gros_dossiers(rapports);
    if !dossiers.is_empty() {
        let _ = writeln!(s, "{}", t.plus_gros_dossiers());
        for (chemin, t) in dossiers {
            let _ = writeln!(s, "  {:>10}  {}", taille(t), chemin.display());
        }
        let _ = writeln!(s);
    }

    // Plus gros fichiers
    let fichiers = plus_gros_fichiers(rapports);
    if !fichiers.is_empty() {
        let _ = writeln!(s, "{}", t.plus_gros_fichiers());
        for (chemin, t) in fichiers {
            let _ = writeln!(s, "  {:>10}  {}", taille(t), chemin.display());
        }
        let _ = writeln!(s);
    }

    // Zones illisibles
    let illisibles: Vec<_> = rapports.iter().flat_map(|r| &r.illisibles).collect();
    if !illisibles.is_empty() {
        let _ = writeln!(
            s,
            "{}",
            t.zones_illisibles(&nombre(illisibles.len() as u64))
        );
        // Les chemins les plus courts d'abord : les plus proches de la racine parlent le plus.
        let mut tries = illisibles.clone();
        tries.sort_by_key(|i| (i.chemin.components().count(), i.chemin.clone()));
        for i in tries.iter().take(5) {
            let _ = writeln!(s, "  {} ({})", i.chemin.display(), i.raison);
        }
        if illisibles.len() > 5 {
            let _ = writeln!(s, "  …");
        }
        if !privilegie {
            let _ = writeln!(s, "  {}", t.pour_les_inclure());
        }
    }

    // Dossiers exclus par l'utilisateur (E1-9).
    let exclus: Vec<_> = rapports.iter().flat_map(|r| &r.exclus).collect();
    if !exclus.is_empty() {
        let _ = writeln!(s, "{}", t.dossiers_exclus(&nombre(exclus.len() as u64)));
        for chemin in exclus.iter().take(5) {
            let _ = writeln!(s, "  {}", chemin.display());
        }
        if exclus.len() > 5 {
            let _ = writeln!(s, "  …");
        }
    }

    // Instantanés non montés (btrfs, ZFS), non parcourus (AUDIT P-3).
    let instantanes: Vec<_> = rapports.iter().flat_map(|r| &r.instantanes).collect();
    if !instantanes.is_empty() {
        let _ = writeln!(
            s,
            "{}",
            t.instantanes_non_parcourus(&nombre(instantanes.len() as u64), instantanes.len())
        );
        for chemin in instantanes.iter().take(5) {
            let _ = writeln!(s, "  {}", chemin.display());
        }
        if instantanes.len() > 5 {
            let _ = writeln!(s, "  …");
        }
    }

    s
}

/// « 42 image en lecture seule, 6 système virtuel… » regroupé par catégorie.
fn resumer_ignores(selection: &Selection) -> String {
    // `BTreeMap` : un dictionnaire trié par clé, pour un affichage stable.
    let mut par_categorie: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, categorie) in &selection.ignores {
        *par_categorie.entry(categorie.description()).or_default() += 1;
    }
    if !selection.doublons.is_empty() {
        par_categorie.insert(
            crate::textes::t().montage_en_double(),
            selection.doublons.len(),
        );
    }
    // Les systèmes virtuels sont attendus partout : on les mentionne en dernier.
    let virtuel = Categorie::Virtuel.description();
    let mut parties: Vec<String> = par_categorie
        .iter()
        .filter(|(c, _)| **c != virtuel)
        .map(|(c, n)| format!("{n} × {c}"))
        .collect();
    if let Some(n) = par_categorie.get(virtuel) {
        parties.push(format!("{n} × {virtuel}"));
    }
    parties.join(", ")
}

/// Les plus gros dossiers jusqu'à `PROFONDEUR_DOSSIERS` niveaux sous chaque
/// racine. On ne garde que les dossiers « au bout » de cette profondeur
/// (profondeur maximale atteinte, ou sans sous-dossier) pour éviter que
/// `/home` et `/home/moi` apparaissent ensemble.
fn plus_gros_dossiers(rapports: &[Rapport]) -> Vec<(PathBuf, u64)> {
    let mut candidats = Vec::new();
    for r in rapports {
        collecter_dossiers(&r.racine, &r.chemin, 0, &mut candidats);
    }
    candidats.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    candidats.truncate(TOP);
    candidats
}

fn collecter_dossiers(
    d: &Dossier,
    chemin: &Path,
    profondeur: usize,
    sortie: &mut Vec<(PathBuf, u64)>,
) {
    let au_bout = profondeur == PROFONDEUR_DOSSIERS || d.sous_dossiers.is_empty();
    if au_bout {
        if profondeur > 0 {
            sortie.push((chemin.to_path_buf(), d.totaux.taille_disque));
        }
        return;
    }
    for sous in &d.sous_dossiers {
        collecter_dossiers(sous, &chemin.join(&sous.nom), profondeur + 1, sortie);
    }
}

fn plus_gros_fichiers(rapports: &[Rapport]) -> Vec<(PathBuf, u64)> {
    let mut fichiers = Vec::new();
    for r in rapports {
        collecter_fichiers(&r.racine, &r.chemin, &mut fichiers);
    }
    fichiers.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    fichiers.truncate(TOP);
    fichiers
}

fn collecter_fichiers(d: &Dossier, chemin: &Path, sortie: &mut Vec<(PathBuf, u64)>) {
    for f in &d.gros_fichiers {
        sortie.push((chemin.join(&f.nom), f.taille_disque));
    }
    for sous in &d.sous_dossiers {
        collecter_fichiers(sous, &chemin.join(&sous.nom), sortie);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::arbre::Fichier;
    use crate::scan::parcours::Illisible;

    fn dossier(nom: &str, taille_disque: u64, sous: Vec<Dossier>) -> Dossier {
        Dossier {
            nom: nom.into(),
            totaux: Totaux {
                taille_disque,
                ..Totaux::default()
            },
            sous_dossiers: sous,
            ..Dossier::default()
        }
    }

    fn rapport(racine: Dossier) -> Rapport {
        Rapport {
            chemin: PathBuf::from("/r"),
            racine,
            illisibles: vec![],
            montages_croises: vec![],
            exclus: vec![],
            instantanes: vec![],
            interrompu: false,
        }
    }

    #[test]
    fn les_plus_gros_dossiers_ne_listent_pas_un_parent_et_son_enfant() {
        // /r/home/moi/projets : seul le dossier au bout de la profondeur apparaît
        let arbre = dossier(
            "/r",
            100,
            vec![dossier(
                "home",
                90,
                vec![dossier("moi", 90, vec![dossier("projets", 80, vec![])])],
            )],
        );

        let liste = plus_gros_dossiers(&[rapport(arbre)]);

        assert_eq!(liste, vec![(PathBuf::from("/r/home/moi/projets"), 80)]);
    }

    #[test]
    fn les_gros_fichiers_sont_listes_avec_leur_chemin_complet() {
        let mut sous = dossier("Downloads", 0, vec![]);
        sous.gros_fichiers.push(Fichier {
            nom: "ubuntu.iso".into(),
            taille_apparente: 5,
            taille_disque: 5_000_000,
            modifie: 0,
            accede: 0,
            proprietaire: 0,
            inode: 1,
            peripherique: 1,
            naissance: None,
            liens: 1,
        });

        let liste = plus_gros_fichiers(&[rapport(dossier("/r", 0, vec![sous]))]);

        assert_eq!(
            liste,
            vec![(PathBuf::from("/r/Downloads/ubuntu.iso"), 5_000_000)]
        );
    }

    #[test]
    fn le_resume_compte_les_dossiers_exclus() {
        // Préparer
        let mut r = rapport(Dossier::default());
        r.exclus = vec![PathBuf::from("/r/a"), PathBuf::from("/r/b")];

        // Agir
        let texte = rediger(&[r], None, Duration::from_secs(1), false);

        // Vérifier
        assert!(
            texte.contains("Dossiers exclus (Réglages) : 2, non parcourus"),
            "{texte}"
        );
        assert!(texte.contains("  /r/a\n"), "{texte}");
    }

    #[test]
    fn le_resume_annonce_les_instantanes_non_parcourus() {
        // Préparer (AUDIT P-3)
        let mut r = rapport(Dossier::default());
        r.instantanes = vec![PathBuf::from("/r/.snapshots/1/snapshot")];

        // Agir
        let texte = rediger(&[r], None, Duration::from_secs(1), false);

        // Vérifier
        assert!(
            texte.contains("Instantané btrfs ou ZFS : 1, non parcouru (leurs données"),
            "{texte}"
        );
        assert!(texte.contains("  /r/.snapshots/1/snapshot\n"), "{texte}");
        assert!(!texte.contains("Dossiers exclus"), "{texte}");
    }

    #[test]
    fn le_resume_propose_le_scan_privilegie_quand_des_zones_sont_illisibles() {
        let mut r = rapport(dossier("/r", 0, vec![]));
        r.illisibles.push(Illisible {
            chemin: PathBuf::from("/r/secret"),
            raison: "accès refusé".into(),
        });

        let texte = rediger(&[r], None, Duration::from_secs(1), false);

        assert!(texte.contains("/r/secret (accès refusé)"), "{texte}");
        assert!(texte.contains("sudo jdd scan --privileged"));
    }

    #[test]
    fn le_resume_signale_un_scan_interrompu() {
        let mut r = rapport(dossier("/r", 0, vec![]));
        r.interrompu = true;

        let texte = rediger(&[r], None, Duration::from_secs(1), false);

        assert!(texte.starts_with("Scan interrompu"));
    }

    #[test]
    fn sans_partition_reconnue_la_racine_parcourue_est_nommee() {
        // Conteneur : `/` est une couche overlay, les fichiers montés seuls
        // sont écartés ; `/` est alors parcouru tel quel.
        let mut r = rapport(dossier("/", 3 * 1024 * 1024, vec![]));
        r.chemin = PathBuf::from("/");
        let selection = Selection::default();

        let texte = rediger(&[r], Some(&selection), Duration::from_millis(5), false);

        let ligne = texte
            .lines()
            .find(|l| l.contains("aucune partition de disque reconnue"))
            .expect("la racine parcourue doit être nommée");
        assert!(ligne.trim_start().starts_with("/ "), "{ligne}");
        assert!(ligne.contains("3,0 Mo"), "{ligne}");
    }
}

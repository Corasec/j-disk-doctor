//! Tests du rescan ciblé (E1-7) : greffer le nouveau scan d'un dossier dans
//! l'index doit donner le même résultat qu'un scan complet refait.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use j_disk_doctor::index::{Index, Scan, enregistrer, greffer};
use j_disk_doctor::regles::Environnement;
use j_disk_doctor::scan::arbre::Totaux;
use j_disk_doctor::scan::exclusions::Exclusions;
use j_disk_doctor::scan::parcours::{Options, Rapport, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::planifier_rescan;
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

const MO: u64 = 1024 * 1024;

fn fichier(chemin: &Path, taille: u64) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    let mut f = File::create(chemin).unwrap();
    f.write_all(&vec![0xCD_u8; taille as usize]).unwrap();
}

fn scanner_avec(chemin: &Path, options: &Options) -> Rapport {
    scanner(chemin, options, &Progression::default()).unwrap()
}

fn scanner_tout(chemin: &Path) -> Rapport {
    scanner_avec(chemin, &Options::default())
}

/// Enregistre un scan complet de `racine` dans `dossier/index.sqlite`.
fn indexer(racine: &Path, dossier: &Path) -> PathBuf {
    let chemin = dossier.join("index.sqlite");
    let rapport = scanner_tout(racine);
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(10),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    chemin
}

/// Ce que l'index dit de chaque dossier, par chemin relatif à la racine :
/// totaux, petits fichiers et noms des gros fichiers. Les identifiants et les
/// dates sont laissés de côté.
fn contenu(index: &Index) -> BTreeMap<PathBuf, (Totaux, Totaux, Vec<String>)> {
    let racine = &index.racines().unwrap()[0];
    let mut resultat = BTreeMap::new();
    let mut pile = vec![(PathBuf::new(), racine.dossier.clone())];
    while let Some((relatif, dossier)) = pile.pop() {
        let mut gros: Vec<String> = index
            .gros_fichiers(dossier.id)
            .unwrap()
            .iter()
            .map(|f| f.nom.to_string_lossy().into_owned())
            .collect();
        gros.sort();
        for sous in index.sous_dossiers(dossier.id).unwrap() {
            pile.push((relatif.join(&sous.nom), sous));
        }
        resultat.insert(relatif, (dossier.totaux, dossier.petits_fichiers, gros));
    }
    resultat
}

/// Une arborescence avec deux branches, indexée.
fn arbre_indexe() -> (TempDir, TempDir, PathBuf) {
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("Videos/film.mkv"), 3 * MO);
    fichier(&arbre.path().join("Videos/vacances/clip.mp4"), 2 * MO);
    fichier(&arbre.path().join("Videos/vacances/notes.txt"), 300);
    fichier(&arbre.path().join("Documents/projet-a/rapport.odt"), 4_000);
    let donnees = TempDir::new().unwrap();
    let index = indexer(arbre.path(), donnees.path());
    (arbre, donnees, index)
}

#[test]
fn greffer_un_dossier_modifie_donne_le_resultat_d_un_scan_complet() {
    // Préparer : l'index du scan, puis des changements dans Videos
    // (un fichier parti, un sous-dossier créé, un fichier grossi)
    let (arbre, donnees, index) = arbre_indexe();
    let videos = arbre.path().join("Videos");
    fs::remove_file(videos.join("vacances/clip.mp4")).unwrap();
    fichier(&videos.join("nouveau/serie/episode.mkv"), 5 * MO);
    fichier(&videos.join("vacances/notes.txt"), 2 * MO);

    // Agir : rescan de Videos seulement
    let greffe = greffer(&index, &[scanner_tout(&videos)], None).unwrap();

    // Vérifier : même contenu qu'un index refait de zéro
    let refait = TempDir::new().unwrap();
    let attendu = contenu(&Index::ouvrir(&indexer(arbre.path(), refait.path())).unwrap());
    let obtenu = contenu(&Index::ouvrir(&index).unwrap());
    assert_eq!(obtenu, attendu);
    assert_eq!(greffe.dossiers.len(), 1);
    assert!(greffe.absents.is_empty());
    // −2 Mo, +5 Mo, +2 Mo ; à quelques blocs près (dossiers créés, petit
    // fichier devenu gros), selon le système de fichiers.
    let ecart = greffe.difference() - (5 * MO) as i128;
    assert!(ecart.abs() < 64 * 1024, "écart inattendu : {ecart}");
    drop(donnees);
}

#[test]
fn le_dossier_rescanne_garde_son_identifiant_et_sa_date_de_rescan() {
    let (arbre, _donnees, index) = arbre_indexe();
    let videos = arbre.path().join("Videos");
    let avant = Index::ouvrir(&index).unwrap();
    let (id_videos, _) = avant.retrouver(&videos).unwrap().unwrap();
    let (id_documents, _) = avant
        .retrouver(&arbre.path().join("Documents"))
        .unwrap()
        .unwrap();
    assert_eq!(avant.rescanne_le(id_videos).unwrap(), None);
    drop(avant);

    greffer(&index, &[scanner_tout(&videos)], None).unwrap();

    let apres = Index::ouvrir(&index).unwrap();
    assert_eq!(apres.retrouver(&videos).unwrap(), Some((id_videos, false)));
    assert!(apres.rescanne_le(id_videos).unwrap().is_some());
    // Un sous-dossier est couvert par le rescan de son parent ; le voisin et
    // la racine, eux, gardent les chiffres du scan complet.
    let (id_vacances, _) = apres.retrouver(&videos.join("vacances")).unwrap().unwrap();
    assert!(apres.rescanne_le(id_vacances).unwrap().is_some());
    assert_eq!(apres.rescanne_le(id_documents).unwrap(), None);
    let racine = apres.racines().unwrap()[0].dossier.id;
    assert_eq!(apres.rescanne_le(racine).unwrap(), None);
}

#[test]
fn un_dossier_absent_de_l_index_est_signale_sans_rien_changer() {
    // Préparer : un dossier créé après le scan
    let (arbre, _donnees, index) = arbre_indexe();
    let nouveau = arbre.path().join("Musique");
    fichier(&nouveau.join("album/piste.flac"), 2 * MO);
    let avant = contenu(&Index::ouvrir(&index).unwrap());

    let greffe = greffer(&index, &[scanner_tout(&nouveau)], None).unwrap();

    assert!(greffe.dossiers.is_empty());
    assert_eq!(greffe.absents, vec![nouveau]);
    assert_eq!(contenu(&Index::ouvrir(&index).unwrap()), avant);
}

#[test]
fn rescanner_la_racine_entiere_revient_a_un_scan_complet() {
    let (arbre, _donnees, index) = arbre_indexe();
    fichier(&arbre.path().join("Musique/album/piste.flac"), 2 * MO);
    fs::remove_dir_all(arbre.path().join("Documents")).unwrap();

    greffer(&index, &[scanner_tout(arbre.path())], None).unwrap();

    let refait = TempDir::new().unwrap();
    let attendu = contenu(&Index::ouvrir(&indexer(arbre.path(), refait.path())).unwrap());
    assert_eq!(contenu(&Index::ouvrir(&index).unwrap()), attendu);
}

#[test]
fn plusieurs_greffes_successives_restent_justes() {
    let (arbre, _donnees, index) = arbre_indexe();
    let videos = arbre.path().join("Videos");
    let vacances = videos.join("vacances");

    // Un sous-dossier, puis son parent, puis le sous-dossier à nouveau.
    fichier(&vacances.join("photo.jpg"), 3 * MO);
    greffer(&index, &[scanner_tout(&vacances)], None).unwrap();
    fs::remove_file(videos.join("film.mkv")).unwrap();
    greffer(&index, &[scanner_tout(&videos)], None).unwrap();
    fs::remove_file(vacances.join("clip.mp4")).unwrap();
    greffer(&index, &[scanner_tout(&vacances)], None).unwrap();

    let refait = TempDir::new().unwrap();
    let attendu = contenu(&Index::ouvrir(&indexer(arbre.path(), refait.path())).unwrap());
    assert_eq!(contenu(&Index::ouvrir(&index).unwrap()), attendu);
}

#[test]
fn sans_index_la_greffe_echoue_proprement() {
    let arbre = TempDir::new().unwrap();
    let donnees = TempDir::new().unwrap();
    let index = donnees.path().join("index.sqlite");

    let erreur = greffer(&index, &[scanner_tout(arbre.path())], None).unwrap_err();

    assert!(format!("{erreur:#}").contains("scan complet"));
    assert!(!index.exists());
}

#[test]
fn les_zones_illisibles_du_dossier_sont_remplacees() {
    use std::os::unix::fs::PermissionsExt;
    // root lit tout : le test n'a de sens qu'en utilisateur normal.
    if rustix::process::geteuid().is_root() {
        return;
    }
    // Préparer : un dossier fermé au moment du scan
    let arbre = TempDir::new().unwrap();
    let ferme = arbre.path().join("Videos/prive");
    fichier(&ferme.join("secret.mkv"), 2 * MO);
    fs::set_permissions(&ferme, fs::Permissions::from_mode(0o000)).unwrap();
    let donnees = TempDir::new().unwrap();
    let index = indexer(arbre.path(), donnees.path());
    assert_eq!(
        Index::ouvrir(&index).unwrap().resume().unwrap().illisibles,
        1
    );

    // Agir : on le rouvre, puis on rescanne Videos
    fs::set_permissions(&ferme, fs::Permissions::from_mode(0o755)).unwrap();
    greffer(&index, &[scanner_tout(&arbre.path().join("Videos"))], None).unwrap();

    let relu = Index::ouvrir(&index).unwrap();
    assert_eq!(relu.resume().unwrap().illisibles, 0);
    assert!(relu.retrouver(&ferme).unwrap().is_some());
}

#[test]
fn la_cible_d_un_rescan_est_le_plus_proche_dossier_de_l_index() {
    // Préparer : un index avec un dossier exclu
    let arbre = TempDir::new().unwrap();
    fichier(&arbre.path().join("Videos/film.mkv"), 2 * MO);
    fichier(&arbre.path().join("Cache/gros.bin"), 2 * MO);
    let env = Environnement::depuis(arbre.path(), |_| None);
    let exclusions = Exclusions::depuis(&[arbre.path().join("Cache").display().to_string()], &env);
    let rapport = scanner_avec(
        arbre.path(),
        &Options {
            exclusions,
            ..Options::default()
        },
    );
    let donnees = TempDir::new().unwrap();
    let chemin = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::ZERO,
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&chemin, &scan, None).unwrap();
    let index = Index::ouvrir(&chemin).unwrap();
    let videos = arbre.path().join("Videos");

    // Vérifier
    assert_eq!(
        index.cible_de_rescan(&videos).unwrap(),
        Some(videos.clone())
    );
    assert_eq!(
        index
            .cible_de_rescan(&videos.join("cree/depuis/le-scan"))
            .unwrap(),
        Some(videos),
        "un dossier créé depuis le scan : son plus proche parent connu"
    );
    // Le contenu d'un dossier exclu n'est pas dans l'index : la cible est le
    // dossier exclu lui-même (l'interface vérifie ensuite les Réglages).
    let cache = arbre.path().join("Cache");
    assert_eq!(
        index.retrouver(&cache).unwrap().map(|(_, exclu)| exclu),
        Some(true)
    );
    assert_eq!(
        index.cible_de_rescan(&cache.join("sous")).unwrap(),
        Some(cache)
    );
    assert_eq!(
        index
            .cible_de_rescan(Path::new("/ailleurs/tout-a-fait"))
            .unwrap(),
        None
    );
}

#[test]
fn le_plan_d_un_rescan_ne_garde_que_les_dossiers_les_plus_hauts() {
    let arbre = TempDir::new().unwrap();
    let a = arbre.path().join("a");
    let ab = a.join("b");
    let ac = arbre.path().join("a c");
    fs::create_dir_all(&ab).unwrap();
    fs::create_dir_all(&ac).unwrap();

    let plan = planifier_rescan(&[
        ab.clone(),
        a.clone(),
        ac.clone(),
        a.clone(),
        arbre.path().join("disparu"),
    ]);

    let a = fs::canonicalize(a).unwrap();
    let ac = fs::canonicalize(ac).unwrap();
    assert_eq!(plan.racines, vec![a, ac]);
    assert!(!plan.est_complet());
}

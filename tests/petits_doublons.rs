//! Petits fichiers en double (AUDIT D-2) : la relecture du disque, de 16 Ko
//! à 1 Mo, et ce qu'elle laisse de côté. Tout se passe dans un dossier
//! temporaire, sans index.

use std::fs;
use std::path::{Path, PathBuf};

use j_disk_doctor::doublons::petits::{self, ResultatsPetits};
use j_disk_doctor::doublons::{Avancement, Preferences};
use j_disk_doctor::regles::{Environnement, Regles, analyser};
use j_disk_doctor::scan::exclusions::Exclusions;
use tempfile::TempDir;

const KO: usize = 1024;

/// Un contenu de `taille` octets, varié, dérivé de `graine`.
fn contenu(taille: usize, graine: u8) -> Vec<u8> {
    (0..taille)
        .map(|i| ((i % 251) as u8).wrapping_add(graine))
        .collect()
}

fn ecrire(chemin: &Path, octets: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, octets).unwrap();
}

/// Nom visible : `TempDir::new()` donnerait `/tmp/.tmpXXXX`, un dossier caché.
fn dossier() -> TempDir {
    tempfile::Builder::new()
        .prefix("jdd-petits")
        .tempdir()
        .unwrap()
}

fn chercher(racine: &Path, regles: &Regles, exclusions: &Exclusions) -> ResultatsPetits {
    petits::rechercher(
        racine,
        regles,
        exclusions,
        &Preferences::default(),
        &Avancement::default(),
    )
}

/// Les chemins de chaque groupe, triés, relatifs à `racine`.
fn chemins(resultats: &ResultatsPetits, racine: &Path) -> Vec<Vec<PathBuf>> {
    let mut groupes: Vec<Vec<PathBuf>> = resultats
        .groupes
        .iter()
        .map(|g| {
            let mut c: Vec<PathBuf> = g
                .copies
                .iter()
                .map(|c| c.chemin.strip_prefix(racine).unwrap().to_path_buf())
                .collect();
            c.sort();
            c
        })
        .collect();
    groupes.sort();
    groupes
}

#[test]
fn trois_copies_d_une_facture_de_300_ko_forment_un_groupe() {
    // Préparer
    let tmp = dossier();
    let h = tmp.path();
    let facture = contenu(300 * KO, 1);
    ecrire(&h.join("Documents/factures/facture-2026-03.pdf"), &facture);
    ecrire(&h.join("Téléchargements/facture-2026-03.pdf"), &facture);
    ecrire(&h.join("Bureau/facture (copie).pdf"), &facture);
    // Même taille, autre contenu : pas un doublon.
    ecrire(&h.join("Bureau/devis.pdf"), &contenu(300 * KO, 2));

    // Agir
    let resultats = chercher(h, &Regles::default(), &Exclusions::default());

    // Vérifier
    assert_eq!(
        chemins(&resultats, h),
        [vec![
            PathBuf::from("Bureau/facture (copie).pdf"),
            PathBuf::from("Documents/factures/facture-2026-03.pdf"),
            PathBuf::from("Téléchargements/facture-2026-03.pdf"),
        ]]
    );
    let groupe = &resultats.groupes[0];
    assert!(groupe.petit);
    assert_eq!(groupe.copies_supprimables().count(), 2);
    assert_eq!(resultats.bilan.fichiers, 4);
    assert!(!resultats.bilan.interrompue);
}

#[test]
fn les_fichiers_de_moins_de_16_ko_et_de_1_mo_et_plus_sont_laisses() {
    // Préparer : les gros sont dans l'index, les minuscules ne valent rien.
    let tmp = dossier();
    let h = tmp.path();
    for (nom, taille) in [("minuscule.txt", 4 * KO), ("gros.iso", 2048 * KO)] {
        let octets = contenu(taille, 3);
        ecrire(&h.join("a").join(nom), &octets);
        ecrire(&h.join("b").join(nom), &octets);
    }

    // Agir
    let resultats = chercher(h, &Regles::default(), &Exclusions::default());

    // Vérifier
    assert!(resultats.groupes.is_empty(), "{:?}", resultats.groupes);
    assert_eq!(resultats.bilan.fichiers, 0);
}

#[test]
fn les_donnees_d_outils_de_projets_et_les_exclusions_ne_sont_pas_relues() {
    // Préparer : une copie de référence, et la même ailleurs, à ne pas relire.
    let tmp = dossier();
    let h = tmp.path();
    let octets = contenu(64 * KO, 4);
    ecrire(&h.join("Documents/notes.odt"), &octets);
    let ailleurs = [
        ".config/appli/notes.odt",         // dossier caché
        "outils/node_modules/x/notes.odt", // dossier d'outil
        "site/package.json",               // projet repéré…
        "site/public/notes.odt",           // …et son contenu
        "depot/.git/HEAD",                 // dépôt git…
        "depot/doc/notes.odt",             // …et son contenu
        "Archives/notes.odt",              // exclusion de l'utilisateur
        "Cache-appli/notes.odt",           // zone d'une règle non protégée
    ];
    for relatif in ailleurs {
        ecrire(&h.join(relatif), &octets);
    }
    let env = Environnement::depuis(h, |_| None);
    let exclusions = Exclusions::depuis(&["~/Archives".to_string()], &env);
    let mut regles = Regles::default();
    regles.ajouter(
        analyser(
            r#"
[[regle]]
id = "cache-test"
nom = "Cache de test"
famille = "Test"
chemins = ["~/Cache-appli"]
risque = "regenerable"
c_est_quoi = "Un cache."
"#,
            "test.toml",
            &env,
        )
        .unwrap(),
    );

    // Agir
    let resultats = chercher(h, &regles, &exclusions);

    // Vérifier : seule la copie de Documents reste, donc aucun groupe.
    assert!(resultats.groupes.is_empty(), "{:?}", resultats.groupes);
    let sautes = &resultats.bilan.sautes;
    assert_eq!(sautes.get("dossiers cachés"), Some(&1));
    assert_eq!(sautes.get("dossiers d'outils"), Some(&1));
    assert_eq!(sautes.get("projets et dépôts git"), Some(&2));
    assert_eq!(sautes.get("vos exclusions"), Some(&1));
    assert_eq!(
        sautes.get("caches et dossiers décrits par une règle"),
        Some(&1)
    );
}

#[test]
fn deux_noms_du_meme_fichier_ne_sont_pas_des_doublons() {
    // Préparer : un lien physique, en supprimer un ne libère rien.
    let tmp = dossier();
    let h = tmp.path();
    ecrire(&h.join("a/lettre.odt"), &contenu(40 * KO, 5));
    fs::create_dir_all(h.join("b")).unwrap();
    fs::hard_link(h.join("a/lettre.odt"), h.join("b/lettre.odt")).unwrap();

    // Agir
    let resultats = chercher(h, &Regles::default(), &Exclusions::default());

    // Vérifier
    assert!(resultats.groupes.is_empty(), "{:?}", resultats.groupes);
}

#[test]
fn une_copie_protegee_est_toujours_l_exemplaire_garde() {
    // Préparer
    let tmp = dossier();
    let h = tmp.path();
    let octets = contenu(100 * KO, 6);
    ecrire(&h.join("Coffre/contrat.pdf"), &octets);
    ecrire(&h.join("Téléchargements/contrat.pdf"), &octets);
    let env = Environnement::depuis(h, |_| None);
    let mut regles = Regles::default();
    regles.ajouter(
        analyser(
            r#"
[[regle]]
id = "coffre"
nom = "Coffre"
famille = "Test"
chemins = ["~/Coffre"]
risque = "protege"
c_est_quoi = "À garder."
"#,
            "test.toml",
            &env,
        )
        .unwrap(),
    );

    // Agir
    let resultats = chercher(h, &regles, &Exclusions::default());

    // Vérifier
    let groupe = &resultats.groupes[0];
    assert_eq!(
        groupe.exemplaire_garde().chemin,
        h.join("Coffre/contrat.pdf")
    );
    assert!(groupe.exemplaire_garde().protegee);
}

#[test]
fn une_recherche_annulee_s_arrete_et_le_dit() {
    // Préparer
    let tmp = dossier();
    let h = tmp.path();
    let octets = contenu(20 * KO, 7);
    ecrire(&h.join("a/x.bin"), &octets);
    ecrire(&h.join("b/x.bin"), &octets);
    let avancement = Avancement::default();
    avancement.annuler();

    // Agir
    let resultats = petits::rechercher(
        h,
        &Regles::default(),
        &Exclusions::default(),
        &Preferences::default(),
        &avancement,
    );

    // Vérifier
    assert!(resultats.groupes.is_empty());
    assert!(resultats.bilan.interrompue);
}

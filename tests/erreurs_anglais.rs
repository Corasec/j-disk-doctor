//! Les erreurs techniques en anglais (E9-7, audit de l'interface anglaise) :
//! index absent, dossier impossible à créer. Dossiers jetables seulement.
//!
//! Chaque test met **son** fil en anglais (`textes::pour_ce_test`).

use std::os::unix::fs::PermissionsExt;

use std::time::Duration;

use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::textes::{self, Langue};
use tempfile::TempDir;

#[test]
fn un_index_absent_le_dit_en_anglais() {
    // Préparer
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let dossier = TempDir::new().unwrap();

    // Agir
    let Err(erreur) = Index::ouvrir(&dossier.path().join("index.sqlite")) else {
        panic!("index absent ouvert");
    };

    // Vérifier
    assert_eq!(erreur.to_string(), "no index: run a scan first (jdd scan)");
}

#[test]
fn un_index_impossible_a_ecrire_le_dit_en_anglais() {
    // Préparer : l'index irait dans un dossier en lecture seule (sans effet
    // en root, qui écrit partout : le test n'a alors rien à vérifier).
    if rustix::process::geteuid().is_root() {
        return;
    }
    let _anglais = textes::pour_ce_test(Langue::Anglais);
    let dossier = TempDir::new().unwrap();
    std::fs::write(dossier.path().join("a.txt"), "x").unwrap();
    let rapport = scanner(dossier.path(), &Options::default(), &Progression::default()).unwrap();
    let ferme = dossier.path().join("ferme");
    std::fs::create_dir(&ferme).unwrap();
    std::fs::set_permissions(&ferme, std::fs::Permissions::from_mode(0o500)).unwrap();
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };

    // Agir
    let resultat = enregistrer(&ferme.join("donnees/index.sqlite"), &scan, None);
    std::fs::set_permissions(&ferme, std::fs::Permissions::from_mode(0o700)).unwrap();

    // Vérifier : le contexte et la cause, en anglais.
    let texte = j_disk_doctor::erreur::chaine(&resultat.unwrap_err());
    assert!(texte.starts_with("cannot open "), "{texte}");
    assert!(texte.contains("it must be a real folder"), "{texte}");
    assert!(!texte.contains("impossible"), "{texte}");
}

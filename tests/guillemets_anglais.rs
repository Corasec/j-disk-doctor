//! Garde-fou (E9-7, audit de l'interface anglaise) : les textes anglais du
//! catalogue s'écrivent avec des guillemets droits "…", jamais « … ».
//!
//! Le test lit les sources de `src/textes/` : les blocs `impl … for Anglais`
//! et, dans `aide.rs`, les tables anglaises (`…_EN`). Les commentaires,
//! écrits en français, sont ignorés.

use std::fs;
use std::path::Path;

/// Les lignes anglaises d'un fichier du catalogue, avec leur numéro.
fn lignes_anglaises(texte: &str) -> Vec<(usize, &str)> {
    let mut trouvees = Vec::new();
    let mut profondeur: i64 = 0;
    let mut dans_impl = false;
    let mut dans_table = false;
    for (i, ligne) in texte.lines().enumerate() {
        let nette = ligne.trim_start();
        if nette.starts_with("impl ") && nette.contains(" for Anglais") {
            dans_impl = true;
            profondeur = 0;
        }
        if nette.starts_with("const ") {
            dans_table = nette.contains("_EN");
        }
        if dans_impl {
            profondeur += ligne.matches('{').count() as i64;
            profondeur -= ligne.matches('}').count() as i64;
        }
        if (dans_impl || dans_table) && !nette.starts_with("//") {
            trouvees.push((i + 1, ligne));
        }
        if dans_impl && profondeur == 0 && ligne.contains('}') {
            dans_impl = false;
        }
    }
    trouvees
}

#[test]
fn les_textes_anglais_n_ont_pas_de_guillemets_francais() {
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/textes");
    let mut fautes = Vec::new();
    let mut lues = 0;
    for entree in fs::read_dir(&dossier).unwrap() {
        let chemin = entree.unwrap().path();
        if chemin.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let texte = fs::read_to_string(&chemin).unwrap();
        let nom = chemin.file_name().unwrap().to_string_lossy().into_owned();
        for (numero, ligne) in lignes_anglaises(&texte) {
            lues += 1;
            if ligne.contains('«') || ligne.contains('»') {
                fautes.push(format!("{nom}:{numero}: {}", ligne.trim()));
            }
        }
    }
    // Le test lit bien quelque chose (un changement de structure du
    // catalogue le rendrait sinon muet).
    assert!(lues > 1000, "seulement {lues} lignes anglaises lues");
    assert!(
        fautes.is_empty(),
        "guillemets français dans les textes anglais :\n{}",
        fautes.join("\n")
    );
}

#[test]
fn le_garde_fou_repere_bien_des_guillemets_francais() {
    let texte = "impl Truc for Anglais {\n    fn a(&self) -> &str {\n        \"« x »\"\n    }\n}\n";
    let lignes = lignes_anglaises(texte);
    assert!(lignes.iter().any(|(_, l)| l.contains('«')));
    let francais =
        "impl Truc for Francais {\n    fn a(&self) -> &str {\n        \"« x »\"\n    }\n}\n";
    assert!(lignes_anglaises(francais).is_empty());
}

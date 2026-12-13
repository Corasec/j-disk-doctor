//! Onglet Docker : lecture de la réponse du moteur et règles de ce qui est
//! gardé ou proposé (D-33). Aucun vrai moteur n'est touché : une réponse
//! type, et un faux `docker` dans un `PATH` jetable.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use j_disk_doctor::docker::{self, Garde, Inventaire, Reference};
use tempfile::TempDir;

/// Une réponse de `docker system df -v --format '{{json .}}'`, au format
/// réel (toutes les valeurs en texte).
const REPONSE: &str = include_str!("donnees/docker-system-df.json");

fn inventaire_evalue(references: &[Reference]) -> Inventaire {
    let mut inventaire = docker::analyser(REPONSE).unwrap();
    docker::evaluer(
        &mut inventaire,
        references,
        &["boutique".into(), "vitrine".into()],
        1,
    );
    inventaire
}

/// Les noms des images proposées (non gardées).
fn proposees(inventaire: &Inventaire) -> Vec<String> {
    let mut noms: Vec<String> = inventaire
        .images
        .iter()
        .filter(|i| i.gardee.is_none())
        .map(|i| i.nom())
        .collect();
    noms.sort();
    noms
}

#[test]
fn la_reponse_du_moteur_est_lue_en_octets_et_en_dates() {
    // Agir
    let inventaire = docker::analyser(REPONSE).unwrap();

    // Vérifier
    assert_eq!(inventaire.images.len(), 6);
    assert_eq!(inventaire.images[0].id, "aaaa00000000");
    assert_eq!(inventaire.images[0].unique, 300_000_000);
    assert_eq!(inventaire.conteneurs[0].volumes, ["donnees-pg"]);
    assert_eq!(
        inventaire.volumes[0].projet_compose.as_deref(),
        Some("boutique")
    );
    assert!(inventaire.volumes[1].anonyme);
    assert_eq!(inventaire.taille_cache(), 3_500_000_000);
}

#[test]
fn on_garde_le_dernier_tag_du_depot_et_les_images_utilisees() {
    // Agir
    let inventaire = inventaire_evalue(&[]);

    // Vérifier : postgres:16 (la plus récente), postgres:15 (conteneur),
    // nginx:1.25 (la plus récente) sont gardées.
    assert_eq!(
        proposees(&inventaire),
        ["<none> (dddd00000000)", "nginx:1.20", "postgres:14"]
    );
    let raison = |nom: &str| {
        inventaire
            .images
            .iter()
            .find(|i| i.nom() == nom)
            .unwrap()
            .gardee
            .clone()
            .unwrap()
    };
    assert_eq!(raison("postgres:16"), Garde::PlusRecentes(1), "★");
    assert_eq!(raison("postgres:15"), Garde::ParConteneur);
}

#[test]
fn une_image_citee_par_un_projet_est_gardee() {
    // Préparer : le Dockerfile du projet « vitrine » part de nginx:1.20.
    let references = [Reference {
        image: "nginx:1.20".into(),
        projet: 1,
        source: "Dockerfile".into(),
    }];

    // Agir
    let inventaire = inventaire_evalue(&references);

    // Vérifier
    let nginx = inventaire
        .images
        .iter()
        .find(|i| i.nom() == "nginx:1.20")
        .unwrap();
    let garde = nginx.gardee.as_ref().unwrap();
    assert_eq!(
        *garde,
        Garde::CiteeParProjet {
            projet: "vitrine".into(),
            source: "Dockerfile".into()
        }
    );
    assert_eq!(garde.texte(), "citée par le projet vitrine (Dockerfile)");
}

#[test]
fn un_conteneur_en_marche_et_un_volume_monte_sont_gardes() {
    // Agir
    let inventaire = inventaire_evalue(&[]);

    // Vérifier
    let base = &inventaire.conteneurs[0];
    let cache = &inventaire.conteneurs[1];
    assert!(base.gardee.is_none(), "arrêté : proposé (à vérifier)");
    assert!(matches!(cache.gardee, Some(Garde::EnMarche(_))));
    assert_eq!(inventaire.volumes[0].gardee, Some(Garde::MontePar(1)));
    assert_eq!(
        Garde::MontePar(1).texte(),
        "monté par 1 conteneur",
        "en français par défaut dans les tests"
    );
    assert!(
        inventaire.volumes[1].gardee.is_none(),
        "orphelin : proposé (à vérifier)"
    );
}

#[test]
fn le_cache_liberable_epargne_le_recent_et_ce_qui_sert() {
    // Préparer : le 8 décembre 2026.
    let maintenant = docker::date("2026-12-08 12:00:00 +0000 UTC").unwrap();

    // Agir
    let inventaire = docker::analyser(REPONSE).unwrap();

    // Vérifier : seul l'élément de 2 Go (2024, hors usage) part à 7 jours.
    assert_eq!(inventaire.cache_liberable(7, maintenant), 2_000_000_000);
    assert_eq!(inventaire.cache_liberable(0, maintenant), 2_500_000_000);
}

/// Un faux moteur : un script qui écrit `sortie` et `erreurs`, et finit
/// avec `code`.
fn faux_moteur(sortie: &str, erreurs: &str, code: i32) -> (TempDir, docker::Moteur) {
    let bin = TempDir::new().unwrap();
    let programme = bin.path().join("docker");
    fs::write(bin.path().join("sortie.json"), sortie).unwrap();
    fs::write(
        &programme,
        format!(
            "#!/bin/sh\ncat '{}'\necho '{erreurs}' >&2\nexit {code}\n",
            bin.path().join("sortie.json").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();
    let moteur = docker::moteur(bin.path().as_os_str()).unwrap();
    (bin, moteur)
}

#[test]
fn le_moteur_est_interroge_par_sa_ligne_de_commande() {
    // Préparer
    let (_bin, moteur) = faux_moteur(REPONSE, "", 0);

    // Agir
    let inventaire = docker::lire(&moteur).unwrap();

    // Vérifier
    assert_eq!(moteur.nom, "docker");
    assert_eq!(inventaire.images.len(), 6);
}

#[test]
fn un_acces_refuse_au_demon_est_explique_sans_passer_root() {
    // Préparer
    let (_bin, moteur) = faux_moteur(
        "",
        "permission denied while trying to connect to the Docker daemon socket",
        1,
    );

    // Agir
    let erreur = docker::lire(&moteur).unwrap_err();

    // Vérifier
    assert!(erreur.contains("groupe « docker »"), "{erreur}");
    assert!(erreur.contains("jamais root"), "{erreur}");
}

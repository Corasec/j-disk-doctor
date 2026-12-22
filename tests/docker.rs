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

// --- Podman (AUDIT P-18) ---------------------------------------------------------

/// Les réponses d'un vrai Podman 6.2 (essai en conteneur, `tests/donnees/
/// podman/`) : images appli:1 et appli:2, une image sans nom, alpine ; le
/// conteneur « ancien » (arrêté, sur appli:1, volumes « donnees » et un
/// anonyme) et « serveur » (en marche, sur appli:2) ; le volume
/// « cache-projet » d'un projet podman-compose, monté par personne.
const PODMAN_IMAGES: &str = include_str!("donnees/podman/images.json");
const PODMAN_PS: &str = include_str!("donnees/podman/ps.json");
const PODMAN_INSPECT: &str = include_str!("donnees/podman/inspect.json");
const PODMAN_VOLUMES: &str = include_str!("donnees/podman/volumes.json");
const PODMAN_TABLEAU: &str = include_str!("donnees/podman/system-df.txt");

fn inventaire_podman(tableau: &str) -> Inventaire {
    let mut inventaire = docker::analyser_podman(
        PODMAN_IMAGES,
        PODMAN_PS,
        PODMAN_INSPECT,
        PODMAN_VOLUMES,
        tableau,
    )
    .unwrap();
    docker::evaluer(&mut inventaire, &[], &[], 1);
    inventaire
}

#[test]
fn podman_est_lu_et_seuls_l_image_sans_nom_et_le_conteneur_arrete_sont_proposes() {
    // Agir
    let inventaire = inventaire_podman(PODMAN_TABLEAU);

    // Vérifier : les images des deux conteneurs gardées, alpine gardée
    // (dernière de son dépôt), l'image sans nom proposée.
    assert_eq!(inventaire.images.len(), 4);
    assert_eq!(proposees(&inventaire), ["<none> (d36d0bb23e28)"]);
    let appli_1 = inventaire
        .images
        .iter()
        .find(|i| i.nom() == "localhost/appli:1")
        .unwrap();
    assert_eq!(appli_1.gardee, Some(Garde::ParConteneur));
    assert_eq!(appli_1.taille, 8_752_678);
    // Le conteneur en marche gardé, l'arrêté proposé, avec sa couche.
    let serveur = inventaire
        .conteneurs
        .iter()
        .find(|c| c.nom == "serveur")
        .unwrap();
    assert!(matches!(serveur.gardee, Some(Garde::EnMarche(_))));
    let ancien = inventaire
        .conteneurs
        .iter()
        .find(|c| c.nom == "ancien")
        .unwrap();
    assert_eq!(ancien.gardee, None);
    assert_eq!(ancien.taille, 1_012_063);
    assert!(ancien.volumes.contains(&"donnees".to_string()));
}

#[test]
fn les_volumes_de_podman_ont_leur_taille_leurs_liens_et_leur_projet() {
    // Agir
    let inventaire = inventaire_podman(PODMAN_TABLEAU);

    // Vérifier
    let volume = |debut: &str| {
        inventaire
            .volumes
            .iter()
            .find(|v| v.nom.starts_with(debut))
            .unwrap()
    };
    let donnees = volume("donnees");
    assert_eq!((donnees.taille, donnees.taille_connue), (3_000_000, true));
    assert_eq!(donnees.gardee, Some(Garde::MontePar(1)));
    let anonyme = volume("a70d38c7");
    assert!(anonyme.anonyme);
    assert_eq!(anonyme.taille, 1_500_000);
    assert_eq!(anonyme.gardee, Some(Garde::MontePar(1)));
    let projet = volume("cache-projet");
    assert_eq!(projet.projet_compose.as_deref(), Some("projet-a"));
    assert_eq!(projet.gardee, None);
}

#[test]
fn sans_le_tableau_de_podman_les_volumes_restent_gardes_par_leurs_conteneurs() {
    // Préparer : `podman system df -v` a échoué (tableau vide).

    // Agir
    let inventaire = inventaire_podman("");

    // Vérifier : tailles inconnues, mais le volume monté reste gardé (le
    // lien vient de `container inspect`).
    assert!(inventaire.volumes.iter().all(|v| !v.taille_connue));
    let donnees = inventaire
        .volumes
        .iter()
        .find(|v| v.nom == "donnees")
        .unwrap();
    assert_eq!(donnees.gardee, Some(Garde::MontePar(1)));
}

/// Un faux `podman` qui répond les captures selon sa commande.
fn faux_podman() -> (TempDir, docker::Moteur) {
    let bin = TempDir::new().unwrap();
    let donnees = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/donnees/podman");
    let programme = bin.path().join("podman");
    fs::write(
        &programme,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n\
             images) cat '{donnees}/images.json' ;;\n\
             ps) cat '{donnees}/ps.json' ;;\n\
             container) cat '{donnees}/inspect.json' ;;\n\
             volume) cat '{donnees}/volumes.json' ;;\n\
             system) [ \"$3\" = --format ] && {{ echo 'Error: cannot combine --format and --verbose flags' >&2; exit 125; }}\n\
             cat '{donnees}/system-df.txt' ;;\n\
             esac\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&programme, fs::Permissions::from_mode(0o755)).unwrap();
    let moteur = docker::moteur(bin.path().as_os_str()).unwrap();
    (bin, moteur)
}

#[test]
fn podman_est_interroge_par_ses_propres_commandes() {
    // Préparer : un faux podman qui, comme le vrai, refuse `system df -v
    // --format`.
    let (_bin, moteur) = faux_podman();

    // Agir
    let inventaire = docker::lire(&moteur).unwrap();

    // Vérifier
    assert_eq!(moteur.nom, "podman");
    assert_eq!(inventaire.images.len(), 4);
    assert_eq!(inventaire.conteneurs.len(), 2);
    assert_eq!(inventaire.volumes.len(), 3);
    assert!(inventaire.volumes.iter().all(|v| v.taille_connue));
}

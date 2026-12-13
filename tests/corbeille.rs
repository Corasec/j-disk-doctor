//! Tests de la mise à la corbeille.
//!
//! Tout se passe dans des dossiers temporaires, avec une **fausse corbeille
//! personnelle** elle aussi temporaire : la vraie corbeille n'est jamais
//! touchée. Les deux sont sur le même système de fichiers (`/tmp`), comme une
//! corbeille personnelle et le dossier personnel en vrai.

use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use j_disk_doctor::corbeille::{self, Blocage, Contexte};
use j_disk_doctor::doublons::{Avancement, presque};
use j_disk_doctor::panier::admissibilite::Refus;
use j_disk_doctor::panier::{Element, ExemplaireGarde, Identite};
use j_disk_doctor::scan::montages::Montage;
use tempfile::TempDir;

struct Banc {
    /// Là où sont les éléments à mettre à la corbeille.
    arbre: TempDir,
    /// Contient la fausse corbeille personnelle, `Trash/`.
    _donnees: TempDir,
    ctx: Contexte,
}

impl Banc {
    fn nouveau() -> Self {
        let arbre = TempDir::new().unwrap();
        let donnees = TempDir::new().unwrap();
        let ctx = Contexte {
            personnelle: donnees.path().join("Trash"),
            regles: Default::default(),
            montages: Vec::new(),
        };
        Self {
            arbre,
            _donnees: donnees,
            ctx,
        }
    }

    fn chemin(&self, relatif: &str) -> PathBuf {
        self.arbre.path().join(relatif)
    }

    fn corbeille(&self, relatif: &str) -> PathBuf {
        self.ctx.personnelle.join(relatif)
    }
}

/// Un élément du panier pour ce chemin, avec son identité actuelle (comme au scan).
fn element(chemin: &Path) -> Element {
    let meta = fs::symlink_metadata(chemin).unwrap();
    Element {
        chemin: chemin.to_path_buf(),
        identite: Identite::de(&meta),
        taille: meta.len(),
        est_dossier: meta.is_dir(),
        risque: None,
        regle: None,
        fermer_avant: Vec::new(),
        depots: Vec::new(),
        ignore_dans: None,
        avertissement: None,
        doublon: None,
        reinstaller: None,
    }
}

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

// --- Ce qui doit marcher ------------------------------------------------------------

#[test]
fn un_fichier_part_a_la_corbeille_avec_son_trashinfo() {
    // Préparer
    let banc = Banc::nouveau();
    let fichier = banc.chemin("Téléchargements/mon film.mkv");
    ecrire(&fichier, "film");

    // Agir
    let destination = corbeille::mettre(&element(&fichier), &banc.ctx).unwrap();

    // Vérifier : parti de sa place, intact dans files/, décrit dans info/
    assert!(!fichier.exists());
    assert_eq!(destination, banc.corbeille("files/mon film.mkv"));
    assert_eq!(fs::read_to_string(&destination).unwrap(), "film");
    let info = fs::read_to_string(banc.corbeille("info/mon film.mkv.trashinfo")).unwrap();
    let attendu = format!(
        "Path={}/T%C3%A9l%C3%A9chargements/mon%20film.mkv",
        banc.arbre.path().display()
    );
    assert!(info.starts_with("[Trash Info]\n"), "{info}");
    assert!(info.contains(&attendu), "{info}");
    assert!(info.contains("\nDeletionDate=20"), "{info}");
}

#[test]
fn un_dossier_part_en_entier() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("cache/a/b.bin"), "b");
    ecrire(&banc.chemin("cache/c.bin"), "c");

    corbeille::mettre(&element(&banc.chemin("cache")), &banc.ctx).unwrap();

    assert!(!banc.chemin("cache").exists());
    assert_eq!(
        fs::read_to_string(banc.corbeille("files/cache/a/b.bin")).unwrap(),
        "b"
    );
}

#[test]
fn un_nom_deja_pris_dans_la_corbeille_devient_nom_point_2() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("un/notes.txt"), "1");
    ecrire(&banc.chemin("deux/notes.txt"), "2");
    corbeille::mettre(&element(&banc.chemin("un/notes.txt")), &banc.ctx).unwrap();

    let destination =
        corbeille::mettre(&element(&banc.chemin("deux/notes.txt")), &banc.ctx).unwrap();

    assert_eq!(destination, banc.corbeille("files/notes.txt.2"));
    assert!(banc.corbeille("info/notes.txt.2.trashinfo").exists());
    // Le premier n'a pas été écrasé.
    assert_eq!(
        fs::read_to_string(banc.corbeille("files/notes.txt")).unwrap(),
        "1"
    );
}

// --- S-4 : ce n'est plus le même élément ---------------------------------------------

#[test]
fn un_element_remplace_depuis_le_scan_est_laisse_en_place() {
    // Préparer : on note l'élément, puis un autre fichier prend sa place
    let banc = Banc::nouveau();
    let fichier = banc.chemin("rapport.pdf");
    ecrire(&fichier, "ancien");
    let note = element(&fichier);
    // Garder l'ancien ouvert empêche le système de redonner son numéro
    // d'inode au nouveau (limite connue de S-4, voir docs/SCOPE.md).
    let _ancien = File::open(&fichier).unwrap();
    fs::remove_file(&fichier).unwrap();
    ecrire(&fichier, "nouveau, précieux");

    // Agir
    let resultat = corbeille::mettre(&note, &banc.ctx);

    // Vérifier
    assert!(matches!(resultat, Err(Blocage::Change(_))), "{resultat:?}");
    assert_eq!(fs::read_to_string(&fichier).unwrap(), "nouveau, précieux");
}

#[test]
fn un_inode_redonne_a_un_autre_element_est_reconnu_a_sa_date_de_naissance() {
    // Préparer : le cas que le disque et l'inode ne voient pas (E4-17).
    // Un inode libéré redonné à un nouveau fichier ne se provoque pas à
    // coup sûr ; on le simule : même disque, même inode, mais la date de
    // naissance notée n'est plus celle du fichier en place.
    let banc = Banc::nouveau();
    let fichier = banc.chemin("rapport.pdf");
    ecrire(&fichier, "nouveau, précieux");
    let mut note = element(&fichier);
    let Some(naissance) = note.identite.naissance else {
        eprintln!("ce système de fichiers ne donne pas la date de naissance : test sans objet");
        return;
    };
    note.identite.naissance = Some(naissance - 1);

    // Agir
    let resultat = corbeille::mettre(&note, &banc.ctx);

    // Vérifier : refusé, le fichier reste en place
    assert!(matches!(resultat, Err(Blocage::Change(_))), "{resultat:?}");
    assert_eq!(fs::read_to_string(&fichier).unwrap(), "nouveau, précieux");
}

#[test]
fn sans_date_de_naissance_le_disque_et_l_inode_suffisent() {
    // Préparer : naissance inconnue au scan (NFS, FUSE, vieux noyau)
    let banc = Banc::nouveau();
    let fichier = banc.chemin("vieux.iso");
    ecrire(&fichier, "iso");
    let mut note = element(&fichier);
    note.identite.naissance = None;

    // Agir
    let resultat = corbeille::mettre(&note, &banc.ctx);

    // Vérifier : repli sur la vérification d'avant E4-17, l'élément part
    assert!(resultat.is_ok(), "{resultat:?}");
    assert!(!fichier.exists());
}

#[test]
fn la_date_de_naissance_lue_au_scan_est_celle_que_verifie_la_corbeille() {
    // Préparer : la date donnée par la bibliothèque standard (scan) et
    // celle lue par `statx` (vérification) doivent s'accorder à la
    // nanoseconde, sinon tout serait refusé.
    let banc = Banc::nouveau();
    let dossier = banc.chemin("projet/cache");
    ecrire(&dossier.join("a.bin"), "a");
    let note = element(&dossier);
    if note.identite.naissance.is_none() {
        eprintln!("ce système de fichiers ne donne pas la date de naissance : test sans objet");
        return;
    }

    // Agir
    let resultat = corbeille::mettre(&note, &banc.ctx);

    // Vérifier
    assert!(resultat.is_ok(), "{resultat:?}");
}

#[test]
fn un_refus_du_systeme_nomme_le_dossier_en_cause() {
    // root passe outre les droits : rien à vérifier dans ce cas.
    if rustix::process::geteuid().is_root() {
        return;
    }
    // Préparer : un fichier dans un dossier en lecture seule.
    use std::os::unix::fs::PermissionsExt;
    let banc = Banc::nouveau();
    let fichier = banc.chemin("archives/vieux.tar");
    ecrire(&fichier, "x");
    let dossier = banc.chemin("archives");
    fs::set_permissions(&dossier, fs::Permissions::from_mode(0o555)).unwrap();

    // Agir
    let resultat = corbeille::mettre(&element(&fichier), &banc.ctx);
    fs::set_permissions(&dossier, fs::Permissions::from_mode(0o755)).unwrap();

    // Vérifier : laissé en place, et la raison dit quel dossier (AUDIT L3-6).
    assert!(fichier.exists());
    match resultat {
        Err(Blocage::Panier(Refus::PasLesDroits { raison })) => {
            assert!(raison.contains(&dossier.display().to_string()), "{raison}");
            assert!(raison.contains("n'est pas modifiable"), "{raison}");
        }
        autre => panic!("refus attendu, obtenu : {autre:?}"),
    }
}

#[test]
fn un_element_disparu_est_signale() {
    let banc = Banc::nouveau();
    let fichier = banc.chemin("x");
    ecrire(&fichier, "x");
    let note = element(&fichier);
    fs::remove_file(&fichier).unwrap();

    assert_eq!(corbeille::mettre(&note, &banc.ctx), Err(Blocage::Disparu));
}

#[test]
fn un_dossier_du_chemin_devenu_lien_bloque_tout() {
    // Préparer : `projet/cache` est noté, puis `projet` devient un lien vers
    // un autre dossier qui a lui aussi un `cache`.
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("projet/cache/x"), "x");
    let note = element(&banc.chemin("projet/cache"));
    fs::rename(banc.chemin("projet"), banc.chemin("projet-original")).unwrap();
    ecrire(&banc.chemin("autre/cache/y"), "à garder");
    std::os::unix::fs::symlink(banc.chemin("autre"), banc.chemin("projet")).unwrap();

    let resultat = corbeille::mettre(&note, &banc.ctx);

    assert!(matches!(resultat, Err(Blocage::Change(_))), "{resultat:?}");
    assert!(banc.chemin("autre/cache/y").exists());
}

// --- S-5 : un disque monté à l'intérieur ----------------------------------------------

#[test]
fn un_dossier_contenant_un_point_de_montage_est_laisse_en_place() {
    // Monter un vrai disque demande root : on simule la table des montages.
    let mut banc = Banc::nouveau();
    ecrire(&banc.chemin("media/cle/photo.jpg"), "x");
    banc.ctx.montages.push(Montage {
        peripherique: "8:17".into(),
        racine: "/".into(),
        point: banc.chemin("media/cle"),
        type_fs: "vfat".into(),
        source: "/dev/sdb1".into(),
        options: "rw,relatime".into(),
    });

    let resultat = corbeille::mettre(&element(&banc.chemin("media")), &banc.ctx);

    assert_eq!(resultat, Err(Blocage::Montage(banc.chemin("media/cle"))));
    assert!(banc.chemin("media/cle/photo.jpg").exists());
}

// --- S-9 : programmes en cours ---------------------------------------------------------

/// Lance `sleep 30` dans `dossier` ; il est arrêté quand la garde est détruite.
struct Programme(std::process::Child);

impl Programme {
    fn lancer_dans(dossier: &Path) -> Self {
        Self(
            Command::new("sleep")
                .arg("30")
                .current_dir(dossier)
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for Programme {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn un_dossier_utilise_par_un_programme_est_laisse_en_place() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("en-cours/x"), "x");
    let _programme = Programme::lancer_dans(&banc.chemin("en-cours"));

    let resultat = corbeille::mettre(&element(&banc.chemin("en-cours")), &banc.ctx);

    let Err(Blocage::FichiersOuverts(programmes)) = resultat else {
        panic!("{resultat:?}");
    };
    assert!(programmes.iter().any(|p| p.nom == "sleep"));
    assert!(banc.chemin("en-cours/x").exists());
}

#[test]
fn un_programme_a_fermer_avant_qui_tourne_bloque() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("profil/x"), "x");
    let _programme = Programme::lancer_dans(banc.arbre.path().parent().unwrap());
    let mut note = element(&banc.chemin("profil"));
    note.fermer_avant = vec!["sleep".into()];

    let resultat = corbeille::mettre(&note, &banc.ctx);

    assert_eq!(
        resultat,
        Err(Blocage::ProgrammesLances(vec!["sleep".into()]))
    );
    assert!(banc.chemin("profil/x").exists());
}

// --- Revérifications du panier ---------------------------------------------------------

fn git(dossier: &Path, arguments: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dossier)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn un_depot_modifie_apres_l_ajout_au_panier_bloque() {
    // Préparer : un dépôt propre et poussé au moment de l'ajout…
    let banc = Banc::nouveau();
    let distant = banc.chemin("distant.git");
    let depot = banc.chemin("projets/app");
    ecrire(&depot.join("main.rs"), "fn main() {}");
    if !git(banc.arbre.path(), &["init", "--bare", "distant.git"])
        || !git(&depot, &["init", "-b", "main"])
        || !git(&depot, &["add", "."])
        || !git(&depot, &["commit", "-m", "premier"])
        || !git(
            &depot,
            &["remote", "add", "origin", distant.to_str().unwrap()],
        )
        || !git(&depot, &["push", "-u", "origin", "main"])
    {
        return; // git absent : rien à tester
    }
    let mut note = element(&banc.chemin("projets"));
    note.depots = vec![depot.clone()];
    // … puis du travail non commité arrive.
    ecrire(&depot.join("nouveau.rs"), "travail en cours");

    let resultat = corbeille::mettre(&note, &banc.ctx);

    assert!(
        matches!(resultat, Err(Blocage::Panier(Refus::DepotGit { .. }))),
        "{resultat:?}"
    );
    assert!(depot.join("nouveau.rs").exists());
}

#[test]
fn un_dossier_qui_contient_la_corbeille_est_laisse_en_place() {
    let arbre = TempDir::new().unwrap();
    ecrire(&arbre.path().join("donnees/x"), "x");
    let ctx = Contexte {
        personnelle: arbre.path().join("donnees/Trash"),
        regles: Default::default(),
        montages: Vec::new(),
    };

    let resultat = corbeille::mettre(&element(&arbre.path().join("donnees")), &ctx);

    assert_eq!(resultat, Err(Blocage::DansLaCorbeille));
    assert!(arbre.path().join("donnees/x").exists());
}

// --- S-8 : une autre partition ----------------------------------------------------------

/// Les tests qui touchent à la corbeille de `/dev/shm` passent l'un après
/// l'autre : l'un la crée puis la supprime, l'autre vérifie qu'elle n'apparaît
/// pas. En parallèle, le second verrait passer la corbeille du premier.
fn verrou_shm() -> std::sync::MutexGuard<'static, ()> {
    static VERROU: std::sync::Mutex<()> = std::sync::Mutex::new(());
    // Un test qui a échoué en tenant le verrou l'« empoisonne » : on le
    // reprend quand même, l'état protégé (rien) ne peut pas être abîmé.
    VERROU.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn sur_une_autre_partition_l_element_va_dans_la_corbeille_de_cette_partition() {
    let _verrou = verrou_shm();
    // `/dev/shm` est un système de fichiers en mémoire (tmpfs), présent sur
    // presque toutes les distributions : un vrai « autre disque » sans root.
    let shm = Path::new("/dev/shm");
    let banc = Banc::nouveau();
    let Ok(meta_shm) = fs::metadata(shm) else {
        return;
    };
    if meta_shm.dev() == fs::metadata(banc.arbre.path()).unwrap().dev() {
        return; // même disque que /tmp : rien à tester ici
    }
    let uid = rustix::process::geteuid().as_raw();
    let corbeille_shm = shm.join(format!(".Trash-{uid}"));
    let existait = corbeille_shm.exists();
    let dossier = tempfile::Builder::new()
        .prefix("jdd-essai-")
        .tempdir_in(shm)
        .unwrap();
    let fichier = dossier.path().join("essai.bin");
    ecrire(&fichier, "x");

    let resultat = corbeille::mettre(&element(&fichier), &banc.ctx);

    // Nettoyer d'abord ce que le test a créé, et seulement cela.
    let nom = dossier
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    if let Ok(destination) = &resultat {
        let info = corbeille_shm.join("info").join(format!(
            "{}.trashinfo",
            destination.file_name().unwrap().to_string_lossy()
        ));
        let contenu_info = fs::read_to_string(&info).unwrap_or_default();
        let _ = fs::remove_file(destination);
        let _ = fs::remove_file(&info);
        if !existait {
            let _ = fs::remove_dir_all(&corbeille_shm);
        }
        // Le chemin est relatif à la racine de la partition (norme freedesktop).
        assert!(
            contenu_info.contains(&format!("\nPath={nom}/essai.bin\n")),
            "{contenu_info}"
        );
    }
    let destination = resultat.unwrap();
    assert!(
        destination.starts_with(&corbeille_shm),
        "{}",
        destination.display()
    );
    assert!(!fichier.exists());
    // La fausse corbeille personnelle n'a pas servi.
    assert!(!banc.corbeille("files/essai.bin").exists());
}

// --- Contenu de la corbeille : lister, restaurer ----------------------------------------

use j_disk_doctor::corbeille::contenu::{self, Emplacement};

fn emplacements(banc: &Banc) -> Vec<Emplacement> {
    vec![Emplacement {
        dossier: banc.ctx.personnelle.clone(),
        racine: None,
    }]
}

#[test]
fn ce_qui_est_mis_a_la_corbeille_y_est_liste_avec_son_origine() {
    let banc = Banc::nouveau();
    let fichier = banc.chemin("Mes documents/rapport.pdf");
    fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    fs::write(&fichier, vec![1; 20_000]).unwrap();
    corbeille::mettre(&element(&fichier), &banc.ctx).unwrap();

    let entrees = contenu::lister(&emplacements(&banc));

    assert_eq!(entrees.len(), 1);
    assert_eq!(entrees[0].nom, "rapport.pdf");
    assert_eq!(entrees[0].origine.as_deref(), Some(fichier.as_path()));
    assert!(entrees[0].taille >= 20_000);
    assert!(entrees[0].date.as_deref().unwrap().starts_with("20"));
}

#[test]
fn restaurer_remet_l_element_a_sa_place() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("projet/cache/x"), "x");
    corbeille::mettre(&element(&banc.chemin("projet/cache")), &banc.ctx).unwrap();
    let entree = contenu::lister(&emplacements(&banc)).remove(0);

    let origine = contenu::restaurer(&entree).unwrap();

    assert_eq!(origine, banc.chemin("projet/cache"));
    assert_eq!(
        fs::read_to_string(banc.chemin("projet/cache/x")).unwrap(),
        "x"
    );
    assert!(contenu::lister(&emplacements(&banc)).is_empty());
    assert!(!banc.corbeille("info/cache.trashinfo").exists());
}

#[test]
fn restaurer_n_ecrase_jamais_un_element_revenu_a_la_meme_place() {
    let banc = Banc::nouveau();
    let fichier = banc.chemin("notes.txt");
    ecrire(&fichier, "ancien");
    corbeille::mettre(&element(&fichier), &banc.ctx).unwrap();
    ecrire(&fichier, "nouveau");
    let entree = contenu::lister(&emplacements(&banc)).remove(0);

    let erreur = contenu::restaurer(&entree).unwrap_err();

    assert!(erreur.contains("déjà ce nom"), "{erreur}");
    assert_eq!(fs::read_to_string(&fichier).unwrap(), "nouveau");
    assert!(banc.corbeille("files/notes.txt").exists());
}

#[test]
fn vider_n_efface_jamais_un_autre_element_arrive_sous_le_meme_nom() {
    // La vue Corbeille a lu `notes.txt` ; depuis, il a été restauré et un
    // autre `notes.txt` a été mis à la corbeille. Supprimer ce qui a été lu
    // ne doit pas effacer le nouveau.
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("notes.txt"), "ancien");
    corbeille::mettre(&element(&banc.chemin("notes.txt")), &banc.ctx).unwrap();
    let lue = contenu::lister(&emplacements(&banc)).remove(0);
    contenu::restaurer(&lue).unwrap();
    fs::rename(banc.chemin("notes.txt"), banc.chemin("gardé.txt")).unwrap();
    ecrire(&banc.chemin("notes.txt"), "nouveau");
    corbeille::mettre(&element(&banc.chemin("notes.txt")), &banc.ctx).unwrap();
    let corbeille_ouverte =
        corbeille::emplacement::ouvrir_existante(&banc.ctx.personnelle, None).unwrap();

    let resultat = corbeille::vidage::supprimer(&corbeille_ouverte, &lue.nom, Some(lue.identite));

    assert!(resultat.is_err(), "{resultat:?}");
    assert_eq!(
        fs::read_to_string(banc.corbeille("files/notes.txt")).unwrap(),
        "nouveau"
    );
}

#[test]
fn un_nom_tres_long_va_a_la_corbeille_et_revient_avec_son_vrai_nom() {
    // 255 octets, le maximum d'un nom : `nom.trashinfo` ne tiendrait pas,
    // le nom est raccourci dans la corbeille seulement (AUDIT L1-7).
    for longueur in [246, 251] {
        let banc = Banc::nouveau();
        let nom = format!("{}.pdf", "n".repeat(longueur));
        let fichier = banc.chemin(&nom);
        ecrire(&fichier, "contenu");

        let dans_la_corbeille = corbeille::mettre(&element(&fichier), &banc.ctx).unwrap();
        let entree = contenu::lister(&emplacements(&banc)).remove(0);
        let origine = contenu::restaurer(&entree).unwrap();

        assert!(dans_la_corbeille.to_str().unwrap().ends_with("~.pdf"));
        assert_eq!(origine, fichier);
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "contenu");
    }
}

#[test]
fn deux_noms_tres_longs_au_meme_debut_ne_s_ecrasent_pas() {
    let banc = Banc::nouveau();
    let debut = "n".repeat(248);
    for fin in ["a.pdf", "b.pdf"] {
        let fichier = banc.chemin(&format!("{debut}{fin}"));
        ecrire(&fichier, fin);
        corbeille::mettre(&element(&fichier), &banc.ctx).unwrap();
    }

    let entrees = contenu::lister(&emplacements(&banc));

    assert_eq!(entrees.len(), 2);
    for entree in entrees {
        contenu::restaurer(&entree).unwrap();
    }
    assert_eq!(
        fs::read_to_string(banc.chemin(&format!("{debut}b.pdf"))).unwrap(),
        "b.pdf"
    );
}

#[test]
fn une_origine_avec_point_point_n_est_pas_restauree() {
    // Un `.trashinfo` écrit par un autre programme, ou à la main.
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("f"), "x");
    fs::create_dir(banc.chemin("sous")).unwrap();
    corbeille::mettre(&element(&banc.chemin("f")), &banc.ctx).unwrap();
    fs::write(
        banc.corbeille("info/f.trashinfo"),
        format!(
            "[Trash Info]\nPath={}\nDeletionDate=2026-01-01T00:00:00\n",
            banc.chemin("sous/../g").display()
        ),
    )
    .unwrap();
    let entree = contenu::lister(&emplacements(&banc)).remove(0);

    let erreur = contenu::restaurer(&entree).unwrap_err();

    assert!(erreur.contains("chemin d'origine anormal"), "{erreur}");
    assert!(banc.corbeille("files/f").exists());
}

#[test]
fn un_element_sans_trashinfo_est_liste_sans_origine_et_non_restaurable() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("x"), "x");
    corbeille::mettre(&element(&banc.chemin("x")), &banc.ctx).unwrap();
    fs::remove_file(banc.corbeille("info/x.trashinfo")).unwrap();

    let entree = contenu::lister(&emplacements(&banc)).remove(0);

    assert_eq!(entree.origine, None);
    assert!(contenu::restaurer(&entree).is_err());
}

// --- Doublons (S-14) -------------------------------------------------------------------

/// La copie `copie` d'un doublon, dont l'exemplaire gardé est `garde`.
fn copie_de(copie: &Path, garde: &Path) -> Element {
    let g = element(garde);
    Element {
        doublon: Some(ExemplaireGarde {
            chemin: g.chemin,
            identite: g.identite,
            presque: None,
            image: false,
        }),
        ..element(copie)
    }
}

#[test]
fn la_copie_d_un_doublon_part_si_l_exemplaire_garde_est_identique() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("Images/photo.jpg"), "pixels");
    ecrire(&banc.chemin("Téléchargements/photo.jpg"), "pixels");
    let copie = copie_de(
        &banc.chemin("Téléchargements/photo.jpg"),
        &banc.chemin("Images/photo.jpg"),
    );

    corbeille::mettre(&copie, &banc.ctx).unwrap();

    assert!(!banc.chemin("Téléchargements/photo.jpg").exists());
    assert!(banc.chemin("Images/photo.jpg").exists());
}

#[test]
fn la_copie_reste_si_l_exemplaire_garde_a_ete_modifie_depuis() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("Images/photo.jpg"), "pixels");
    ecrire(&banc.chemin("Téléchargements/photo.jpg"), "pixels");
    let copie = copie_de(
        &banc.chemin("Téléchargements/photo.jpg"),
        &banc.chemin("Images/photo.jpg"),
    );
    // Retouchée entre la recherche et l'exécution (même taille).
    fs::write(banc.chemin("Images/photo.jpg"), "PIXELS").unwrap();

    let blocage = corbeille::mettre(&copie, &banc.ctx).unwrap_err();

    assert!(matches!(blocage, Blocage::Doublon(_)), "{blocage:?}");
    assert!(blocage.explication().contains("n'est plus identique"));
    assert!(banc.chemin("Téléchargements/photo.jpg").exists());
}

#[test]
fn la_copie_reste_si_l_exemplaire_garde_est_deja_parti() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("Images/photo.jpg"), "pixels");
    ecrire(&banc.chemin("Téléchargements/photo.jpg"), "pixels");
    let copie = copie_de(
        &banc.chemin("Téléchargements/photo.jpg"),
        &banc.chemin("Images/photo.jpg"),
    );
    corbeille::mettre(&element(&banc.chemin("Images/photo.jpg")), &banc.ctx).unwrap();

    let blocage = corbeille::mettre(&copie, &banc.ctx).unwrap_err();

    assert!(
        blocage.explication().contains("n'existe plus"),
        "{blocage:?}"
    );
    assert!(banc.chemin("Téléchargements/photo.jpg").exists());
}

#[test]
fn un_dossier_copie_reste_si_l_exemplaire_garde_a_change() {
    let banc = Banc::nouveau();
    for d in ["Images/album", "Téléchargements/album"] {
        ecrire(&banc.chemin(&format!("{d}/a.jpg")), "pixels");
        ecrire(&banc.chemin(&format!("{d}/2024/b.jpg")), "autres pixels");
    }
    let copie = copie_de(
        &banc.chemin("Téléchargements/album"),
        &banc.chemin("Images/album"),
    );
    fs::write(banc.chemin("Images/album/2024/b.jpg"), "AUTRES pixels").unwrap();

    let blocage = corbeille::mettre(&copie, &banc.ctx).unwrap_err();

    assert!(matches!(blocage, Blocage::Doublon(_)), "{blocage:?}");
    assert!(
        blocage.explication().contains("b.jpg"),
        "{}",
        blocage.explication()
    );
    assert!(banc.chemin("Téléchargements/album/2024/b.jpg").exists());
}

#[test]
fn un_dossier_copie_identique_part_en_entier() {
    let banc = Banc::nouveau();
    for d in ["Images/album", "Téléchargements/album"] {
        ecrire(&banc.chemin(&format!("{d}/a.jpg")), "pixels");
        ecrire(&banc.chemin(&format!("{d}/2024/b.jpg")), "autres pixels");
    }
    let copie = copie_de(
        &banc.chemin("Téléchargements/album"),
        &banc.chemin("Images/album"),
    );

    corbeille::mettre(&copie, &banc.ctx).unwrap();

    assert!(!banc.chemin("Téléchargements/album").exists());
    assert!(banc.chemin("Images/album/2024/b.jpg").exists());
}

// --- Dossiers presque identiques (E7-9) ------------------------------------------------

/// L'ancienne version d'un site, mesurée contre la nouvelle, prête pour la
/// corbeille ; elle a un fichier propre (annoncé perdu).
fn ancienne_version(banc: &Banc) -> Element {
    for d in ["site_old", "site"] {
        ecrire(
            &banc.chemin(&format!("{d}/images/logo.png")),
            &"x".repeat(900),
        );
    }
    ecrire(&banc.chemin("site_old/notes.txt"), "notes");
    let (ancien, nouveau) = (banc.chemin("site_old"), banc.chemin("site"));
    let r = presque::mesurer(&ancien, &nouveau, 0, &Avancement::default())
        .unwrap()
        .expect("paire attendue");
    Element {
        doublon: Some(r.pour_le_panier(r.a.chemin == ancien)),
        reinstaller: None,
        ..element(&ancien)
    }
}

#[test]
fn une_version_presque_identique_inchangee_part_a_la_corbeille() {
    // Préparer
    let banc = Banc::nouveau();
    let ancienne = ancienne_version(&banc);

    // Agir
    corbeille::mettre(&ancienne, &banc.ctx).unwrap();

    // Vérifier
    assert!(!banc.chemin("site_old").exists());
    assert!(banc.chemin("site/images/logo.png").exists());
}

#[test]
fn une_version_presque_identique_reste_si_l_autre_a_change_depuis() {
    // Préparer : le fichier commun est modifié dans la version gardée.
    let banc = Banc::nouveau();
    let ancienne = ancienne_version(&banc);
    fs::write(banc.chemin("site/images/logo.png"), "y".repeat(900)).unwrap();

    // Agir
    let blocage = corbeille::mettre(&ancienne, &banc.ctx).unwrap_err();

    // Vérifier
    assert!(matches!(blocage, Blocage::Doublon(_)), "{blocage:?}");
    assert!(banc.chemin("site_old/notes.txt").exists());
}

// --- Mode simulation (E4-8) ---------------------------------------------------------

/// Tous les fichiers sous `dossier`, pour vérifier que rien n'a bougé.
fn arborescence(dossier: &Path) -> Vec<PathBuf> {
    let mut chemins: Vec<PathBuf> = walk(dossier);
    chemins.sort();
    chemins
}

fn walk(dossier: &Path) -> Vec<PathBuf> {
    let Ok(entrees) = fs::read_dir(dossier) else {
        return Vec::new();
    };
    entrees
        .flatten()
        .flat_map(|e| {
            let chemin = e.path();
            let mut sous = walk(&chemin);
            sous.insert(0, chemin);
            sous
        })
        .collect()
}

#[test]
fn simuler_ne_touche_a_rien_et_annonce_la_corbeille_a_creer() {
    // Préparer : un dossier, et pas encore de corbeille personnelle
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("projet/cache/donnees"), "x");
    let avant = arborescence(banc.arbre.path());

    // Agir
    let prevue = corbeille::simuler(&element(&banc.chemin("projet/cache")), &banc.ctx).unwrap();

    // Vérifier : la corbeille personnelle, qui serait créée ; rien n'a bougé
    assert_eq!(prevue.dossier, banc.ctx.personnelle);
    assert!(prevue.a_creer);
    assert!(!banc.ctx.personnelle.exists(), "aucune corbeille créée");
    assert_eq!(arborescence(banc.arbre.path()), avant);
}

#[test]
fn une_corbeille_existante_est_annoncee_sans_creation() {
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("a"), "a");
    ecrire(&banc.chemin("b"), "b");
    corbeille::mettre(&element(&banc.chemin("a")), &banc.ctx).unwrap();

    let prevue = corbeille::simuler(&element(&banc.chemin("b")), &banc.ctx).unwrap();

    assert!(!prevue.a_creer);
    assert!(banc.chemin("b").exists());
}

#[test]
fn simuler_et_mettre_trouvent_les_memes_blocages() {
    // Préparer : un élément disparu, un remplacé, un utilisé, un dont le
    // programme « à fermer avant » tourne.
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("disparu"), "x");
    let disparu = element(&banc.chemin("disparu"));
    fs::remove_file(banc.chemin("disparu")).unwrap();

    ecrire(&banc.chemin("remplace"), "ancien");
    let remplace = element(&banc.chemin("remplace"));
    let _ancien = File::open(banc.chemin("remplace")).unwrap();
    fs::remove_file(banc.chemin("remplace")).unwrap();
    ecrire(&banc.chemin("remplace"), "nouveau");

    ecrire(&banc.chemin("utilise/x"), "x");
    let _programme = Programme::lancer_dans(&banc.chemin("utilise"));
    let utilise = element(&banc.chemin("utilise"));

    ecrire(&banc.chemin("profil/x"), "x");
    let mut profil = element(&banc.chemin("profil"));
    profil.fermer_avant = vec!["sleep".into()];

    for note in [disparu, remplace, utilise, profil] {
        // Agir : simuler, puis vraiment essayer
        let simule = corbeille::simuler(&note, &banc.ctx);
        let reel = corbeille::mettre(&note, &banc.ctx);

        // Vérifier : le même blocage, rien n'est parti
        let Err(blocage) = reel else {
            panic!("{} aurait dû rester : {reel:?}", note.chemin.display());
        };
        // La liste des programmes peut varier d'un instant à l'autre : on
        // compare la sorte de blocage.
        assert_eq!(
            std::mem::discriminant(&simule.clone().unwrap_err()),
            std::mem::discriminant(&blocage),
            "{} : {simule:?} / {blocage:?}",
            note.chemin.display()
        );
    }
    assert_eq!(
        fs::read_to_string(banc.chemin("remplace")).unwrap(),
        "nouveau"
    );
    assert!(banc.chemin("utilise/x").exists() && banc.chemin("profil/x").exists());
}

#[test]
fn la_simulation_d_un_lot_compte_ce_qui_partirait() {
    use j_disk_doctor::corbeille::execution;
    let banc = Banc::nouveau();
    ecrire(&banc.chemin("vieux/a"), "aaaa");
    ecrire(&banc.chemin("encore"), "x");
    let encore = element(&banc.chemin("encore"));
    fs::remove_file(banc.chemin("encore")).unwrap();

    let simulation = execution::simuler(&[element(&banc.chemin("vieux")), encore], &banc.ctx);

    assert_eq!(simulation.partiraient().count(), 1);
    assert_eq!(simulation.nombre_bloques(), 1);
    assert!(banc.chemin("vieux/a").exists());
}

#[test]
fn sur_une_autre_partition_la_simulation_ne_cree_pas_la_corbeille() {
    let _verrou = verrou_shm();
    // Même cas que plus haut, sur /dev/shm, mais simulé.
    let shm = Path::new("/dev/shm");
    let banc = Banc::nouveau();
    let Ok(meta_shm) = fs::metadata(shm) else {
        return;
    };
    if meta_shm.dev() == fs::metadata(banc.arbre.path()).unwrap().dev() {
        return;
    }
    let uid = rustix::process::geteuid().as_raw();
    let corbeille_shm = shm.join(format!(".Trash-{uid}"));
    let existait = corbeille_shm.exists();
    let dossier = tempfile::Builder::new()
        .prefix("jdd-essai-")
        .tempdir_in(shm)
        .unwrap();
    let fichier = dossier.path().join("essai.bin");
    ecrire(&fichier, "x");

    let prevue = corbeille::simuler(&element(&fichier), &banc.ctx).unwrap();

    assert!(fichier.exists());
    assert_eq!(corbeille_shm.exists(), existait, "rien de créé");
    assert_eq!(prevue.a_creer, !existait);
    // `.Trash/<uid>` partagé (rare sur /dev/shm) ou `.Trash-<uid>`.
    assert!(
        prevue.dossier == corbeille_shm || prevue.dossier.starts_with(shm.join(".Trash")),
        "{}",
        prevue.dossier.display()
    );
}

// --- Élément protégé apparu depuis l'ajout (S-6, AUDIT A-4) ----------------------

#[test]
fn un_dossier_ou_un_profil_firefox_est_apparu_depuis_l_ajout_ne_part_pas() {
    // Préparer : ~/.var sans Firefox au moment de l'ajout au panier
    let mut banc = Banc::nouveau();
    let home = banc.arbre.path().to_path_buf();
    banc.ctx.regles = j_disk_doctor::regles::Regles::integrees(
        &j_disk_doctor::regles::Environnement::depuis(&home, |_| None),
    );
    let var = banc.chemin(".var");
    ecrire(&var.join("app/org.exemple.Lecteur/cache/a"), "cache");
    let ajoute = element(&var);
    // … puis Firefox flatpak s'installe et crée son profil
    ecrire(
        &var.join("app/org.mozilla.firefox/.mozilla/firefox/profil/places.sqlite"),
        "marque-pages",
    );

    // Agir
    let simulation = corbeille::simuler(&ajoute, &banc.ctx);
    let resultat = corbeille::mettre(&ajoute, &banc.ctx);

    // Vérifier : refusé aux deux, rien n'a bougé
    for bilan in [simulation.err(), resultat.err()] {
        assert!(
            matches!(
                bilan,
                Some(Blocage::Panier(Refus::ContientProtege { ref regle }))
                    if regle == "Profils Firefox et Thunderbird"
            ),
            "{bilan:?}"
        );
    }
    assert!(var.join("app/org.mozilla.firefox/.mozilla").exists());
}

#[test]
fn sans_profil_firefox_le_meme_dossier_part() {
    let mut banc = Banc::nouveau();
    let home = banc.arbre.path().to_path_buf();
    banc.ctx.regles = j_disk_doctor::regles::Regles::integrees(
        &j_disk_doctor::regles::Environnement::depuis(&home, |_| None),
    );
    let var = banc.chemin(".var");
    ecrire(&var.join("app/org.exemple.Lecteur/cache/a"), "cache");

    let resultat = corbeille::mettre(&element(&var), &banc.ctx);

    assert!(resultat.is_ok(), "{resultat:?}");
    assert!(!var.exists());
}

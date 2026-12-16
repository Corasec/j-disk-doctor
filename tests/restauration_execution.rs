//! L'exécution de la restauration par jdd (E8-7, D-17) : les questions
//! (oui, sauter, tout, quitter ; réessayer après un échec), la reprise
//! après un arrêt, l'archive ouverte sans rien laisser sortir de son
//! dossier, et les fichiers posés sans rien écraser, l'ancien passant par
//! la corbeille de jdd et le journal. Tout se passe dans un dossier
//! jetable ; les commandes lancées sont de petits `sh` sur ce dossier.

use std::fs;
use std::io::Cursor;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use age::secrecy::SecretString;
use j_disk_doctor::corbeille;
use j_disk_doctor::journal::{Journal, Resultat};
use j_disk_doctor::restauration::execution::{self, Bilan, Contexte, Pose, Reprise};
use j_disk_doctor::restauration::{Etape, Plan, Sorte};
use j_disk_doctor::snapshot::Systeme;
use j_disk_doctor::snapshot::secrets::{self, Chiffrement};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn lire(chemin: &Path) -> String {
    fs::read_to_string(chemin).unwrap()
}

/// Un dossier jetable : `home/` (le dossier personnel), `ouverte/`
/// (l'archive ouverte), `donnees/` (journal, reprises) et la corbeille
/// dans `home/.local/share/Trash`, sur le même système de fichiers.
struct Banc {
    dossier: TempDir,
    corbeille: corbeille::Contexte,
    journal: Journal,
}

impl Banc {
    fn new() -> Self {
        let dossier = TempDir::new().unwrap();
        let r = dossier.path();
        for d in ["home", "ouverte", "donnees"] {
            fs::create_dir_all(r.join(d)).unwrap();
        }
        let corbeille = corbeille::Contexte {
            personnelle: r.join("home/.local/share/Trash"),
            montages: j_disk_doctor::scan::montages::lire().unwrap(),
            regles: Default::default(),
        };
        let journal = Journal::ouvrir(&r.join("donnees")).unwrap();
        Banc {
            dossier,
            corbeille,
            journal,
        }
    }
    fn home(&self) -> PathBuf {
        self.dossier.path().join("home")
    }
    fn ouverte(&self) -> PathBuf {
        self.dossier.path().join("ouverte")
    }
    fn donnees(&self) -> PathBuf {
        self.dossier.path().join("donnees")
    }
    fn reprise(&self) -> Reprise {
        Reprise::ouvrir(&self.donnees(), "0123abcd")
    }

    /// Lance le plan avec ces réponses ; renvoie le bilan et ce qui s'est
    /// affiché.
    fn executer(&self, plan: &Plan, reponses: &str, phrases: &mut Vec<&str>) -> (Bilan, String) {
        let mut phrase = || {
            if phrases.is_empty() {
                None
            } else {
                Some(SecretString::from(phrases.remove(0).to_string()))
            }
        };
        let (home, ouverte) = (self.home(), self.ouverte());
        let mut ctx = Contexte {
            plan,
            archive: Path::new("/tmp/snap.tar.gz"),
            ouverte: &ouverte,
            home: &home,
            corbeille: &self.corbeille,
            journal: &self.journal,
            phrase: &mut phrase,
            shell: Path::new("/bin/sh"),
        };
        let mut sortie = Vec::new();
        let bilan = execution::executer(
            &mut ctx,
            &mut self.reprise(),
            &mut Cursor::new(reponses.as_bytes()),
            &mut sortie,
        )
        .unwrap();
        (bilan, String::from_utf8(sortie).unwrap())
    }
}

fn plan(etapes: Vec<Etape>) -> Plan {
    let systeme = Systeme {
        id: "debian".into(),
        id_like: Vec::new(),
        version_id: None,
        nom: None,
        architecture: "x86_64".into(),
    };
    Plan {
        origine: systeme.clone(),
        machine_origine: "portable-a".into(),
        cree: 1_800_000_000,
        ici: systeme,
        famille: None,
        avertissements: Vec::new(),
        etapes,
        a_la_main: Vec::new(),
        prevus: Vec::new(),
    }
}

/// Une étape de commandes : son code `sh`.
fn commande(sorte: Sorte, code: &str) -> Etape {
    Etape {
        sorte,
        montre: vec![code.lines().next().unwrap_or("").into()],
        code: code.into(),
        sudo: false,
        toujours_demander: false,
    }
}

fn configs() -> Etape {
    Etape {
        sorte: Sorte::Configs,
        montre: vec!["configs/home/ → ~/ (1)".into()],
        code: "poser_arbre \"$X/configs/home\" \"$HOME\"\n".into(),
        sudo: false,
        toujours_demander: false,
    }
}

/// Ce qui est dans la corbeille (noms dans `files/`).
fn dans_la_corbeille(banc: &Banc) -> Vec<String> {
    let mut noms: Vec<String> = fs::read_dir(banc.corbeille.personnelle.join("files"))
        .map(|l| {
            l.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    noms.sort();
    noms
}

// --- Pose des fichiers ---------------------------------------------------------------

#[test]
fn les_fichiers_sont_poses_sans_rien_ecraser_l_ancien_a_la_corbeille_de_jdd() {
    let banc = Banc::new();
    let source = banc.ouverte().join("configs/home");
    ecrire(&source.join(".bashrc"), "nouveau\n");
    ecrire(&source.join(".profile"), "pareil\n");
    ecrire(&source.join(".config/app/reglages.toml"), "a = 1\n");
    ecrire(&source.join(".ssh/config"), "Host a\n");
    fs::set_permissions(source.join(".ssh"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(
        source.join(".ssh/config"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    symlink(".bashrc", source.join(".lien")).unwrap();
    let home = banc.home();
    ecrire(&home.join(".bashrc"), "ancien\n");
    ecrire(&home.join(".profile"), "pareil\n");
    ecrire(&home.join(".config/autre.toml"), "garde\n");

    let mut sortie = Vec::new();
    let mut pose = Pose::new(&banc.corbeille, &banc.journal, &mut sortie);
    pose.arbre(&source, &home);
    assert_eq!(
        (pose.poses, pose.identiques, pose.corbeille, pose.echecs),
        (4, 1, 1, 0)
    );
    pose.bilan();
    let sortie = String::from_utf8(sortie).unwrap();
    assert!(
        sortie.contains("posés : 4, déjà identiques : 1, anciens à la corbeille : 1"),
        "{sortie}"
    );

    assert_eq!(lire(&home.join(".bashrc")), "nouveau\n");
    assert_eq!(lire(&home.join(".config/app/reglages.toml")), "a = 1\n");
    // Un dossier déjà là n'est pas remplacé : son contenu reste.
    assert_eq!(lire(&home.join(".config/autre.toml")), "garde\n");
    assert_eq!(
        fs::read_link(home.join(".lien")).unwrap(),
        Path::new(".bashrc")
    );
    // ~/.ssh copié avec ses droits.
    let droits = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(droits(&home.join(".ssh")), 0o700);
    assert_eq!(droits(&home.join(".ssh/config")), 0o600);

    // L'ancien .bashrc est dans la corbeille, avec son .trashinfo, et au
    // journal : il se restaure depuis l'onglet Corbeille.
    assert_eq!(dans_la_corbeille(&banc), vec![".bashrc".to_string()]);
    assert_eq!(
        lire(&banc.corbeille.personnelle.join("files/.bashrc")),
        "ancien\n"
    );
    assert!(
        banc.corbeille
            .personnelle
            .join("info/.bashrc.trashinfo")
            .exists()
    );
    let journal = banc.journal.dernieres(10).unwrap();
    assert_eq!(journal.len(), 1);
    assert_eq!(journal[0].action, "corbeille");
    assert_eq!(journal[0].chemin, home.join(".bashrc"));
    assert!(matches!(journal[0].resultat, Resultat::Fait { .. }));

    // Une seconde fois : tout est identique, rien ne bouge.
    let mut sortie = Vec::new();
    let mut pose = Pose::new(&banc.corbeille, &banc.journal, &mut sortie);
    pose.arbre(&source, &home);
    assert_eq!(
        (pose.poses, pose.identiques, pose.corbeille, pose.echecs),
        (0, 5, 0, 0)
    );
}

#[test]
fn un_ancien_fichier_qui_ne_peut_pas_partir_reste_et_le_nouveau_n_est_pas_pose() {
    let banc = Banc::new();
    let source = banc.ouverte().join("configs/home");
    ecrire(&source.join(".bashrc"), "nouveau\n");
    let home = banc.home();
    ecrire(&home.join(".bashrc"), "ancien\n");
    // La corbeille ne peut pas être créée : un fichier à sa place.
    ecrire(&home.join(".local/share/Trash"), "pas un dossier");

    let mut sortie = Vec::new();
    let mut pose = Pose::new(&banc.corbeille, &banc.journal, &mut sortie);
    pose.arbre(&source, &home);
    assert_eq!((pose.poses, pose.corbeille, pose.echecs), (0, 0, 1));
    let sortie = String::from_utf8(sortie).unwrap();
    assert!(
        sortie.contains("laissé en place, le nouveau n'est pas posé"),
        "{sortie}"
    );
    assert_eq!(lire(&home.join(".bashrc")), "ancien\n");
    let journal = banc.journal.dernieres(10).unwrap();
    assert!(matches!(journal[0].resultat, Resultat::Refuse { .. }));
}

// --- Questions, échecs, reprise ----------------------------------------------------

#[test]
fn quitter_tout_de_suite_ne_lance_rien() {
    let banc = Banc::new();
    let marque = banc.dossier.path().join("lancee");
    let p = plan(vec![commande(
        Sorte::Outils,
        &format!("touch '{}'", marque.display()),
    )]);
    let (bilan, sortie) = banc.executer(&p, "q\n", &mut vec![]);
    assert!(bilan.arretee);
    assert_eq!((bilan.faites, bilan.sautees), (0, 0));
    assert!(!marque.exists());
    assert!(sortie.contains("Étape 1/1 · Versions d'outils"), "{sortie}");
    assert!(sortie.contains("[q]uitter : "), "{sortie}");
}

#[test]
fn une_reponse_inattendue_repose_la_question_et_la_fin_de_l_entree_quitte() {
    let banc = Banc::new();
    let p = plan(vec![commande(Sorte::Outils, "true")]);
    let (bilan, sortie) = banc.executer(&p, "peut-être\n", &mut vec![]);
    assert!(bilan.arretee);
    assert_eq!(sortie.matches("[q]uitter : ").count(), 2, "{sortie}");
}

#[test]
fn sauter_puis_tout_le_reste_sans_autre_question_sauf_la_crontab() {
    let banc = Banc::new();
    let d = banc.dossier.path();
    let marque = |n: &str| d.join(n);
    let mut crontab = commande(
        Sorte::Crontab,
        &format!("touch '{}'", marque("c").display()),
    );
    crontab.toujours_demander = true;
    let p = plan(vec![
        commande(Sorte::Outils, &format!("touch '{}'", marque("a").display())),
        commande(Sorte::Crates, &format!("touch '{}'", marque("b").display())),
        commande(Sorte::Depots, &format!("touch '{}'", marque("d").display())),
        crontab,
    ]);
    // n : la première sautée ; t : la deuxième et toutes les suivantes,
    // mais la crontab est demandée quand même : n.
    let (bilan, sortie) = banc.executer(&p, "n\nt\nn\n", &mut vec![]);
    assert!(!bilan.arretee);
    assert_eq!((bilan.faites, bilan.sautees), (2, 2));
    assert!(!marque("a").exists());
    assert!(marque("b").exists() && marque("d").exists());
    assert!(!marque("c").exists());
    assert_eq!(sortie.matches("[q]uitter : ").count(), 3, "{sortie}");
}

#[test]
fn apres_un_echec_on_reessaie_puis_on_saute_et_le_journal_le_dit() {
    let banc = Banc::new();
    let compte = banc.dossier.path().join("essais");
    // Échoue toujours, en comptant ses essais.
    let p = plan(vec![commande(
        Sorte::Depots,
        &format!("echo x >> '{}'; false", compte.display()),
    )]);
    let (bilan, sortie) = banc.executer(&p, "o\nr\ns\n", &mut vec![]);
    assert_eq!((bilan.faites, bilan.sautees), (0, 1));
    assert_eq!(lire(&compte).lines().count(), 2);
    assert_eq!(
        sortie
            .matches("Échec. [r]éessayer, [s]auter, [q]uitter : ")
            .count(),
        2,
        "{sortie}"
    );
    let journal = banc.journal.dernieres(10).unwrap();
    assert_eq!(journal.len(), 2);
    assert!(
        journal
            .iter()
            .all(|e| e.action == "snapshot" && matches!(e.resultat, Resultat::Refuse { .. }))
    );
    assert!(
        journal[0]
            .commande
            .as_deref()
            .unwrap()
            .starts_with("echo x")
    );
}

#[test]
fn une_etape_faite_est_notee_et_sautee_au_lancement_suivant() {
    let banc = Banc::new();
    let compte = banc.dossier.path().join("lancements");
    let reussit = commande(Sorte::Outils, &format!("echo x >> '{}'", compte.display()));
    let echoue = commande(Sorte::Depots, "false");
    let p = plan(vec![reussit.clone(), echoue]);
    // Première fois : la première faite, la seconde en échec, on quitte.
    let (bilan, _) = banc.executer(&p, "t\nq\n", &mut vec![]);
    assert!(bilan.arretee);
    assert_eq!(bilan.faites, 1);
    assert!(banc.reprise().faite(&reussit).is_some());
    let fichier = banc.donnees().join("restaurations/0123abcd.toml");
    assert_eq!(
        fs::metadata(&fichier).unwrap().permissions().mode() & 0o777,
        0o600
    );
    // Seconde fois : la première est annoncée déjà faite, pas relancée ;
    // la question porte sur la seconde.
    let (bilan, sortie) = banc.executer(&p, "n\n", &mut vec![]);
    assert_eq!((bilan.deja, bilan.faites, bilan.sautees), (1, 0, 1));
    assert_eq!(lire(&compte).lines().count(), 1);
    assert!(
        sortie.contains("Étape 1/2 · Versions d'outils : déjà faite le "),
        "{sortie}"
    );
    assert_eq!(banc.reprise().deja_faites(&p), 1);
}

#[test]
fn une_etape_dont_le_code_change_n_est_plus_la_meme() {
    let a = commande(
        Sorte::Paquets(j_disk_doctor::snapshot::Gestionnaire::Apt),
        "jq htop",
    );
    let b = commande(
        Sorte::Paquets(j_disk_doctor::snapshot::Gestionnaire::Apt),
        "htop",
    );
    assert_ne!(execution::cle(&a), execution::cle(&b));
    assert_eq!(execution::cle(&a), execution::cle(&a.clone()));
}

#[test]
fn le_prelude_du_script_est_la_pour_les_commandes() {
    let banc = Banc::new();
    let sortie_sh = banc.dossier.path().join("sortie");
    ecrire(
        &banc.ouverte().join("configs/texte/a.txt"),
        "dans l'archive\n",
    );
    // `$X` : le dossier où l'archive est ouverte ; `$SUDO` choisi ;
    // les fonctions du prélude (jdd_dire) disponibles.
    let p = plan(vec![commande(
        Sorte::Dconf,
        &format!(
            "{{ cat \"$X/configs/texte/a.txt\"; jdd_dire \"sudo=${{SUDO:+oui}}\"; }} > '{}'",
            sortie_sh.display()
        ),
    )]);
    let (bilan, _) = banc.executer(&p, "o\n", &mut vec![]);
    assert_eq!(bilan.faites, 1);
    assert_eq!(lire(&sortie_sh), "dans l'archive\nsudo=oui\n");
}

#[test]
fn l_etape_des_fichiers_pose_par_jdd_et_compte_un_echec() {
    let banc = Banc::new();
    ecrire(&banc.ouverte().join("configs/home/.bashrc"), "nouveau\n");
    ecrire(&banc.home().join(".bashrc"), "ancien\n");
    let (bilan, sortie) = banc.executer(&plan(vec![configs()]), "o\n", &mut vec![]);
    assert_eq!(bilan.faites, 1);
    assert!(sortie.contains("anciens à la corbeille : 1"), "{sortie}");
    assert_eq!(lire(&banc.home().join(".bashrc")), "nouveau\n");
    assert_eq!(dans_la_corbeille(&banc), vec![".bashrc".to_string()]);
    // Au journal : la mise à la corbeille, puis l'étape, sans commande.
    let journal = banc.journal.dernieres(10).unwrap();
    assert_eq!(journal.len(), 2);
    assert_eq!(journal[0].action, "snapshot");
    assert_eq!(journal[0].commande, None);
    assert_eq!(journal[1].action, "corbeille");
}

#[test]
fn les_fichiers_de_etc_sont_deposes_a_part_jamais_dans_etc() {
    let banc = Banc::new();
    let source = banc.ouverte().join("configs/etc");
    ecrire(&source.join("apt/sources.list.d/depot-a.list"), "deb a\n");
    ecrire(&source.join("hosts"), "127.0.0.1 a\n");
    // Une première restauration a déjà déposé l'ancien hosts.
    ecrire(&banc.home().join("etc-de-portable-a/hosts"), "ancien\n");
    let etape = Etape {
        sorte: Sorte::Etc,
        montre: vec!["configs/etc/ → ~/etc-de-portable-a/ (2)".into()],
        code: String::new(),
        sudo: false,
        toujours_demander: false,
    };
    let (bilan, sortie) = banc.executer(&plan(vec![etape]), "o\n", &mut vec![]);
    assert_eq!(bilan.faites, 1, "{sortie}");
    let dossier = banc.home().join("etc-de-portable-a");
    assert_eq!(
        lire(&dossier.join("apt/sources.list.d/depot-a.list")),
        "deb a\n"
    );
    assert_eq!(lire(&dossier.join("hosts")), "127.0.0.1 a\n");
    assert_eq!(dans_la_corbeille(&banc), vec!["hosts".to_string()]);
    // Le journal ne montre pas de commande pour une pose de fichiers.
    assert_eq!(banc.journal.dernieres(1).unwrap()[0].commande, None);
}

#[test]
fn le_dossier_de_etc_est_cree_prive() {
    let banc = Banc::new();
    ecrire(&banc.ouverte().join("configs/etc/hosts"), "127.0.0.1 a\n");
    let etape = Etape {
        sorte: Sorte::Etc,
        montre: Vec::new(),
        code: String::new(),
        sudo: false,
        toujours_demander: false,
    };
    banc.executer(&plan(vec![etape]), "o\n", &mut vec![]);
    let mode = fs::metadata(banc.home().join("etc-de-portable-a"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}

// --- Secrets -----------------------------------------------------------------------

/// `secrets.age` : un tar.gz chiffré avec `configs/home/.ssh/id_essai`.
fn secrets_chiffres(banc: &Banc, phrase: &str) {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::default(),
    ));
    let mut ajouter = |nom: &str, genre: tar::EntryType, mode: u32, contenu: &[u8]| {
        let mut h = tar::Header::new_gnu();
        h.set_path(nom).unwrap();
        h.set_entry_type(genre);
        h.set_mode(mode);
        h.set_size(contenu.len() as u64);
        h.set_cksum();
        tar.append(&h, contenu).unwrap();
    };
    ajouter("configs/home/.ssh", tar::EntryType::Directory, 0o700, b"");
    ajouter(
        "configs/etc/wireguard/wg0.conf",
        tar::EntryType::Regular,
        0o600,
        b"PrivateKey = inventee\n",
    );
    ajouter(
        "configs/home/.ssh/id_essai",
        tar::EntryType::Regular,
        0o600,
        b"cle-inventee\n",
    );
    let clair = tar.into_inner().unwrap().finish().unwrap();
    let chiffrement = Chiffrement {
        phrase: SecretString::from(phrase.to_string()),
        cout: 2,
    };
    fs::write(
        banc.ouverte().join(secrets::NOM),
        secrets::chiffrer(&clair, &chiffrement).unwrap(),
    )
    .unwrap();
}

fn etape_secrets() -> Etape {
    Etape {
        sorte: Sorte::Secrets,
        montre: vec!["secrets.age → ~/".into()],
        code: String::new(),
        sudo: false,
        toujours_demander: false,
    }
}

#[test]
fn les_secrets_sont_dechiffres_par_jdd_apres_une_mauvaise_phrase() {
    let banc = Banc::new();
    secrets_chiffres(&banc, "phrase juste");
    let mut phrases = vec!["phrase fausse", "phrase juste"];
    let (bilan, sortie) = banc.executer(&plan(vec![etape_secrets()]), "o\n", &mut phrases);
    assert_eq!(bilan.faites, 1, "{sortie}");
    assert!(sortie.contains("Ce n'est pas la bonne phrase."), "{sortie}");
    let cle = banc.home().join(".ssh/id_essai");
    assert_eq!(lire(&cle), "cle-inventee\n");
    assert_eq!(
        fs::metadata(&cle).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(banc.home().join(".ssh"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    // Ceux de /etc rejoignent le dossier à part, jamais /etc.
    assert_eq!(
        lire(&banc.home().join("etc-de-portable-a/wireguard/wg0.conf")),
        "PrivateKey = inventee\n"
    );
    // Les secrets en clair ne restent pas dans le dossier temporaire.
    assert!(!banc.ouverte().join("secrets").exists());
}

#[test]
fn trois_mauvaises_phrases_et_l_etape_echoue_sans_rien_poser() {
    let banc = Banc::new();
    secrets_chiffres(&banc, "phrase juste");
    let mut phrases = vec!["a", "b", "c"];
    let (bilan, sortie) = banc.executer(&plan(vec![etape_secrets()]), "o\ns\n", &mut phrases);
    assert_eq!((bilan.faites, bilan.sautees), (0, 1));
    assert!(
        sortie.contains("trois essais sans la bonne phrase"),
        "{sortie}"
    );
    assert!(!banc.home().join(".ssh").exists());
}

// --- Archive -----------------------------------------------------------------------

/// Une archive `.tar.gz` faite à la main : (nom, genre, lien).
fn tar_gz(entrees: &[(&str, tar::EntryType, &str)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::default(),
    ));
    for (nom, genre, lien) in entrees {
        let mut h = tar::Header::new_gnu();
        let octets = nom.as_bytes();
        h.as_gnu_mut().unwrap().name[..octets.len()].copy_from_slice(octets);
        h.set_entry_type(*genre);
        h.set_mode(0o4755);
        if !lien.is_empty() {
            h.set_link_name(lien).unwrap();
        }
        h.set_size(if genre.is_file() { 1 } else { 0 });
        h.set_cksum();
        let contenu: &[u8] = if genre.is_file() { b"x" } else { b"" };
        tar.append(&h, contenu).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

#[test]
fn l_archive_s_ouvre_dans_son_dossier_et_rien_n_en_sort() {
    use tar::EntryType::{Block, Link, Regular, Symlink};
    let dossier = TempDir::new().unwrap();
    let bonne = tar_gz(&[("configs/home/.bashrc", Regular, "")]);
    let ici = dossier.path().join("bonne");
    fs::create_dir(&ici).unwrap();
    execution::ouvrir_archive(&bonne[..], &ici).unwrap();
    assert_eq!(lire(&ici.join("configs/home/.bashrc")), "x");

    for (n, entrees) in [
        vec![("../dehors", Regular, "")],
        vec![("/tmp/dehors", Regular, "")],
        vec![("l", Symlink, "/etc"), ("l/dehors", Regular, "")],
        vec![("lien-physique", Link, "/etc/passwd")],
        vec![("disque", Block, "")],
    ]
    .into_iter()
    .enumerate()
    {
        let ici = dossier.path().join(format!("piege-{n}"));
        fs::create_dir(&ici).unwrap();
        let erreur = execution::ouvrir_archive(&tar_gz(&entrees)[..], &ici)
            .unwrap_err()
            .to_string();
        assert!(erreur.contains("sortirait du dossier"), "{n} : {erreur}");
    }
    assert!(!dossier.path().join("dehors").exists());
}

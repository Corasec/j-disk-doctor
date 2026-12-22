//! L'archive du snapshot (E8-4) : ce qu'elle contient, ses droits, son
//! nom, et qu'elle s'ouvre avec le `tar` du système. Un faux dossier
//! personnel dans un dossier jetable ; la commande `jdd snapshot` est lancée
//! avec `HOME`, les dossiers XDG et le `PATH` redirigés vers lui : le vrai
//! dossier personnel n'est jamais lu.
//!
//! Les secrets (`--secrets`) : chiffrés dans `secrets.age`, jamais en clair
//! ailleurs dans l'archive, et rendus intacts au déchiffrement.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::applis::Sources;
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::scan::exclusions::Exclusions;
use j_disk_doctor::snapshot::secrets::{self, Chiffrement, ListeSecrets};
use j_disk_doctor::snapshot::{self, Contexte, Genre, Manifeste, Raison, archive};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn executable(chemin: &Path, contenu: &str) {
    ecrire(chemin, contenu);
    fs::set_permissions(chemin, fs::Permissions::from_mode(0o755)).unwrap();
}

struct Faux {
    dossier: TempDir,
}

impl Faux {
    fn nouveau() -> Self {
        let faux = Faux {
            dossier: tempfile::Builder::new()
                .prefix("jdd-test")
                .tempdir()
                .unwrap(),
        };
        fs::create_dir_all(faux.home()).unwrap();
        fs::create_dir_all(faux.sortie()).unwrap();
        fs::create_dir_all(faux.racine().join("bin")).unwrap();
        faux
    }

    fn racine(&self) -> &Path {
        self.dossier.path()
    }

    fn home(&self) -> PathBuf {
        self.racine().join("home/ana")
    }

    fn h(&self, relatif: &str) -> PathBuf {
        self.home().join(relatif)
    }

    /// Où l'archive est écrite (hors du dossier personnel).
    fn sortie(&self) -> PathBuf {
        self.racine().join("sortie")
    }

    /// Inventaire puis archive, dans `sortie`, sous le nom `base`.
    fn archiver(&self, base: &str) -> (Manifeste, archive::Ecrite) {
        self.archiver_avec(base, None)
    }

    /// De même, avec les secrets chiffrés si `chiffrement`.
    fn archiver_avec(
        &self,
        base: &str,
        chiffrement: Option<&Chiffrement>,
    ) -> (Manifeste, archive::Ecrite) {
        let sources = Sources {
            racine: self.racine().to_path_buf(),
            env: Environnement::depuis(&self.home(), |_| None),
            path: self.racine().join("bin").into_os_string(),
        };
        let regles = Regles::integrees(&sources.env);
        let variable = |_: &str| None;
        let contexte = Contexte {
            sources: &sources,
            regles: &regles,
            exclusions: &Exclusions::default(),
            points_de_montage: &HashSet::new(),
            index: None,
            variable: &variable,
            moteurs: Vec::new(),
            maintenant: 1_800_000_000,
        };
        let (mut manifeste, a_prendre) = snapshot::inventorier_tout(&contexte);
        let ecrite = archive::ecrire(
            &mut manifeste,
            &a_prendre,
            &self.home(),
            &self.sortie(),
            base,
            chiffrement,
        )
        .unwrap();
        (manifeste, ecrite)
    }
}

/// Le contenu de l'archive : chemin → (genre tar, octets ou cible).
fn lire_archive(chemin: &Path) -> Vec<(String, tar::EntryType, Vec<u8>)> {
    lire_tar_gz(fs::File::open(chemin).unwrap())
}

/// Le contenu d'un `.tar.gz` lu dans `source`.
fn lire_tar_gz(source: impl Read) -> Vec<(String, tar::EntryType, Vec<u8>)> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(source));
    tar.entries()
        .unwrap()
        .map(|e| {
            let mut e = e.unwrap();
            let chemin = e.path().unwrap().to_string_lossy().into_owned();
            let genre = e.header().entry_type();
            let mut contenu = Vec::new();
            if genre == tar::EntryType::Symlink {
                contenu = e
                    .link_name()
                    .unwrap()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
                    .into_bytes();
            } else {
                e.read_to_end(&mut contenu).unwrap();
            }
            (chemin, genre, contenu)
        })
        .collect()
}

fn noms(entrees: &[(String, tar::EntryType, Vec<u8>)]) -> Vec<&str> {
    entrees.iter().map(|(n, _, _)| n.as_str()).collect()
}

#[test]
fn l_archive_contient_les_reglages_le_manifeste_et_le_mode_d_emploi_pas_les_secrets() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "alias ll='ls -l'\n");
    ecrire(&faux.h(".config/git/config"), "[user]\n");
    ecrire(
        &faux.h(".config/git/credentials"),
        "https://ana:jeton@example.invalid\n",
    );
    ecrire(&faux.h(".ssh/id_ed25519"), "CLÉ PRIVÉE\n");
    ecrire(&faux.h(".config/appli-a/a.ini"), "a=1\n");

    let (manifeste, ecrite) = faux.archiver("essai");

    assert_eq!(ecrite.chemin, faux.sortie().join("essai.tar.gz"));
    let droits = fs::metadata(&ecrite.chemin).unwrap().permissions().mode() & 0o777;
    assert_eq!(droits, 0o600, "{droits:o}");
    let entrees = lire_archive(&ecrite.chemin);
    assert_eq!(
        noms(&entrees),
        vec![
            "LISEZMOI.txt",
            "README.txt",
            "configs/home/.bashrc",
            "configs/home/.config/git",
            "configs/home/.config/git/config",
            "manifeste.toml",
        ]
    );
    let tout = format!("{entrees:?}");
    assert!(!tout.contains("jeton") && !tout.contains("CLÉ"), "{tout}");
    // Un dossier est un dossier, un fichier a son contenu.
    assert_eq!(entrees[3].1, tar::EntryType::Directory);
    assert_eq!(entrees[2].2, b"alias ll='ls -l'\n");

    // Le manifeste de l'archive est celui renvoyé, et se relit.
    let texte = String::from_utf8(entrees[5].2.clone()).unwrap();
    let relu = Manifeste::depuis_toml(&texte).unwrap();
    assert_eq!(relu, manifeste);
    let bashrc = relu
        .fichiers
        .iter()
        .find(|f| f.archive == "configs/home/.bashrc")
        .unwrap();
    assert_eq!(bashrc.vers.as_deref(), Some("~/.bashrc"));
    assert_eq!(bashrc.genre, Genre::Fichier);
    assert_eq!(bashrc.taille, 17);
    assert_eq!(bashrc.empreinte.as_ref().unwrap().len(), 32);
    assert!(bashrc.droits.is_some());
    // Les secrets restent cités : « non sauvegardés ».
    assert!(
        relu.configs
            .iter()
            .any(|c| c.secret && c.chemin == "~/.ssh")
    );

    let lisezmoi = String::from_utf8(entrees[0].2.clone()).unwrap();
    assert!(lisezmoi.contains("tar xzf essai.tar.gz"), "{lisezmoi}");
    // Pas `cp -an` : il ne copie rien avec BusyBox (AUDIT P-22).
    assert!(lisezmoi.contains("(cd configs/home &&"), "{lisezmoi}");
    assert!(!lisezmoi.contains("cp -an"), "{lisezmoi}");
    let readme = String::from_utf8(entrees[1].2.clone()).unwrap();
    assert!(readme.contains("Restore by hand, without jdd"), "{readme}");
}

#[test]
fn un_lien_reste_un_lien_et_les_textes_vont_dans_configs_texte() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/nvim/init.lua"), "-- a\n");
    symlink("../ailleurs/inexistant", faux.h(".config/nvim/lien")).unwrap();
    ecrire(&faux.h(".config/dconf/user"), "\u{0}binaire");
    executable(
        &faux.racine().join("bin/dconf"),
        "#!/bin/sh\nprintf '[org/gnome/a]\\nx=1\\n'\n",
    );

    let (manifeste, ecrite) = faux.archiver("essai");

    let entrees: BTreeMap<String, (tar::EntryType, Vec<u8>)> = lire_archive(&ecrite.chemin)
        .into_iter()
        .map(|(n, g, c)| (n, (g, c)))
        .collect();
    let lien = &entrees["configs/home/.config/nvim/lien"];
    assert_eq!(lien.0, tar::EntryType::Symlink);
    assert_eq!(lien.1, b"../ailleurs/inexistant");
    assert_eq!(
        entrees["configs/texte/dconf.txt"].1,
        b"[org/gnome/a]\nx=1\n"
    );
    // La base binaire elle-même ne part pas.
    assert!(!entrees.keys().any(|n| n.contains("dconf/user")));
    let texte = manifeste
        .fichiers
        .iter()
        .find(|f| f.archive == "configs/texte/dconf.txt")
        .unwrap();
    assert_eq!(texte.genre, Genre::Texte);
    assert_eq!(texte.vers, None);
}

#[test]
fn une_archive_existante_n_est_jamais_remplacee() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "a\n");
    ecrire(&faux.sortie().join("essai.tar.gz"), "ancienne");

    let (_, premiere) = faux.archiver("essai");
    let (_, seconde) = faux.archiver("essai");

    assert_eq!(premiere.chemin, faux.sortie().join("essai-2.tar.gz"));
    assert_eq!(seconde.chemin, faux.sortie().join("essai-3.tar.gz"));
    assert_eq!(
        fs::read_to_string(faux.sortie().join("essai.tar.gz")).unwrap(),
        "ancienne"
    );
    // Aucun fichier provisoire ne reste.
    let mut restes: Vec<String> = fs::read_dir(faux.sortie())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    restes.sort();
    assert_eq!(
        restes,
        vec!["essai-2.tar.gz", "essai-3.tar.gz", "essai.tar.gz"]
    );
}

#[test]
fn un_fichier_illisible_est_signale_et_l_archive_est_ecrite_quand_meme() {
    if rustix::process::geteuid().is_root() {
        // root lit tout : rien d'illisible à essayer.
        return;
    }
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/git/config"), "[user]\n");
    let illisible = faux.h(".config/git/ignore");
    ecrire(&illisible, "*.o\n");
    fs::set_permissions(&illisible, fs::Permissions::from_mode(0o000)).unwrap();

    let (manifeste, ecrite) = faux.archiver("essai");

    assert!(
        manifeste
            .signales
            .iter()
            .any(|s| s.quoi == "~/.config/git/ignore" && matches!(s.raison, Raison::Illisible(_))),
        "{:?}",
        manifeste.signales
    );
    let entrees = lire_archive(&ecrite.chemin);
    assert!(noms(&entrees).contains(&"configs/home/.config/git/config"));
    assert!(!noms(&entrees).contains(&"configs/home/.config/git/ignore"));
}

/// La commande « copier sans rien remplacer » du mode d'emploi extrait :
/// de la ligne qui commence par `(cd configs/home` à celle qui finit par
/// `sh {} +)`, telle qu'on la copierait dans un terminal.
fn commande_du_mode_d_emploi(texte: &str) -> String {
    let debut = texte
        .find("(cd configs/home")
        .expect("commande absente du mode d'emploi");
    let fin =
        texte[debut..].find("sh {} +)").expect("fin de la commande") + debut + "sh {} +)".len();
    texte[debut..fin].to_string()
}

#[test]
fn l_archive_s_ouvre_avec_le_tar_du_systeme_et_se_restaure_a_la_main() {
    for mode_d_emploi in ["LISEZMOI.txt", "README.txt"] {
        let faux = Faux::nouveau();
        ecrire(&faux.h(".bashrc"), "alias ll='ls -l'\n");
        ecrire(&faux.h(".config/git/config"), "[user]\n");
        let (_, ecrite) = faux.archiver("essai");

        let ailleurs = faux.racine().join("nouvelle-machine");
        let nouveau_home = ailleurs.join("home");
        fs::create_dir_all(&nouveau_home).unwrap();
        // Un réglage déjà là sur la nouvelle machine : il n'est pas remplacé.
        ecrire(&nouveau_home.join(".bashrc"), "à moi\n");
        let tar = Command::new("tar")
            .arg("-xzf")
            .arg(&ecrite.chemin)
            .current_dir(&ailleurs)
            .status()
            .unwrap();
        assert!(tar.success());

        // Agir : la commande du mode d'emploi, telle quelle, par `sh`
        // (AUDIT P-22 : `cp -an` ne copiait rien avec BusyBox).
        let texte = fs::read_to_string(ailleurs.join(mode_d_emploi)).unwrap();
        let copie = Command::new("sh")
            .arg("-c")
            .arg(commande_du_mode_d_emploi(&texte))
            .env("HOME", &nouveau_home)
            .current_dir(&ailleurs)
            .output()
            .unwrap();

        // Vérifier
        assert!(
            copie.status.success(),
            "{}",
            String::from_utf8_lossy(&copie.stderr)
        );
        assert_eq!(
            fs::read_to_string(nouveau_home.join(".config/git/config")).unwrap(),
            "[user]\n"
        );
        assert_eq!(
            fs::read_to_string(nouveau_home.join(".bashrc")).unwrap(),
            "à moi\n",
            "{mode_d_emploi} : un réglage déjà là a été remplacé"
        );
    }
}

// --- Ligne de commande -----------------------------------------------------------------

/// `jdd` lancé sur le faux dossier personnel seulement, dans une nouvelle
/// session : sans terminal, même si les tests sont lancés depuis un
/// terminal (`--secrets` ne doit jamais attendre une saisie).
fn jdd(faux: &Faux, arguments: &[&str]) -> std::process::Output {
    let mut commande = Command::new(env!("CARGO_BIN_EXE_jdd"));
    // `pre_exec` : lancé dans le processus enfant juste avant `jdd`.
    // `unsafe` : seuls des appels sûrs après un `fork` y sont permis ;
    // `setsid` en est un.
    unsafe {
        commande.pre_exec(|| {
            rustix::process::setsid()?;
            Ok(())
        });
    }
    commande
        .args(arguments)
        .env_clear()
        .env("HOME", faux.home())
        .env("XDG_CONFIG_HOME", faux.h(".config"))
        .env("XDG_DATA_HOME", faux.h(".local/share"))
        .env("XDG_CACHE_HOME", faux.h(".cache"))
        .env("XDG_STATE_HOME", faux.h(".local/state"))
        .env("PATH", faux.racine().join("bin"))
        // Le faux système, pas le vrai `/etc` ni les vrais paquets.
        .env("JDD_RACINE_SYSTEME", faux.racine())
        .env("LC_MESSAGES", "fr_FR.UTF-8")
        .current_dir(faux.sortie())
        .output()
        .unwrap()
}

#[test]
fn jdd_snapshot_ecrit_l_archive_et_le_dit() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "alias ll='ls -l'\n");
    ecrire(&faux.h(".ssh/config"), "Host *\n");
    ecrire(&faux.h(".config/appli-a/a.ini"), "a=1\n");

    let sortie = jdd(&faux, &["snapshot", "--output", "essai.tar.gz"]);

    let texte = String::from_utf8_lossy(&sortie.stdout);
    assert!(
        sortie.status.success(),
        "{texte}{}",
        String::from_utf8_lossy(&sortie.stderr)
    );
    let archive = faux.sortie().join("essai.tar.gz");
    assert!(
        texte.contains(&format!("Snapshot écrit : {}", archive.display())),
        "{texte}"
    );
    assert!(texte.contains("lisible par vous seul"), "{texte}");
    assert!(texte.contains("  1 réglage (1 fichier)"), "{texte}");
    assert!(texte.contains("1 secret non inclus"), "{texte}");
    assert!(texte.contains("1 élément à décider non inclus"), "{texte}");
    assert!(noms(&lire_archive(&archive)).contains(&"configs/home/.bashrc"));
}

#[test]
fn jdd_snapshot_refuse_secrets_sans_terminal_et_un_dossier_absent_sans_rien_ecrire() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "a\n");

    let secrets = jdd(&faux, &["snapshot", "--secrets"]);
    assert_eq!(secrets.status.code(), Some(1));
    let erreurs = String::from_utf8_lossy(&secrets.stderr);
    assert!(
        erreurs.contains("--secrets demande la phrase de passe dans un terminal"),
        "{erreurs}"
    );

    let absent = jdd(&faux, &["snapshot", "-o", "absent/essai.tar.gz"]);
    assert_eq!(absent.status.code(), Some(1));
    let erreurs = String::from_utf8_lossy(&absent.stderr);
    assert!(
        erreurs.contains("n'existe pas : rien n'a été écrit"),
        "{erreurs}"
    );

    let liste_et_sortie = jdd(&faux, &["snapshot", "--list", "-o", "x"]);
    assert_eq!(liste_et_sortie.status.code(), Some(2));

    assert_eq!(fs::read_dir(faux.sortie()).unwrap().count(), 0);
}

// --- Secrets (--secrets) ------------------------------------------------------------

/// Un chiffrement rapide pour les tests (coût de scrypt bas).
fn chiffrement(phrase: &str) -> Chiffrement {
    Chiffrement {
        phrase: phrase.to_string().into(),
        cout: 10,
    }
}

/// Le faux dossier personnel des tests de secrets : un réglage, une clé
/// SSH et un fichier d'identifiants dans un dossier gardé.
fn faux_avec_secrets() -> Faux {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "alias ll='ls -l'\n");
    ecrire(&faux.h(".config/git/config"), "[user]\n");
    ecrire(
        &faux.h(".config/git/credentials"),
        "https://ana:jeton@example.invalid\n",
    );
    ecrire(&faux.h(".ssh/id_ed25519"), "CLÉ PRIVÉE\n");
    fs::set_permissions(faux.h(".ssh"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(faux.h(".ssh/id_ed25519"), fs::Permissions::from_mode(0o600)).unwrap();
    faux
}

#[test]
fn avec_secrets_ils_sont_chiffres_dans_secrets_age_et_nulle_part_en_clair() {
    let faux = faux_avec_secrets();
    let (manifeste, ecrite) = faux.archiver_avec("essai", Some(&chiffrement("cheval agrafe pile")));

    let entrees = lire_archive(&ecrite.chemin);
    assert_eq!(
        noms(&entrees),
        vec![
            "LISEZMOI.txt",
            "README.txt",
            "configs/home/.bashrc",
            "configs/home/.config/git",
            "configs/home/.config/git/config",
            "secrets.age",
            "manifeste.toml",
        ]
    );
    // Rien des secrets en clair : ni leur contenu, ni les fichiers d'un
    // dossier secret (le manifeste cite `~/.ssh` et, dans `sauf`, le nom
    // `credentials`, comme sans `--secrets`).
    let en_clair: Vec<u8> = entrees
        .iter()
        .filter(|(n, _, _)| n != "secrets.age")
        .flat_map(|(_, _, c)| c.clone())
        .collect();
    let en_clair = String::from_utf8_lossy(&en_clair);
    for absent in ["ana:jeton", "CLÉ PRIVÉE", "id_ed25519"] {
        assert!(!en_clair.contains(absent), "{absent} : {en_clair}");
    }
    assert!(manifeste.secrets_inclus);
    assert!(
        manifeste
            .fichiers
            .iter()
            .all(|f| !f.archive.contains(".ssh"))
    );
    let lisezmoi = String::from_utf8(entrees[0].2.clone()).unwrap();
    assert!(
        lisezmoi.contains("age -d secrets.age | tar xzf -"),
        "{lisezmoi}"
    );

    // Déchiffré : les secrets, rangés comme les réglages, avec leurs droits.
    let chiffre = &entrees[5].2;
    assert!(chiffre.starts_with(b"age-encryption.org/v1\n"));
    let clair = secrets::dechiffrer(chiffre, "cheval agrafe pile".to_string().into()).unwrap();
    let dedans = lire_tar_gz(clair.as_slice());
    assert_eq!(
        noms(&dedans),
        vec![
            "configs/home/.config/git/credentials",
            "configs/home/.ssh",
            "configs/home/.ssh/id_ed25519",
            "manifeste-secrets.toml",
        ]
    );
    assert_eq!(dedans[2].2, "CLÉ PRIVÉE\n".as_bytes());
    let liste: ListeSecrets = toml::from_str(std::str::from_utf8(&dedans[3].2).unwrap()).unwrap();
    let cle = liste
        .fichiers
        .iter()
        .find(|f| f.archive == "configs/home/.ssh/id_ed25519")
        .unwrap();
    assert_eq!(cle.vers.as_deref(), Some("~/.ssh/id_ed25519"));
    assert_eq!(cle.droits.as_deref(), Some("0600"));
    assert_eq!(cle.empreinte.as_ref().unwrap().len(), 32);
    let ssh = liste
        .fichiers
        .iter()
        .find(|f| f.archive == "configs/home/.ssh")
        .unwrap();
    assert_eq!(ssh.droits.as_deref(), Some("0700"));
}

#[test]
fn une_autre_phrase_ne_dechiffre_pas_les_secrets() {
    let faux = faux_avec_secrets();
    let (_, ecrite) = faux.archiver_avec("essai", Some(&chiffrement("cheval agrafe pile")));
    let entrees = lire_archive(&ecrite.chemin);
    let (_, _, chiffre) = entrees.iter().find(|(n, _, _)| n == "secrets.age").unwrap();
    assert!(matches!(
        secrets::dechiffrer(chiffre, "cheval agrafe pila".to_string().into()),
        Err(secrets::EchecDechiffrement::Phrase)
    ));
}

#[test]
fn avec_secrets_demandes_mais_aucun_trouve_pas_de_secrets_age() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "a\n");
    let (manifeste, ecrite) = faux.archiver_avec("essai", Some(&chiffrement("cheval agrafe pile")));
    let entrees = lire_archive(&ecrite.chemin);
    assert!(!noms(&entrees).contains(&"secrets.age"));
    assert!(!manifeste.secrets_inclus);
    let lisezmoi = String::from_utf8(entrees[0].2.clone()).unwrap();
    assert!(!lisezmoi.contains("age -d"), "{lisezmoi}");
    let resume = snapshot::resume(&manifeste, &ecrite, true);
    assert!(resume.contains("Aucun secret trouvé"), "{resume}");
}

#[test]
fn le_resume_dit_combien_de_secrets_sont_chiffres() {
    let faux = faux_avec_secrets();
    let (manifeste, ecrite) = faux.archiver_avec("essai", Some(&chiffrement("cheval agrafe pile")));
    let resume = snapshot::resume(&manifeste, &ecrite, true);
    assert!(
        resume.contains("2 secrets chiffrés dans secrets.age"),
        "{resume}"
    );
}

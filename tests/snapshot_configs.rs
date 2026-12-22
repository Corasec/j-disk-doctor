//! Les fichiers de configuration du snapshot (E8-2) : ce qui partirait
//! dans l'archive d'après les règles de sauvegarde, ce qui est secret, ce
//! qui est à décider. Un faux dossier personnel dans un dossier jetable ;
//! le `PATH` ne contient que le faux système : aucun vrai programme
//! (`crontab`, `dconf`) n'est lancé.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use j_disk_doctor::applis::Sources;
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::scan::exclusions::Exclusions;
use j_disk_doctor::snapshot::{self, Config, Contexte, Manifeste, Raison};
use j_disk_doctor::textes::{self, Langue};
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
        fs::create_dir_all(faux.racine().join("bin")).unwrap();
        faux
    }

    fn racine(&self) -> &Path {
        self.dossier.path()
    }

    fn home(&self) -> PathBuf {
        self.racine().join("home/ana")
    }

    /// Un fichier du faux dossier personnel.
    fn h(&self, relatif: &str) -> PathBuf {
        self.home().join(relatif)
    }

    fn inventaire(&self) -> Manifeste {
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
        snapshot::inventorier(&contexte)
    }
}

fn config<'a>(m: &'a Manifeste, chemin: &str) -> Option<&'a Config> {
    m.configs.iter().find(|c| c.chemin == chemin)
}

fn chemins(m: &Manifeste) -> Vec<&str> {
    m.configs.iter().map(|c| c.chemin.as_str()).collect()
}

fn a_decider(m: &Manifeste) -> Vec<&str> {
    m.a_decider.iter().map(|c| c.chemin.as_str()).collect()
}

#[test]
fn les_reglages_connus_partent_les_secrets_a_part_et_l_inconnu_est_a_decider() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "alias ll='ls -l'\n");
    ecrire(&faux.h(".config/git/config"), "[user]\n\tname = Ana\n");
    ecrire(&faux.h(".config/nvim/init.lua"), "vim.o.number = true\n");
    ecrire(&faux.h(".ssh/id_ed25519"), "CLÉ\n");
    ecrire(&faux.h(".config/appli-a/reglages.ini"), "a=1\n");
    ecrire(&faux.h(".cache/appli-a/x"), "cache\n");

    let m = faux.inventaire();

    assert_eq!(
        chemins(&m),
        vec!["~/.bashrc", "~/.config/git", "~/.config/nvim", "~/.ssh"]
    );
    assert_eq!(config(&m, "~/.bashrc").unwrap().regle, "bash");
    assert_eq!(config(&m, "~/.bashrc").unwrap().taille, 17);
    assert!(config(&m, "~/.ssh").unwrap().secret);
    assert!(!config(&m, "~/.config/git").unwrap().secret);
    assert_eq!(a_decider(&m), vec!["~/.config/appli-a"]);
    assert_eq!(m.a_decider[0].taille, 4);
    // Le cache n'est nulle part.
    assert!(!format!("{m:?}").contains(".cache"));
}

#[test]
fn seule_la_partie_couverte_d_un_dossier_part() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/Code/User/settings.json"), "{}\n");
    ecrire(
        &faux.h(".config/Code/User/workspaceStorage/a/state"),
        "état\n",
    );
    ecrire(&faux.h(".config/Code/Cache/x"), "cache\n");
    ecrire(&faux.h(".cargo/config.toml"), "[build]\n");
    ecrire(&faux.h(".cargo/registry/index/x"), "paquet\n");
    ecrire(&faux.h(".local/bin/outil-a"), "#!/bin/sh\n");
    ecrire(&faux.h(".local/share/appli-a/donnees"), "données\n");

    let m = faux.inventaire();

    assert_eq!(
        chemins(&m),
        vec![
            "~/.cargo/config.toml",
            "~/.local/bin",
            "~/.config/Code/User/settings.json",
        ]
    );
    // Ni « à décider » : le reste de ces dossiers ne part pas, sans bruit.
    assert!(m.a_decider.is_empty(), "{:?}", m.a_decider);
}

#[test]
fn un_secret_dans_un_dossier_garde_en_est_detache() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/git/config"), "[user]\n");
    ecrire(
        &faux.h(".config/git/credentials"),
        "https://ana:jeton@example.invalid\n",
    );

    let m = faux.inventaire();

    let git = config(&m, "~/.config/git").unwrap();
    assert_eq!(git.sauf, vec!["credentials"]);
    assert_eq!(git.taille, 7);
    let secret = config(&m, "~/.config/git/credentials").unwrap();
    assert!(secret.secret);
    assert_eq!(secret.regle, "identifiants");
}

#[test]
fn le_regenerable_et_les_fichiers_trop_gros_ne_partent_pas() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/fish/config.fish"), "set -g a 1\n");
    // `$XDG_CONFIG_HOME/*/Cache` : une règle de nettoyage le dit régénérable.
    ecrire(&faux.h(".config/fish/Cache/x"), "cache\n");
    let gros = faux.h(".local/bin/gros-binaire");
    ecrire(&gros, "");
    // Un fichier creux : 11 Mo annoncés, presque rien sur le disque.
    fs::File::options()
        .write(true)
        .open(&gros)
        .unwrap()
        .set_len(11 * 1024 * 1024)
        .unwrap();
    ecrire(&faux.h(".local/bin/petit"), "#!/bin/sh\n");

    let m = faux.inventaire();

    let fish = config(&m, "~/.config/fish").unwrap();
    assert_eq!(fish.sauf, vec!["Cache"]);
    let bin = config(&m, "~/.local/bin").unwrap();
    assert_eq!(bin.sauf, vec!["gros-binaire"]);
    assert_eq!(bin.taille, 10);
    assert!(
        m.signales
            .iter()
            .any(|s| s.quoi == "~/.local/bin/gros-binaire"
                && s.raison == Raison::TropGros(11 * 1024 * 1024)),
        "{:?}",
        m.signales
    );
}

#[test]
fn un_lien_reste_un_lien_et_n_est_pas_suivi() {
    let faux = Faux::nouveau();
    ecrire(&faux.racine().join("ailleurs/enorme"), &"x".repeat(5000));
    ecrire(&faux.h(".config/nvim/init.lua"), "-- a\n");
    symlink(faux.racine().join("ailleurs"), faux.h(".config/nvim/lien")).unwrap();

    let m = faux.inventaire();

    let nvim = config(&m, "~/.config/nvim").unwrap();
    assert!(nvim.taille < 5000, "{}", nvim.taille);
    assert!(nvim.sauf.is_empty());
}

#[test]
fn dconf_et_crontab_sont_notes_en_texte() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/dconf/user"), "\u{0}binaire");
    executable(
        &faux.racine().join("bin/dconf"),
        "#!/bin/sh\n[ \"$1 $2\" = 'dump /' ] || exit 9\nprintf '[org/gnome/a]\\nx=1\\n'\n",
    );
    executable(
        &faux.racine().join("bin/crontab"),
        "#!/bin/sh\n[ \"$1\" = '-l' ] || exit 9\necho '0 9 * * * ~/.local/bin/outil-a'\n",
    );

    let m = faux.inventaire();

    let dconf = config(&m, "~/.config/dconf").unwrap();
    assert_eq!(dconf.texte, vec!["dconf", "dump", "/"]);
    assert_eq!(dconf.taille, 18);
    let crontab = config(&m, "crontab").unwrap();
    assert_eq!(crontab.texte, vec!["crontab", "-l"]);
}

#[test]
fn sans_crontab_rien_n_est_note_et_sans_dconf_c_est_signale() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/dconf/user"), "\u{0}binaire");
    // « no crontab for ana » : code 1.
    executable(&faux.racine().join("bin/crontab"), "#!/bin/sh\nexit 1\n");

    let m = faux.inventaire();

    assert!(m.configs.is_empty(), "{:?}", m.configs);
    assert!(m.a_decider.is_empty(), "{:?}", m.a_decider);
    let dconf: Vec<&Raison> = m
        .signales
        .iter()
        .filter(|s| s.quoi == "~/.config/dconf")
        .map(|s| &s.raison)
        .collect();
    assert_eq!(dconf, vec![&Raison::SansProgramme("dconf".into())]);
}

#[test]
fn les_profils_de_navigateur_les_sockets_et_la_corbeille_ne_partent_jamais() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".mozilla/firefox/profil-a/logins.json"), "{}");
    ecrire(&faux.h(".config/chromium/Default/Cookies"), "x");
    let socket = faux.h(".config/appli-a.sock");
    let _ecoute = std::os::unix::net::UnixListener::bind(&socket).unwrap();

    let m = faux.inventaire();

    assert!(m.configs.is_empty(), "{:?}", m.configs);
    assert!(m.a_decider.is_empty(), "{:?}", m.a_decider);
}

#[test]
fn une_regle_de_l_utilisateur_garde_un_inconnu_ou_eteint_une_regle_fournie() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/appli-a/reglages.ini"), "a=1\n");
    ecrire(&faux.h(".bashrc"), "alias a=b\n");
    ecrire(
        &faux.h(".config/j-disk-doctor/sauvegarde/miennes.toml"),
        r#"
[[sauvegarde]]
id = "appli-a"
nom = "Appli A"
famille = "Outils"
chemins = ["$XDG_CONFIG_HOME/appli-a"]
decision = "garder"
c_est_quoi = "Réglages de l'appli A."

[[sauvegarde]]
id = "bash"
nom = "Pas bash"
famille = "Shell"
decision = "jamais"
c_est_quoi = "Je ne garde pas mon bashrc."
"#,
    );

    let m = faux.inventaire();

    // `~/.config/j-disk-doctor` part aussi (règle fournie).
    assert_eq!(
        chemins(&m),
        vec!["~/.config/appli-a", "~/.config/j-disk-doctor"]
    );
    assert_eq!(config(&m, "~/.config/appli-a").unwrap().nom, "Appli A");
    // Éteinte, la règle bash ne couvre plus rien : .bashrc est à décider.
    assert_eq!(a_decider(&m), vec!["~/.bashrc"]);
}

#[test]
fn une_regle_de_l_utilisateur_fautive_est_signalee_et_le_reste_est_lu() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "alias a=b\n");
    ecrire(
        &faux.h(".config/j-disk-doctor/sauvegarde/fautive.toml"),
        "[[sauvegarde]]\nid = \"a\"\nnom = \"A\"\nfamille = \"Outils\"\nchemins = [\"/usr/a\"]\ndecision = \"garder\"\nc_est_quoi = \"x\"\n",
    );

    let _fr = textes::pour_ce_test(Langue::Francais);
    let m = faux.inventaire();

    assert!(config(&m, "~/.bashrc").is_some());
    let raisons: Vec<String> = m
        .signales
        .iter()
        .filter(|s| s.quoi == "~/.config/j-disk-doctor/sauvegarde")
        .map(|s| format!("{:?}", s.raison))
        .collect();
    assert_eq!(raisons.len(), 1, "{:?}", m.signales);
    assert!(raisons[0].contains("/usr/a"), "{}", raisons[0]);
}

#[test]
fn la_liste_montre_les_configurations_par_regle_dans_la_langue_choisie() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".bashrc"), "a\n");
    ecrire(&faux.h(".profile"), "b\n");
    ecrire(&faux.h(".config/git/config"), "[user]\n");
    ecrire(&faux.h(".config/git/credentials"), "x\n");
    ecrire(&faux.h(".config/appli-a/reglages.ini"), "a=1\n");

    let _fr = textes::pour_ce_test(Langue::Francais);
    let m = faux.inventaire();
    let texte = snapshot::afficher(&m);
    assert!(texte.contains("Fichiers de configuration (3)"), "{texte}");
    assert!(
        texte.contains("  Réglages de bash : ~/.bashrc, ~/.profile (4 o)"),
        "{texte}"
    );
    assert!(
        texte.contains("  Réglages de git : ~/.config/git (1 élément à part) (7 o)"),
        "{texte}"
    );
    assert!(texte.contains("Secrets (1)"), "{texte}");
    assert!(
        texte.contains("Ne partent qu'avec jdd snapshot --secrets"),
        "{texte}"
    );
    assert!(texte.contains("À décider (ne partent pas) (1)"), "{texte}");
    assert!(texte.contains("  ~/.config/appli-a  (4 o)"), "{texte}");
    drop(_fr);

    let _en = textes::pour_ce_test(Langue::Anglais);
    let m = faux.inventaire();
    let texte = snapshot::afficher(&m);
    assert!(texte.contains("Configuration files (3)"), "{texte}");
    assert!(
        texte.contains("  bash settings: ~/.bashrc, ~/.profile (4 B)"),
        "{texte}"
    );
    assert!(texte.contains("To decide (not saved) (1)"), "{texte}");
}

#[test]
fn le_manifeste_avec_les_configurations_se_relit_a_l_identique() {
    let faux = Faux::nouveau();
    ecrire(&faux.h(".config/git/config"), "[user]\n");
    ecrire(&faux.h(".config/git/credentials"), "x\n");
    ecrire(&faux.h(".config/appli-a/a"), "a\n");

    let m = faux.inventaire();
    let texte = m.en_toml().unwrap();
    assert!(texte.contains("[[configs]]"), "{texte}");
    assert!(texte.contains("sauf = [\"credentials\"]"), "{texte}");
    assert!(texte.contains("[[a_decider]]"), "{texte}");
    assert_eq!(Manifeste::depuis_toml(&texte).unwrap(), m);
}

#[test]
fn l_exemple_de_regle_de_l_aide_est_une_regle_valide() {
    for langue in ["fr_FR.UTF-8", "en_US.UTF-8"] {
        let sortie = std::process::Command::new(env!("CARGO_BIN_EXE_jdd"))
            .args(["snapshot", "--help"])
            .env("LC_MESSAGES", langue)
            .output()
            .unwrap();
        let aide = String::from_utf8_lossy(&sortie.stdout);
        let debut = aide
            .find("[[sauvegarde]]")
            .expect("exemple absent de l'aide");
        let fin = aide[debut..].find("\n\n").unwrap() + debut;
        let env = Environnement::depuis(Path::new("/home/ana"), |_| None);
        let regles = snapshot::configs::analyser(&aide[debut..fin], "aide", &env, false).unwrap();
        assert_eq!(regles.len(), 1, "{langue}");
    }
}

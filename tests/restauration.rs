//! La restauration (E8-5, E8-6, D-17) : la nouvelle machine reconnue, le
//! plan fabriqué d'après elle, le manifeste traité comme non sûr, l'archive
//! vérifiée, et le script `sh` (pose des fichiers sans rien écraser,
//! corbeille de la norme XDG). Tout se passe dans un faux système, dans un
//! dossier jetable : rien du vrai système n'est lu ni modifié.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use j_disk_doctor::applis::Sources;
use j_disk_doctor::regles::Environnement;
use j_disk_doctor::restauration::machine::{Famille, Machine};
use j_disk_doctor::restauration::{
    self, AFaire, Avertissement, Par, Pourquoi, Sorte, afficher, construire, script,
};
use j_disk_doctor::snapshot::{
    DepotFlatpak, DepotGit, Extension, Fichier, Genre, Gestionnaire, ImageDocker, Manifeste, Outil,
    Paquet, Systeme,
};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &str) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

/// Un faux système : `os-release`, une base dpkg, des programmes dans
/// `bin/` (des scripts vides : seule leur présence compte).
struct Faux {
    dossier: TempDir,
}

impl Faux {
    fn ubuntu(installes: &[&str], programmes: &[&str]) -> Self {
        let faux = Faux {
            dossier: TempDir::new().unwrap(),
        };
        let r = faux.dossier.path();
        ecrire(
            &r.join("etc/os-release"),
            "ID=ubuntu\nID_LIKE=debian\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04\"\n",
        );
        let mut statut = String::new();
        for p in installes {
            statut.push_str(&format!(
                "Package: {p}\nStatus: install ok installed\nVersion: 1\n\n"
            ));
        }
        ecrire(&r.join("var/lib/dpkg/status"), &statut);
        fs::create_dir_all(r.join("home/ana")).unwrap();
        fs::create_dir_all(r.join("bin")).unwrap();
        for p in programmes {
            let chemin = r.join("bin").join(p);
            ecrire(&chemin, "#!/bin/sh\n");
            fs::set_permissions(&chemin, fs::Permissions::from_mode(0o755)).unwrap();
        }
        faux
    }

    fn machine(&self) -> Machine {
        let r = self.dossier.path();
        Machine::lire(&Sources {
            racine: r.to_path_buf(),
            env: Environnement::depuis(&r.join("home/ana"), |_| None),
            path: r.join("bin").into_os_string(),
        })
    }
}

fn systeme(id: &str, id_like: &[&str], architecture: &str) -> Systeme {
    Systeme {
        id: id.into(),
        id_like: id_like.iter().map(|s| s.to_string()).collect(),
        version_id: None,
        nom: Some(format!("{id} (essai)")),
        architecture: architecture.into(),
    }
}

fn paquet(gestionnaire: Gestionnaire, nom: &str) -> Paquet {
    Paquet {
        gestionnaire,
        nom: nom.into(),
        classique: false,
        systeme: false,
    }
}

/// Un manifeste venu d'une Debian x86_64.
fn manifeste() -> Manifeste {
    Manifeste {
        format: 1,
        cree: 1_800_000_000,
        machine: "portable-a".into(),
        systeme: systeme("debian", &[], std::env::consts::ARCH),
        ..Manifeste::default()
    }
}

fn sortes(plan: &restauration::Plan) -> Vec<Sorte> {
    plan.etapes.iter().map(|e| e.sorte.clone()).collect()
}

fn a_la_main<'a>(plan: &'a restauration::Plan, pourquoi: &Pourquoi) -> Option<&'a AFaire> {
    plan.a_la_main.iter().find(|a| a.pourquoi == *pourquoi)
}

#[test]
fn la_nouvelle_machine_est_reconnue_avec_ce_qu_elle_a_deja() {
    let faux = Faux::ubuntu(&["git", "libjq1"], &["sudo", "git"]);
    let machine = faux.machine();
    assert_eq!(machine.famille, Some(Famille::Debian));
    assert_eq!(machine.systeme.id, "ubuntu");
    assert!(machine.installe(Gestionnaire::Apt, "git"));
    assert!(machine.installe(Gestionnaire::Apt, "libjq1"));
    assert!(!machine.installe(Gestionnaire::Apt, "jq"));
    assert!(machine.a("git") && machine.a("sudo"));
    assert!(!machine.a("flatpak"));
}

#[test]
fn meme_famille_seuls_les_paquets_qui_manquent_verifies_dans_les_depots() {
    let faux = Faux::ubuntu(&["git"], &["sudo", "git"]);
    let mut m = manifeste();
    m.paquets = vec![
        paquet(Gestionnaire::Apt, "git"),
        paquet(Gestionnaire::Apt, "jq"),
        paquet(Gestionnaire::Apt, "htop"),
    ];
    let plan = construire(&m, &faux.machine(), Par::Script);

    assert!(plan.avertissements.is_empty(), "{:?}", plan.avertissements);
    assert_eq!(sortes(&plan), vec![Sorte::Paquets(Gestionnaire::Apt)]);
    let etape = &plan.etapes[0];
    assert!(etape.sudo);
    assert_eq!(
        etape.montre,
        vec![
            "sudo apt-get update".to_string(),
            "sudo apt-get install jq htop (2)".to_string()
        ]
    );
    // Chaque nom est d'abord cherché dans les dépôts : un nom absent n'empêche
    // pas l'installation des autres.
    assert!(
        etape.code.contains("for p in jq htop; do"),
        "{}",
        etape.code
    );
    assert!(
        etape
            .code
            .contains("apt-cache show --no-all-versions \"$p\"")
    );
    assert!(etape.code.contains("$SUDO apt-get install $liste"));
    // Si l'installation groupée échoue (un conflit), un paquet à la fois,
    // puis la liste de ceux qui n'ont pas pu l'être.
    assert!(
        etape.code.contains(
            "for p in $liste; do $SUDO apt-get install -y \"$p\" || rates=\"$rates $p\"; done"
        ),
        "{}",
        etape.code
    );
    assert!(!etape.code.contains(" git"), "{}", etape.code);
}

#[test]
fn un_programme_deja_dans_les_paquets_a_installer_n_a_pas_sa_propre_etape() {
    let faux = Faux::ubuntu(&[], &["sudo"]);
    let mut m = manifeste();
    m.paquets = vec![paquet(Gestionnaire::Apt, "git")];
    m.depots_git = vec![DepotGit {
        chemin: "~/projets/a".into(),
        distant: "https://example.invalid/a.git".into(),
        branche: None,
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);
    assert_eq!(
        sortes(&plan),
        vec![Sorte::Paquets(Gestionnaire::Apt), Sorte::Depots]
    );
}

#[test]
fn autre_famille_les_paquets_sont_a_la_main_le_reste_suit() {
    let faux = Faux::ubuntu(&[], &["sudo", "git"]);
    let mut m = manifeste();
    m.systeme = systeme("arch", &[], std::env::consts::ARCH);
    m.paquets = vec![
        paquet(Gestionnaire::Pacman, "jq"),
        paquet(Gestionnaire::Nix, "hello"),
    ];
    m.depots_git = vec![DepotGit {
        chemin: "~/projets/projet-a".into(),
        distant: "https://example.invalid/ana/projet-a.git".into(),
        branche: Some("main".into()),
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);

    assert_eq!(plan.avertissements, vec![Avertissement::AutreFamille]);
    assert_eq!(sortes(&plan), vec![Sorte::Depots]);
    assert_eq!(
        a_la_main(&plan, &Pourquoi::AutreFamille(Gestionnaire::Pacman))
            .unwrap()
            .quoi,
        vec!["jq"]
    );
    assert_eq!(
        a_la_main(&plan, &Pourquoi::Nix).unwrap().quoi,
        vec!["hello"]
    );
    let code = &plan.etapes[0].code;
    assert!(
        code.contains(
            "if [ -e \"$HOME\"/projets/projet-a ]; then jdd_dire \"$T_DEJA_LA \"'~/projets/projet-a'; \
             else git clone --branch main -- https://example.invalid/ana/projet-a.git \"$HOME\"/projets/projet-a"
        ),
        "{code}"
    );
}

#[test]
fn un_programme_absent_est_installe_d_abord_s_il_a_un_paquet_sur() {
    // Ni flatpak ni git : flatpak et git ont un paquet sûr sous Debian.
    let faux = Faux::ubuntu(&[], &["sudo"]);
    let mut m = manifeste();
    m.paquets = vec![Paquet {
        systeme: false,
        ..paquet(Gestionnaire::Flatpak, "org.example.Appli")
    }];
    m.depots_flatpak = vec![DepotFlatpak {
        nom: "flathub".into(),
        url: "https://dl.flathub.org/repo/flathub.flatpakrepo".into(),
        systeme: false,
    }];
    m.depots_git = vec![DepotGit {
        chemin: "~/projets/projet-a".into(),
        distant: "https://example.invalid/a.git".into(),
        branche: None,
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);
    assert_eq!(
        sortes(&plan),
        vec![
            Sorte::Programme("flatpak"),
            Sorte::Flatpaks,
            Sorte::Programme("git"),
            Sorte::Depots,
        ]
    );
    assert_eq!(
        plan.etapes[0].code,
        "$SUDO apt-get update && $SUDO apt-get install flatpak"
    );
    assert_eq!(
        plan.etapes[1].montre,
        vec![
            "flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo",
            "flatpak install --user org.example.Appli",
        ]
    );
    assert!(!plan.etapes[1].sudo);
}

#[test]
fn sans_paquet_sur_le_programme_est_a_installer_a_la_main() {
    // Sous Debian, dconf n'a pas de paquet « sûr » : l'étape est sautée.
    let faux = Faux::ubuntu(&[], &["sudo"]);
    let mut m = manifeste();
    m.fichiers = vec![Fichier {
        archive: "configs/texte/dconf.txt".into(),
        vers: None,
        genre: Genre::Texte,
        droits: None,
        taille: 10,
        empreinte: None,
        cible: None,
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);
    assert!(plan.etapes.is_empty());
    assert_eq!(
        a_la_main(&plan, &Pourquoi::SansProgramme("dconf"))
            .unwrap()
            .quoi,
        vec!["dconf"]
    );
}

#[test]
fn les_secrets_demandent_age_au_script_mais_pas_a_jdd() {
    // Ni age ni paquet sûr pour lui (famille inconnue) : le script ne peut
    // pas ouvrir les secrets, jdd si (il les déchiffre lui-même).
    let faux = Faux::ubuntu(&[], &["sudo"]);
    fs::write(faux.dossier.path().join("etc/os-release"), "ID=inconnue\n").unwrap();
    let mut m = manifeste();
    m.secrets_inclus = true;
    let script = construire(&m, &faux.machine(), Par::Script);
    assert!(!sortes(&script).contains(&Sorte::Secrets));
    assert!(a_la_main(&script, &Pourquoi::SansProgramme("age")).is_some());
    let jdd = construire(&m, &faux.machine(), Par::Jdd);
    assert_eq!(sortes(&jdd), vec![Sorte::Secrets]);
    assert!(a_la_main(&jdd, &Pourquoi::SansProgramme("age")).is_none());
    assert_eq!(jdd.etapes[0].montre, vec!["secrets.age → ~/".to_string()]);
}

/// Un fichier de l'archive, d'après le manifeste.
fn fichier(archive: &str, vers: &str) -> Fichier {
    Fichier {
        archive: archive.into(),
        vers: Some(vers.into()),
        genre: Genre::Fichier,
        droits: None,
        taille: 1,
        empreinte: None,
        cible: None,
    }
}

#[test]
fn les_fichiers_de_etc_sont_deposes_a_part_et_la_comparaison_est_a_la_main() {
    let faux = Faux::ubuntu(&[], &["sudo"]);
    let mut m = manifeste();
    m.fichiers = vec![
        fichier("configs/home/.bashrc", "~/.bashrc"),
        fichier("configs/etc/hosts", "/etc/hosts"),
        fichier(
            "configs/etc/apt/sources.list.d/depot-a.list",
            "/etc/apt/sources.list.d/depot-a.list",
        ),
    ];
    for par in [Par::Jdd, Par::Script] {
        let plan = construire(&m, &faux.machine(), par);
        assert_eq!(sortes(&plan), vec![Sorte::Configs, Sorte::Etc]);
        let etc = &plan.etapes[1];
        assert_eq!(
            etc.montre,
            vec!["configs/etc/ → ~/etc-de-portable-a/ (2)".to_string()]
        );
        assert!(!etc.sudo);
        // Aucune destination dans /etc.
        assert!(
            !etc.code.contains("\"/etc") && !etc.code.contains(" /etc"),
            "{}",
            etc.code
        );
        let note = a_la_main(
            &plan,
            &Pourquoi::Etc {
                autre_famille: false,
            },
        )
        .unwrap();
        assert_eq!(
            note.quoi,
            vec!["diff -ru ~/etc-de-portable-a /etc".to_string()]
        );
    }
    // Venus d'une autre famille : c'est dit.
    m.systeme = systeme("arch", &[], std::env::consts::ARCH);
    let plan = construire(&m, &faux.machine(), Par::Jdd);
    assert!(
        a_la_main(
            &plan,
            &Pourquoi::Etc {
                autre_famille: true
            }
        )
        .is_some()
    );
    // Un nom de machine douteux ne sort pas du dossier personnel.
    m.machine = "../..".into();
    let plan = construire(&m, &faux.machine(), Par::Jdd);
    let etc = plan.etapes.iter().find(|e| e.sorte == Sorte::Etc).unwrap();
    assert!(
        etc.code.contains("$HOME/etc-de-machine.._..\""),
        "{}",
        etc.code
    );
}

#[test]
fn le_script_depose_les_fichiers_de_etc_dans_le_dossier_a_part() {
    let faux = Faux::ubuntu(&[], &["sudo"]);
    let mut m = manifeste();
    m.fichiers = vec![fichier("configs/etc/hosts", "/etc/hosts")];
    let plan = construire(&m, &faux.machine(), Par::Script);
    let code = &plan.etapes[0].code;
    for shell in shells() {
        let d = TempDir::new().unwrap();
        let (home, x) = (d.path().join("home"), d.path().join("x"));
        ecrire(&x.join("configs/etc/hosts"), "127.0.0.1 a\n");
        fs::create_dir_all(&home).unwrap();
        let sortie = sh(&shell, &home, &x, &format!("etape() {{\n{code}}}\netape"));
        assert!(sortie.status.success(), "{shell:?} : {sortie:?}");
        let dossier = home.join("etc-de-portable-a");
        assert_eq!(
            fs::read_to_string(dossier.join("hosts")).unwrap(),
            "127.0.0.1 a\n"
        );
        assert_eq!(
            fs::metadata(&dossier).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
}

#[test]
fn ordre_des_etapes_configurations_avant_outils_et_depots() {
    let faux = Faux::ubuntu(&[], &["sudo", "git", "age", "dconf", "crontab"]);
    let mut m = manifeste();
    let fichier = |archive: &str, genre| Fichier {
        archive: archive.into(),
        vers: None,
        genre,
        droits: None,
        taille: 1,
        empreinte: None,
        cible: None,
    };
    m.fichiers = vec![
        fichier("configs/home/.bashrc", Genre::Fichier),
        fichier("configs/texte/dconf.txt", Genre::Texte),
        fichier("configs/texte/crontab.txt", Genre::Texte),
    ];
    m.secrets_inclus = true;
    m.outils = vec![Outil {
        outil: "node".into(),
        gestionnaire: "nvm".into(),
        version: "20".into(),
        defaut: true,
        reinstaller: vec!["nvm".into(), "install".into(), "20".into()],
        globaux: vec!["typescript".into()],
    }];
    m.extensions = vec![Extension {
        editeur: "code".into(),
        id: "editeur-a.extension-un".into(),
    }];
    m.depots_git = vec![DepotGit {
        chemin: "~/projets/a".into(),
        distant: "https://example.invalid/a.git".into(),
        branche: None,
    }];
    m.images = vec![ImageDocker {
        moteur: "docker".into(),
        nom: "debian:12".into(),
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);
    assert_eq!(
        sortes(&plan),
        vec![
            Sorte::Configs,
            Sorte::Secrets,
            Sorte::Dconf,
            Sorte::Crontab,
            Sorte::Outils,
            Sorte::Extensions,
            Sorte::Depots,
            Sorte::Images,
        ]
    );
    // La crontab remplace l'actuelle : demandée même après « tout ».
    let crontab = plan
        .etapes
        .iter()
        .find(|e| e.sorte == Sorte::Crontab)
        .unwrap();
    assert!(crontab.toujours_demander);
    let outils = plan
        .etapes
        .iter()
        .find(|e| e.sorte == Sorte::Outils)
        .unwrap();
    assert_eq!(
        outils.montre,
        vec!["nvm install 20 && nvm exec 20 npm install -g typescript"]
    );
}

#[test]
fn le_manifeste_n_est_pas_sur_les_noms_douteux_sont_ecartes() {
    let faux = Faux::ubuntu(&[], &["sudo", "git", "docker", "code"]);
    let mut m = manifeste();
    m.paquets = vec![
        paquet(Gestionnaire::Apt, "jq"),
        paquet(Gestionnaire::Apt, "x;rm -rf ~"),
        paquet(Gestionnaire::Apt, "--allow-unauthenticated"),
    ];
    m.depots_git = vec![
        DepotGit {
            chemin: "~/../../etc".into(),
            distant: "https://example.invalid/a.git".into(),
            branche: None,
        },
        DepotGit {
            chemin: "~/projets/b".into(),
            distant: "--upload-pack=touch /tmp/x".into(),
            branche: None,
        },
    ];
    m.images = vec![ImageDocker {
        moteur: "sh -c".into(),
        nom: "debian".into(),
    }];
    m.extensions = vec![Extension {
        editeur: "rm".into(),
        id: "a.b".into(),
    }];
    m.outils = vec![Outil {
        outil: "node".into(),
        gestionnaire: "nvm".into(),
        version: "20".into(),
        defaut: false,
        reinstaller: vec!["nvm".into(), "install".into(), "$(id)".into()],
        globaux: vec![],
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);
    let tout: String = plan.etapes.iter().map(|e| e.code.clone()).collect();
    assert!(tout.contains("for p in jq;"), "{tout}");
    for douteux in [
        "rm -rf",
        "allow-unauthenticated",
        "etc",
        "upload-pack",
        "sh -c",
        "$(id)",
    ] {
        assert!(!tout.contains(douteux), "{douteux} : {tout}");
    }
    let refuses = &a_la_main(&plan, &Pourquoi::Refuse).unwrap().quoi;
    assert_eq!(refuses.len(), 7, "{refuses:?}");
}

#[test]
fn autre_architecture_un_avertissement() {
    let faux = Faux::ubuntu(&[], &["sudo"]);
    let mut m = manifeste();
    m.systeme.architecture = "riscv64".into();
    let plan = construire(&m, &faux.machine(), Par::Script);
    assert_eq!(
        plan.avertissements,
        vec![Avertissement::Architecture {
            origine: "riscv64".into(),
            ici: std::env::consts::ARCH.into(),
        }]
    );
    let texte = afficher::plan(&plan);
    assert!(texte.contains("autre architecture (riscv64 →"), "{texte}");
    assert!(
        texte.contains("Rien à faire : tout est déjà là."),
        "{texte}"
    );
}

// --- Archive -----------------------------------------------------------------------

/// Une archive `.tar.gz` faite à la main : (nom, lien ou contenu).
fn archive(dossier: &Path, entrees: &[(&str, Option<&str>, &str)]) -> PathBuf {
    let chemin = dossier.join("essai.tar.gz");
    let fichier = fs::File::create(&chemin).unwrap();
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        fichier,
        flate2::Compression::default(),
    ));
    for (nom, lien, contenu) in entrees {
        let mut h = tar::Header::new_gnu();
        // Le nom écrit tel quel dans l'en-tête : `set_path` refuserait `..`.
        let octets = nom.as_bytes();
        h.as_gnu_mut().unwrap().name[..octets.len()].copy_from_slice(octets);
        h.set_mode(0o644);
        match lien {
            Some(cible) => {
                h.set_entry_type(tar::EntryType::Symlink);
                h.set_link_name(cible).unwrap();
                h.set_size(0);
                h.set_cksum();
                tar.append(&h, std::io::empty()).unwrap();
            }
            None => {
                h.set_entry_type(tar::EntryType::Regular);
                h.set_size(contenu.len() as u64);
                h.set_cksum();
                tar.append(&h, contenu.as_bytes()).unwrap();
            }
        }
    }
    tar.into_inner().unwrap().finish().unwrap();
    chemin
}

const MANIFESTE: &str = "format = 1\ncree = 1800000000\nmachine = \"portable-a\"\n\n[systeme]\nid = \"debian\"\narchitecture = \"x86_64\"\n";

#[test]
fn le_manifeste_d_une_archive_se_lit() {
    let dossier = TempDir::new().unwrap();
    let a = archive(
        dossier.path(),
        &[
            ("LISEZMOI.txt", None, "a"),
            ("manifeste.toml", None, MANIFESTE),
        ],
    );
    let m = restauration::lire_manifeste(&a).unwrap();
    assert_eq!(m.machine, "portable-a");
}

#[test]
fn une_archive_qui_sortirait_de_son_dossier_est_refusee() {
    let dossier = TempDir::new().unwrap();
    for entrees in [
        vec![
            ("../dehors", None, "x"),
            ("manifeste.toml", None, MANIFESTE),
        ],
        vec![
            ("/etc/dehors", None, "x"),
            ("manifeste.toml", None, MANIFESTE),
        ],
        // Un fichier rangé sous un lien serait écrit à travers lui.
        vec![
            ("configs/home/l", Some("/etc"), ""),
            ("configs/home/l/dehors", None, "x"),
            ("manifeste.toml", None, MANIFESTE),
        ],
    ] {
        let a = archive(dossier.path(), &entrees);
        let erreur = restauration::lire_manifeste(&a).unwrap_err().to_string();
        assert!(erreur.contains("sortirait du dossier"), "{erreur}");
    }
}

#[test]
fn une_archive_sans_manifeste_ou_trop_recente_est_expliquee() {
    let dossier = TempDir::new().unwrap();
    let a = archive(dossier.path(), &[("LISEZMOI.txt", None, "a")]);
    let erreur = restauration::lire_manifeste(&a).unwrap_err().to_string();
    assert!(
        erreur.contains("ce n'est pas un snapshot de jdd"),
        "{erreur}"
    );
    let a = archive(
        dossier.path(),
        &[(
            "manifeste.toml",
            None,
            &MANIFESTE.replace("format = 1", "format = 99"),
        )],
    );
    let erreur = restauration::lire_manifeste(&a).unwrap_err().to_string();
    assert!(erreur.contains("version plus récente de jdd"), "{erreur}");
}

// --- Script ------------------------------------------------------------------------

/// Les shells disponibles parmi ceux qu'on veut couvrir (dash, bash, sh de
/// BusyBox) ; `sh` au moins.
fn shells() -> Vec<Vec<String>> {
    let mut shells = vec![vec!["sh".to_string()]];
    for (programme, arguments) in [
        ("dash", vec![]),
        ("bash", vec!["--posix"]),
        ("busybox", vec!["sh"]),
    ] {
        if Command::new("sh")
            .args(["-c", &format!("command -v {programme}")])
            .output()
            .is_ok_and(|s| s.status.success())
        {
            let mut ligne = vec![programme.to_string()];
            ligne.extend(arguments.iter().map(|a| a.to_string()));
            shells.push(ligne);
        }
    }
    shells
}

/// Lance `code` avec le prélude du script, dans `$X` jetable.
fn sh(shell: &[String], home: &Path, x: &Path, code: &str) -> std::process::Output {
    let mut texte = String::new();
    for (nom, valeur) in [
        ("T_A_LA_CORBEILLE", "corbeille :"),
        ("T_POSES", "poses"),
        ("T_IDENTIQUES", "identiques"),
        ("T_CORBEILLE", "corbeille"),
    ] {
        texte.push_str(&format!("{nom}='{valeur}'\n"));
    }
    texte.push_str(&format!("X='{}'\n", x.display()));
    texte.push_str(script::PRELUDE);
    texte.push_str(code);
    Command::new(&shell[0])
        .args(&shell[1..])
        .args(["-c", &texte])
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap()
}

#[test]
fn le_script_pose_sans_rien_ecraser_et_met_l_ancien_a_la_corbeille() {
    for shell in shells() {
        let d = TempDir::new().unwrap();
        let (source, home, x) = (
            d.path().join("src"),
            d.path().join("home"),
            d.path().join("x"),
        );
        fs::create_dir_all(&x).unwrap();
        // Dans l'archive : un fichier nouveau, un identique, un différent,
        // un lien, et un dossier secret en 700 absent ici.
        ecrire(&source.join(".bashrc"), "nouveau\n");
        ecrire(&source.join(".config/git/config"), "[user]\n");
        ecrire(&source.join(".profile"), "a\n");
        symlink("cible-a", source.join(".lien")).unwrap();
        ecrire(&source.join(".ssh/id_ed25519"), "CLE\n");
        fs::set_permissions(source.join(".ssh"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(
            source.join(".ssh/id_ed25519"),
            fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        // Ici : la config identique, un .bashrc différent (nom avec espace
        // dans le chemin pour l'encodage du .trashinfo), pas de .profile.
        let home = home.join("ana b");
        ecrire(&home.join(".config/git/config"), "[user]\n");
        ecrire(&home.join(".bashrc"), "ancien\n");

        let sortie = sh(
            &shell,
            &home,
            &x,
            &format!("poser_arbre '{}' \"$HOME\"", source.display()),
        );
        let texte = String::from_utf8_lossy(&sortie.stdout).into_owned()
            + &String::from_utf8_lossy(&sortie.stderr);
        assert!(sortie.status.success(), "{shell:?} : {texte}");
        assert!(
            texte.contains("poses 4, identiques 1, corbeille 1"),
            "{shell:?} : {texte}"
        );

        assert_eq!(
            fs::read_to_string(home.join(".bashrc")).unwrap(),
            "nouveau\n"
        );
        assert_eq!(fs::read_to_string(home.join(".profile")).unwrap(), "a\n");
        assert_eq!(
            fs::read_link(home.join(".lien")).unwrap(),
            Path::new("cible-a")
        );
        let droits = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(droits(&home.join(".ssh")), 0o700, "{shell:?}");
        assert_eq!(droits(&home.join(".ssh/id_ed25519")), 0o600, "{shell:?}");

        // L'ancien .bashrc, à la corbeille avec son .trashinfo.
        let corbeille = home.join(".local/share/Trash");
        assert_eq!(
            fs::read_to_string(corbeille.join("files/.bashrc")).unwrap(),
            "ancien\n"
        );
        let info = fs::read_to_string(corbeille.join("info/.bashrc.trashinfo")).unwrap();
        let attendu = format!("Path={}/ana%20b/.bashrc\n", d.path().join("home").display());
        assert!(info.starts_with("[Trash Info]\n"), "{info}");
        assert!(info.contains(&attendu), "{shell:?} : {info} / {attendu}");
        assert!(info.contains("DeletionDate=20"), "{info}");

        // Une deuxième fois : tout est identique, rien ne bouge.
        let sortie = sh(
            &shell,
            &home,
            &x,
            &format!("poser_arbre '{}' \"$HOME\"", source.display()),
        );
        let texte = String::from_utf8_lossy(&sortie.stdout);
        assert!(
            texte.contains("poses 0, identiques 5, corbeille 0"),
            "{shell:?} : {texte}"
        );
    }
}

#[test]
fn deux_fois_a_la_corbeille_le_meme_nom_ne_s_ecrase_pas() {
    for shell in shells() {
        let d = TempDir::new().unwrap();
        let (home, x) = (d.path().join("home"), d.path().join("x"));
        fs::create_dir_all(&x).unwrap();
        ecrire(&home.join("a/.bashrc"), "un\n");
        ecrire(&home.join("b/.bashrc"), "deux\n");
        let sortie = sh(
            &shell,
            &home,
            &x,
            "CORBEILLE=0; jdd_corbeille \"$HOME/a/.bashrc\" && jdd_corbeille \"$HOME/b/.bashrc\"",
        );
        assert!(sortie.status.success(), "{shell:?}");
        let files = home.join(".local/share/Trash/files");
        assert_eq!(fs::read_to_string(files.join(".bashrc")).unwrap(), "un\n");
        assert_eq!(
            fs::read_to_string(files.join(".bashrc.2")).unwrap(),
            "deux\n"
        );
        assert!(
            home.join(".local/share/Trash/info/.bashrc.2.trashinfo")
                .is_file()
        );
    }
}

#[test]
fn le_script_entier_est_du_sh_valide_et_verifie_son_archive() {
    let faux = Faux::ubuntu(&[], &["sudo", "git"]);
    let mut m = manifeste();
    m.paquets = vec![paquet(Gestionnaire::Apt, "jq")];
    m.depots_git = vec![DepotGit {
        chemin: "~/mes projets/l'appli".into(),
        distant: "https://example.invalid/a.git".into(),
        branche: None,
    }];
    let plan = construire(&m, &faux.machine(), Par::Script);
    let texte = script::ecrire(&plan, "/tmp/mon archive.tar.gz", "abc123");
    assert!(texte.starts_with("#!/bin/sh\n# "));
    assert!(
        texte.contains("ARCHIVE=${1:-'/tmp/mon archive.tar.gz'}"),
        "{texte}"
    );
    assert!(texte.contains("EMPREINTE=abc123"));
    assert!(texte.contains("TOTAL=2"));
    assert!(texte.contains("jdd_etape 1 'Paquets de la distribution (apt) (sudo)' 0"));
    for shell in shells() {
        let sortie = Command::new(&shell[0])
            .args(&shell[1..])
            .args(["-n", "-c", &texte])
            .output()
            .unwrap();
        assert!(
            sortie.status.success(),
            "{shell:?} : {}",
            String::from_utf8_lossy(&sortie.stderr)
        );
    }
}

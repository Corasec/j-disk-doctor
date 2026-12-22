//! Les fichiers de `/etc` du snapshot (fin de E8-2) : un fichier livré
//! par un paquet et modifié part ; un fichier ajouté à la main ne part que
//! s'il est sous un endroit suivi ; les autres sont comptés ; les fichiers
//! propres à la machine ne partent jamais, les connexions réseau seulement
//! avec les secrets. Un faux système (bases de paquets et `/etc`) dans un
//! dossier jetable ; le `PATH` ne contient que le faux système.

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use j_disk_doctor::applis::Sources;
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::scan::exclusions::Exclusions;
use j_disk_doctor::snapshot::{self, Config, Contexte, Manifeste, Raison, archive};
use j_disk_doctor::textes::{self, Langue};
use tempfile::TempDir;

fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn md5(contenu: &[u8]) -> String {
    hexa(&j_disk_doctor::snapshot::etc::Algo::Md5.empreinte(contenu))
}

fn hexa(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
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

    /// Un chemin du faux système (`/etc/…`, `/var/lib/…`).
    fn s(&self, absolu: &str) -> PathBuf {
        self.racine().join(absolu.trim_start_matches('/'))
    }

    fn sources(&self) -> Sources {
        Sources {
            racine: self.racine().to_path_buf(),
            env: Environnement::depuis(&self.home(), |_| None),
            path: self.racine().join("bin").into_os_string(),
        }
    }

    fn inventaire(&self) -> Manifeste {
        self.inventaire_et_contenu().0
    }

    fn inventaire_et_contenu(&self) -> (Manifeste, Vec<snapshot::configs::APrendre>) {
        let sources = self.sources();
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
        snapshot::inventorier_tout(&contexte)
    }

    /// Un faux dpkg : un paquet `paquet-a` qui livre ces fichiers ; les
    /// `conffiles` dans `status`, les autres dans `md5sums`.
    fn dpkg(&self, conffiles: &[(&str, &[u8])], autres: &[(&str, &[u8])]) {
        let mut statut = String::from(
            "Package: paquet-a\nStatus: install ok installed\nVersion: 1.0\nConffiles:\n",
        );
        let mut liste = String::from("/.\n/etc\n");
        for (chemin, origine) in conffiles {
            statut.push_str(&format!(" {chemin} {}\n", md5(origine)));
            liste.push_str(&format!("{chemin}\n"));
        }
        statut.push('\n');
        let mut md5sums = String::new();
        for (chemin, origine) in autres {
            md5sums.push_str(&format!("{}  {}\n", md5(origine), &chemin[1..]));
            liste.push_str(&format!("{chemin}\n"));
        }
        ecrire(&self.s("/var/lib/dpkg/status"), statut.as_bytes());
        ecrire(
            &self.s("/var/lib/dpkg/info/paquet-a.list"),
            liste.as_bytes(),
        );
        ecrire(
            &self.s("/var/lib/dpkg/info/paquet-a.md5sums"),
            md5sums.as_bytes(),
        );
    }
}

fn config<'a>(m: &'a Manifeste, chemin: &str) -> Option<&'a Config> {
    m.configs.iter().find(|c| c.chemin == chemin)
}

fn etc(m: &Manifeste) -> Vec<&str> {
    m.configs
        .iter()
        .map(|c| c.chemin.as_str())
        .filter(|c| c.starts_with("/etc/"))
        .collect()
}

#[test]
fn dpkg_un_fichier_modifie_part_un_fichier_intact_non() {
    // Préparer
    let faux = Faux::nouveau();
    faux.dpkg(
        &[
            ("/etc/appli-a/a.conf", b"origine\n"),
            ("/etc/appli-a/b.conf", b"origine\n"),
        ],
        &[("/etc/appli-a/c.conf", b"livre\n")],
    );
    ecrire(&faux.s("/etc/appli-a/a.conf"), b"modifie\n");
    ecrire(&faux.s("/etc/appli-a/b.conf"), b"origine\n");
    ecrire(&faux.s("/etc/appli-a/c.conf"), b"change aussi\n");

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert_eq!(etc(&m), ["/etc/appli-a/a.conf", "/etc/appli-a/c.conf"]);
    let a = config(&m, "/etc/appli-a/a.conf").unwrap();
    assert_eq!(a.regle, snapshot::etc::MODIFIES);
    assert!(!a.secret);
    assert_eq!(a.taille, 8);
    assert_eq!(m.etc_non_suivis, 0);
}

#[test]
fn un_fichier_ajoute_part_s_il_est_sous_un_endroit_suivi_sinon_il_est_compte() {
    // Préparer
    let faux = Faux::nouveau();
    faux.dpkg(&[("/etc/apt/sources.list", b"deb a\n")], &[]);
    ecrire(&faux.s("/etc/apt/sources.list"), b"deb a\n");
    ecrire(
        &faux.s("/etc/apt/sources.list.d/depot-a.list"),
        b"deb https://depot-a.example stable main\n",
    );
    ecrire(
        &faux.s("/etc/udev/rules.d/99-cle-a.rules"),
        b"SUBSYSTEM==\"usb\"\n",
    );
    ecrire(&faux.s("/etc/genere-par-le-systeme.cache"), b"x\n");
    ecrire(&faux.s("/etc/appli-b/etat"), b"x\n");
    // Un lien (alternatives, services activés) : jamais suivi.
    std::os::unix::fs::symlink("/usr/bin/a", faux.s("/etc/lien-a")).unwrap();

    let _langue = textes::pour_ce_test(Langue::Francais);

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert_eq!(
        etc(&m),
        [
            "/etc/apt/sources.list.d/depot-a.list",
            "/etc/udev/rules.d/99-cle-a.rules"
        ]
    );
    assert_eq!(
        config(&m, "/etc/apt/sources.list.d/depot-a.list")
            .unwrap()
            .regle,
        "etc-depots"
    );
    assert_eq!(m.etc_non_suivis, 2);
    assert!(
        snapshot::afficher(&m).contains("2 autres fichiers hors paquets, non suivis"),
        "{}",
        snapshot::afficher(&m)
    );
}

#[test]
fn les_fichiers_propres_a_la_machine_ne_partent_jamais_le_reseau_est_secret() {
    // Préparer : tous modifiés par rapport au paquet.
    let faux = Faux::nouveau();
    faux.dpkg(
        &[
            ("/etc/fstab", b"origine\n"),
            ("/etc/hostname", b"origine\n"),
            ("/etc/ssh/ssh_host_ed25519_key", b"origine\n"),
        ],
        &[],
    );
    ecrire(&faux.s("/etc/fstab"), b"UUID=a / ext4 defaults 0 1\n");
    ecrire(&faux.s("/etc/hostname"), b"portable-a\n");
    ecrire(&faux.s("/etc/ssh/ssh_host_ed25519_key"), b"CLE\n");
    ecrire(
        &faux.s("/etc/passwd"),
        b"ana:x:1000:1000::/home/ana:/bin/sh\n",
    );
    ecrire(&faux.s("/etc/ssl/private/cle-a.pem"), b"CLE\n");
    ecrire(
        &faux.s("/etc/NetworkManager/system-connections/Wifi-a.nmconnection"),
        b"[wifi-security]\npsk=secret\n",
    );
    ecrire(&faux.s("/etc/wireguard/wg0.conf"), b"PrivateKey = a\n");

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert_eq!(
        etc(&m),
        [
            "/etc/NetworkManager/system-connections/Wifi-a.nmconnection",
            "/etc/wireguard/wg0.conf"
        ]
    );
    assert!(
        m.configs
            .iter()
            .filter(|c| c.chemin.starts_with("/etc/"))
            .all(|c| c.secret)
    );
    // Jamais ne veut pas dire « compté » : ils ne sont nulle part.
    assert_eq!(m.etc_non_suivis, 0);
    assert!(!format!("{m:?}").contains("fstab"));
}

#[test]
fn pacman_apk_et_portage_donnent_aussi_l_empreinte_d_origine() {
    use base64::Engine;
    // Préparer : trois faux systèmes, un fichier modifié et un intact
    // chacun.
    let pacman = Faux::nouveau();
    let mut mtree = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let sha = |c: &[u8]| hexa(&snapshot::etc::Algo::Sha256.empreinte(c));
    writeln!(
        mtree,
        "#mtree\n/set type=file uid=0 gid=0 mode=644\n./etc/appli-a.conf time=1.0 size=8 sha256digest={}\n./etc/appli-b.conf time=1.0 size=8 sha256digest={}",
        sha(b"origine\n"),
        sha(b"origine\n")
    )
    .unwrap();
    ecrire(
        &pacman.s("/var/lib/pacman/local/paquet-a-1.0-1/mtree"),
        &mtree.finish().unwrap(),
    );
    ecrire(
        &pacman.s("/var/lib/pacman/local/paquet-a-1.0-1/files"),
        b"%FILES%\netc/\netc/appli-a.conf\netc/appli-b.conf\n",
    );

    let apk = Faux::nouveau();
    let sha1 = |c: &[u8]| {
        base64::engine::general_purpose::STANDARD.encode(snapshot::etc::Algo::Sha1.empreinte(c))
    };
    ecrire(
        &apk.s("/lib/apk/db/installed"),
        format!(
            "P:paquet-a\nV:1.0\nF:etc\nR:appli-a.conf\nZ:Q1{}\nR:appli-b.conf\nZ:Q1{}\n\n",
            sha1(b"origine\n"),
            sha1(b"origine\n")
        )
        .as_bytes(),
    );

    let portage = Faux::nouveau();
    ecrire(
        &portage.s("/var/db/pkg/app-misc/paquet-a-1.0/CONTENTS"),
        format!(
            "dir /etc\nobj /etc/appli-a.conf {} 1700000000\nobj /etc/appli-b.conf {} 1700000000\n",
            md5(b"origine\n"),
            md5(b"origine\n")
        )
        .as_bytes(),
    );

    for (nom, faux) in [("pacman", &pacman), ("apk", &apk), ("portage", &portage)] {
        ecrire(&faux.s("/etc/appli-a.conf"), b"modifie\n");
        ecrire(&faux.s("/etc/appli-b.conf"), b"origine\n");

        // Agir
        let m = faux.inventaire();

        // Vérifier
        assert_eq!(etc(&m), ["/etc/appli-a.conf"], "{nom}");
        assert_eq!(m.etc_non_suivis, 0, "{nom}");
        assert!(
            !m.signales.iter().any(|s| s.raison == Raison::EtcSansBase),
            "{nom}"
        );
    }
}

#[test]
fn rpm_donne_l_empreinte_d_origine_et_le_proprietaire() {
    use std::os::unix::fs::PermissionsExt;
    // Préparer : un faux `rpm` qui, comme le vrai, refuse une valeur par
    // paquet dans `[…]` sans `%{=…}`.
    let faux = Faux::nouveau();
    fs::create_dir_all(faux.s("/var/lib/rpm")).unwrap();
    let sha = |c: &[u8]| hexa(&snapshot::etc::Algo::Sha256.empreinte(c));
    let script = format!(
        "#!/bin/sh\n\
         case \"$3\" in\n\
         *'%{{=FILEDIGESTALGO}}'*) printf '8\\t{a}\\t/etc/appli-a.conf\\n8\\t{a}\\t/etc/appli-b.conf\\n8\\t{x}\\t/etc/yum.repos.d/livre.repo\\n' ;;\n\
         *'%{{=NAME}}'*) printf 'paquet-a\\t/etc/appli-a.conf\\npaquet-a\\t/etc/appli-b.conf\\npaquet-a\\t/etc/yum.repos.d/livre.repo\\n' ;;\n\
         *) echo 'error: incorrect format: array iterator used with different sized arrays' >&2; exit 1 ;;\n\
         esac\n",
        a = sha(b"origine\n"),
        x = sha(b"x\n")
    );
    let rpm = faux.racine().join("bin/rpm");
    ecrire(&rpm, script.as_bytes());
    fs::set_permissions(&rpm, fs::Permissions::from_mode(0o755)).unwrap();
    ecrire(&faux.s("/etc/appli-a.conf"), b"modifie\n");
    ecrire(&faux.s("/etc/appli-b.conf"), b"origine\n");
    // Livré, intact, sous un endroit suivi : ne part pas.
    ecrire(&faux.s("/etc/yum.repos.d/livre.repo"), b"x\n");

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert_eq!(etc(&m), ["/etc/appli-a.conf"]);
    assert_eq!(m.etc_non_suivis, 0);
}

#[test]
fn sans_base_de_paquets_seuls_les_endroits_suivis_partent_et_c_est_dit() {
    // Préparer
    let faux = Faux::nouveau();
    ecrire(&faux.s("/etc/appli-a.conf"), b"a\n");
    ecrire(&faux.s("/etc/sysctl.d/90-a.conf"), b"vm.swappiness=10\n");

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert_eq!(etc(&m), ["/etc/sysctl.d/90-a.conf"]);
    assert_eq!(m.etc_non_suivis, 1);
    assert!(
        m.signales
            .iter()
            .any(|s| s.quoi == "/etc" && s.raison == Raison::EtcSansBase)
    );
}

#[test]
fn un_fichier_illisible_sans_root_est_signale() {
    use std::os::unix::fs::PermissionsExt;
    // Préparer
    let faux = Faux::nouveau();
    faux.dpkg(&[("/etc/appli-a.conf", b"origine\n")], &[]);
    ecrire(&faux.s("/etc/appli-a.conf"), b"modifie\n");
    ecrire(&faux.s("/etc/sudoers.d/ana"), b"ana ALL=(ALL) ALL\n");
    for f in ["/etc/appli-a.conf", "/etc/sudoers.d/ana"] {
        fs::set_permissions(faux.s(f), fs::Permissions::from_mode(0o000)).unwrap();
    }
    if fs::read(faux.s("/etc/appli-a.conf")).is_ok() {
        // En root, tout se lit : rien à vérifier.
        return;
    }

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert!(etc(&m).is_empty());
    // Une seule ligne pour tous.
    let illisibles: Vec<&Raison> = m
        .signales
        .iter()
        .filter(|s| s.quoi == "/etc")
        .map(|s| &s.raison)
        .collect();
    assert_eq!(
        illisibles,
        [&Raison::IllisiblesSansRoot(vec![
            "/etc/appli-a.conf".into(),
            "/etc/sudoers.d/ana".into()
        ])]
    );
    let _langue = textes::pour_ce_test(Langue::Francais);
    assert!(
        snapshot::afficher(&m).contains(
            "/etc : 2 fichiers illisibles sous votre compte (droits de root), ne partent pas : \
             appli-a.conf, sudoers.d/ana"
        ),
        "{}",
        snapshot::afficher(&m)
    );
}

#[test]
fn une_regle_de_l_utilisateur_ajoute_un_endroit_de_etc_ou_en_retire_un() {
    // Préparer
    let faux = Faux::nouveau();
    faux.dpkg(&[("/etc/appli-a/a.conf", b"origine\n")], &[]);
    ecrire(&faux.s("/etc/appli-a/a.conf"), b"modifie\n");
    ecrire(&faux.s("/etc/appli-b/b.conf"), b"ajoute\n");
    ecrire(
        &faux
            .home()
            .join(".config/j-disk-doctor/sauvegarde/miennes.toml"),
        br#"
[[sauvegarde]]
id = "appli-b"
nom = "Appli B"
famille = "Outils"
chemins = ["/etc/appli-b"]
decision = "garder"
c_est_quoi = "x"

[[sauvegarde]]
id = "appli-a"
nom = "Appli A"
famille = "Outils"
chemins = ["/etc/appli-a"]
decision = "jamais"
c_est_quoi = "x"
"#,
    );

    // Agir
    let m = faux.inventaire();

    // Vérifier
    assert_eq!(etc(&m), ["/etc/appli-b/b.conf"]);
    assert_eq!(config(&m, "/etc/appli-b/b.conf").unwrap().regle, "appli-b");
}

#[test]
fn dans_l_archive_ils_vont_dans_configs_etc_et_reviendront_vers_etc() {
    // Préparer
    let faux = Faux::nouveau();
    faux.dpkg(&[("/etc/appli-a.conf", b"origine\n")], &[]);
    ecrire(&faux.s("/etc/appli-a.conf"), b"modifie\n");
    let (mut m, a_prendre) = faux.inventaire_et_contenu();
    let sortie = faux.racine().join("sortie");
    fs::create_dir(&sortie).unwrap();

    // Agir
    let ecrite = archive::ecrire(&mut m, &a_prendre, &faux.home(), &sortie, "snap", None).unwrap();

    // Vérifier
    let f = m
        .fichiers
        .iter()
        .find(|f| f.archive == "configs/etc/appli-a.conf")
        .unwrap();
    assert_eq!(f.vers.as_deref(), Some("/etc/appli-a.conf"));
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(
        fs::File::open(&ecrite.chemin).unwrap(),
    ));
    let mut trouve = false;
    for entree in tar.entries().unwrap() {
        let mut entree = entree.unwrap();
        if entree.path().unwrap() == Path::new("configs/etc/appli-a.conf") {
            let mut contenu = String::new();
            std::io::Read::read_to_string(&mut entree, &mut contenu).unwrap();
            assert_eq!(contenu, "modifie\n");
            trouve = true;
        }
    }
    assert!(trouve);
}

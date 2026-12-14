//! L'inventaire du snapshot (E8-3) : ce qui est seulement listé, pour être
//! réinstallé. Un faux système dans un dossier jetable (bases de paquets,
//! dépôts git, outils, faux moteur de conteneurs) ; rien du vrai système
//! n'est lu.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use j_disk_doctor::applis::Sources;
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::scan::exclusions::Exclusions;
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use j_disk_doctor::snapshot::{
    self, Contexte, Crate, DepotFlatpak, Extension, Gestionnaire, ImageDocker, Manifeste, Paquet,
    Raison,
};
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

/// Le faux système : `racine` (le `/`), `home/ana` dedans, `bin` pour
/// `PATH`. Le dossier jetable a un nom visible : le scan écarte les dossiers
/// cachés comme `/tmp/.tmpXXX`.
struct Faux {
    dossier: TempDir,
    /// Les points de montage annoncés (la table des montages du faux
    /// système).
    points_de_montage: HashSet<PathBuf>,
}

impl Faux {
    fn nouveau() -> Self {
        let faux = Faux {
            dossier: tempfile::Builder::new()
                .prefix("jdd-test")
                .tempdir()
                .unwrap(),
            points_de_montage: HashSet::new(),
        };
        fs::create_dir_all(faux.home()).unwrap();
        fs::create_dir_all(faux.racine().join("bin")).unwrap();
        // Le `PATH` des tests passe aussi par le vrai `/usr/bin` (pour git) :
        // de faux `crontab` et `dconf`, sans rien à dire, passent avant les
        // vrais, qui liraient les réglages de la machine.
        for programme in ["crontab", "dconf"] {
            executable(
                &faux.racine().join("bin").join(programme),
                "#!/bin/sh\nexit 1\n",
            );
        }
        faux
    }

    fn racine(&self) -> &Path {
        self.dossier.path()
    }

    fn home(&self) -> PathBuf {
        self.racine().join("home/ana")
    }

    fn env(&self) -> Environnement {
        Environnement::depuis(&self.home(), |_| None)
    }

    /// `PATH` : le `bin` du faux système, et celui du vrai pour `git` si
    /// `avec_git`.
    fn sources(&self, avec_git: bool) -> Sources {
        let mut path = self.racine().join("bin").into_os_string();
        if avec_git {
            path.push(":/usr/bin:/bin");
        }
        Sources {
            racine: self.racine().to_path_buf(),
            env: self.env(),
            path,
        }
    }

    /// L'inventaire, avec ou sans index, sans moteur de conteneurs.
    fn inventaire(&self, index: Option<&Index>) -> Manifeste {
        self.inventaire_avec(index, &Exclusions::default(), false)
    }

    fn inventaire_avec(
        &self,
        index: Option<&Index>,
        exclusions: &Exclusions,
        avec_moteur: bool,
    ) -> Manifeste {
        let sources = self.sources(true);
        let regles = Regles::integrees(&sources.env);
        let variable = |_: &str| None;
        let moteur = if avec_moteur {
            j_disk_doctor::docker::moteur(&self.racine().join("bin").into_os_string())
        } else {
            None
        };
        let contexte = Contexte {
            sources: &sources,
            regles: &regles,
            exclusions,
            points_de_montage: &self.points_de_montage,
            index: index.map(Ok),
            variable: &variable,
            moteur,
            maintenant: 1_800_000_000,
        };
        snapshot::inventorier(&contexte)
    }

    /// Scanne le dossier personnel et ouvre l'index (gardé dans le
    /// `TempDir` renvoyé).
    fn indexer(&self) -> (Index, TempDir) {
        let rapport = scanner(&self.home(), &Options::default(), &Progression::default()).unwrap();
        let donnees = TempDir::new().unwrap();
        let fichier = donnees.path().join("index.sqlite");
        let scan = Scan {
            rapports: std::slice::from_ref(&rapport),
            selection: None,
            duree: Duration::from_millis(1),
            privilegie: false,
            seuil_gros_fichier: SEUIL_GROS_FICHIER,
        };
        enregistrer(&fichier, &scan, None).unwrap();
        (Index::ouvrir(&fichier).unwrap(), donnees)
    }
}

/// `git` dans `dossier`, avec une identité de test.
fn git(dossier: &Path, arguments: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dossier)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

/// Un dépôt avec un commit.
fn depot(dossier: &Path) {
    fs::create_dir_all(dossier).unwrap();
    git(dossier, &["init", "-q"]);
    ecrire(&dossier.join("LISEZMOI"), "projet\n");
    git(dossier, &["add", "."]);
    git(dossier, &["commit", "-q", "-m", "début"]);
}

fn noms(manifeste: &Manifeste, gestionnaire: Gestionnaire) -> Vec<&str> {
    manifeste
        .paquets
        .iter()
        .filter(|p| p.gestionnaire == gestionnaire)
        .map(|p| p.nom.as_str())
        .collect()
}

fn signale(manifeste: &Manifeste, quoi: &str) -> Vec<Raison> {
    manifeste
        .signales
        .iter()
        .filter(|s| s.quoi == quoi)
        .map(|s| s.raison.clone())
        .collect()
}

// --- Système d'origine ---------------------------------------------------------

#[test]
fn le_systeme_d_origine_est_lu_dans_os_release() {
    let faux = Faux::nouveau();
    ecrire(
        &faux.racine().join("etc/os-release"),
        "ID=debian\nVERSION_ID=\"12\"\nPRETTY_NAME=\"Debian GNU/Linux 12\"\n",
    );
    ecrire(&faux.racine().join("etc/hostname"), "portable-a\n");

    let manifeste = faux.inventaire(None);

    assert_eq!(manifeste.systeme.id, "debian");
    assert_eq!(manifeste.systeme.version_id.as_deref(), Some("12"));
    assert_eq!(manifeste.systeme.architecture, std::env::consts::ARCH);
    assert_eq!(manifeste.machine, "portable-a");
    assert_eq!(manifeste.format, snapshot::FORMAT);
    assert_eq!(manifeste.cree, 1_800_000_000);
}

// --- Paquets -----------------------------------------------------------------------

#[test]
fn seuls_les_paquets_installes_a_la_main_sont_notes() {
    let faux = Faux::nouveau();
    let r = faux.racine();
    ecrire(
        &r.join("var/lib/dpkg/status"),
        "Package: gimp\nStatus: install ok installed\nVersion: 2.10\n\n\
         Package: libfoo\nStatus: install ok installed\nVersion: 1.0\n\n\
         Package: ancien\nStatus: deinstall ok config-files\nVersion: 0.1\n",
    );
    ecrire(
        &r.join("var/lib/apt/extended_states"),
        "Package: libfoo\nArchitecture: amd64\nAuto-Installed: 1\n",
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(noms(&manifeste, Gestionnaire::Apt), vec!["gimp"]);
}

#[test]
fn un_snap_classique_le_reste_et_les_snaps_de_base_ne_sont_pas_notes() {
    let faux = Faux::nouveau();
    let r = faux.racine();
    for (nom, meta) in [
        ("editeur-a", "name: editeur-a\nconfinement: classic\n"),
        ("lecteur-b", "name: lecteur-b\nconfinement: strict\n"),
        ("core22", "name: core22\ntype: base\n"),
    ] {
        ecrire(&r.join(format!("var/lib/snapd/snaps/{nom}_5.snap")), "x");
        ecrire(&r.join(format!("snap/{nom}/5/meta/snap.yaml")), meta);
        symlink("5", r.join(format!("snap/{nom}/current"))).unwrap();
    }

    let manifeste = faux.inventaire(None);

    let snaps: Vec<&Paquet> = manifeste
        .paquets
        .iter()
        .filter(|p| p.gestionnaire == Gestionnaire::Snap)
        .collect();
    assert_eq!(snaps.len(), 2, "{snaps:?}");
    assert!(snaps.iter().any(|p| p.nom == "editeur-a" && p.classique));
    assert!(snaps.iter().any(|p| p.nom == "lecteur-b" && !p.classique));
}

#[test]
fn les_flatpaks_viennent_avec_leurs_depots() {
    let faux = Faux::nouveau();
    let donnees = faux.env().donnees;
    fs::create_dir_all(donnees.join("flatpak/app/org.example.Appli")).unwrap();
    ecrire(
        &donnees.join("flatpak/repo/config"),
        "[core]\nrepo_version=1\n\n[remote \"flathub\"]\nurl=https://dl.flathub.org/repo/\n",
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(
        noms(&manifeste, Gestionnaire::Flatpak),
        vec!["org.example.Appli"]
    );
    assert_eq!(
        manifeste.depots_flatpak,
        vec![DepotFlatpak {
            nom: "flathub".into(),
            url: "https://dl.flathub.org/repo/".into(),
            systeme: false,
        }]
    );
}

/// Une base rpm et un faux `rpm` qui liste deux paquets.
fn base_rpm(faux: &Faux) {
    fs::create_dir_all(faux.racine().join("var/lib/rpm")).unwrap();
    executable(
        &faux.racine().join("bin/rpm"),
        "#!/bin/sh\nprintf 'outil-a\\t1.0-1\\t100\\nlib-b\\t2.0-1\\t50\\n'\n",
    );
}

#[test]
fn avec_dnf_seuls_les_paquets_rpm_demandes_sont_notes() {
    let faux = Faux::nouveau();
    base_rpm(&faux);
    // dnf répond seulement à `-C -q repoquery --userinstalled` (le cache,
    // jamais le réseau) ; tout autre appel échoue.
    executable(
        &faux.racine().join("bin/dnf"),
        "#!/bin/sh\n[ \"$1 $2 $3 $4\" = '-C -q repoquery --userinstalled' ] || exit 9\necho outil-a\n",
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(noms(&manifeste, Gestionnaire::Dnf), vec!["outil-a"]);
    assert!(signale(&manifeste, "dnf").is_empty());
}

#[test]
fn avec_zypper_les_dependances_notees_sont_ecartees() {
    let faux = Faux::nouveau();
    base_rpm(&faux);
    ecrire(
        &faux.racine().join("var/lib/zypp/AutoInstalled"),
        "# Liste des paquets installés comme dépendance\nlib-b\n",
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(noms(&manifeste, Gestionnaire::Zypper), vec!["outil-a"]);
}

#[test]
fn sans_dnf_ni_zypper_tous_les_paquets_rpm_sont_notes_et_c_est_signale() {
    let faux = Faux::nouveau();
    base_rpm(&faux);

    let manifeste = faux.inventaire(None);

    assert_eq!(
        noms(&manifeste, Gestionnaire::Rpm),
        vec!["lib-b", "outil-a"]
    );
    assert_eq!(
        signale(&manifeste, "rpm"),
        vec![Raison::PaquetsSansDistinction]
    );
}

#[test]
fn si_dnf_echoue_tous_les_paquets_rpm_sont_notes_et_c_est_signale() {
    let faux = Faux::nouveau();
    base_rpm(&faux);
    executable(&faux.racine().join("bin/dnf"), "#!/bin/sh\nexit 1\n");

    let manifeste = faux.inventaire(None);

    assert_eq!(
        noms(&manifeste, Gestionnaire::Dnf),
        vec!["lib-b", "outil-a"]
    );
    assert_eq!(
        signale(&manifeste, "dnf"),
        vec![Raison::PaquetsSansDistinction]
    );
}

#[test]
fn gentoo_seuls_les_paquets_du_world_sont_notes() {
    let faux = Faux::nouveau();
    let r = faux.racine();
    ecrire(&r.join("var/db/pkg/app-misc/jq-1.7.1-r2/SIZE"), "1024\n");
    ecrire(
        &r.join("var/db/pkg/dev-libs/oniguruma-6.9.9/SIZE"),
        "2048\n",
    );
    ecrire(
        &r.join("var/db/pkg/x11-misc/font-a-100dpi-1.0.4/SIZE"),
        "10\n",
    );
    ecrire(
        &r.join("var/lib/portage/world"),
        "app-misc/jq\nx11-misc/font-a-100dpi:0\n",
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(
        noms(&manifeste, Gestionnaire::Portage),
        vec!["app-misc/jq", "x11-misc/font-a-100dpi"]
    );
}

#[test]
fn void_les_paquets_installes_automatiquement_sont_ecartes() {
    let faux = Faux::nouveau();
    ecrire(
        &faux.racine().join("var/db/xbps/pkgdb-0.38.plist"),
        "<plist version=\"1.0\"><dict>\
         <key>jq</key><dict><key>pkgver</key><string>jq-1.7.1_1</string>\
         <key>state</key><string>installed</string></dict>\
         <key>oniguruma</key><dict><key>automatic-install</key><true/>\
         <key>pkgver</key><string>oniguruma-6.9.9_1</string>\
         <key>state</key><string>installed</string></dict>\
         </dict></plist>",
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(noms(&manifeste, Gestionnaire::Xbps), vec!["jq"]);
}

/// Un système atomique : la base rpm est celle de l'image, et `dnf`, s'il
/// est là, ne doit pas être consulté (il ne sait rien des paquets ajoutés).
fn systeme_atomique(faux: &Faux, statut: &str) {
    base_rpm(faux);
    ecrire(&faux.racine().join("run/ostree-booted"), "");
    executable(
        &faux.racine().join("bin/rpm-ostree"),
        &format!(
            "#!/bin/sh\n[ \"$1 $2\" = 'status --json' ] || exit 9\ncat <<'FIN'\n{statut}\nFIN\n"
        ),
    );
    executable(&faux.racine().join("bin/dnf"), "#!/bin/sh\necho lib-b\n");
}

#[test]
fn rpm_ostree_seuls_les_paquets_ajoutes_a_l_image_sont_notes() {
    let faux = Faux::nouveau();
    systeme_atomique(
        &faux,
        r#"{"deployments": [{"booted": true, "requested-packages": ["outil-a"]}]}"#,
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(noms(&manifeste, Gestionnaire::RpmOstree), vec!["outil-a"]);
    assert!(noms(&manifeste, Gestionnaire::Dnf).is_empty());
    assert!(noms(&manifeste, Gestionnaire::Rpm).is_empty());
}

#[test]
fn rpm_ostree_muet_ne_note_aucun_paquet_de_l_image_et_le_dit() {
    let faux = Faux::nouveau();
    systeme_atomique(&faux, "pas du json");

    let manifeste = faux.inventaire(None);

    assert!(manifeste.paquets.is_empty(), "{:?}", manifeste.paquets);
    assert!(
        manifeste
            .signales
            .iter()
            .any(|s| matches!(&s.raison, Raison::Illisible(t) if t.contains("rpm-ostree"))),
        "{:?}",
        manifeste.signales
    );
}

#[test]
fn gentoo_void_et_rpm_ostree_se_desinstallent_par_leur_gestionnaire() {
    use j_disk_doctor::applis::{self, Appli, Origine};
    let texte = |origine: Origine, id: &str| {
        applis::methode(
            &Appli::nouvelle(id, id, origine, String::new()),
            "".as_ref(),
        )
        .texte()
    };
    assert_eq!(
        texte(Origine::Portage, "app-misc/jq"),
        "sudo emerge --depclean app-misc/jq"
    );
    assert_eq!(texte(Origine::Xbps, "jq"), "sudo xbps-remove jq");
    assert_eq!(
        texte(Origine::RpmOstree, "jq"),
        "sudo rpm-ostree uninstall jq"
    );
}

// --- Dépôts git --------------------------------------------------------------------

#[test]
fn un_depot_pousse_est_note_avec_son_adresse_et_sa_branche() {
    let faux = Faux::nouveau();
    let distant = faux.racine().join("srv/projet-a.git");
    fs::create_dir_all(&distant).unwrap();
    git(&distant, &["init", "-q", "--bare"]);
    let projet = faux.home().join("projets/projet-a");
    depot(&projet);
    git(
        &projet,
        &["remote", "add", "origin", distant.to_str().unwrap()],
    );
    git(&projet, &["push", "-q", "-u", "origin", "main"]);

    let manifeste = faux.inventaire(None);

    assert_eq!(manifeste.depots_git.len(), 1, "{:?}", manifeste.depots_git);
    let d = &manifeste.depots_git[0];
    assert_eq!(d.chemin, "~/projets/projet-a");
    assert_eq!(d.distant, distant.to_str().unwrap());
    assert_eq!(d.branche.as_deref(), Some("main"));
    assert!(signale(&manifeste, "~/projets/projet-a").is_empty());
}

#[test]
fn un_jeton_dans_l_adresse_ne_part_pas_et_le_travail_non_pousse_est_signale() {
    let faux = Faux::nouveau();
    let projet = faux.home().join("projets/projet-b");
    depot(&projet);
    git(
        &projet,
        &[
            "remote",
            "add",
            "origin",
            "https://jeton-secret@example.invalid/ana/projet-b.git",
        ],
    );

    let manifeste = faux.inventaire(None);

    assert_eq!(
        manifeste.depots_git[0].distant,
        "https://example.invalid/ana/projet-b.git"
    );
    let toml = manifeste.en_toml().unwrap();
    assert!(!toml.contains("jeton-secret"), "{toml}");
    // `main` n'a jamais été poussée.
    let raisons = signale(&manifeste, "~/projets/projet-b");
    assert!(
        matches!(raisons.as_slice(), [Raison::TravailLocal(_)]),
        "{raisons:?}"
    );
}

#[test]
fn un_depot_sans_distant_est_signale_et_pas_note() {
    let faux = Faux::nouveau();
    depot(&faux.home().join("brouillon"));

    let manifeste = faux.inventaire(None);

    assert!(manifeste.depots_git.is_empty());
    // Une seule raison : « jamais poussée » serait redondant.
    assert_eq!(
        signale(&manifeste, "~/brouillon"),
        vec![Raison::SansDistant]
    );
}

#[test]
fn les_caches_les_exclusions_node_modules_et_les_liens_ne_sont_pas_parcourus() {
    let faux = Faux::nouveau();
    let h = faux.home();
    // Des clones qui ne sont pas à l'utilisateur, ou qu'il a exclus.
    depot(&h.join(".cache/outil/clone"));
    depot(&h.join("projets/appli/node_modules/module-a"));
    depot(&h.join("Archives/ancien"));
    // Un lien vers un dépôt : le dépôt est déjà trouvé par son vrai chemin.
    depot(&h.join("projets/vrai"));
    symlink(h.join("projets/vrai"), h.join("raccourci")).unwrap();
    // Un dépôt dans un dépôt : trouvé aussi. Un sous-module (`.git` est un
    // fichier) n'est pas un dépôt à part.
    depot(&h.join("projets/vrai/interne"));
    ecrire(
        &h.join("projets/vrai/module/.git"),
        "gitdir: ../.git/modules/module\n",
    );
    let exclusions = Exclusions::depuis(&["~/Archives".to_string()], &faux.env());

    let manifeste = faux.inventaire_avec(None, &exclusions, false);

    let mut trouves: Vec<&str> = manifeste
        .signales
        .iter()
        .filter(|s| s.raison == Raison::SansDistant)
        .map(|s| s.quoi.as_str())
        .collect();
    trouves.sort();
    assert_eq!(trouves, vec!["~/projets/vrai", "~/projets/vrai/interne"]);
}

#[test]
fn un_point_de_montage_n_est_pas_franchi_mais_signale() {
    let mut faux = Faux::nouveau();
    let h = faux.home();
    depot(&h.join("Donnees/projet-c"));
    faux.points_de_montage.insert(h.join("Donnees"));

    let manifeste = faux.inventaire(None);

    assert_eq!(
        signale(&manifeste, "~/Donnees"),
        vec![Raison::AutrePartition]
    );
    assert!(signale(&manifeste, "~/Donnees/projet-c").is_empty());
}

/// Sur btrfs, un sous-volume a son propre numéro de périphérique sans être
/// un point de montage : seul ce que dit la table des montages compte. Ici,
/// aucun point de montage annoncé : tout le dossier personnel est parcouru,
/// quel que soit le système de fichiers sous le dossier jetable.
#[test]
fn sans_point_de_montage_annonce_tout_est_parcouru() {
    let faux = Faux::nouveau();
    depot(&faux.home().join("Donnees/projet-c"));

    let manifeste = faux.inventaire(None);

    assert!(signale(&manifeste, "~/Donnees").is_empty());
    assert_eq!(
        signale(&manifeste, "~/Donnees/projet-c"),
        vec![Raison::SansDistant]
    );
}

#[test]
fn les_zones_tenues_par_un_logiciel_ne_sont_pas_parcourues() {
    let faux = Faux::nouveau();
    let h = faux.home();
    // Une image de conteneur sans root, des greffons d'éditeur, une zone
    // flatpak (règle « désinstaller »), un jeu Steam.
    depot(&h.join(".local/share/containers/storage/overlay/abc/diff/srv/appli"));
    depot(&h.join(".local/share/nvim/lazy/greffon-a"));
    depot(&h.join(".local/share/flatpak/repo/x"));
    depot(&h.join(".local/share/Steam/steamapps/common/jeu-a"));
    depot(&h.join("projets/vrai"));

    let manifeste = faux.inventaire(None);

    let trouves: Vec<&str> = manifeste
        .signales
        .iter()
        .filter(|s| s.raison == Raison::SansDistant)
        .map(|s| s.quoi.as_str())
        .collect();
    assert_eq!(trouves, vec!["~/projets/vrai"]);
}

// --- Outils ------------------------------------------------------------------------

#[test]
fn les_versions_d_outils_viennent_de_l_index_avec_les_paquets_npm_globaux() {
    let faux = Faux::nouveau();
    let h = faux.home();
    ecrire(
        &h.join(".nvm/versions/node/v20.11.0/lib/node_modules/typescript/package.json"),
        "{}",
    );
    ecrire(
        &h.join(".nvm/versions/node/v20.11.0/lib/node_modules/npm/package.json"),
        "{}",
    );
    ecrire(&h.join(".nvm/alias/default"), "20\n");
    let (index, _donnees) = faux.indexer();

    let manifeste = faux.inventaire(Some(&index));

    let node: Vec<_> = manifeste
        .outils
        .iter()
        .filter(|o| o.outil == "Node")
        .collect();
    assert_eq!(node.len(), 1, "{:?}", manifeste.outils);
    assert_eq!(node[0].gestionnaire, "nvm");
    assert_eq!(node[0].version, "v20.11.0");
    assert!(node[0].defaut);
    assert_eq!(node[0].reinstaller, vec!["nvm", "install", "v20.11.0"]);
    assert_eq!(node[0].globaux, vec!["typescript"]);
}

#[test]
fn sans_index_les_versions_d_outils_sont_signalees_et_le_reste_est_lu() {
    let faux = Faux::nouveau();
    ecrire(
        &faux.home().join(".cargo/.crates2.json"),
        r#"{"installs": {"outil-a 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)": {}}}"#,
    );

    let manifeste = faux.inventaire(None);

    assert!(manifeste.outils.is_empty());
    assert!(
        manifeste
            .signales
            .iter()
            .any(|s| s.raison == Raison::SansIndex)
    );
    assert_eq!(
        manifeste.crates,
        vec![Crate {
            nom: "outil-a".into(),
            git: None
        }]
    );
}

#[test]
fn les_extensions_des_editeurs_sont_notees_par_editeur() {
    let faux = Faux::nouveau();
    let h = faux.home();
    ecrire(
        &h.join(".vscode/extensions/extensions.json"),
        r#"[{"identifier": {"id": "editeur-a.un"}}, {"identifier": {"id": "editeur-b.deux"}}]"#,
    );
    fs::create_dir_all(h.join(".vscode-oss/extensions/editeur-c.trois-1.0.0")).unwrap();
    fs::create_dir_all(
        h.join(".var/app/com.visualstudio.code/data/vscode/extensions/editeur-d.quatre-2.0.0"),
    )
    .unwrap();

    let manifeste = faux.inventaire(None);

    let extension = |editeur: &str, id: &str| Extension {
        editeur: editeur.into(),
        id: id.into(),
    };
    assert_eq!(
        manifeste.extensions,
        vec![
            extension("code", "editeur-a.un"),
            extension("code", "editeur-b.deux"),
            extension("codium", "editeur-c.trois"),
            extension("flatpak:com.visualstudio.code", "editeur-d.quatre"),
        ]
    );
}

// --- Images de conteneurs ----------------------------------------------------------

#[test]
fn les_images_d_un_registre_sont_notees_celles_construites_ici_signalees() {
    let faux = Faux::nouveau();
    executable(
        &faux.racine().join("bin/docker"),
        "#!/bin/sh\n[ \"$1 $2 $3\" = 'image ls --digests' ] || exit 9\n\
         echo '{\"Repository\":\"postgres\",\"Tag\":\"16\",\"Digest\":\"sha256:aa\"}'\n\
         echo '{\"Repository\":\"ana/appli-web\",\"Tag\":\"dev\",\"Digest\":\"<none>\"}'\n",
    );

    let manifeste = faux.inventaire_avec(None, &Exclusions::default(), true);

    assert_eq!(
        manifeste.images,
        vec![ImageDocker {
            moteur: "docker".into(),
            nom: "postgres:16".into()
        }]
    );
    assert_eq!(
        signale(&manifeste, "ana/appli-web:dev"),
        vec![Raison::ImageLocale]
    );
}

#[test]
fn un_moteur_arrete_est_signale_et_l_inventaire_continue() {
    let faux = Faux::nouveau();
    executable(
        &faux.racine().join("bin/docker"),
        "#!/bin/sh\necho 'Cannot connect to the Docker daemon at unix:///var/run/docker.sock' >&2\nexit 1\n",
    );
    depot(&faux.home().join("brouillon"));

    let manifeste = faux.inventaire_avec(None, &Exclusions::default(), true);

    assert!(manifeste.images.is_empty());
    assert!(matches!(
        signale(&manifeste, "docker").as_slice(),
        [Raison::MoteurMuet(_)]
    ));
    assert!(!signale(&manifeste, "~/brouillon").is_empty());
}

// --- Affichage et manifeste ----------------------------------------------------------

/// Un inventaire complet du faux système, écrit puis relu.
#[test]
fn le_manifeste_d_un_vrai_inventaire_se_relit_a_l_identique() {
    let faux = Faux::nouveau();
    base_rpm(&faux);
    depot(&faux.home().join("brouillon"));
    ecrire(
        &faux.home().join(".vscode/extensions/extensions.json"),
        r#"[{"identifier": {"id": "editeur-a.un"}}]"#,
    );

    let manifeste = faux.inventaire(None);
    let texte = manifeste.en_toml().unwrap();

    assert_eq!(Manifeste::depuis_toml(&texte).unwrap(), manifeste);
}

#[test]
fn la_liste_affichee_regroupe_par_partie_dans_la_langue_choisie() {
    let faux = Faux::nouveau();
    ecrire(
        &faux.racine().join("etc/os-release"),
        "ID=debian\nPRETTY_NAME=\"Debian GNU/Linux 12\"\n",
    );
    base_rpm(&faux);
    depot(&faux.home().join("brouillon"));
    let manifeste = faux.inventaire(None);

    let _fr = textes::pour_ce_test(Langue::Francais);
    let texte = snapshot::afficher(&manifeste);
    assert!(
        texte.contains("Système d'origine : Debian GNU/Linux 12 (debian,"),
        "{texte}"
    );
    assert!(texte.contains("Paquets installés à la main (2)"), "{texte}");
    assert!(texte.contains("  rpm (2) : lib-b, outil-a"), "{texte}");
    assert!(texte.contains("À signaler ("), "{texte}");
    assert!(
        texte.contains("~/brouillon : aucun dépôt distant : un git clone ne le rendrait pas"),
        "{texte}"
    );
    drop(_fr);

    let _en = textes::pour_ce_test(Langue::Anglais);
    let texte = snapshot::afficher(&manifeste);
    assert!(texte.contains("Packages installed by hand (2)"), "{texte}");
    assert!(texte.contains("  rpm (2): lib-b, outil-a"), "{texte}");
    assert!(
        texte.contains("~/brouillon: no remote: a git clone would not bring it back"),
        "{texte}"
    );
}

#[test]
fn un_systeme_vide_n_a_rien_a_noter() {
    let faux = Faux::nouveau();
    let sources = faux.sources(false);
    let regles = Regles::integrees(&sources.env);
    let variable = |_: &str| None;
    let contexte = Contexte {
        sources: &sources,
        regles: &regles,
        exclusions: &Exclusions::default(),
        points_de_montage: &HashSet::new(),
        index: Some(Err("index abîmé".into())),
        variable: &variable,
        moteur: None,
        maintenant: 0,
    };
    let manifeste = snapshot::inventorier(&contexte);

    let _fr = textes::pour_ce_test(Langue::Francais);
    let texte = snapshot::afficher(&manifeste);
    assert!(texte.contains("Rien à noter."), "{texte}");
    assert!(
        texte.contains("versions d'outils : index illisible : index abîmé"),
        "{texte}"
    );
}

// --- Ligne de commande -----------------------------------------------------------------

#[test]
fn sans_list_la_commande_dit_que_l_archive_n_est_pas_prete() {
    let sortie = Command::new(env!("CARGO_BIN_EXE_jdd"))
        .arg("snapshot")
        .env("LC_MESSAGES", "fr_FR.UTF-8")
        .output()
        .unwrap();
    assert_eq!(sortie.status.code(), Some(1));
    let erreurs = String::from_utf8_lossy(&sortie.stderr);
    assert!(erreurs.contains("jdd snapshot --list"), "{erreurs}");
}

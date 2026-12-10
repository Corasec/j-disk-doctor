//! Table des montages : quelles partitions scanner (décision D-20).
//!
//! Le noyau Linux décrit chaque montage dans `/proc/self/mountinfo`, une ligne
//! par montage. Exemple :
//!
//! ```text
//! 36 35 98:0 /mnt1 /mnt/parent rw,noatime master:1 - ext3 /dev/root rw
//! │  │  │    │     │           │          │        │ │    │
//! │  │  │    │     │           │          │        │ │    └ source (périphérique…)
//! │  │  │    │     │           │          │        │ └ type de système de fichiers
//! │  │  │    │     │           │          │        └ séparateur
//! │  │  │    │     │           │          └ champs optionnels (0 ou plus)
//! │  │  │    │     │           └ options de montage
//! │  │  │    │     └ point de montage
//! │  │  │    └ racine : partie du système de fichiers montée ici
//! │  │  └ numéro du périphérique (majeur:mineur)
//! └──┴ identifiants du montage et de son parent
//! ```

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// Un montage lu dans la table du noyau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Montage {
    /// Numéro du périphérique, sous la forme « majeur:mineur ».
    pub peripherique: String,
    /// Partie du système de fichiers montée à cet endroit (« / » = tout).
    pub racine: PathBuf,
    /// Où le montage apparaît dans l'arborescence.
    pub point: PathBuf,
    /// Type de système de fichiers (ext4, btrfs, tmpfs…).
    pub type_fs: String,
    /// Source : périphérique (`/dev/…`), serveur réseau, nom de pool ZFS…
    pub source: String,
    /// Options de ce montage (`rw,relatime,…`) : par exemple la tenue de
    /// la date d'ouverture des fichiers (E1-10).
    pub options: String,
}

/// La nature d'un montage, qui décide s'il est scanné.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Categorie {
    /// Partition locale d'un vrai disque : scannée.
    DisqueLocal,
    /// Système virtuel en mémoire ou du noyau (proc, sysfs, tmpfs…).
    Virtuel,
    /// Image en lecture seule (snaps, ISO…).
    Image,
    /// Couche de conteneur (overlay de Docker, Podman…).
    Conteneur,
    /// Montage réseau (NFS, Samba, SSHFS…).
    Reseau,
    /// Support amovible probable (clé USB, disque externe).
    Amovible,
    /// Instantanés (snapper, timeshift) : les scanner gonflerait les totaux.
    Instantane,
    /// Type inconnu : ignoré par prudence.
    Inconnu,
    /// Un fichier monté seul, et non un dossier (`/etc/hostname` dans les
    /// conteneurs Docker et Podman, toolbox, distrobox) : rien à parcourir.
    FichierMonte,
}

impl Categorie {
    /// Description courte pour le résumé du scan.
    pub fn description(self) -> &'static str {
        match self {
            Categorie::DisqueLocal => "partition locale",
            Categorie::Virtuel => "système virtuel",
            Categorie::Image => "image en lecture seule",
            Categorie::Conteneur => "couche de conteneur",
            Categorie::Reseau => "montage réseau",
            Categorie::Amovible => "support amovible",
            Categorie::Instantane => "instantanés",
            Categorie::Inconnu => "type inconnu",
            Categorie::FichierMonte => "fichier monté seul",
        }
    }
}

/// Systèmes de fichiers de vrais disques. Liste large, pour couvrir toutes
/// les distributions (D-23).
const FS_DISQUE: &[&str] = &[
    "ext2", "ext3", "ext4", "btrfs", "xfs", "zfs", "f2fs", "bcachefs", "jfs", "reiserfs", "nilfs2",
    "vfat", "msdos", "exfat", "ntfs", "ntfs3", "fuseblk", "hfs", "hfsplus", "ufs", "minix",
];

const FS_VIRTUEL: &[&str] = &[
    "proc",
    "sysfs",
    "tmpfs",
    "devtmpfs",
    "devpts",
    "ramfs",
    "cgroup",
    "cgroup2",
    "mqueue",
    "debugfs",
    "tracefs",
    "securityfs",
    "pstore",
    "bpf",
    "configfs",
    "fusectl",
    "hugetlbfs",
    "autofs",
    "binfmt_misc",
    "efivarfs",
    "nsfs",
    "rpc_pipefs",
    "selinuxfs",
    "nfsd",
    "fuse.gvfsd-fuse",
    "fuse.portal",
    "fuse.xdg-document-portal",
];

const FS_IMAGE: &[&str] = &[
    "squashfs",
    "iso9660",
    "udf",
    "erofs",
    "cramfs",
    "fuse.squashfuse",
    "fuse.appimage",
];

const FS_CONTENEUR: &[&str] = &["overlay", "aufs", "fuse-overlayfs", "fuse.fuse-overlayfs"];

const FS_RESEAU: &[&str] = &[
    "nfs",
    "nfs4",
    "cifs",
    "smb3",
    "smbfs",
    "sshfs",
    "fuse.sshfs",
    "9p",
    "ceph",
    "glusterfs",
    "fuse.glusterfs",
    "davfs",
    "fuse.davfs2",
    "fuse.rclone",
    "afs",
    "lustre",
];

/// Lit la table des montages du processus courant.
pub fn lire() -> std::io::Result<Vec<Montage>> {
    let texte = std::fs::read_to_string("/proc/self/mountinfo")?;
    Ok(analyser(&texte))
}

/// Analyse le texte de `/proc/self/mountinfo`. Les lignes mal formées sont ignorées.
pub fn analyser(texte: &str) -> Vec<Montage> {
    texte.lines().filter_map(analyser_ligne).collect()
}

fn analyser_ligne(ligne: &str) -> Option<Montage> {
    // Avant « - » : champs fixes puis optionnels ; après : type, source, options.
    let (avant, apres) = ligne.split_once(" - ")?;
    let champs: Vec<&str> = avant.split(' ').collect();
    let suite: Vec<&str> = apres.split(' ').collect();

    // `?` sur un `Option` : si `get` renvoie `None`, la fonction renvoie `None`.
    Some(Montage {
        peripherique: champs.get(2)?.to_string(),
        racine: dechiffrer(champs.get(3)?),
        point: dechiffrer(champs.get(4)?),
        type_fs: suite.first()?.to_string(),
        source: suite.get(1).unwrap_or(&"").to_string(),
        options: champs.get(5).unwrap_or(&"").to_string(),
    })
}

/// Le noyau remplace certains caractères des chemins par leur code octal :
/// espace → `\040`, tabulation → `\011`, saut de ligne → `\012`, `\` → `\134`.
/// On travaille en octets : un nom de fichier Linux n'est pas forcément de l'UTF-8.
fn dechiffrer(champ: &str) -> PathBuf {
    let octets = champ.as_bytes();
    let mut resultat = Vec::with_capacity(octets.len());
    let mut i = 0;
    while i < octets.len() {
        // Une séquence complète fait 4 octets : `\` suivi de 3 chiffres octaux.
        if octets[i] == b'\\' && i + 4 <= octets.len() {
            // On décode sur les octets (et non sur le texte) pour ne jamais
            // couper un caractère accentué en deux.
            let valeur = std::str::from_utf8(&octets[i + 1..i + 4])
                .ok()
                .and_then(|code| u8::from_str_radix(code, 8).ok());
            if let Some(valeur) = valeur {
                resultat.push(valeur);
                i += 4;
                continue;
            }
        }
        resultat.push(octets[i]);
        i += 1;
    }
    PathBuf::from(OsString::from_vec(resultat))
}

/// Classe un montage.
pub fn categorie(montage: &Montage) -> Categorie {
    let t = montage.type_fs.as_str();
    let point = &montage.point;

    if FS_DISQUE.contains(&t) {
        if est_instantane(point) {
            Categorie::Instantane
        } else if point.starts_with("/media") || point.starts_with("/run/media") {
            Categorie::Amovible
        } else {
            Categorie::DisqueLocal
        }
    } else if FS_VIRTUEL.contains(&t) {
        Categorie::Virtuel
    } else if FS_IMAGE.contains(&t) {
        Categorie::Image
    } else if FS_CONTENEUR.contains(&t) {
        Categorie::Conteneur
    } else if FS_RESEAU.contains(&t) {
        Categorie::Reseau
    } else {
        Categorie::Inconnu
    }
}

/// Instantanés connus : snapper (`…/.snapshots`) et timeshift.
fn est_instantane(point: &Path) -> bool {
    point.file_name().is_some_and(|nom| nom == ".snapshots")
        || point.starts_with("/run/timeshift")
        || point.starts_with("/timeshift")
}

/// Le choix des montages : ceux à scanner et ceux ignorés (avec la raison).
#[derive(Debug, Default)]
pub struct Selection {
    pub a_scanner: Vec<Montage>,
    pub ignores: Vec<(Montage, Categorie)>,
    /// Montages « bind » d'une partie d'un système déjà scanné.
    pub doublons: Vec<Montage>,
}

/// Choisit les montages à scanner, sans double comptage.
pub fn selectionner(montages: &[Montage]) -> Selection {
    let mut selection = Selection::default();

    let mut disques: Vec<&Montage> = Vec::new();
    for m in montages {
        match categorie(m) {
            Categorie::DisqueLocal => disques.push(m),
            autre => selection.ignores.push((m.clone(), autre)),
        }
    }

    // On examine d'abord les montages qui couvrent le plus (racine la plus courte).
    disques.sort_by_key(|m| m.racine.components().count());
    for m in disques {
        // Un montage est un doublon si un montage déjà retenu du même
        // système de fichiers couvre déjà sa racine (montage « bind »).
        let couvert = selection
            .a_scanner
            .iter()
            .any(|k| k.peripherique == m.peripherique && m.racine.starts_with(&k.racine));
        if couvert {
            selection.doublons.push(m.clone());
        } else {
            selection.a_scanner.push(m.clone());
        }
    }

    // Ordre d'affichage stable : par point de montage.
    selection.a_scanner.sort_by(|a, b| a.point.cmp(&b.point));
    selection
}

/// Écarte des montages à scanner ceux qui ne sont pas des dossiers
/// (fichier monté seul, AUDIT L4-1). `est_dossier` dit ce qu'il en est sur
/// le disque ; il est passé en paramètre pour que les tests n'aient pas
/// besoin de vrais montages.
pub fn ecarter_fichiers(selection: &mut Selection, est_dossier: impl Fn(&Path) -> bool) {
    // `std::mem::take` vide le vecteur et nous le rend : on peut alors le
    // répartir sans copier les montages.
    let montages = std::mem::take(&mut selection.a_scanner);
    for m in montages {
        if est_dossier(&m.point) {
            selection.a_scanner.push(m);
        } else {
            selection.ignores.push((m, Categorie::FichierMonte));
        }
    }
}

/// Le point de montage est-il un dossier ? Dans le doute (illisible), oui :
/// le scan le comptera alors comme une zone illisible, sans s'arrêter.
pub fn est_un_dossier(point: &Path) -> bool {
    std::fs::symlink_metadata(point).map_or(true, |m| m.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    /// Fabrique une ligne de mountinfo minimale.
    fn ligne(periph: &str, racine: &str, point: &str, type_fs: &str, source: &str) -> String {
        format!("1 0 {periph} {racine} {point} rw,relatime shared:1 - {type_fs} {source} rw")
    }

    fn points(montages: &[Montage]) -> Vec<&str> {
        montages.iter().map(|m| m.point.to_str().unwrap()).collect()
    }

    #[test]
    fn une_ligne_complete_est_analysee() {
        let texte =
            "36 35 98:0 /mnt1 /mnt/parent rw,noatime master:1 - ext3 /dev/root rw,errors=continue";

        let montages = analyser(texte);

        assert_eq!(
            montages,
            vec![Montage {
                peripherique: "98:0".into(),
                racine: "/mnt1".into(),
                point: "/mnt/parent".into(),
                type_fs: "ext3".into(),
                source: "/dev/root".into(),
                options: "rw,noatime".into(),
            }]
        );
    }

    #[test]
    fn une_ligne_sans_champ_optionnel_est_analysee() {
        let texte = "22 1 0:21 / /proc rw,nosuid - proc proc rw";

        let montages = analyser(texte);

        assert_eq!(montages[0].point, PathBuf::from("/proc"));
        assert_eq!(montages[0].type_fs, "proc");
    }

    #[test]
    fn les_lignes_mal_formees_sont_ignorees() {
        let texte = "n'importe quoi\n\n22 1 0:21 / /proc rw - proc proc rw\n1 2 3";

        assert_eq!(analyser(texte).len(), 1);
    }

    #[test]
    fn les_espaces_codes_en_octal_sont_dechiffres() {
        let texte = ligne("8:17", "/", "/mnt/Mes\\040Documents", "ext4", "/dev/sdb1");

        let montages = analyser(&texte);

        assert_eq!(montages[0].point, PathBuf::from("/mnt/Mes Documents"));
    }

    #[test]
    fn un_antislash_suivi_d_un_accent_ne_fait_pas_planter() {
        let texte = ligne("8:17", "/", "/mnt/a\\é", "ext4", "/dev/sdb1");

        let montages = analyser(&texte);

        assert_eq!(montages[0].point, PathBuf::from("/mnt/a\\é"));
    }

    #[test]
    fn un_chemin_non_utf8_est_conserve_en_octets() {
        // \377 = octet 0xFF, invalide en UTF-8.
        let texte = ligne("8:17", "/", "/mnt/\\377disque", "ext4", "/dev/sdb1");

        let montages = analyser(&texte);

        assert_eq!(montages[0].point.as_os_str().as_bytes(), b"/mnt/\xFFdisque");
    }

    #[test]
    fn les_systemes_de_fichiers_de_disque_sont_scannes() {
        for type_fs in [
            "ext4", "btrfs", "xfs", "zfs", "f2fs", "vfat", "exfat", "ntfs3", "fuseblk",
        ] {
            let m = &analyser(&ligne("8:1", "/", "/data", type_fs, "/dev/sda1"))[0];

            assert_eq!(categorie(m), Categorie::DisqueLocal, "type {type_fs}");
        }
    }

    #[test]
    fn les_montages_non_disque_sont_classes_et_ignores() {
        let cas = [
            ("proc", "/proc", Categorie::Virtuel),
            ("tmpfs", "/run", Categorie::Virtuel),
            ("squashfs", "/snap/core/1", Categorie::Image),
            (
                "overlay",
                "/var/lib/docker/overlay2/x/merged",
                Categorie::Conteneur,
            ),
            ("nfs4", "/mnt/nas", Categorie::Reseau),
            ("fuse.sshfs", "/mnt/serveur", Categorie::Reseau),
            ("truc-inconnu", "/mnt/x", Categorie::Inconnu),
        ];
        for (type_fs, point, attendu) in cas {
            let m = &analyser(&ligne("0:1", "/", point, type_fs, "none"))[0];

            assert_eq!(categorie(m), attendu, "{type_fs} sur {point}");
        }
    }

    #[test]
    fn un_disque_sous_media_est_considere_comme_amovible() {
        let m = &analyser(&ligne("8:33", "/", "/media/anna/CLE", "vfat", "/dev/sdc1"))[0];
        let n = &analyser(&ligne(
            "8:33",
            "/",
            "/run/media/ana/USB",
            "exfat",
            "/dev/sdc1",
        ))[0];

        assert_eq!(categorie(m), Categorie::Amovible);
        assert_eq!(categorie(n), Categorie::Amovible);
    }

    #[test]
    fn les_instantanes_snapper_et_timeshift_sont_ignores() {
        let snapper = &analyser(&ligne(
            "0:34",
            "/@/.snapshots",
            "/.snapshots",
            "btrfs",
            "/dev/nvme0n1p2",
        ))[0];
        let timeshift = &analyser(&ligne(
            "8:2",
            "/",
            "/run/timeshift/backup",
            "ext4",
            "/dev/sda2",
        ))[0];

        assert_eq!(categorie(snapper), Categorie::Instantane);
        assert_eq!(categorie(timeshift), Categorie::Instantane);
    }

    #[test]
    fn ubuntu_classique_racine_et_efi_sont_scannees() {
        let texte = [
            ligne("259:5", "/", "/", "ext4", "/dev/nvme0n1p5"),
            ligne("259:1", "/", "/boot/efi", "vfat", "/dev/nvme0n1p1"),
            ligne("7:3", "/", "/snap/firefox/123", "squashfs", "/dev/loop3"),
            ligne("0:25", "/", "/run", "tmpfs", "tmpfs"),
        ]
        .join("\n");

        let selection = selectionner(&analyser(&texte));

        assert_eq!(points(&selection.a_scanner), vec!["/", "/boot/efi"]);
        assert_eq!(selection.ignores.len(), 2);
    }

    #[test]
    fn home_sur_une_partition_separee_est_scanne_aussi() {
        let texte = [
            ligne("8:2", "/", "/", "ext4", "/dev/sda2"),
            ligne("8:3", "/", "/home", "xfs", "/dev/sda3"),
        ]
        .join("\n");

        let selection = selectionner(&analyser(&texte));

        assert_eq!(points(&selection.a_scanner), vec!["/", "/home"]);
    }

    #[test]
    fn fedora_btrfs_les_sous_volumes_root_et_home_sont_scannes_chacun_une_fois() {
        // Sur btrfs, les deux sous-volumes ont le même numéro de périphérique
        // dans mountinfo, mais des racines différentes : ce ne sont pas des doublons.
        let texte = [
            ligne("0:35", "/root", "/", "btrfs", "/dev/nvme0n1p3"),
            ligne("0:35", "/home", "/home", "btrfs", "/dev/nvme0n1p3"),
        ]
        .join("\n");

        let selection = selectionner(&analyser(&texte));

        assert_eq!(points(&selection.a_scanner), vec!["/", "/home"]);
        assert!(selection.doublons.is_empty());
    }

    #[test]
    fn un_montage_bind_d_un_dossier_deja_scanne_n_est_pas_compte_deux_fois() {
        let texte = [
            ligne("8:2", "/", "/", "ext4", "/dev/sda2"),
            // /srv/donnees est un « bind » de /var/donnees, sur la même partition
            ligne("8:2", "/var/donnees", "/srv/donnees", "ext4", "/dev/sda2"),
        ]
        .join("\n");

        let selection = selectionner(&analyser(&texte));

        assert_eq!(points(&selection.a_scanner), vec!["/"]);
        assert_eq!(points(&selection.doublons), vec!["/srv/donnees"]);
    }

    #[test]
    fn zfs_chaque_jeu_de_donnees_est_scanne() {
        let texte = [
            ligne("0:26", "/", "/", "zfs", "rpool/ROOT/ubuntu"),
            ligne("0:27", "/", "/home", "zfs", "rpool/USERDATA/home"),
        ]
        .join("\n");

        let selection = selectionner(&analyser(&texte));

        assert_eq!(points(&selection.a_scanner), vec!["/", "/home"]);
    }

    #[test]
    fn une_table_vide_ne_selectionne_rien() {
        let selection = selectionner(&[]);

        assert!(selection.a_scanner.is_empty());
    }

    #[test]
    fn un_fichier_monte_seul_est_ecarte_avec_sa_raison() {
        // Dans un conteneur : `/` est une couche overlay, les fichiers montés
        // seuls viennent du disque de l'hôte, et un vrai disque est monté.
        let texte = [
            ligne("0:52", "/", "/", "overlay", "overlay"),
            ligne(
                "8:1",
                "/var/lib/docker/conteneur/hostname",
                "/etc/hostname",
                "ext4",
                "/dev/sda1",
            ),
            ligne("8:2", "/", "/home", "ext4", "/dev/sda2"),
        ]
        .join("\n");
        let mut selection = selectionner(&analyser(&texte));

        ecarter_fichiers(&mut selection, |p| p != Path::new("/etc/hostname"));

        assert_eq!(points(&selection.a_scanner), vec!["/home"]);
        let ecartes: Vec<_> = selection
            .ignores
            .iter()
            .filter(|(_, c)| *c == Categorie::FichierMonte)
            .map(|(m, c)| (m.point.to_str().unwrap(), *c))
            .collect();
        assert_eq!(ecartes, vec![("/etc/hostname", Categorie::FichierMonte)]);
        assert_eq!(Categorie::FichierMonte.description(), "fichier monté seul");
    }

    #[test]
    fn un_point_de_montage_illisible_ou_disparu_reste_a_scanner() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join("hostname");
        std::fs::write(&fichier, "ana-pc").unwrap();

        assert!(est_un_dossier(dossier.path()));
        assert!(!est_un_dossier(&fichier));
        // Disparu : le scan le dira lui-même, sans s'arrêter.
        assert!(est_un_dossier(&dossier.path().join("absent")));
    }
}

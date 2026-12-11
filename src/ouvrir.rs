//! Ouvrir un fichier avec l'application par défaut, ou montrer où il est
//! dans le gestionnaire de fichiers (E7-8, E2-6) : pour vérifier une copie
//! avant de la supprimer.
//!
//! Comme pour les commandes (S-10), rien ne passe par un shell : un programme
//! (chemin absolu trouvé dans le `PATH`) et une liste d'arguments. Les
//! programmes utilisés existent sur toutes les distributions de bureau :
//! `xdg-open` (xdg-utils), sinon `gio open` (GLib), sinon `kde-open`.
//!
//! **Ouvrir n'exécute jamais rien (S-16)** : un fichier exécutable, un script
//! ou un lanceur (`.desktop`, `.exe` via Wine…) n'est pas ouvert, seulement
//! montré dans son dossier.
//!
//! **Seule exception (D-35)** : [`desinstaller_steam`] ouvre le lien
//! `steam://uninstall/<numéro>`. Steam s'ouvre et **demande lui-même**
//! confirmation avant de désinstaller le jeu : rien n'est fait sans que
//! l'utilisateur le valide dans Steam.

use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::commande::trouver;

/// Ce que l'on veut voir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Le fichier lui-même, avec l'application par défaut (un dossier
    /// s'ouvre dans le gestionnaire de fichiers).
    Ouvrir,
    /// Le dossier qui le contient, l'élément sélectionné si possible.
    MontrerDansLeDossier,
}

/// Un programme à lancer, prêt. `secours` : à lancer si le premier échoue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ouverture {
    pub programme: PathBuf,
    pub arguments: Vec<OsString>,
    pub secours: Option<Box<Ouverture>>,
}

/// Extensions de fichiers qu'une application par défaut pourrait exécuter.
const LANCABLES: [&str; 22] = [
    "desktop",
    "sh",
    "bash",
    "zsh",
    "fish",
    "csh",
    "run",
    "bin",
    "appimage",
    "exe",
    "msi",
    "bat",
    "cmd",
    "com",
    "jar",
    "py",
    "pl",
    "rb",
    "lua",
    "php",
    "js",
    "flatpakref",
];

/// Prépare l'ouverture de `chemin`. `path` : où chercher les programmes ;
/// `graphique` : une session graphique est-elle là (sans elle, rien ne peut
/// s'afficher) ?
pub fn preparer(
    chemin: &Path,
    mode: Mode,
    path: &OsStr,
    graphique: bool,
) -> Result<Ouverture, String> {
    if !graphique {
        return Err(
            "pas de session graphique (connexion SSH ou console ?) : rien ne peut s'ouvrir".into(),
        );
    }
    // `symlink_metadata` ne suit pas les liens : un lien n'est jamais ouvert,
    // il pourrait mener n'importe où.
    let infos = std::fs::symlink_metadata(chemin).map_err(|_| "il n'existe plus".to_string())?;
    if infos.file_type().is_symlink() {
        return Err("c'est un lien symbolique : il n'est pas ouvert".into());
    }
    match mode {
        Mode::Ouvrir => {
            if infos.is_file() && pourrait_s_executer(chemin, infos.permissions().mode()) {
                return Err(
                    "c'est un programme ou un script : par sécurité il n'est pas ouvert, seulement montré dans son dossier (O)"
                        .into(),
                );
            }
            if !infos.is_file() && !infos.is_dir() {
                return Err("ce n'est ni un fichier ni un dossier ordinaire".into());
            }
            ouvreur(chemin, path)
        }
        Mode::MontrerDansLeDossier => {
            let parent = chemin
                .parent()
                .ok_or_else(|| "il n'a pas de dossier parent".to_string())?;
            let dans_le_dossier = ouvreur(parent, path)?;
            // Le gestionnaire de fichiers sélectionne l'élément s'il connaît
            // l'interface D-Bus standard `org.freedesktop.FileManager1`
            // (Nautilus, Dolphin, Nemo, Caja, Thunar…) ; sinon on ouvre
            // simplement le dossier.
            Ok(match trouver("dbus-send", path) {
                Some(dbus_send) => Ouverture {
                    programme: dbus_send,
                    arguments: [
                        "--session",
                        "--print-reply",
                        "--reply-timeout=3000",
                        "--dest=org.freedesktop.FileManager1",
                        "/org/freedesktop/FileManager1",
                        "org.freedesktop.FileManager1.ShowItems",
                    ]
                    .iter()
                    .map(OsString::from)
                    .chain([
                        OsString::from(format!("array:string:{}", uri(chemin))),
                        OsString::from("string:"),
                    ])
                    .collect(),
                    secours: Some(Box::new(dans_le_dossier)),
                },
                None => dans_le_dossier,
            })
        }
    }
}

/// Le fichier pourrait-il être exécuté par l'application qui l'ouvre ?
fn pourrait_s_executer(chemin: &Path, mode: u32) -> bool {
    let extension = chemin
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    mode & 0o111 != 0 || LANCABLES.contains(&extension.as_str())
}

/// Prépare l'ouverture de `steam://uninstall/<id>` (D-35) : Steam demande
/// lui-même confirmation. `id` doit être un numéro de jeu Steam (que des
/// chiffres) : rien d'autre ne peut se glisser dans le lien.
pub fn desinstaller_steam(id: &str, path: &OsStr, graphique: bool) -> Result<Ouverture, String> {
    if id.is_empty() || id.len() > 10 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("« {id} » n'est pas un numéro de jeu Steam"));
    }
    if !graphique {
        return Err(
            "pas de session graphique (connexion SSH ou console ?) : Steam ne peut pas s'ouvrir"
                .into(),
        );
    }
    ouvreur(OsStr::new(&format!("steam://uninstall/{id}")), path)
}

/// Le programme qui ouvre un chemin absolu (ou un lien `steam://`) avec
/// l'application par défaut.
fn ouvreur(chemin: impl AsRef<OsStr>, path: &OsStr) -> Result<Ouverture, String> {
    let chemin = chemin.as_ref();
    let (programme, mut arguments) = if let Some(p) = trouver("xdg-open", path) {
        (p, Vec::new())
    } else if let Some(p) = trouver("gio", path) {
        (p, vec![OsString::from("open")])
    } else if let Some(p) = trouver("kde-open", path).or_else(|| trouver("kde-open5", path)) {
        (p, Vec::new())
    } else {
        return Err("aucun programme pour ouvrir les fichiers (xdg-open, gio ou kde-open)".into());
    };
    // Un chemin absolu (ou un lien `steam://`) ne commence jamais par `-` :
    // il ne peut pas être pris pour une option du programme.
    debug_assert!(!chemin.as_encoded_bytes().starts_with(b"-"));
    arguments.push(chemin.to_os_string());
    Ok(Ouverture {
        programme,
        arguments,
        secours: None,
    })
}

/// `file:///chemin` encodé (une virgule séparerait les éléments pour dbus-send).
fn uri(chemin: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    format!(
        "file://{}",
        crate::corbeille::encoder(chemin.as_os_str().as_bytes())
    )
}

/// Lance l'ouverture sans attendre : l'application choisie vit sa vie. Un
/// fil d'arrière-plan attend la fin du lanceur (sinon il resterait un
/// processus « zombie ») et essaie le secours s'il a échoué.
pub fn lancer(ouverture: Ouverture) {
    std::thread::spawn(move || {
        let mut suivante = Some(ouverture);
        while let Some(o) = suivante.take() {
            let mut commande = Command::new(&o.programme);
            commande
                .args(&o.arguments)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                // Son propre groupe de processus : il n'écrit pas dans
                // l'interface et un Ctrl+C dans le terminal ne le tue pas.
                .process_group(0);
            let reussi = crate::externe::demarrer(&mut commande)
                .and_then(|mut enfant| enfant.wait())
                .is_ok_and(|s| s.success());
            if !reussi {
                suivante = o.secours.map(|s| *s);
            }
        }
    });
}

/// Une session graphique est-elle disponible ?
pub fn session_graphique() -> bool {
    ["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Un dossier `bin` jetable avec de faux programmes (scripts vides).
    fn bin(programmes: &[&str]) -> TempDir {
        let dossier = TempDir::new().unwrap();
        for p in programmes {
            let chemin = dossier.path().join(p);
            fs::write(&chemin, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&chemin, fs::Permissions::from_mode(0o755)).unwrap();
        }
        dossier
    }

    fn fichier(dossier: &Path, nom: &str) -> PathBuf {
        let chemin = dossier.join(nom);
        fs::write(&chemin, "x").unwrap();
        chemin
    }

    #[test]
    fn un_fichier_s_ouvre_avec_xdg_open_sinon_gio() {
        let tmp = TempDir::new().unwrap();
        let photo = fichier(tmp.path(), "photo.jpg");
        let les_deux = bin(&["xdg-open", "gio"]);
        let gio_seul = bin(&["gio"]);

        let o = preparer(&photo, Mode::Ouvrir, les_deux.path().as_os_str(), true).unwrap();
        assert_eq!(o.programme, les_deux.path().join("xdg-open"));
        assert_eq!(o.arguments, [photo.as_os_str()]);

        let o = preparer(&photo, Mode::Ouvrir, gio_seul.path().as_os_str(), true).unwrap();
        assert_eq!(o.programme, gio_seul.path().join("gio"));
        assert_eq!(o.arguments, [OsStr::new("open"), photo.as_os_str()]);
    }

    #[test]
    fn montrer_dans_le_dossier_selectionne_le_fichier_sinon_ouvre_le_dossier() {
        let tmp = TempDir::new().unwrap();
        let photo = fichier(tmp.path(), "vacances, été.jpg");
        let avec_dbus = bin(&["xdg-open", "dbus-send"]);

        let o = preparer(
            &photo,
            Mode::MontrerDansLeDossier,
            avec_dbus.path().as_os_str(),
            true,
        )
        .unwrap();

        assert_eq!(o.programme, avec_dbus.path().join("dbus-send"));
        let element = o.arguments[6].to_string_lossy().to_string();
        assert!(
            element.starts_with("array:string:file:///")
                && element.ends_with("vacances%2C%20%C3%A9t%C3%A9.jpg"),
            "virgule et accents encodés : {element}"
        );
        let secours = o.secours.unwrap();
        assert_eq!(secours.programme, avec_dbus.path().join("xdg-open"));
        assert_eq!(secours.arguments, [tmp.path().as_os_str()]);

        let sans_dbus = bin(&["xdg-open"]);
        let o = preparer(
            &photo,
            Mode::MontrerDansLeDossier,
            sans_dbus.path().as_os_str(),
            true,
        )
        .unwrap();
        assert_eq!(o.arguments, [tmp.path().as_os_str()]);
    }

    #[test]
    fn un_programme_ou_un_script_n_est_jamais_ouvert() {
        let tmp = TempDir::new().unwrap();
        let outils = bin(&["xdg-open"]);
        let path = outils.path().as_os_str();
        let executable = fichier(tmp.path(), "installer");
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
        for chemin in [
            executable,
            fichier(tmp.path(), "lanceur.desktop"),
            fichier(tmp.path(), "setup.EXE"),
            fichier(tmp.path(), "nettoie.sh"),
        ] {
            let refus = preparer(&chemin, Mode::Ouvrir, path, true).unwrap_err();
            assert!(
                refus.contains("programme ou un script"),
                "{chemin:?} : {refus}"
            );
            // Le montrer dans son dossier reste possible.
            assert!(preparer(&chemin, Mode::MontrerDansLeDossier, path, true).is_ok());
        }
    }

    #[test]
    fn rien_ne_s_ouvre_sans_session_graphique_ni_pour_un_lien() {
        let tmp = TempDir::new().unwrap();
        let outils = bin(&["xdg-open"]);
        let path = outils.path().as_os_str();
        let photo = fichier(tmp.path(), "photo.jpg");
        let lien = tmp.path().join("lien.jpg");
        std::os::unix::fs::symlink(&photo, &lien).unwrap();

        assert!(
            preparer(&photo, Mode::Ouvrir, path, false)
                .unwrap_err()
                .contains("graphique")
        );
        assert!(
            preparer(&lien, Mode::Ouvrir, path, true)
                .unwrap_err()
                .contains("lien")
        );
        assert!(
            preparer(&tmp.path().join("parti.jpg"), Mode::Ouvrir, path, true)
                .unwrap_err()
                .contains("n'existe plus")
        );
        assert!(
            preparer(&photo, Mode::Ouvrir, OsStr::new(""), true)
                .unwrap_err()
                .contains("aucun programme")
        );
    }

    #[test]
    fn le_secours_est_lance_si_le_premier_programme_echoue() {
        let tmp = TempDir::new().unwrap();
        let trace = tmp.path().join("trace");
        let echoue = tmp.path().join("echoue");
        fs::write(&echoue, "#!/bin/sh\nexit 1\n").unwrap();
        let note = tmp.path().join("note");
        fs::write(
            &note,
            format!("#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n", trace.display()),
        )
        .unwrap();
        for p in [&echoue, &note] {
            fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
        }

        lancer(Ouverture {
            programme: echoue,
            arguments: Vec::new(),
            secours: Some(Box::new(Ouverture {
                programme: note,
                arguments: vec![OsString::from("/un dossier")],
                secours: None,
            })),
        });

        let debut = std::time::Instant::now();
        while !trace.exists() || fs::read_to_string(&trace).unwrap().is_empty() {
            assert!(
                debut.elapsed().as_secs() < 10,
                "le secours n'a pas été lancé"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(fs::read_to_string(&trace).unwrap(), "/un dossier");
    }
}

//! Un faux système, dans un dossier jetable, pour l'onglet Applications :
//! bases dpkg et apt, snaps, `/opt`, lanceurs, Steam (deux
//! bibliothèques), Minecraft, Wine, et un dossier personnel avec des
//! traces. Rien du vrai système n'est lu.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use j_disk_doctor::applis::Sources;
use j_disk_doctor::regles::Environnement;
use tempfile::TempDir;

/// Écrit un fichier en créant ses dossiers.
pub fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

pub fn executable(chemin: &Path, contenu: &str) {
    ecrire(chemin, contenu.as_bytes());
    fs::set_permissions(chemin, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Le faux système : `racine` (le `/`), `home` dedans, et un `PATH` vide.
pub struct Systeme {
    pub dossier: TempDir,
}

impl Systeme {
    pub fn racine(&self) -> &Path {
        self.dossier.path()
    }

    pub fn home(&self) -> std::path::PathBuf {
        self.racine().join("home/ana")
    }

    pub fn sources(&self) -> Sources {
        Sources {
            racine: self.racine().to_path_buf(),
            env: Environnement::depuis(&self.home(), |_| None),
            path: self.racine().join("bin").into_os_string(),
        }
    }
}

pub fn construire() -> Systeme {
    let systeme = Systeme {
        dossier: TempDir::new().unwrap(),
    };
    let r = systeme.racine();
    let h = systeme.home();
    fs::create_dir_all(r.join("bin")).unwrap();

    // dpkg : gimp et vlc demandés, libfoo dépendance, ancien désinstallé.
    ecrire(
        &r.join("var/lib/dpkg/status"),
        b"Package: gimp\nStatus: install ok installed\nVersion: 2.10\nInstalled-Size: 2048\nDescription: retouche\n continuation: ignoree\n\n\
Package: vlc\nStatus: install ok installed\nVersion: 3.0\nInstalled-Size: 100\n\n\
Package: libfoo\nStatus: install ok installed\nVersion: 1\nInstalled-Size: 10\n\n\
Package: ancien\nStatus: deinstall ok config-files\nVersion: 1\nInstalled-Size: 10\n",
    );
    ecrire(
        &r.join("var/lib/apt/extended_states"),
        b"Package: libfoo\nArchitecture: amd64\nAuto-Installed: 1\n",
    );
    ecrire(
        &r.join("var/lib/dpkg/info/gimp.list"),
        b"/usr\n/usr/bin/gimp\n/usr/share/applications/gimp.desktop\n",
    );
    ecrire(
        &r.join("var/lib/dpkg/info/vlc:amd64.list"),
        b"/usr/share/applications/vlc.desktop\n/opt/vlc-greffons\n/opt/vlc-greffons/greffon\n",
    );
    ecrire(
        &r.join("usr/share/applications/gimp.desktop"),
        b"[Desktop Entry]\nType=Application\nName=GIMP\nExec=gimp %U\n",
    );
    ecrire(
        &r.join("usr/share/applications/vlc.desktop"),
        b"[Desktop Entry]\nType=Application\nName=VLC\nExec=vlc\nNoDisplay=true\n",
    );

    // Snaps : discord (deux révisions), core (une base).
    ecrire(&r.join("var/lib/snapd/snaps/discord_320.snap"), &[0; 1000]);
    ecrire(&r.join("var/lib/snapd/snaps/discord_321.snap"), &[0; 2000]);
    ecrire(&r.join("var/lib/snapd/snaps/core_1.snap"), &[0; 500]);
    ecrire(
        &r.join("snap/discord/321/meta/snap.yaml"),
        b"name: discord\ntitle: Discord\nversion: 1.0.168\ntype: app\n",
    );
    std::os::unix::fs::symlink("321", r.join("snap/discord/current")).unwrap();
    ecrire(
        &r.join("snap/core/1/meta/snap.yaml"),
        b"name: core\ntype: base\n",
    );
    std::os::unix::fs::symlink("1", r.join("snap/core/current")).unwrap();
    ecrire(
        &r.join("var/lib/snapd/desktop/applications/discord_discord.desktop"),
        b"[Desktop Entry]\nType=Application\nName=Discord\nExec=/snap/bin/discord\n",
    );

    // /opt : une appli à la main, un dossier vide, un dossier d'un paquet.
    executable(&r.join("opt/android-studio/bin/studio.sh"), "#!/bin/sh\n");
    fs::create_dir_all(r.join("opt/vide")).unwrap();
    executable(&r.join("opt/vlc-greffons/greffon"), "#!/bin/sh\n");
    ecrire(
        &h.join(".local/share/applications/studio.desktop"),
        b"[Desktop Entry]\nType=Application\nName=Android Studio\nExec=\"/opt/android-studio/bin/studio.sh\" %f\n",
    );
    // Un AppImage (signature ELF + « AI » type 2), sans extension.
    let mut appimage = b"\x7fELF\x02\x01\x01\x00AI\x02".to_vec();
    appimage.resize(4096, 0);
    ecrire(&h.join("Applications/outil"), &appimage);

    // Traces dans le dossier personnel.
    ecrire(
        &h.join(".config/Google/AndroidStudio2024.2/options.xml"),
        &[1; 3000],
    );
    ecrire(
        &h.join(".cache/Google/AndroidStudio2024.2/index"),
        &[1; 2000],
    );
    ecrire(&h.join(".config/GIMP/gimprc"), b"x");
    ecrire(&h.join(".cache/gimp/vignettes"), b"x");
    ecrire(&h.join("snap/discord/321/donnees"), b"x");
    // Un dossier au nom voisin qui n'est pas une trace de GIMP.
    ecrire(&h.join(".config/gimp-greffons-tiers/x"), b"x");

    // Steam : deux bibliothèques, un outil, une dernière partie.
    let steam = h.join(".local/share/Steam");
    let bib2 = r.join("disque2/SteamLibrary");
    ecrire(
        &steam.join("steamapps/libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n\t\"0\" {{ \"path\" \"{}\" }}\n\t\"1\" {{ \"path\" \"{}\" }}\n\t\"2\" {{ \"path\" \"/disque-debranche/SteamLibrary\" \"apps\" {{ \"55\" \"1000\" }} }}\n}}\n",
            steam.display(),
            bib2.display()
        )
        .as_bytes(),
    );
    ecrire(
        &steam.join("steamapps/appmanifest_10.acf"),
        b"\"AppState\"\n{\n\t\"appid\"\t\"10\"\n\t\"name\"\t\"Jeu Test\"\n\t\"installdir\"\t\"JeuTest\"\n\t\"SizeOnDisk\"\t\"5000000\"\n}\n",
    );
    ecrire(
        &steam.join("steamapps/appmanifest_20.acf"),
        b"\"AppState\" { \"appid\" \"20\" \"name\" \"Proton 9.0\" \"installdir\" \"Proton 9.0\" \"SizeOnDisk\" \"100\" }",
    );
    ecrire(
        &bib2.join("steamapps/appmanifest_30.acf"),
        b"\"AppState\" { \"appid\" \"30\" \"name\" \"Autre Jeu\" \"installdir\" \"../evasion\" \"SizeOnDisk\" \"7\" }",
    );
    ecrire(
        &steam.join("userdata/123/config/localconfig.vdf"),
        b"\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"10\" { \"LastPlayed\" \"1765000000\" } } } } } }",
    );

    // Restes Steam : le jeu 99 désinstallé (préfixe Proton et shaders), le
    // 77 (shaders seuls). Pas des restes : le préfixe du jeu 10 installé,
    // celui du 55 (bibliothèque sur un disque débranché), un raccourci
    // « jeu hors Steam » (numéro ≥ 2³¹), un nom qui n'est pas un numéro.
    ecrire(
        &steam.join("steamapps/compatdata/99/pfx/drive_c/sauvegarde"),
        &[1; 2000],
    );
    ecrire(&steam.join("steamapps/shadercache/99/cache"), &[1; 1000]);
    ecrire(&steam.join("steamapps/shadercache/77/cache"), &[1; 1000]);
    ecrire(&steam.join("steamapps/compatdata/10/pfx/x"), b"x");
    ecrire(&steam.join("steamapps/compatdata/55/pfx/x"), b"x");
    ecrire(&steam.join("steamapps/compatdata/3000000000/pfx/x"), b"x");
    ecrire(&steam.join("steamapps/compatdata/abc/x"), b"x");

    // Minecraft avec des mondes, un préfixe Wine.
    ecrire(&h.join(".minecraft/saves/monde/level.dat"), b"x");
    ecrire(&h.join(".wine/system.reg"), b"x");
    fs::create_dir_all(h.join(".wine/drive_c")).unwrap();
    systeme
}

//! La nature d'un fichier, devinée d'après son extension (E2-5).
//!
//! C'est une indication pour filtrer et expliquer, jamais une raison de
//! supprimer : un `.img` peut être une image disque jetable comme le disque
//! d'une machine virtuelle encore utilisée.

use std::path::Path;

/// Grandes familles de fichiers volumineux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeFichier {
    Video,
    Audio,
    Image,
    Archive,
    /// Image de disque ou de machine virtuelle (ISO, qcow2, VDI…).
    ImageDisque,
    /// Paquet ou installateur (APK, deb, AppImage…).
    Paquet,
    /// Base de données ou sauvegarde de base.
    BaseDeDonnees,
    Document,
    Autre,
}

impl TypeFichier {
    /// Tous les types, dans l'ordre des filtres.
    pub const TOUS: [TypeFichier; 9] = [
        TypeFichier::Video,
        TypeFichier::Audio,
        TypeFichier::Image,
        TypeFichier::Archive,
        TypeFichier::ImageDisque,
        TypeFichier::Paquet,
        TypeFichier::BaseDeDonnees,
        TypeFichier::Document,
        TypeFichier::Autre,
    ];

    /// Le type d'un fichier, d'après son nom.
    pub fn de(nom: &Path) -> Self {
        let nom = nom.to_string_lossy().to_lowercase();
        // Extensions doubles d'abord : `x.tar.gz`, `dump.sql.gz`.
        if nom.ends_with(".sql.gz") || nom.ends_with(".sql.zst") || nom.ends_with(".sql.xz") {
            return TypeFichier::BaseDeDonnees;
        }
        let extension = nom.rsplit_once('.').map_or("", |(_, e)| e);
        match extension {
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "m4v" | "wmv" | "flv" | "mpg" | "mpeg"
            | "ts" | "3gp" => TypeFichier::Video,
            "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "m4b" | "aac" | "aax" | "aa"
            | "wma" => TypeFichier::Audio,
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "tif" | "tiff" | "bmp" | "raw"
            | "cr2" | "nef" | "arw" | "dng" | "psd" | "xcf" | "svg" => TypeFichier::Image,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "lz4" | "lzma" => {
                TypeFichier::Archive
            }
            "iso" | "img" | "qcow2" | "vdi" | "vmdk" | "vhd" | "vhdx" | "raw-disk" | "ova"
            | "dmg" => TypeFichier::ImageDisque,
            "apk" | "aab" | "deb" | "rpm" | "appimage" | "snap" | "flatpak" | "pkg" | "msi"
            | "exe" | "jar" | "whl" | "xapk" => TypeFichier::Paquet,
            "sql" | "sqlite" | "sqlite3" | "db" | "dump" | "bak" | "mdb" | "ibd" => {
                TypeFichier::BaseDeDonnees
            }
            "pdf" | "doc" | "docx" | "odt" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp"
            | "epub" => TypeFichier::Document,
            _ => TypeFichier::Autre,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            TypeFichier::Video => "Vidéo",
            TypeFichier::Audio => "Audio",
            TypeFichier::Image => "Image",
            TypeFichier::Archive => "Archive",
            TypeFichier::ImageDisque => "Image disque",
            TypeFichier::Paquet => "Paquet",
            TypeFichier::BaseDeDonnees => "Base de données",
            TypeFichier::Document => "Document",
            TypeFichier::Autre => "Autre",
        }
    }

    /// Une phrase pour la fiche : ce que c'est d'habitude.
    pub fn explication(self) -> &'static str {
        match self {
            TypeFichier::Video => "Vidéo : souvent personnelle, parfois retéléchargeable.",
            TypeFichier::Audio => "Fichier audio.",
            TypeFichier::Image => "Image ou photo : souvent personnelle.",
            TypeFichier::Archive => {
                "Archive : vérifiez si son contenu a déjà été extrait ailleurs."
            }
            TypeFichier::ImageDisque => {
                "Image disque : installateur souvent retéléchargeable, ou disque de machine virtuelle encore utilisé."
            }
            TypeFichier::Paquet => "Paquet ou installateur : souvent retéléchargeable.",
            TypeFichier::BaseDeDonnees => {
                "Base de données ou sauvegarde : vérifiez qu'elle n'est plus utile."
            }
            TypeFichier::Document => "Document : souvent personnel.",
            TypeFichier::Autre => "Type non reconnu.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_extensions_courantes_sont_reconnues() {
        let cas = [
            ("film.MKV", TypeFichier::Video),
            ("ubuntu-24.04-desktop-amd64.iso", TypeFichier::ImageDisque),
            ("pixel_7.avd/userdata.img", TypeFichier::ImageDisque),
            ("app-release.aab", TypeFichier::Paquet),
            ("Obsidian-1.5.AppImage", TypeFichier::Paquet),
            ("sources.tar.gz", TypeFichier::Archive),
            ("backup-db-2024.sql.gz", TypeFichier::BaseDeDonnees),
            ("rapport.pdf", TypeFichier::Document),
            ("livre-audio.m4b", TypeFichier::Audio),
            ("Makefile", TypeFichier::Autre),
        ];
        for (nom, attendu) in cas {
            assert_eq!(TypeFichier::de(Path::new(nom)), attendu, "{nom}");
        }
    }
}

//! La nature d'un fichier, devinée d'après son extension (E2-5).
//!
//! C'est une indication pour filtrer et expliquer, jamais une raison de
//! supprimer : un `.img` peut être une image disque jetable comme le disque
//! d'une machine virtuelle encore utilisée.

use std::path::Path;

/// Grandes familles de fichiers volumineux. L'ordre fixe le numéro
/// enregistré dans l'index (`code`) : ne pas le changer sans changer la
/// version de l'index.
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
        use std::os::unix::ffi::OsStrExt;
        Self::de_octets(nom.as_os_str().as_bytes())
    }

    /// Le type d'après le nom en octets bruts (le dernier élément d'un
    /// chemin compte). Sans allocation : le scan l'appelle sur chaque
    /// fichier du disque (E2-7).
    pub fn de_octets(nom: &[u8]) -> Self {
        let nom = nom.rsplit(|&o| o == b'/').next().unwrap_or(nom);
        // Extensions doubles d'abord : `dump.sql.gz`.
        let finit_par = |suffixe: &[u8]| {
            nom.len() >= suffixe.len()
                && nom[nom.len() - suffixe.len()..].eq_ignore_ascii_case(suffixe)
        };
        if finit_par(b".sql.gz") || finit_par(b".sql.zst") || finit_par(b".sql.xz") {
            return TypeFichier::BaseDeDonnees;
        }
        let Some(point) = nom.iter().rposition(|&o| o == b'.') else {
            return TypeFichier::Autre;
        };
        let extension = &nom[point + 1..];
        // Les extensions connues font 8 lettres au plus : on les met en
        // minuscules dans un petit tableau sur la pile.
        let mut tampon = [0_u8; 8];
        if extension.len() > tampon.len() {
            return TypeFichier::Autre;
        }
        for (case, octet) in tampon.iter_mut().zip(extension) {
            *case = octet.to_ascii_lowercase();
        }
        match &tampon[..extension.len()] {
            b"mp4" | b"mkv" | b"avi" | b"mov" | b"webm" | b"m4v" | b"wmv" | b"flv" | b"mpg"
            | b"mpeg" | b"ts" | b"3gp" => TypeFichier::Video,
            b"mp3" | b"flac" | b"wav" | b"ogg" | b"opus" | b"m4a" | b"m4b" | b"aac" | b"aax"
            | b"aa" | b"wma" => TypeFichier::Audio,
            b"jpg" | b"jpeg" | b"png" | b"gif" | b"webp" | b"heic" | b"tif" | b"tiff" | b"bmp"
            | b"raw" | b"cr2" | b"nef" | b"arw" | b"dng" | b"psd" | b"xcf" | b"svg" => {
                TypeFichier::Image
            }
            b"zip" | b"tar" | b"gz" | b"tgz" | b"bz2" | b"xz" | b"zst" | b"7z" | b"rar"
            | b"lz4" | b"lzma" => TypeFichier::Archive,
            b"iso" | b"img" | b"qcow2" | b"vdi" | b"vmdk" | b"vhd" | b"vhdx" | b"raw-disk"
            | b"ova" | b"dmg" => TypeFichier::ImageDisque,
            b"apk" | b"aab" | b"deb" | b"rpm" | b"appimage" | b"snap" | b"flatpak" | b"pkg"
            | b"msi" | b"exe" | b"jar" | b"whl" | b"xapk" => TypeFichier::Paquet,
            b"sql" | b"sqlite" | b"sqlite3" | b"db" | b"dump" | b"bak" | b"mdb" | b"ibd" => {
                TypeFichier::BaseDeDonnees
            }
            b"pdf" | b"doc" | b"docx" | b"odt" | b"xls" | b"xlsx" | b"ods" | b"ppt" | b"pptx"
            | b"odp" | b"epub" => TypeFichier::Document,
            _ => TypeFichier::Autre,
        }
    }

    /// Le numéro du type, stable : c'est lui que l'index enregistre (E2-7).
    pub fn code(self) -> u8 {
        self as u8
    }

    /// Le type d'un numéro enregistré ; `None` s'il est inconnu.
    pub fn depuis_code(code: i64) -> Option<Self> {
        usize::try_from(code)
            .ok()
            .and_then(|i| Self::TOUS.get(i))
            .copied()
    }

    /// Le libellé d'une catégorie de la répartition, au pluriel.
    pub fn libelle_pluriel(self) -> &'static str {
        match self {
            TypeFichier::Video => "Vidéos",
            TypeFichier::Audio => "Audio",
            TypeFichier::Image => "Images",
            TypeFichier::Archive => "Archives",
            TypeFichier::ImageDisque => "Images disque",
            TypeFichier::Paquet => "Paquets",
            TypeFichier::BaseDeDonnees => "Bases de données",
            TypeFichier::Document => "Documents",
            TypeFichier::Autre => "Autres",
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

/// L'espace occupé par chaque type de fichier dans un dossier, sous-dossiers
/// compris (E2-7). Seuls les fichiers comptent : la place des dossiers
/// eux-mêmes n'y est pas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TaillesParType([u64; 9]);

impl TaillesParType {
    pub fn ajouter(&mut self, type_fichier: TypeFichier, taille: u64) {
        self.0[usize::from(type_fichier.code())] += taille;
    }

    pub fn de(&self, type_fichier: TypeFichier) -> u64 {
        self.0[usize::from(type_fichier.code())]
    }

    /// Retire `autre`, sans descendre sous zéro.
    pub fn retirer(&mut self, autre: &TaillesParType) {
        for (a, b) in self.0.iter_mut().zip(autre.0) {
            *a = a.saturating_sub(b);
        }
    }

    pub fn total(&self) -> u64 {
        self.0.iter().sum()
    }

    /// Les types présents, avec leur taille, dans l'ordre de `TOUS`.
    pub fn non_nuls(&self) -> impl Iterator<Item = (TypeFichier, u64)> + '_ {
        TypeFichier::TOUS
            .into_iter()
            .map(|t| (t, self.de(t)))
            .filter(|&(_, taille)| taille > 0)
    }
}

impl std::ops::AddAssign<&TaillesParType> for TaillesParType {
    fn add_assign(&mut self, autre: &TaillesParType) {
        for (a, b) in self.0.iter_mut().zip(autre.0) {
            *a += b;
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

    #[test]
    fn le_nom_en_octets_donne_le_meme_type() {
        // Le dernier élément du chemin compte, quelle que soit la casse.
        assert_eq!(
            TypeFichier::de_octets(b"Videos/FILM.Mp4"),
            TypeFichier::Video
        );
        assert_eq!(
            TypeFichier::de_octets(b"dossier.d/Makefile"),
            TypeFichier::Autre
        );
        assert_eq!(
            TypeFichier::de_octets(b"DUMP.SQL.GZ"),
            TypeFichier::BaseDeDonnees
        );
        assert_eq!(TypeFichier::de_octets(b".bashrc"), TypeFichier::Autre);
        assert_eq!(TypeFichier::de_octets(b"fin."), TypeFichier::Autre);
        assert_eq!(
            TypeFichier::de_octets(b"x.extensiontroplongue"),
            TypeFichier::Autre
        );
        // Un nom qui n'est pas de l'UTF-8.
        assert_eq!(
            TypeFichier::de_octets(b"photo-\xff.JPG"),
            TypeFichier::Image
        );
    }

    #[test]
    fn le_code_enregistre_retrouve_le_type() {
        for t in TypeFichier::TOUS {
            assert_eq!(TypeFichier::depuis_code(i64::from(t.code())), Some(t));
        }
        assert_eq!(TypeFichier::depuis_code(99), None);
        assert_eq!(TypeFichier::depuis_code(-1), None);
    }

    #[test]
    fn les_tailles_par_type_s_additionnent_et_se_retirent() {
        let mut a = TaillesParType::default();
        a.ajouter(TypeFichier::Video, 100);
        a.ajouter(TypeFichier::Autre, 5);
        let mut b = TaillesParType::default();
        b.ajouter(TypeFichier::Video, 30);
        a += &b;
        assert_eq!(a.de(TypeFichier::Video), 130);
        assert_eq!(a.total(), 135);
        b.ajouter(TypeFichier::Image, 7);
        a.retirer(&b);
        assert_eq!(a.de(TypeFichier::Video), 100);
        assert_eq!(a.de(TypeFichier::Image), 0, "jamais sous zéro");
        assert_eq!(
            a.non_nuls().collect::<Vec<_>>(),
            [(TypeFichier::Video, 100), (TypeFichier::Autre, 5)]
        );
    }
}

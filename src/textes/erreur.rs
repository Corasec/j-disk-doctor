//! Les erreurs du système et des bibliothèques, dites simplement (AUDIT
//! L3-2, E9-7). Le texte d'origine du système est en anglais, souvent
//! technique (« Permission denied (os error 13) ») : on le remplace par une
//! phrase courte, avec un conseil quand il y en a un d'évident. Le choix de
//! la phrase se fait dans `crate::erreur` ; ici, seulement les mots.

use super::{Anglais, Francais};

/// Une panne reconnue, dite sans détail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panne {
    Droits,
    Introuvable,
    PasUnDossier,
    EstUnDossier,
    ExisteDeja,
    DossierNonVide,
    TropDeLiens,
    NomTropLong,
    AutreDisque,
    Occupe,
    ProgrammeEnCours,
    LectureSeule,
    DisquePlein,
    Quota,
    FichierTropGros,
    ErreurDisque,
    Memoire,
    TropDeFichiers,
    PeripheriqueAbsent,
    PasUnTerminal,
    Reessayer,
    Delai,
    NonPrisEnCharge,
    PartagePerdu,
    PasUnProgramme,
    ProgrammeArrete,
    PasUneBase,
    BaseAbimee,
    BaseOccupee,
    BaseLectureSeule,
    OuvertureImpossible,
}

/// Une panne dont on garde le texte d'origine entre parenthèses (pour
/// pouvoir le chercher).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvecDetail {
    FichierTronque,
    ContenuInvalide,
    DemandeRefusee,
    ErreurSysteme,
    ErreurSqlite,
    TypeIncorrect,
    SyntaxeToml,
    CleDeuxFois,
}

/// Les textes des erreurs.
pub trait Erreurs {
    fn panne(&self, panne: Panne) -> &'static str;
    fn avec_detail(&self, quoi: AvecDetail, detail: &str) -> String;
    /// Ce qui sépare une erreur de sa cause : « ouverture impossible : droits
    /// insuffisants ».
    fn separateur_cause(&self) -> &'static str;
    fn ligne_toml(&self, ligne: usize, message: &str) -> String;
    fn champ_manquant(&self, champ: &str) -> String;
    fn champ_inconnu(&self, champ: &str, possibles: Option<&str>) -> String;
    fn valeur_inconnue(&self, valeur: &str, possibles: Option<&str>) -> String;
    fn ecrit_deux_fois(&self, cle: &str) -> String;
}

impl Erreurs for Francais {
    fn panne(&self, panne: Panne) -> &'static str {
        match panne {
            Panne::Droits => "droits insuffisants",
            Panne::Introuvable => "introuvable (déplacé ou supprimé entre-temps ?)",
            Panne::PasUnDossier => "un élément du chemin n'est pas un dossier",
            Panne::EstUnDossier => "c'est un dossier",
            Panne::ExisteDeja => "existe déjà",
            Panne::DossierNonVide => "dossier non vide",
            Panne::TropDeLiens => "trop de liens symboliques (un lien qui tourne en rond ?)",
            Panne::NomTropLong => "nom trop long pour ce système de fichiers",
            Panne::AutreDisque => "ce n'est pas le même disque",
            Panne::Occupe => "occupé (en cours d'utilisation ou point de montage)",
            Panne::ProgrammeEnCours => "fichier en cours d'utilisation par un programme",
            Panne::LectureSeule => "système de fichiers en lecture seule",
            Panne::DisquePlein => "disque plein : libérez de la place, puis réessayez",
            Panne::Quota => "quota de disque dépassé : libérez de la place, puis réessayez",
            Panne::FichierTropGros => "fichier trop gros pour ce système de fichiers",
            Panne::ErreurDisque => {
                "erreur de lecture ou d'écriture du disque (abîmé ou débranché ?)"
            }
            Panne::Memoire => "mémoire insuffisante",
            Panne::TropDeFichiers => "trop de fichiers ouverts",
            Panne::PeripheriqueAbsent => "périphérique absent",
            Panne::PasUnTerminal => "ce n'est pas un terminal",
            Panne::Reessayer => "momentanément indisponible : réessayez",
            Panne::Delai => "délai dépassé",
            Panne::NonPrisEnCharge => "non pris en charge par ce système de fichiers",
            Panne::PartagePerdu => "partage réseau perdu : remontez-le, puis réessayez",
            Panne::PasUnProgramme => "ce n'est pas un programme exécutable",
            Panne::ProgrammeArrete => "le programme s'est arrêté en cours de route",
            Panne::PasUneBase => "fichier abîmé (pas une base SQLite)",
            Panne::BaseAbimee => "base abîmée",
            Panne::BaseOccupee => "base occupée (un autre jdd est-il ouvert ?)",
            Panne::BaseLectureSeule => "base en lecture seule",
            Panne::OuvertureImpossible => {
                "ouverture impossible (dossier absent ou droits insuffisants ?)"
            }
        }
    }
    fn avec_detail(&self, quoi: AvecDetail, detail: &str) -> String {
        match quoi {
            AvecDetail::FichierTronque => format!("fichier tronqué ({detail})"),
            AvecDetail::ContenuInvalide => format!("contenu invalide ({detail})"),
            AvecDetail::DemandeRefusee => format!("demande refusée par le système ({detail})"),
            AvecDetail::ErreurSysteme => format!("erreur du système ({detail})"),
            AvecDetail::ErreurSqlite => format!("erreur SQLite ({detail})"),
            AvecDetail::TypeIncorrect => format!("type de valeur incorrect (« {detail} »)"),
            AvecDetail::SyntaxeToml => format!("syntaxe TOML incorrecte (« {detail} »)"),
            AvecDetail::CleDeuxFois => format!("clé écrite deux fois (« {detail} »)"),
        }
    }
    fn separateur_cause(&self) -> &'static str {
        " : "
    }
    fn ligne_toml(&self, ligne: usize, message: &str) -> String {
        format!("ligne {ligne} : {message}")
    }
    fn champ_manquant(&self, champ: &str) -> String {
        format!("champ « {champ} » manquant")
    }
    fn champ_inconnu(&self, champ: &str, possibles: Option<&str>) -> String {
        match possibles {
            Some(liste) => format!("champ « {champ} » inconnu (possibles : {liste})"),
            None => format!("champ « {champ} » inconnu"),
        }
    }
    fn valeur_inconnue(&self, valeur: &str, possibles: Option<&str>) -> String {
        match possibles {
            Some(liste) => format!("valeur « {valeur} » inconnue (possibles : {liste})"),
            None => format!("valeur « {valeur} » inconnue"),
        }
    }
    fn ecrit_deux_fois(&self, cle: &str) -> String {
        format!("« {cle} » écrit deux fois")
    }
}

impl Erreurs for Anglais {
    fn panne(&self, panne: Panne) -> &'static str {
        match panne {
            Panne::Droits => "permission denied",
            Panne::Introuvable => "not found (moved or deleted in the meantime?)",
            Panne::PasUnDossier => "part of the path is not a folder",
            Panne::EstUnDossier => "it is a folder",
            Panne::ExisteDeja => "already exists",
            Panne::DossierNonVide => "folder not empty",
            Panne::TropDeLiens => "too many symbolic links (a link that loops?)",
            Panne::NomTropLong => "name too long for this file system",
            Panne::AutreDisque => "not the same disk",
            Panne::Occupe => "busy (in use, or a mount point)",
            Panne::ProgrammeEnCours => "file in use by a program",
            Panne::LectureSeule => "read-only file system",
            Panne::DisquePlein => "disk full: free some space, then try again",
            Panne::Quota => "disk quota exceeded: free some space, then try again",
            Panne::FichierTropGros => "file too large for this file system",
            Panne::ErreurDisque => "disk read or write error (damaged or unplugged?)",
            Panne::Memoire => "out of memory",
            Panne::TropDeFichiers => "too many open files",
            Panne::PeripheriqueAbsent => "device missing",
            Panne::PasUnTerminal => "not a terminal",
            Panne::Reessayer => "temporarily unavailable: try again",
            Panne::Delai => "timed out",
            Panne::NonPrisEnCharge => "not supported by this file system",
            Panne::PartagePerdu => "network share lost: mount it again, then try again",
            Panne::PasUnProgramme => "not an executable program",
            Panne::ProgrammeArrete => "the program stopped midway",
            Panne::PasUneBase => "damaged file (not an SQLite database)",
            Panne::BaseAbimee => "damaged database",
            Panne::BaseOccupee => "database busy (is another jdd open?)",
            Panne::BaseLectureSeule => "read-only database",
            Panne::OuvertureImpossible => "cannot open (folder missing or permission denied?)",
        }
    }
    fn avec_detail(&self, quoi: AvecDetail, detail: &str) -> String {
        match quoi {
            AvecDetail::FichierTronque => format!("truncated file ({detail})"),
            AvecDetail::ContenuInvalide => format!("invalid content ({detail})"),
            AvecDetail::DemandeRefusee => format!("request refused by the system ({detail})"),
            AvecDetail::ErreurSysteme => format!("system error ({detail})"),
            AvecDetail::ErreurSqlite => format!("SQLite error ({detail})"),
            AvecDetail::TypeIncorrect => format!("wrong type of value (« {detail} »)"),
            AvecDetail::SyntaxeToml => format!("incorrect TOML syntax (« {detail} »)"),
            AvecDetail::CleDeuxFois => format!("key written twice (« {detail} »)"),
        }
    }
    fn separateur_cause(&self) -> &'static str {
        ": "
    }
    fn ligne_toml(&self, ligne: usize, message: &str) -> String {
        format!("line {ligne}: {message}")
    }
    fn champ_manquant(&self, champ: &str) -> String {
        format!("field « {champ} » missing")
    }
    fn champ_inconnu(&self, champ: &str, possibles: Option<&str>) -> String {
        match possibles {
            Some(liste) => format!("unknown field « {champ} » (possible: {liste})"),
            None => format!("unknown field « {champ} »"),
        }
    }
    fn valeur_inconnue(&self, valeur: &str, possibles: Option<&str>) -> String {
        match possibles {
            Some(liste) => format!("unknown value « {valeur} » (possible: {liste})"),
            None => format!("unknown value « {valeur} »"),
        }
    }
    fn ecrit_deux_fois(&self, cle: &str) -> String {
        format!("« {cle} » written twice")
    }
}

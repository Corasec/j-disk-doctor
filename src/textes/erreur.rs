//! Les erreurs du système et des bibliothèques, dites simplement (AUDIT
//! L3-2, E9-7). Le texte d'origine du système est en anglais, souvent
//! technique (« Permission denied (os error 13) ») : on le remplace par une
//! phrase courte, avec un conseil quand il y en a un d'évident. Le choix de
//! la phrase se fait dans `crate::erreur` ; ici, seulement les mots.

use super::{Anglais, Francais};
use std::path::Path;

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
    /// --- Contextes techniques (ce qui échouait quand une erreur est arrivée) ---
    fn sans_dossier_parent(&self, chemin: &Path) -> String;
    fn sans_nom(&self, chemin: &Path) -> String;
    fn creation_impossible(&self, chemin: &Path) -> String;
    fn ouverture_impossible(&self, chemin: &Path) -> String;
    fn ouverture_vrai_dossier_impossible(&self, chemin: &Path) -> String;
    fn lecture_de(&self, chemin: &Path) -> String;
    fn lecture_de_impossible(&self, chemin: &Path) -> String;
    fn aucun_parent_existant(&self, chemin: &Path) -> String;
    fn dossier_temporaire(&self, chemin: &Path) -> String;
    fn dossier_de_l_index(&self, chemin: &Path) -> String;
    fn rendre_impossible(&self, chemin: &Path) -> String;
    fn rendre_prive_impossible(&self, chemin: &Path) -> String;
    fn appartient_a_un_autre(&self, chemin: &Path, proprietaire: u32, attendu: u32) -> String;
    fn temporaire_index_impossible(&self) -> &'static str;
    fn rendre_index_impossible(&self) -> &'static str;
    fn remplacement_index_impossible(&self) -> &'static str;
    fn copie_index_impossible(&self) -> &'static str;
    fn index_sans_date(&self) -> &'static str;
    fn dossier_absent_de_l_index(&self, id: i64) -> String;
    /// --- Index et compte d'origine ---
    fn aucun_index(&self) -> &'static str;
    fn index_autre_version(&self) -> &'static str;
    fn aucun_index_a_mettre_a_jour(&self) -> &'static str;
    fn index_autre_version_complet(&self) -> &'static str;
    fn origine_introuvable(&self) -> &'static str;
    fn lecture_compte_impossible(&self) -> &'static str;
    /// `musl` : le binaire musl, qui ne voit que /etc/passwd.
    fn compte_origine_introuvable(&self, musl: bool) -> String;
    fn origine_root(&self) -> &'static str;
    /// --- Divers ---
    fn home_introuvable(&self) -> &'static str;
    fn emplacement_corbeille_inconnu(&self) -> &'static str;
    fn interface_en_root(&self) -> &'static str;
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
    fn sans_dossier_parent(&self, chemin: &Path) -> String {
        format!("{} : pas de dossier parent", chemin.display())
    }
    fn sans_nom(&self, chemin: &Path) -> String {
        format!("{} : pas de nom", chemin.display())
    }
    fn creation_impossible(&self, chemin: &Path) -> String {
        format!("création de {} impossible", chemin.display())
    }
    fn ouverture_impossible(&self, chemin: &Path) -> String {
        format!("ouverture de {} impossible", chemin.display())
    }
    fn ouverture_vrai_dossier_impossible(&self, chemin: &Path) -> String {
        format!(
            "ouverture de {} impossible (ce doit être un vrai dossier, pas un lien)",
            chemin.display()
        )
    }
    fn lecture_de(&self, chemin: &Path) -> String {
        format!("lecture de {}", chemin.display())
    }
    fn lecture_de_impossible(&self, chemin: &Path) -> String {
        format!("lecture de {} impossible", chemin.display())
    }
    fn aucun_parent_existant(&self, chemin: &Path) -> String {
        format!("aucun dossier parent existant pour {}", chemin.display())
    }
    fn dossier_temporaire(&self, chemin: &Path) -> String {
        format!("dossier temporaire {}", chemin.display())
    }
    fn dossier_de_l_index(&self, chemin: &Path) -> String {
        format!("dossier de l'index {}", chemin.display())
    }
    fn rendre_impossible(&self, chemin: &Path) -> String {
        format!(
            "impossible de rendre {} à son propriétaire",
            chemin.display()
        )
    }
    fn rendre_prive_impossible(&self, chemin: &Path) -> String {
        format!("impossible de rendre {} privé", chemin.display())
    }
    fn appartient_a_un_autre(&self, chemin: &Path, proprietaire: u32, attendu: u32) -> String {
        format!(
            "{} appartient à l'utilisateur {proprietaire} au lieu de {attendu} : index non écrit",
            chemin.display()
        )
    }
    fn temporaire_index_impossible(&self) -> &'static str {
        "création du fichier temporaire de l'index impossible"
    }
    fn rendre_index_impossible(&self) -> &'static str {
        "impossible de rendre l'index à son propriétaire"
    }
    fn remplacement_index_impossible(&self) -> &'static str {
        "remplacement de l'index impossible"
    }
    fn copie_index_impossible(&self) -> &'static str {
        "copie de l'index impossible"
    }
    fn index_sans_date(&self) -> &'static str {
        "index sans date de scan"
    }
    fn dossier_absent_de_l_index(&self, id: i64) -> String {
        format!("dossier {id} absent de l'index")
    }
    fn aucun_index(&self) -> &'static str {
        "aucun index : lancez d'abord un scan (jdd scan)"
    }
    fn index_autre_version(&self) -> &'static str {
        "index d'une autre version de jdd : relancez un scan pour le recréer"
    }
    fn aucun_index_a_mettre_a_jour(&self) -> &'static str {
        "aucun index à mettre à jour : lancez d'abord un scan complet"
    }
    fn index_autre_version_complet(&self) -> &'static str {
        "index d'une autre version de jdd : relancez un scan complet"
    }
    fn origine_introuvable(&self) -> &'static str {
        "utilisateur d'origine introuvable : lancez le scan privilégié avec sudo, doas ou pkexec"
    }
    fn lecture_compte_impossible(&self) -> &'static str {
        "lecture du compte utilisateur impossible"
    }
    fn compte_origine_introuvable(&self, musl: bool) -> String {
        let mut m = "compte de l'utilisateur d'origine introuvable".to_string();
        if musl {
            m.push_str(
                " (ce binaire, fait pour musl, ne lit que /etc/passwd, et `getent` ne le \
                 connaît pas non plus : pour un compte réseau (LDAP, SSSD), prendre le \
                 binaire glibc)",
            );
        }
        m
    }
    fn origine_root(&self) -> &'static str {
        "l'utilisateur d'origine est root : rien à rendre, lancez sans sudo"
    }
    fn home_introuvable(&self) -> &'static str {
        "dossier personnel introuvable (HOME)"
    }
    fn emplacement_corbeille_inconnu(&self) -> &'static str {
        "emplacement dans la corbeille inconnu"
    }
    fn interface_en_root(&self) -> &'static str {
        "l'interface ne se lance pas en root. Lancez « jdd » sans sudo ; \
             seul « sudo jdd scan --privileged » utilise les droits root, en lecture seule."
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
            AvecDetail::TypeIncorrect => format!("wrong type of value (\"{detail}\")"),
            AvecDetail::SyntaxeToml => format!("incorrect TOML syntax (\"{detail}\")"),
            AvecDetail::CleDeuxFois => format!("key written twice (\"{detail}\")"),
        }
    }
    fn separateur_cause(&self) -> &'static str {
        ": "
    }
    fn ligne_toml(&self, ligne: usize, message: &str) -> String {
        format!("line {ligne}: {message}")
    }
    fn champ_manquant(&self, champ: &str) -> String {
        format!("field \"{champ}\" missing")
    }
    fn champ_inconnu(&self, champ: &str, possibles: Option<&str>) -> String {
        match possibles {
            Some(liste) => format!("unknown field \"{champ}\" (possible: {liste})"),
            None => format!("unknown field \"{champ}\""),
        }
    }
    fn valeur_inconnue(&self, valeur: &str, possibles: Option<&str>) -> String {
        match possibles {
            Some(liste) => format!("unknown value \"{valeur}\" (possible: {liste})"),
            None => format!("unknown value \"{valeur}\""),
        }
    }
    fn ecrit_deux_fois(&self, cle: &str) -> String {
        format!("\"{cle}\" written twice")
    }
    fn sans_dossier_parent(&self, chemin: &Path) -> String {
        format!("{}: no parent folder", chemin.display())
    }
    fn sans_nom(&self, chemin: &Path) -> String {
        format!("{}: no name", chemin.display())
    }
    fn creation_impossible(&self, chemin: &Path) -> String {
        format!("cannot create {}", chemin.display())
    }
    fn ouverture_impossible(&self, chemin: &Path) -> String {
        format!("cannot open {}", chemin.display())
    }
    fn ouverture_vrai_dossier_impossible(&self, chemin: &Path) -> String {
        format!(
            "cannot open {} (it must be a real folder, not a link)",
            chemin.display()
        )
    }
    fn lecture_de(&self, chemin: &Path) -> String {
        format!("reading {}", chemin.display())
    }
    fn lecture_de_impossible(&self, chemin: &Path) -> String {
        format!("cannot read {}", chemin.display())
    }
    fn aucun_parent_existant(&self, chemin: &Path) -> String {
        format!("no existing parent folder for {}", chemin.display())
    }
    fn dossier_temporaire(&self, chemin: &Path) -> String {
        format!("temporary folder {}", chemin.display())
    }
    fn dossier_de_l_index(&self, chemin: &Path) -> String {
        format!("index folder {}", chemin.display())
    }
    fn rendre_impossible(&self, chemin: &Path) -> String {
        format!("cannot give {} back to its owner", chemin.display())
    }
    fn rendre_prive_impossible(&self, chemin: &Path) -> String {
        format!("cannot make {} private", chemin.display())
    }
    fn appartient_a_un_autre(&self, chemin: &Path, proprietaire: u32, attendu: u32) -> String {
        format!(
            "{} belongs to user {proprietaire} instead of {attendu}: index not written",
            chemin.display()
        )
    }
    fn temporaire_index_impossible(&self) -> &'static str {
        "cannot create the temporary index file"
    }
    fn rendre_index_impossible(&self) -> &'static str {
        "cannot give the index back to its owner"
    }
    fn remplacement_index_impossible(&self) -> &'static str {
        "cannot replace the index"
    }
    fn copie_index_impossible(&self) -> &'static str {
        "cannot copy the index"
    }
    fn index_sans_date(&self) -> &'static str {
        "index without a scan date"
    }
    fn dossier_absent_de_l_index(&self, id: i64) -> String {
        format!("folder {id} missing from the index")
    }
    fn aucun_index(&self) -> &'static str {
        "no index: run a scan first (jdd scan)"
    }
    fn index_autre_version(&self) -> &'static str {
        "index from another version of jdd: run a scan again to recreate it"
    }
    fn aucun_index_a_mettre_a_jour(&self) -> &'static str {
        "no index to update: run a full scan first"
    }
    fn index_autre_version_complet(&self) -> &'static str {
        "index from another version of jdd: run a full scan again"
    }
    fn origine_introuvable(&self) -> &'static str {
        "original user not found: run the privileged scan with sudo, doas or pkexec"
    }
    fn lecture_compte_impossible(&self) -> &'static str {
        "cannot read the user account"
    }
    fn compte_origine_introuvable(&self, musl: bool) -> String {
        let mut m = "account of the original user not found".to_string();
        if musl {
            m.push_str(
                " (this musl build only reads /etc/passwd, and `getent` does not know it \
                 either: for a network account (LDAP, SSSD), use the glibc build)",
            );
        }
        m
    }
    fn origine_root(&self) -> &'static str {
        "the original user is root: nothing to give back, run without sudo"
    }
    fn home_introuvable(&self) -> &'static str {
        "home folder not found (HOME)"
    }
    fn emplacement_corbeille_inconnu(&self) -> &'static str {
        "unknown location in the trash"
    }
    fn interface_en_root(&self) -> &'static str {
        "the interface does not run as root. Run \"jdd\" without sudo; \
             only \"sudo jdd scan --privileged\" uses root rights, read-only."
    }
}

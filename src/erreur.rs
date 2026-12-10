//! Les erreurs des bibliothèques et du système, dites en français (AUDIT L3-2).
//!
//! Une erreur du système s'affiche par défaut en anglais
//! (« Permission denied (os error 13) ») ; celles de SQLite et de TOML aussi.
//! C'est souvent la vraie cause d'un échec : ce module la traduit, avec un
//! conseil quand il y en a un d'évident. Les cas rares gardent le texte
//! d'origine entre parenthèses, pour qu'on puisse le chercher.
//!
//! Utilisation : [`io`] pour une `std::io::Error`, [`errno`] pour une erreur
//! de `rustix`, [`chaine`] à la place de `format!("{erreur:#}")` pour une
//! erreur `anyhow` (chaque cause de la chaîne est traduite), [`toml`] pour
//! un fichier TOML mal écrit.

use std::error::Error;
use std::io::{self, ErrorKind};

use rustix::io::Errno;

/// `erreur.fr()` : le texte en français de n'importe quelle erreur traduite
/// ici. Un *trait* ajoute une méthode à des types qui ne sont pas à nous
/// (`std::io::Error`, celles de SQLite…) ; sur un autre type, le compilateur
/// refuse l'appel.
pub trait EnFrancais {
    /// Le texte de l'erreur, en français.
    fn fr(&self) -> String;
}

impl EnFrancais for io::Error {
    fn fr(&self) -> String {
        io(self)
    }
}

impl EnFrancais for Errno {
    fn fr(&self) -> String {
        errno(*self)
    }
}

impl EnFrancais for rusqlite::Error {
    fn fr(&self) -> String {
        sqlite(self)
    }
}

impl EnFrancais for anyhow::Error {
    fn fr(&self) -> String {
        chaine(self)
    }
}

/// Une erreur d'entrée-sortie, en français.
pub fn io(e: &io::Error) -> String {
    match e.raw_os_error() {
        // Une erreur du système : on se fie à son numéro, le même partout
        // sous Linux, plus précis que `kind()`.
        Some(numero) => systeme(Errno::from_raw_os_error(numero), e),
        // Une erreur système enveloppée par une bibliothèque (`tempfile`
        // ajoute « at path … » et perd le numéro) : son genre suffit.
        None => match numero_du_genre(e.kind()) {
            Some(numero) => systeme(numero, e),
            // Une erreur fabriquée par une bibliothèque : son texte est à elle.
            None => match e.kind() {
                ErrorKind::UnexpectedEof => format!("fichier tronqué ({e})"),
                ErrorKind::InvalidData => format!("contenu invalide ({e})"),
                ErrorKind::OutOfMemory => "mémoire insuffisante".into(),
                _ => e.to_string(),
            },
        },
    }
}

/// Le numéro d'erreur système qui correspond à un genre d'erreur, pour les
/// genres traduits par [`systeme`].
fn numero_du_genre(genre: ErrorKind) -> Option<Errno> {
    Some(match genre {
        ErrorKind::PermissionDenied => Errno::ACCESS,
        ErrorKind::NotFound => Errno::NOENT,
        ErrorKind::NotADirectory => Errno::NOTDIR,
        ErrorKind::IsADirectory => Errno::ISDIR,
        ErrorKind::AlreadyExists => Errno::EXIST,
        ErrorKind::DirectoryNotEmpty => Errno::NOTEMPTY,
        ErrorKind::CrossesDevices => Errno::XDEV,
        ErrorKind::ResourceBusy => Errno::BUSY,
        ErrorKind::ExecutableFileBusy => Errno::TXTBSY,
        ErrorKind::ReadOnlyFilesystem => Errno::ROFS,
        ErrorKind::StorageFull => Errno::NOSPC,
        ErrorKind::QuotaExceeded => Errno::DQUOT,
        ErrorKind::FileTooLarge => Errno::FBIG,
        _ => return None,
    })
}

/// Une erreur de `rustix` (appel système direct), en français.
pub fn errno(e: Errno) -> String {
    io(&io::Error::from(e))
}

/// Le texte d'un numéro d'erreur du système. `brute` sert aux cas rares.
fn systeme(numero: Errno, brute: &io::Error) -> String {
    // `match` sur des constantes : `Errno` les compare comme des valeurs.
    let texte = match numero {
        Errno::ACCESS | Errno::PERM => "droits insuffisants",
        Errno::NOENT => "introuvable (déplacé ou supprimé entre-temps ?)",
        Errno::NOTDIR => "un élément du chemin n'est pas un dossier",
        Errno::ISDIR => "c'est un dossier",
        Errno::EXIST => "existe déjà",
        Errno::NOTEMPTY => "dossier non vide",
        Errno::LOOP => "trop de liens symboliques (un lien qui tourne en rond ?)",
        Errno::NAMETOOLONG => "nom trop long pour ce système de fichiers",
        Errno::XDEV => "ce n'est pas le même disque",
        Errno::BUSY => "occupé (en cours d'utilisation ou point de montage)",
        Errno::TXTBSY => "fichier en cours d'utilisation par un programme",
        Errno::ROFS => "système de fichiers en lecture seule",
        Errno::NOSPC => "disque plein : libérez de la place, puis réessayez",
        Errno::DQUOT => "quota de disque dépassé : libérez de la place, puis réessayez",
        Errno::FBIG => "fichier trop gros pour ce système de fichiers",
        Errno::IO => "erreur de lecture ou d'écriture du disque (abîmé ou débranché ?)",
        Errno::NOMEM => "mémoire insuffisante",
        Errno::MFILE | Errno::NFILE => "trop de fichiers ouverts",
        Errno::NXIO | Errno::NODEV => "périphérique absent",
        Errno::NOTTY => "ce n'est pas un terminal",
        Errno::AGAIN => "momentanément indisponible : réessayez",
        Errno::TIMEDOUT => "délai dépassé",
        Errno::NOTSUP => "non pris en charge par ce système de fichiers",
        Errno::STALE => "partage réseau perdu : remontez-le, puis réessayez",
        Errno::NOEXEC => "ce n'est pas un programme exécutable",
        Errno::PIPE => "le programme s'est arrêté en cours de route",
        Errno::INVAL => return format!("demande refusée par le système ({brute})"),
        _ => return format!("erreur du système ({brute})"),
    };
    texte.into()
}

/// Une erreur SQLite (index, journal, historique), en français.
pub fn sqlite(e: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode as C;
    match e {
        rusqlite::Error::SqliteFailure(f, _) => match f.code {
            C::NotADatabase => "fichier abîmé (pas une base SQLite)".into(),
            C::DatabaseCorrupt => "base abîmée".into(),
            C::DatabaseBusy | C::DatabaseLocked => {
                "base occupée (un autre jdd est-il ouvert ?)".into()
            }
            C::ReadOnly => "base en lecture seule".into(),
            C::DiskFull => "disque plein : libérez de la place, puis réessayez".into(),
            C::PermissionDenied => "droits insuffisants".into(),
            C::CannotOpen => {
                "ouverture impossible (dossier absent ou droits insuffisants ?)".into()
            }
            C::SystemIoFailure => {
                "erreur de lecture ou d'écriture du disque (abîmé ou débranché ?)".into()
            }
            _ => format!("erreur SQLite ({e})"),
        },
        _ => format!("erreur SQLite ({e})"),
    }
}

/// La chaîne contient-elle une base SQLite abîmée (ou un fichier qui n'en
/// est pas une) ? Seul ce cas se règle en mettant le fichier de côté.
pub fn base_abimee(e: &anyhow::Error) -> bool {
    use rusqlite::ErrorCode as C;
    e.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<rusqlite::Error>(),
            Some(rusqlite::Error::SqliteFailure(f, _))
                if matches!(f.code, C::NotADatabase | C::DatabaseCorrupt)
        )
    })
}

/// Une erreur `anyhow` avec toutes ses causes, chacune traduite si possible,
/// séparées par « : » (comme `{erreur:#}`, mais en français).
pub fn chaine(e: &anyhow::Error) -> String {
    let mut morceaux = Vec::new();
    for c in e.chain() {
        match traduite(c) {
            // Une cause reconnue est traduite en entier : ce qui la suit dans
            // la chaîne n'est que son détail interne, en anglais (SQLite
            // ajoute par exemple « Error code 26: file is not a database »).
            Some(texte) => {
                morceaux.push(texte);
                break;
            }
            None => morceaux.push(c.to_string()),
        }
    }
    morceaux.join(" : ")
}

/// Une cause de la chaîne, traduite si on reconnaît son type.
fn traduite(e: &(dyn Error + 'static)) -> Option<String> {
    if let Some(e) = e.downcast_ref::<io::Error>() {
        Some(io(e))
    } else if let Some(e) = e.downcast_ref::<Errno>() {
        Some(errno(*e))
    } else if let Some(e) = e.downcast_ref::<rusqlite::Error>() {
        Some(sqlite(e))
    } else {
        e.downcast_ref::<::toml::de::Error>()
            .map(|e| toml_message(e.message()))
    }
}

/// Un fichier TOML mal écrit : « ligne N : … » en français. `texte` est le
/// contenu du fichier, pour retrouver la ligne de l'erreur.
pub fn toml(e: &::toml::de::Error, texte: &str) -> String {
    let message = toml_message(e.message());
    // `span` : la position de l'erreur dans le texte, en octets.
    match e.span() {
        Some(s) => {
            let fin = s.start.min(texte.len());
            // `get` : une position au milieu d'un caractère ne fait pas planter.
            let ligne = texte
                .get(..fin)
                .map_or(1, |avant| avant.lines().count().max(1));
            format!("ligne {ligne} : {message}")
        }
        None => message,
    }
}

/// Les messages courants de `serde` et de TOML, en français ; les autres
/// (fautes de syntaxe, très variées) gardent leur texte entre guillemets.
fn toml_message(message: &str) -> String {
    let message = message.trim();
    // `entre_accents` : ce qui est entre les deux premiers « ` ».
    let entre_accents = |m: &str| m.split('`').nth(1).map(str::to_string);
    let attendus = |m: &str| {
        m.split_once("expected one of ")
            .map(|(_, liste)| liste.replace('`', ""))
    };
    if message.starts_with("missing field")
        && let Some(champ) = entre_accents(message)
    {
        return format!("champ « {champ} » manquant");
    }
    if message.starts_with("unknown field")
        && let Some(champ) = entre_accents(message)
    {
        return match attendus(message) {
            Some(liste) => format!("champ « {champ} » inconnu (possibles : {liste})"),
            None => format!("champ « {champ} » inconnu"),
        };
    }
    if message.starts_with("unknown variant")
        && let Some(valeur) = entre_accents(message)
    {
        return match attendus(message) {
            Some(liste) => format!("valeur « {valeur} » inconnue (possibles : {liste})"),
            None => format!("valeur « {valeur} » inconnue"),
        };
    }
    if message.starts_with("duplicate key") || message.starts_with("duplicate field") {
        return match entre_accents(message) {
            Some(cle) => format!("« {cle} » écrit deux fois"),
            None => format!("clé écrite deux fois (« {message} »)"),
        };
    }
    if message.starts_with("invalid type") {
        return format!("type de valeur incorrect (« {message} »)");
    }
    format!("syntaxe TOML incorrecte (« {message} »)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_erreurs_du_systeme_courantes_sont_en_francais() {
        let droits = io::Error::from_raw_os_error(Errno::ACCESS.raw_os_error());
        let plein = io::Error::from_raw_os_error(Errno::NOSPC.raw_os_error());
        assert_eq!(io(&droits), "droits insuffisants");
        assert!(io(&plein).starts_with("disque plein"));
        assert_eq!(
            errno(Errno::NOTDIR),
            "un élément du chemin n'est pas un dossier"
        );
    }

    #[test]
    fn une_erreur_systeme_enveloppee_par_une_bibliotheque_est_traduite() {
        // Comme `tempfile` : son propre texte, le numéro perdu, le genre gardé.
        let e = io::Error::new(
            ErrorKind::PermissionDenied,
            "Permission denied (os error 13) at path \"/tmp/x\"",
        );
        let plein = io::Error::new(ErrorKind::StorageFull, "No space left on device");

        assert_eq!(
            io(&plein),
            "disque plein : libérez de la place, puis réessayez"
        );
        assert_eq!(io(&e), "droits insuffisants");
    }

    #[test]
    fn une_erreur_rare_garde_son_texte_d_origine() {
        let rare = io::Error::from_raw_os_error(Errno::CONNREFUSED.raw_os_error());
        let texte = io(&rare);
        assert!(texte.starts_with("erreur du système ("), "{texte}");
        assert!(texte.contains("os error"), "{texte}");
    }

    #[test]
    fn une_erreur_de_bibliotheque_garde_son_texte() {
        let e = io::Error::other("réponse inattendue");
        assert_eq!(io(&e), "réponse inattendue");
    }

    #[test]
    fn chaque_cause_d_une_chaine_anyhow_est_traduite() {
        let e = anyhow::Error::new(io::Error::from_raw_os_error(Errno::ROFS.raw_os_error()))
            .context("création de /tmp/x impossible");
        assert_eq!(
            chaine(&e),
            "création de /tmp/x impossible : système de fichiers en lecture seule"
        );
    }

    #[test]
    fn un_fichier_qui_n_est_pas_une_base_est_dit_clairement() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("index.sqlite");
        std::fs::write(&chemin, "pas une base").unwrap();
        let e = rusqlite::Connection::open(&chemin)
            .and_then(|c| {
                c.query_row("SELECT count(*) FROM sqlite_master", [], |l| {
                    l.get::<_, i64>(0)
                })
            })
            .unwrap_err();
        assert!(sqlite(&e).starts_with("fichier abîmé"), "{}", sqlite(&e));
    }

    #[test]
    fn une_base_abimee_est_reconnue_dans_la_chaine() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("journal.sqlite");
        std::fs::write(&chemin, "pas une base").unwrap();
        let abimee = rusqlite::Connection::open(&chemin)
            .and_then(|c| {
                c.query_row("SELECT count(*) FROM sqlite_master", [], |l| {
                    l.get::<_, i64>(0)
                })
            })
            .map_err(|e| anyhow::Error::new(e).context("lecture du journal"))
            .unwrap_err();
        let droits = anyhow::Error::new(io::Error::from_raw_os_error(Errno::ACCESS.raw_os_error()));
        assert!(base_abimee(&abimee));
        // La cause anglaise de SQLite ne suit pas la traduction.
        assert_eq!(
            chaine(&abimee),
            "lecture du journal : fichier abîmé (pas une base SQLite)"
        );
        assert!(!base_abimee(&droits));
    }

    #[test]
    fn un_champ_manquant_est_dit_en_francais_avec_sa_ligne() {
        #[derive(serde::Deserialize, Debug)]
        #[allow(dead_code)]
        struct Regle {
            id: String,
            nom: String,
        }
        let texte = "id = \"x\"\n";
        let e = ::toml::from_str::<Regle>(texte).unwrap_err();
        assert_eq!(toml(&e, texte), "ligne 1 : champ « nom » manquant");
    }

    #[test]
    fn une_faute_de_syntaxe_donne_sa_ligne_et_le_detail_entre_guillemets() {
        let texte = "a = 1\ntheme = \n";
        let e = texte.parse::<::toml::Table>().unwrap_err();
        let message = toml(&e, texte);
        assert!(
            message.starts_with("ligne 2 : syntaxe TOML incorrecte (« "),
            "{message}"
        );
    }

    #[test]
    fn un_champ_inconnu_liste_les_champs_possibles() {
        assert_eq!(
            toml_message("unknown field `nme`, expected one of `id`, `nom`"),
            "champ « nme » inconnu (possibles : id, nom)"
        );
        assert_eq!(
            toml_message("unknown variant `rouge`, expected `a` or `b`"),
            "valeur « rouge » inconnue"
        );
    }
}

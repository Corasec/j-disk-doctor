//! La langue de l'interface (E9-7, D-97) : français ou anglais.
//!
//! Chaque texte affiché est une méthode du trait [`Textes`], écrite une fois
//! par langue ([`fr::Francais`], [`en::Anglais`]). Un texte ajouté au trait
//! sans sa version dans les deux langues **ne compile pas** : aucun texte ne
//! peut rester non traduit par oubli.
//!
//! La langue est choisie au démarrage (réglage « langue », sinon
//! `LC_ALL`, `LC_MESSAGES`, puis `LANG` : `fr…` donne le français, tout le
//! reste l'anglais) et peut changer pendant la session (Réglages). Elle est
//! gardée dans une variable globale : chaque texte la lit au moment d'être
//! écrit, sans qu'il faille la passer de fonction en fonction.
//!
//! ```
//! use j_disk_doctor::textes::{self, Langue};
//! textes::pour_ce_fil(Some(Langue::Anglais));
//! assert_eq!(j_disk_doctor::format::taille(4096), "4.0 KB");
//! textes::pour_ce_fil(None);
//! ```

mod aide;
mod applis;
mod caches;
mod cadre;
mod corbeille;
mod dev;
mod docker;
mod doublons;
mod en;
mod erreur;
mod explorateur;
mod fr;
mod journal;
mod messages;
mod panier;
mod preferences;
mod regles;
mod restauration;
mod scan;
mod snapshot;
mod surveillance;

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

pub use aide::{Aide, Raccourcis};
pub use applis::{BasePaquets, LanceurJeux, TextesApplis};
pub use caches::TextesCaches;
pub use cadre::{Bouton, Cadre, Mot, Titre, Touche};
pub use corbeille::{BoutonCorbeille, TextesCorbeille};
pub use dev::{ColonneGit, TextesDev};
pub use docker::{Proposee, StatutDocker, TextesDocker};
pub use doublons::TextesDoublons;
pub use en::Anglais;
pub use erreur::{AvecDetail, Erreurs, Panne};
pub use explorateur::{Champ, ChampRegle, Exclusion, TextesExplorateur};
pub use fr::Francais;
pub use journal::{FormatsDates, TextesJournal};
pub use messages::Messages;
pub use panier::TextesPanier;
pub use preferences::{Entete, TextesPreferences};
pub use regles::TextesRegles;
pub use restauration::TextesRestauration;
pub use scan::TextesScan;
pub use snapshot::{Partie, TextesSnapshot};
pub use surveillance::TextesSurveillance;

/// Les langues de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Langue {
    Francais,
    Anglais,
}

impl Langue {
    /// Son nom, écrit dans sa propre langue (comme dans tout sélecteur de
    /// langue : on reconnaît la sienne même sans lire l'autre).
    pub fn nom(self) -> &'static str {
        match self {
            Langue::Francais => "français",
            Langue::Anglais => "English",
        }
    }

    fn code(self) -> u8 {
        match self {
            Langue::Francais => 0,
            Langue::Anglais => 1,
        }
    }

    fn depuis_code(code: u8) -> Self {
        if code == 1 {
            Langue::Anglais
        } else {
            Langue::Francais
        }
    }
}

// `AtomicU8` : un nombre que plusieurs fils d'exécution peuvent lire et
// écrire sans verrou (le scan tourne dans un autre fil que l'interface).
// Français par défaut : c'est la langue des tests, qui ne passent pas par
// `main` et ne choisissent donc rien.
static LANGUE: AtomicU8 = AtomicU8::new(0);

// `thread_local!` : une valeur propre à chaque fil. Les tests tournent en
// parallèle, chacun dans son fil : un test en anglais ne doit pas changer
// la langue des autres, d'où cette langue « pour ce fil seulement », qui
// passe avant la globale.
thread_local! {
    static LANGUE_DU_FIL: Cell<Option<Langue>> = const { Cell::new(None) };
}

/// La langue en cours.
pub fn langue() -> Langue {
    LANGUE_DU_FIL
        .with(Cell::get)
        .unwrap_or_else(|| Langue::depuis_code(LANGUE.load(Ordering::Relaxed)))
}

/// Change la langue de tout le programme.
pub fn choisir(langue: Langue) {
    LANGUE.store(langue.code(), Ordering::Relaxed);
}

/// Impose une langue au fil en cours seulement (`None` : revenir à la
/// langue de tout le programme). Pour les tests.
pub fn pour_ce_fil(langue: Option<Langue>) {
    LANGUE_DU_FIL.with(|l| l.set(langue));
}

/// La langue imposée au fil en cours, s'il y en a une : à passer à un
/// fil lancé d'ici ([`pour_ce_fil`]), pour qu'il écrive ses textes dans la
/// même langue. Toujours `None` hors des tests.
pub fn langue_du_fil() -> Option<Langue> {
    LANGUE_DU_FIL.with(Cell::get)
}

/// [`pour_ce_fil`], rétabli tout seul à la fin : la langue reste celle
/// choisie tant que la garde renvoyée existe, même si une assertion échoue
/// (`Drop` s'exécute quand la garde sort de portée). Pour les tests :
/// `let _anglais = textes::pour_ce_test(Langue::Anglais);`.
#[must_use = "la langue revient dès que la garde disparaît"]
pub fn pour_ce_test(langue: Langue) -> GardeLangue {
    pour_ce_fil(Some(langue));
    GardeLangue(())
}

/// Voir [`pour_ce_test`]. Le champ `()` privé : on ne la fabrique qu'avec
/// cette fonction.
pub struct GardeLangue(());

impl Drop for GardeLangue {
    fn drop(&mut self) {
        pour_ce_fil(None);
    }
}

/// La langue d'après les variables du système, dans l'ordre où elles
/// comptent pour les messages : `LC_ALL`, puis `LC_MESSAGES`, puis `LANG`.
/// La première non vide décide : `fr`, `fr_FR.UTF-8`, `fr_CA`… donnent le
/// français ; toute autre langue, `C` ou `POSIX`, l'anglais. Sans aucune
/// variable : anglais.
pub fn detecter(lc_all: Option<&str>, lc_messages: Option<&str>, lang: Option<&str>) -> Langue {
    let valeur = [lc_all, lc_messages, lang]
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty());
    match valeur {
        Some(v) if v == "fr" || v.starts_with("fr_") || v.starts_with("fr.") => Langue::Francais,
        _ => Langue::Anglais,
    }
}

/// [`detecter`] sur les variables du processus.
pub fn detecter_dans_l_environnement() -> Langue {
    let variable = |nom| std::env::var(nom).ok();
    detecter(
        variable("LC_ALL").as_deref(),
        variable("LC_MESSAGES").as_deref(),
        variable("LANG").as_deref(),
    )
}

/// Les textes de la langue en cours.
pub fn t() -> &'static dyn Textes {
    match langue() {
        Langue::Francais => &Francais,
        Langue::Anglais => &Anglais,
    }
}

/// Une ancienneté en jours, déjà arrondie, pour les colonnes et les fiches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    Aujourdhui,
    Hier,
    Jours(i64),
    Mois(i64),
    Ans(i64),
}

/// Le temps écoulé depuis un événement, à la minute près.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ecoule {
    Instant,
    Minutes(i64),
    Heures(i64),
    Jours(i64),
    Mois(i64),
    Ans(i64),
}

/// Tous les textes de l'interface : ceux d'ici (nombres, ligne de commande,
/// langue), plus ceux de chaque domaine, un trait par domaine dans son
/// fichier ([`Cadre`]…). Une méthode par texte ; les paramètres
/// sont ce qui change d'une fois à l'autre (nombre, nom…). Le trait doit
/// être `Sync` pour être lu depuis n'importe quel fil.
///
/// Règle d'écriture : un texte entier par méthode, jamais une phrase
/// recollée par morceaux (l'ordre des mots diffère d'une langue à l'autre).
pub trait Textes:
    Aide
    + TextesApplis
    + Cadre
    + Erreurs
    + Messages
    + TextesCaches
    + TextesCorbeille
    + TextesDev
    + TextesDocker
    + TextesDoublons
    + TextesExplorateur
    + TextesJournal
    + TextesPanier
    + TextesPreferences
    + TextesRegles
    + TextesRestauration
    + TextesScan
    + TextesSnapshot
    + TextesSurveillance
    + Sync
{
    // --- Nombres, tailles, dates ------------------------------------------------

    /// Unités de taille, de l'octet au pétaoctet (binaires : 1 Ko = 1 024 o).
    fn unites_taille(&self) -> [&'static str; 6];
    /// Le séparateur décimal : `,` en français, `.` en anglais.
    fn separateur_decimal(&self) -> char;
    /// Le séparateur des milliers : espace en français, `,` en anglais.
    fn separateur_milliers(&self) -> char;
    /// Le nombre `n` demande-t-il le pluriel ? (français : 2 et plus ;
    /// anglais : tout sauf 1).
    fn est_pluriel(&self, n: u64) -> bool;
    /// Format `strftime` des dates avec l'heure dans les listes (même
    /// largeur dans les deux langues : 16 caractères).
    fn format_date_heure(&self) -> &'static str;
    /// Ancienneté en quelques caractères pour une colonne (7 au plus).
    fn age_court(&self, age: Age) -> String;
    /// Ancienneté dans une phrase : « il y a 3 j », « 3 d ago ».
    fn il_y_a(&self, age: Age) -> String;
    /// Temps écoulé depuis un événement : « il y a 5 min », « 5 min ago ».
    fn depuis(&self, ecoule: Ecoule) -> String;

    // --- Ligne de commande ------------------------------------------------------

    fn cli_a_propos(&self) -> &'static str;
    fn cli_a_propos_long(&self) -> &'static str;
    fn cli_utilisation(&self) -> &'static str;
    fn cli_commandes(&self) -> &'static str;
    fn cli_commande(&self) -> &'static str;
    fn cli_aide(&self) -> &'static str;
    fn cli_version(&self) -> &'static str;
    fn cli_scan_a_propos(&self) -> &'static str;
    fn cli_scan_a_propos_long(&self) -> &'static str;
    /// Le nom du paramètre dans l'aide : `[CHEMIN]`.
    fn cli_scan_nom_chemin(&self) -> &'static str;
    fn cli_scan_chemin(&self) -> &'static str;
    fn cli_scan_privilegie(&self) -> &'static str;
    fn cli_scan_privilegie_long(&self) -> &'static str;
    fn cli_verifier_a_propos(&self) -> &'static str;
    fn cli_verifier_a_propos_long(&self) -> &'static str;
    fn cli_planifier_a_propos(&self) -> &'static str;
    fn cli_planifier_a_propos_long(&self) -> &'static str;
    fn cli_planifier_arreter(&self) -> &'static str;
    fn cli_planifier_etat(&self) -> &'static str;
    fn cli_argument_inconnu(&self, argument: &str) -> String;
    fn cli_sous_commande_inconnue(&self, nom: &str) -> String;
    fn cli_valeur_refusee(&self, argument: &str, valeur: &str) -> String;
    fn cli_nombre_de_valeurs(&self, argument: &str) -> String;
    fn cli_options_incompatibles(&self, argument: &str) -> String;
    fn cli_argument_manquant(&self, argument: &str) -> String;
    fn cli_argument_illisible(&self) -> &'static str;
    fn cli_incorrecte(&self, genre: &str) -> String;
    fn cli_vouliez_vous_dire(&self, proposition: &str) -> String;
    /// « Erreur : {message} » en tête d'une erreur fatale.
    fn erreur(&self, message: &str) -> String;
    /// Erreur de ligne de commande, suivie de l'invitation à lire l'aide.
    fn erreur_ligne_de_commande(&self, message: &str) -> String;

    // --- Réglages ---------------------------------------------------------------

    /// « automatique (English) » : le choix automatique et ce qu'il donne.
    fn langue_automatique(&self, trouvee: Langue) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_langue_vient_de_la_premiere_variable_non_vide() {
        assert_eq!(detecter(None, None, Some("fr_FR.UTF-8")), Langue::Francais);
        assert_eq!(detecter(None, None, Some("en_US.UTF-8")), Langue::Anglais);
        // LC_ALL passe avant tout, LC_MESSAGES avant LANG.
        assert_eq!(
            detecter(Some("C"), Some("fr_FR.UTF-8"), Some("fr_FR.UTF-8")),
            Langue::Anglais
        );
        assert_eq!(
            detecter(None, Some("fr_CA.UTF-8"), Some("C.UTF-8")),
            Langue::Francais
        );
        // Une variable vide ne compte pas.
        assert_eq!(
            detecter(Some(""), None, Some("fr_BE.UTF-8")),
            Langue::Francais
        );
    }

    #[test]
    fn toute_autre_langue_que_le_francais_donne_l_anglais() {
        for valeur in ["de_DE.UTF-8", "C.UTF-8", "POSIX", "C", "es_ES", "frisian"] {
            assert_eq!(
                detecter(None, None, Some(valeur)),
                Langue::Anglais,
                "{valeur}"
            );
        }
        assert_eq!(detecter(None, None, Some("fr")), Langue::Francais);
        assert_eq!(detecter(None, None, None), Langue::Anglais);
    }

    #[test]
    fn la_langue_d_un_fil_ne_touche_pas_les_autres() {
        pour_ce_fil(Some(Langue::Anglais));
        assert_eq!(langue(), Langue::Anglais);
        // Un autre fil voit la langue de tout le programme (français par
        // défaut dans les tests).
        let ailleurs = std::thread::spawn(langue).join().unwrap();
        assert_eq!(ailleurs, Langue::Francais);
        pour_ce_fil(None);
        assert_eq!(langue(), Langue::Francais);
    }

    #[test]
    fn chaque_langue_porte_son_nom() {
        assert_eq!(Langue::Francais.nom(), "français");
        assert_eq!(Langue::Anglais.nom(), "English");
    }
}

//! L'alerte « disque presque plein » (E9-2, D-100).
//!
//! `jdd check` lit l'espace libre de chaque partition locale (comme
//! `df` : un appel `statvfs` par partition, **aucun fichier lu**) et prévient
//! quand l'une d'elles passe sous le seuil :
//!
//! - par une **notification de bureau** (`notify-send` ; sur macOS,
//!   `osascript`, D-105, jamais essayé sur un Mac) ;
//! - sinon (pas de bureau, serveur, `cron`) par un message sur la sortie
//!   d'erreur, que le journal du système garde ;
//! - et, dans tous les cas, au **prochain lancement de l'interface**.
//!
//! Le seuil demande les **deux** conditions à la fois : moins de 10 % libres
//! **et** moins de 5 Go (réglables). Le pourcentage seul alerterait bien
//! trop tôt sur un gros disque (200 Go libres sur 2 To), les Go seuls trop
//! tard sur un petit.
//!
//! Pas d'alerte répétée toutes les heures : une partition est signalée quand
//! elle passe sous le seuil, puis seulement si la place libre a fondu de
//! moitié depuis, ou au plus une fois par jour. Ce qui a été signalé est
//! retenu dans `alertes.tsv`, dans le dossier des données.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::format;
use crate::scan::montages;
use crate::textes::t;

/// Le nom du fichier où sont retenues les alertes envoyées.
pub const FICHIER_ALERTES: &str = "alertes.tsv";
/// Une alerte n'est répétée qu'une fois par jour au plus.
const UN_JOUR: i64 = 24 * 3600;
const GO: u64 = 1024 * 1024 * 1024;

/// Quand une partition est-elle « presque pleine » ?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seuil {
    /// Pourcentage de la capacité, de 1 à 100.
    pub pourcent: u64,
    /// En Go (1 Go = 1 024³ octets).
    pub go: u64,
}

impl Default for Seuil {
    fn default() -> Self {
        Self {
            pourcent: 10,
            go: 5,
        }
    }
}

impl Seuil {
    /// Les deux conditions à la fois : moins de `pourcent` % de la capacité
    /// **et** moins de `go` Go libres. Une capacité nulle (système de
    /// fichiers virtuel, mesure ratée) n'alerte jamais.
    pub fn franchi(&self, libre: u64, capacite: u64) -> bool {
        // `u128` : `capacite × pourcent` ne peut pas déborder.
        capacite > 0
            && u128::from(libre) * 100 < u128::from(capacite) * u128::from(self.pourcent)
            && libre < self.go.saturating_mul(GO)
    }
}

/// L'espace d'une partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Espace {
    pub point: PathBuf,
    /// Disponible pour un utilisateur ordinaire (la colonne « Disponible »
    /// de `df` : sans la réserve de root).
    pub libre: u64,
    pub capacite: u64,
}

impl Espace {
    /// La part libre, en pour cent, arrondie vers le bas.
    pub fn pourcent_libre(&self) -> u64 {
        if self.capacite == 0 {
            return 0;
        }
        u64::try_from(u128::from(self.libre) * 100 / u128::from(self.capacite)).unwrap_or(100)
    }

    /// Le message de l'alerte : titre et corps.
    pub fn alerte(&self) -> (String, String) {
        let point = self.point.display().to_string();
        (
            t().alerte_titre(&point),
            t().alerte_corps(&format::taille(self.libre), self.pourcent_libre()),
        )
    }
}

/// Les partitions à surveiller : celles d'un scan complet (D-20), ou le
/// seul dossier de `JDD_RACINE_SCAN` (essais).
pub fn points_a_surveiller() -> Vec<PathBuf> {
    if let Some(racine) = std::env::var_os("JDD_RACINE_SCAN").filter(|r| !r.is_empty()) {
        return vec![PathBuf::from(racine)];
    }
    let tous = montages::lire().unwrap_or_default();
    let mut selection = montages::selectionner(&tous);
    montages::ecarter_fichiers(&mut selection, montages::est_un_dossier);
    let points: Vec<PathBuf> = selection.a_scanner.into_iter().map(|m| m.point).collect();
    if points.is_empty() {
        vec![PathBuf::from("/")]
    } else {
        points
    }
}

/// Mesure l'espace de chaque point ; un point illisible est sauté.
pub fn mesurer(points: &[PathBuf]) -> Vec<Espace> {
    points
        .iter()
        .filter_map(|point| {
            let s = rustix::fs::statvfs(point.as_path()).ok()?;
            Some(Espace {
                point: point.clone(),
                libre: s.f_bavail.saturating_mul(s.f_frsize),
                capacite: s.f_blocks.saturating_mul(s.f_frsize),
            })
        })
        .collect()
}

/// Les partitions sous le seuil.
pub fn presque_pleines(espaces: &[Espace], seuil: Seuil) -> Vec<Espace> {
    espaces
        .iter()
        .filter(|e| seuil.franchi(e.libre, e.capacite))
        .cloned()
        .collect()
}

/// Le message de l'interface au lancement, s'il y a des partitions sous le
/// seuil : « ⚠ / presque plein : plus que 4,2 Go libres (3 %) », une
/// partition après l'autre.
pub fn message_au_lancement(pleines: &[Espace]) -> Option<String> {
    if pleines.is_empty() {
        return None;
    }
    let parties: Vec<String> = pleines
        .iter()
        .map(|e| {
            t().alerte_lancement(
                &e.point.display().to_string(),
                &format::taille(e.libre),
                e.pourcent_libre(),
            )
        })
        .collect();
    Some(parties.join(" — "))
}

/// Les alertes déjà envoyées : pour chaque partition, la place libre et la
/// date (secondes depuis 1970) de la dernière.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memoire {
    pub alertes: BTreeMap<PathBuf, (u64, i64)>,
}

impl Memoire {
    /// Lit le fichier ; absent ou abîmé : rien de retenu (au pire, une
    /// alerte de trop). Une ligne mal formée est ignorée.
    pub fn lire(chemin: &Path) -> Self {
        let Ok(octets) = std::fs::read(chemin) else {
            return Self::default();
        };
        let mut alertes = BTreeMap::new();
        for ligne in octets.split(|&o| o == b'\n') {
            let mut champs = ligne.splitn(3, |&o| o == b'\t');
            let (Some(date), Some(libre), Some(point)) =
                (champs.next(), champs.next(), champs.next())
            else {
                continue;
            };
            let nombre = |o: &[u8]| std::str::from_utf8(o).ok()?.parse::<i64>().ok();
            if let (Some(date), Some(libre)) = (nombre(date), nombre(libre))
                && !point.is_empty()
            {
                let libre = u64::try_from(libre).unwrap_or(0);
                alertes.insert(
                    PathBuf::from(OsString::from_vec(point.to_vec())),
                    (libre, date),
                );
            }
        }
        Self { alertes }
    }

    /// Écrit le fichier (fichier provisoire puis renommage).
    pub fn ecrire(&self, chemin: &Path) -> std::io::Result<()> {
        let mut contenu = Vec::new();
        for (point, (libre, date)) in &self.alertes {
            contenu.extend_from_slice(format!("{date}\t{libre}\t").as_bytes());
            contenu.extend_from_slice(point.as_os_str().as_bytes());
            contenu.push(b'\n');
        }
        let provisoire = chemin.with_extension("tsv.provisoire");
        std::fs::write(&provisoire, contenu)?;
        std::fs::rename(&provisoire, chemin)
    }
}

/// Qui prévenir, et ce qu'il faut retenir ensuite.
///
/// - Une partition jamais signalée (ou revenue au-dessus du seuil depuis) :
///   alerte.
/// - Déjà signalée : nouvelle alerte si sa place libre a fondu de moitié
///   depuis, ou si la dernière date d'un jour ou plus.
/// - Une partition qui n'est plus sous le seuil est oubliée : si elle y
///   repasse, on prévient de nouveau.
pub fn decider(pleines: &[Espace], memoire: &Memoire, maintenant: i64) -> (Vec<Espace>, Memoire) {
    let mut a_prevenir = Vec::new();
    let mut nouvelle = Memoire::default();
    for espace in pleines {
        let prevenir = match memoire.alertes.get(&espace.point) {
            None => true,
            Some(&(libre_avant, date)) => {
                espace.libre.saturating_mul(2) <= libre_avant || maintenant - date >= UN_JOUR
            }
        };
        let retenu = if prevenir {
            a_prevenir.push(espace.clone());
            (espace.libre, maintenant)
        } else {
            memoire.alertes[&espace.point]
        };
        nouvelle.alertes.insert(espace.point.clone(), retenu);
    }
    (a_prevenir, nouvelle)
}

/// Une notification de bureau, par `notify-send`. `false` : pas de bureau
/// joignable, ou `notify-send` absent (le paquet `libnotify-bin` ou
/// `libnotify`).
pub fn notifier(titre: &str, corps: &str) -> bool {
    let (programme, arguments) = commande_notification(crate::plateforme::ICI, titre, corps);
    let mut commande = Command::new(programme);
    commande.args(arguments);
    matches!(
        crate::externe::interroger(&mut commande, Duration::from_secs(10)),
        Ok(sortie) if sortie.statut.success()
    )
}

/// Le programme et ses arguments. Sur macOS, `osascript` (livré avec le
/// système) : le titre et le texte lui sont donnés **en arguments**, lus
/// par le script (`item 1 of argv`), jamais recopiés dedans : aucun
/// guillemet ne peut en sortir.
fn commande_notification(
    systeme: crate::plateforme::Systeme,
    titre: &str,
    corps: &str,
) -> (&'static str, Vec<String>) {
    match systeme {
        crate::plateforme::Systeme::Linux => (
            "notify-send",
            vec![
                "--app-name=jdd".into(),
                "--icon=drive-harddisk".into(),
                "--urgency=critical".into(),
                "--".into(),
                titre.into(),
                corps.into(),
            ],
        ),
        crate::plateforme::Systeme::Mac => (
            "/usr/bin/osascript",
            vec![
                "-e".into(),
                "on run argv".into(),
                "-e".into(),
                "display notification (item 2 of argv) with title (item 1 of argv)".into(),
                "-e".into(),
                "end run".into(),
                // Le titre est un texte de jdd, qui ne commence jamais par
                // « - » ; après lui, `osascript` ne lit plus d'options.
                titre.into(),
                corps.into(),
            ],
        ),
    }
}

/// `jdd check` : l'espace de chaque partition, et l'alerte s'il le faut.
pub fn verifier() -> anyhow::Result<()> {
    let seuil = seuil_des_preferences();
    let espaces = mesurer(&points_a_surveiller());
    println!(
        "{}",
        t().seuil_alerte(seuil.pourcent, &format::taille(seuil.go.saturating_mul(GO)))
    );
    if espaces.is_empty() {
        println!("{}", t().aucune_partition_mesuree());
    }
    let largeur = espaces
        .iter()
        .map(|e| e.point.display().to_string().chars().count())
        .max()
        .unwrap_or(0);
    for e in &espaces {
        let point = e.point.display().to_string();
        let marge = " ".repeat(largeur.saturating_sub(point.chars().count()));
        println!(
            "  {point}{marge}  {}",
            t().espace_partition(
                &format::taille(e.libre),
                &format::taille(e.capacite),
                e.pourcent_libre(),
                seuil.franchi(e.libre, e.capacite),
            )
        );
    }

    let pleines = presque_pleines(&espaces, seuil);
    let dossier = crate::index::emplacement::destination_utilisateur()?.dossier;
    let fichier = dossier.join(FICHIER_ALERTES);
    let (a_prevenir, memoire) = decider(
        &pleines,
        &Memoire::lire(&fichier),
        crate::format::maintenant(),
    );
    for espace in &a_prevenir {
        let (titre, corps) = espace.alerte();
        if notifier(&titre, &corps) {
            println!(
                "{}",
                t().alerte_envoyee(&espace.point.display().to_string())
            );
        } else {
            eprintln!("{titre} : {corps}");
            eprintln!("{}", t().notification_impossible());
        }
    }
    if a_prevenir.is_empty() && !pleines.is_empty() {
        println!("{}", t().alerte_deja_envoyee());
    }
    // Retenu seulement s'il y a quelque chose à retenir, ou à oublier.
    if !memoire.alertes.is_empty() || fichier.exists() {
        crate::index::emplacement::creer_dossier(&dossier, None)?;
        if let Err(e) = memoire.ecrire(&fichier) {
            eprintln!("{}", t().alertes_non_retenues(&crate::erreur::io(&e)));
        }
    }
    Ok(())
}

/// Le seuil des préférences de l'utilisateur.
pub fn seuil_des_preferences() -> Seuil {
    crate::regles::Environnement::actuel()
        .map(|env| {
            let p =
                crate::preferences::charger(&crate::preferences::chemin(&env.config)).preferences;
            Seuil {
                pourcent: p.alerte_pourcent,
                go: p.alerte_go,
            }
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sur_macos_le_texte_de_la_notification_reste_hors_du_script() {
        use crate::plateforme::Systeme;
        let piege = "Disque \"plein\" » end run";
        let (programme, arguments) = commande_notification(Systeme::Mac, "jdd", piege);
        assert_eq!(programme, "/usr/bin/osascript");
        // Le script ne contient que nos trois lignes fixes.
        let script: Vec<&str> = arguments.chunks(2).take(3).map(|p| p[1].as_str()).collect();
        assert!(script.iter().all(|l| !l.contains("plein")), "{script:?}");
        assert_eq!(arguments[6..], ["jdd", piege]);

        let (programme, arguments) = commande_notification(Systeme::Linux, "jdd", "-x");
        assert_eq!(programme, "notify-send");
        assert_eq!(&arguments[3..], ["--", "jdd", "-x"]);
    }

    fn espace(point: &str, libre_go: u64, capacite_go: u64) -> Espace {
        Espace {
            point: PathBuf::from(point),
            libre: libre_go * GO,
            capacite: capacite_go * GO,
        }
    }

    #[test]
    fn le_seuil_demande_les_deux_conditions_a_la_fois() {
        let seuil = Seuil::default();
        // Gros disque : 200 Go libres sur 2 To font 9,8 %, mais c'est
        // beaucoup de place : pas d'alerte.
        assert!(!seuil.franchi(200 * GO, 2048 * GO));
        // 4 Go libres sur 2 To : alerte.
        assert!(seuil.franchi(4 * GO, 2048 * GO));
        // Petit disque : 4 Go libres sur 20 Go font 20 % : pas d'alerte.
        assert!(!seuil.franchi(4 * GO, 20 * GO));
        // 1 Go sur 20 Go (5 %) : alerte.
        assert!(seuil.franchi(GO, 20 * GO));
    }

    #[test]
    fn une_capacite_nulle_n_alerte_jamais() {
        assert!(!Seuil::default().franchi(0, 0));
    }

    #[test]
    fn le_pourcentage_libre_est_arrondi_vers_le_bas() {
        assert_eq!(espace("/", 3, 100).pourcent_libre(), 3);
        assert_eq!(
            Espace {
                point: "/".into(),
                libre: 199,
                capacite: 1000
            }
            .pourcent_libre(),
            19
        );
        assert_eq!(espace("/", 0, 0).pourcent_libre(), 0);
    }

    #[test]
    fn une_partition_jamais_signalee_est_signalee() {
        let pleines = [espace("/", 4, 500)];
        let (a_prevenir, memoire) = decider(&pleines, &Memoire::default(), 1000);
        assert_eq!(a_prevenir, pleines);
        assert_eq!(memoire.alertes[Path::new("/")], (4 * GO, 1000));
    }

    #[test]
    fn une_heure_plus_tard_sans_changement_pas_de_nouvelle_alerte() {
        let pleines = [espace("/", 4, 500)];
        let (_, memoire) = decider(&pleines, &Memoire::default(), 1000);
        let (a_prevenir, apres) = decider(&pleines, &memoire, 1000 + 3600);
        assert!(a_prevenir.is_empty());
        // La date de la première alerte est gardée : c'est d'elle que court
        // le délai d'un jour.
        assert_eq!(apres, memoire);
    }

    #[test]
    fn une_place_libre_fondue_de_moitie_relance_l_alerte() {
        let (_, memoire) = decider(&[espace("/", 4, 500)], &Memoire::default(), 1000);
        let (a_prevenir, apres) = decider(&[espace("/", 2, 500)], &memoire, 1000 + 3600);
        assert_eq!(a_prevenir.len(), 1);
        assert_eq!(apres.alertes[Path::new("/")], (2 * GO, 1000 + 3600));
    }

    #[test]
    fn un_jour_plus_tard_l_alerte_est_repetee() {
        let pleines = [espace("/", 4, 500)];
        let (_, memoire) = decider(&pleines, &Memoire::default(), 1000);
        let (pas_encore, _) = decider(&pleines, &memoire, 1000 + UN_JOUR - 1);
        assert!(pas_encore.is_empty());
        let (a_prevenir, _) = decider(&pleines, &memoire, 1000 + UN_JOUR);
        assert_eq!(a_prevenir.len(), 1);
    }

    #[test]
    fn une_partition_revenue_au_dessus_du_seuil_est_oubliee_puis_resignalee() {
        let (_, memoire) = decider(&[espace("/", 4, 500)], &Memoire::default(), 1000);
        // Place faite : plus rien sous le seuil, plus rien de retenu.
        let (_, apres) = decider(&[], &memoire, 2000);
        assert!(apres.alertes.is_empty());
        // Elle y repasse : on prévient de nouveau, sans attendre un jour.
        let (a_prevenir, _) = decider(&[espace("/", 4, 500)], &apres, 3000);
        assert_eq!(a_prevenir.len(), 1);
    }

    #[test]
    fn la_memoire_se_relit_telle_qu_ecrite_meme_avec_un_chemin_non_utf8() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join(FICHIER_ALERTES);
        let mut memoire = Memoire::default();
        memoire
            .alertes
            .insert(PathBuf::from("/media/clé usb"), (12, 34));
        memoire.alertes.insert(
            PathBuf::from(OsString::from_vec(b"/mnt/\xff".to_vec())),
            (5, 6),
        );
        memoire.ecrire(&fichier).unwrap();
        assert_eq!(Memoire::lire(&fichier), memoire);
    }

    #[test]
    fn une_memoire_abimee_ou_absente_ne_retient_rien_de_faux() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join(FICHIER_ALERTES);
        assert_eq!(Memoire::lire(&fichier), Memoire::default());
        std::fs::write(&fichier, "n'importe quoi\n12\tdouze\t/\n\n5\t6\t/home\n").unwrap();
        let memoire = Memoire::lire(&fichier);
        assert_eq!(memoire.alertes.len(), 1);
        assert_eq!(memoire.alertes[Path::new("/home")], (6, 5));
    }

    #[test]
    fn le_message_au_lancement_nomme_chaque_partition_presque_pleine() {
        let _francais = crate::textes::pour_ce_test(crate::textes::Langue::Francais);
        assert_eq!(message_au_lancement(&[]), None);
        let message =
            message_au_lancement(&[espace("/", 4, 500), espace("/home", 1, 200)]).unwrap();
        assert!(message.contains("/ presque plein"), "{message}");
        assert!(message.contains("/home presque plein"), "{message}");
        assert!(message.contains("4,0 Go libres"), "{message}");
    }
}

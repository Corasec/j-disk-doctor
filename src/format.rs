//! Mise en forme des nombres, tailles et durées, dans la langue de
//! l'interface (`crate::textes`) : `4,0 Ko` en français, `4.0 KB` en
//! anglais. Les exemples ci-dessous sont en français.

use std::time::Duration;

use crate::textes::{self, Age, Ecoule};

/// Format `strftime` des dates avec l'heure dans les listes (Journal,
/// Corbeille) : `08/12/2026 22:00`, `2026-12-08 22:00` en anglais (voir
/// `crate::date`).
pub fn format_date_heure() -> &'static str {
    textes::t().format_date_heure()
}

/// Une taille lisible : `512 o`, `4,0 Ko`, `1,5 Go`…
///
/// Les unités sont binaires (1 Ko = 1 024 octets), comme `du -h` et `df -h`.
pub fn taille(octets: u64) -> String {
    let unites = textes::t().unites_taille();

    if octets < 1024 {
        return format!("{octets} {}", unites[0]);
    }
    // `as f64` : conversion en nombre à virgule. La perte de précision au-delà
    // de 2^53 octets (8 Po) est sans importance pour un affichage.
    let mut valeur = octets as f64;
    let mut unite = 0;
    while valeur >= 1024.0 && unite < unites.len() - 1 {
        valeur /= 1024.0;
        unite += 1;
    }
    format!("{} {}", decimal(valeur, 1), unites[unite])
}

/// Un entier avec une espace tous les trois chiffres : `2 318 690`
/// (`2,318,690` en anglais).
pub fn nombre(n: u64) -> String {
    let separateur = textes::t().separateur_milliers();
    let chiffres = n.to_string();
    let mut resultat = String::with_capacity(chiffres.len() + chiffres.len() / 3);
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i).is_multiple_of(3) {
            resultat.push(separateur);
        }
        resultat.push(c);
    }
    resultat
}

/// Une durée lisible : `< 1 ms`, `850 ms`, `8,4 s`, `2 min 05 s`.
///
/// Sous la milliseconde, `as_millis` tronque à 0 : « 0 ms » laisserait
/// croire que rien n'a été mesuré (AUDIT V-1), d'où `< 1 ms`.
pub fn duree(d: Duration) -> String {
    let ms = d.as_millis();
    if ms == 0 {
        "< 1 ms".to_string()
    } else if ms < 1000 {
        format!("{ms} ms")
    } else if ms < 60_000 {
        format!("{} s", decimal(d.as_secs_f64(), 1))
    } else {
        let s = d.as_secs();
        format!("{} min {:02} s", s / 60, s % 60)
    }
}

/// Ancienneté lisible d'un événement : `à l'instant`, `il y a 5 min`,
/// `il y a 3 h`, `il y a 2 j`, `il y a 4 mois`, `il y a 2 ans`.
pub fn depuis(secondes: i64) -> String {
    const MINUTE: i64 = 60;
    const HEURE: i64 = 60 * MINUTE;
    const JOUR: i64 = 24 * HEURE;
    const MOIS: i64 = 30 * JOUR;
    const AN: i64 = 365 * JOUR;

    let ecoule = match secondes {
        s if s < MINUTE => Ecoule::Instant,
        s if s < HEURE => Ecoule::Minutes(s / MINUTE),
        s if s < JOUR => Ecoule::Heures(s / HEURE),
        s if s < MOIS => Ecoule::Jours(s / JOUR),
        s if s < AN => Ecoule::Mois(s / MOIS),
        s => Ecoule::Ans(s / AN),
    };
    textes::t().depuis(ecoule)
}

/// Ancienneté en quelques caractères, pour une colonne de tableau :
/// `auj.`, `hier`, `3 j`, `8 mois`, `2 ans`. Une date inconnue (0) donne `—`.
pub fn age_court(date: i64, maintenant: i64) -> String {
    match age(date, maintenant) {
        Some(age) => textes::t().age_court(age),
        None => "—".to_string(),
    }
}

/// L'ancienneté arrondie d'une date ; `None` pour une date inconnue (0).
fn age(date: i64, maintenant: i64) -> Option<Age> {
    const JOUR: i64 = 24 * 60 * 60;
    if date <= 0 {
        return None;
    }
    Some(match maintenant.saturating_sub(date).max(0) / JOUR {
        0 => Age::Aujourdhui,
        1 => Age::Hier,
        j if j < 30 => Age::Jours(j),
        j if j < 365 => Age::Mois(j / 30),
        j => Age::Ans(j / 365),
    })
}

/// Ancienneté courte précédée de « il y a », sauf aujourd'hui et hier :
/// `aujourd'hui`, `hier`, `il y a 3 j`, `il y a 2 ans`.
pub fn il_y_a(date: i64, maintenant: i64) -> String {
    match age(date, maintenant) {
        Some(age) => textes::t().il_y_a(age),
        None => "—".to_string(),
    }
}

/// Un nombre en 5 caractères au plus, pour une colonne : `950`, `9 999`,
/// `12 k`, `184 k`, `2,1 M`.
pub fn nombre_court(n: u64) -> String {
    match n {
        n if n < 10_000 => nombre(n),
        n if n < 1_000_000 => format!("{} k", n / 1_000),
        n => format!("{} M", decimal(n as f64 / 1_000_000.0, 1)),
    }
}

/// Un nom de fichier prêt à afficher : les caractères de contrôle (retour à
/// la ligne, échappements du terminal…) sont remplacés par `�`.
///
/// Un nom de fichier Linux peut contenir presque n'importe quel octet. Écrit
/// tel quel, un nom piégé pourrait brouiller l'écran ou envoyer des commandes
/// au terminal.
pub fn nom_affichable(nom: &str) -> String {
    nom.chars()
        .map(|c| if c.is_control() { '\u{FFFD}' } else { c })
        .collect()
}

/// La part de `partie` dans `total`, en pourcentage arrondi (sans le signe
/// `%`). Une part non nulle mais qui s'arrondirait à 0 s'écrit `< 1`.
pub fn pourcentage(partie: u64, total: u64) -> String {
    if total == 0 {
        return "—".into();
    }
    let valeur = (partie as f64 * 100.0 / total as f64).round() as u64;
    if valeur == 0 && partie > 0 {
        "< 1".into()
    } else {
        nombre(valeur)
    }
}

/// L'heure actuelle en secondes depuis le 1er janvier 1970.
pub fn maintenant() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Secondes écoulées depuis une date (secondes depuis 1970) jusqu'à maintenant.
pub fn secondes_depuis(date: i64) -> i64 {
    maintenant().saturating_sub(date).max(0)
}

/// Un nombre à virgule, avec le séparateur décimal de la langue (virgule
/// en français, point en anglais).
fn decimal(valeur: f64, chiffres_apres_virgule: usize) -> String {
    format!("{valeur:.chiffres_apres_virgule$}")
        .replace('.', &textes::t().separateur_decimal().to_string())
}

/// `/home/ana/.cache/pip` → `~/.cache/pip`.
pub fn abreger(chemin: &std::path::Path, home: Option<&std::path::Path>) -> String {
    match home.and_then(|h| chemin.strip_prefix(h).ok()) {
        Some(reste) if reste.as_os_str().is_empty() => "~".into(),
        Some(reste) => format!("~/{}", reste.display()),
        None => chemin.display().to_string(),
    }
}

/// La marque du pluriel : `"s"` au-delà de 1 en français (0 et 1 sont au
/// singulier), pour tout sauf 1 en anglais.
/// `format!("{n} fichier{}", pluriel(n))`.
pub fn pluriel(n: impl TryInto<u64>) -> &'static str {
    // `TryInto` : accepte `usize`, `u32`, `u64`… ; une valeur négative ou
    // impossible à convertir compte comme un singulier (1).
    if textes::t().est_pluriel(n.try_into().unwrap_or(1)) {
        "s"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn un_pourcentage_minuscule_ne_s_affiche_pas_zero() {
        assert_eq!(pourcentage(1, 3), "33");
        assert_eq!(pourcentage(1, 1_000), "< 1");
        assert_eq!(pourcentage(0, 10), "0");
        assert_eq!(pourcentage(5, 0), "—");
    }

    use super::*;

    #[test]
    fn nombre_court_tient_dans_une_colonne() {
        assert_eq!(nombre_court(6), "6");
        assert_eq!(nombre_court(9_999), "9 999");
        assert_eq!(nombre_court(12_345), "12 k");
        assert_eq!(nombre_court(184_000), "184 k");
        assert_eq!(nombre_court(2_100_000), "2,1 M");
    }

    #[test]
    fn un_nom_avec_des_caracteres_de_controle_est_neutralise() {
        assert_eq!(nom_affichable("photo.jpg"), "photo.jpg");
        assert_eq!(nom_affichable("a\nb"), "a\u{FFFD}b");
        assert_eq!(nom_affichable("\x1b[31mrouge"), "\u{FFFD}[31mrouge");
        assert_eq!(
            nom_affichable("été 日本"),
            "été 日本",
            "les accents restent"
        );
    }

    #[test]
    fn il_y_a_dit_aujourd_hui_et_hier_sans_il_y_a() {
        const JOUR: i64 = 24 * 60 * 60;
        let maintenant = 1_000 * JOUR;
        assert_eq!(il_y_a(maintenant - 60, maintenant), "aujourd'hui");
        assert_eq!(il_y_a(maintenant - JOUR, maintenant), "hier");
        assert_eq!(il_y_a(maintenant - 3 * JOUR, maintenant), "il y a 3 j");
        assert_eq!(il_y_a(0, maintenant), "—");
    }

    #[test]
    fn age_court_tient_en_quelques_caracteres() {
        const J: i64 = 24 * 60 * 60;
        let maintenant = 1_000 * J;
        assert_eq!(age_court(maintenant - 60, maintenant), "auj.");
        assert_eq!(age_court(maintenant - J, maintenant), "hier");
        assert_eq!(age_court(maintenant - 3 * J, maintenant), "3 j");
        assert_eq!(age_court(maintenant - 250 * J, maintenant), "8 mois");
        assert_eq!(age_court(maintenant - 400 * J, maintenant), "1 an");
        assert_eq!(age_court(maintenant - 800 * J, maintenant), "2 ans");
    }

    #[test]
    fn age_court_d_une_date_inconnue_ou_future() {
        assert_eq!(age_court(0, 1_000_000), "—");
        assert_eq!(
            age_court(2_000_000, 1_000_000),
            "auj.",
            "date dans le futur"
        );
    }

    #[test]
    fn les_petites_tailles_restent_en_octets() {
        assert_eq!(taille(0), "0 o");
        assert_eq!(taille(1023), "1023 o");
    }

    #[test]
    fn les_tailles_utilisent_des_unites_binaires_et_une_virgule() {
        assert_eq!(taille(1024), "1,0 Ko");
        assert_eq!(taille(1536), "1,5 Ko");
        assert_eq!(taille(5 * 1024 * 1024 * 1024), "5,0 Go");
    }

    #[test]
    fn les_tres_grandes_tailles_ne_depassent_pas_le_petaoctet() {
        assert_eq!(taille(u64::MAX), "16384,0 Po");
    }

    #[test]
    fn les_nombres_sont_groupes_par_trois() {
        assert_eq!(nombre(0), "0");
        assert_eq!(nombre(999), "999");
        assert_eq!(nombre(1000), "1 000");
        assert_eq!(nombre(2_318_690), "2 318 690");
    }

    #[test]
    fn l_anciennete_choisit_l_unite_adaptee() {
        assert_eq!(depuis(5), "à l'instant");
        assert_eq!(depuis(5 * 60), "il y a 5 min");
        assert_eq!(depuis(3 * 3600), "il y a 3 h");
        assert_eq!(depuis(2 * 86_400), "il y a 2 j");
        assert_eq!(depuis(120 * 86_400), "il y a 4 mois");
        assert_eq!(depuis(400 * 86_400), "il y a 1 an");
        assert_eq!(depuis(800 * 86_400), "il y a 2 ans");
    }

    #[test]
    fn une_date_dans_le_futur_compte_comme_maintenant() {
        assert_eq!(secondes_depuis(i64::MAX), 0);
    }

    #[test]
    fn les_durees_choisissent_l_unite_adaptee() {
        assert_eq!(duree(Duration::from_micros(400)), "< 1 ms");
        assert_eq!(duree(Duration::ZERO), "< 1 ms");
        assert_eq!(duree(Duration::from_millis(1)), "1 ms");
        assert_eq!(duree(Duration::from_millis(850)), "850 ms");
        assert_eq!(duree(Duration::from_millis(8_420)), "8,4 s");
        assert_eq!(duree(Duration::from_secs(125)), "2 min 05 s");
    }

    #[test]
    fn en_anglais_les_tailles_ont_un_point_et_les_unites_anglaises() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!(taille(512), "512 B");
        assert_eq!(taille(1536), "1.5 KB");
        assert_eq!(taille(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn en_anglais_les_milliers_sont_separes_par_une_virgule() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!(nombre(999), "999");
        assert_eq!(nombre(2_318_690), "2,318,690");
        assert_eq!(nombre_court(2_100_000), "2.1 M");
        assert_eq!(duree(Duration::from_millis(8_420)), "8.4 s");
    }

    #[test]
    fn en_anglais_les_anciennetes_sont_traduites() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        const JOUR: i64 = 86_400;
        let maintenant = 1_000 * JOUR;
        assert_eq!(depuis(5), "just now");
        assert_eq!(depuis(5 * 60), "5 min ago");
        assert_eq!(depuis(120 * JOUR), "4 months ago");
        assert_eq!(depuis(400 * JOUR), "1 year ago");
        assert_eq!(age_court(maintenant, maintenant), "today");
        assert_eq!(age_court(maintenant - 3 * JOUR, maintenant), "3 d");
        assert_eq!(age_court(maintenant - 800 * JOUR, maintenant), "2 yr");
        assert_eq!(il_y_a(maintenant - JOUR, maintenant), "yesterday");
        assert_eq!(il_y_a(maintenant - 3 * JOUR, maintenant), "3 d ago");
        assert_eq!(il_y_a(0, maintenant), "—");
    }

    #[test]
    fn le_pluriel_suit_la_regle_de_chaque_langue() {
        // Français : 0 et 1 au singulier.
        assert_eq!((pluriel(0), pluriel(1), pluriel(2)), ("", "", "s"));
        // Anglais : tout sauf 1 au pluriel (« 0 files »).
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!((pluriel(0), pluriel(1), pluriel(2)), ("s", "", "s"));
    }

    #[test]
    fn l_anciennete_courte_tient_dans_sa_colonne_dans_les_deux_langues() {
        // Les colonnes « âge » sont larges de 7 caractères.
        const JOUR: i64 = 86_400;
        let maintenant = 100_000 * JOUR;
        for langue in [
            crate::textes::Langue::Francais,
            crate::textes::Langue::Anglais,
        ] {
            crate::textes::pour_ce_fil(Some(langue));
            for jours in 0..20_000 {
                let texte = age_court(maintenant - jours * JOUR, maintenant);
                assert!(texte.chars().count() <= 7, "{langue:?} {jours} j : {texte}");
            }
        }
        crate::textes::pour_ce_fil(None);
    }

    #[test]
    fn les_dates_ont_la_meme_largeur_dans_les_deux_langues() {
        let francais = crate::date::ecrire(1_765_000_000, format_date_heure());
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let anglais = crate::date::ecrire(1_765_000_000, format_date_heure());
        assert_eq!(francais.chars().count(), anglais.chars().count());
        assert!(anglais.starts_with("2025-12-"), "{anglais}");
    }
}

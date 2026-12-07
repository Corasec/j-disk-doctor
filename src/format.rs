//! Mise en forme des nombres, tailles et durées, à la française.

use std::time::Duration;

/// Une taille lisible : `512 o`, `4,0 Ko`, `1,5 Go`…
///
/// Les unités sont binaires (1 Ko = 1 024 octets), comme `du -h` et `df -h`.
pub fn taille(octets: u64) -> String {
    const UNITES: [&str; 6] = ["o", "Ko", "Mo", "Go", "To", "Po"];

    if octets < 1024 {
        return format!("{octets} o");
    }
    // `as f64` : conversion en nombre à virgule. La perte de précision au-delà
    // de 2^53 octets (8 Po) est sans importance pour un affichage.
    let mut valeur = octets as f64;
    let mut unite = 0;
    while valeur >= 1024.0 && unite < UNITES.len() - 1 {
        valeur /= 1024.0;
        unite += 1;
    }
    format!("{} {}", decimal(valeur, 1), UNITES[unite])
}

/// Un entier avec une espace tous les trois chiffres : `2 318 690`.
pub fn nombre(n: u64) -> String {
    let chiffres = n.to_string();
    let mut resultat = String::with_capacity(chiffres.len() + chiffres.len() / 3);
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i).is_multiple_of(3) {
            resultat.push(' ');
        }
        resultat.push(c);
    }
    resultat
}

/// Une durée lisible : `850 ms`, `8,4 s`, `2 min 05 s`.
pub fn duree(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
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

    match secondes {
        s if s < MINUTE => "à l'instant".to_string(),
        s if s < HEURE => format!("il y a {} min", s / MINUTE),
        s if s < JOUR => format!("il y a {} h", s / HEURE),
        s if s < MOIS => format!("il y a {} j", s / JOUR),
        s if s < AN => format!("il y a {} mois", s / MOIS),
        s => {
            let ans = s / AN;
            format!("il y a {ans} an{}", if ans > 1 { "s" } else { "" })
        }
    }
}

/// Secondes écoulées depuis une date (secondes depuis 1970) jusqu'à maintenant.
pub fn secondes_depuis(date: i64) -> i64 {
    let maintenant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    maintenant.saturating_sub(date).max(0)
}

/// Un nombre à virgule avec une virgule (et non un point) comme séparateur.
fn decimal(valeur: f64, chiffres_apres_virgule: usize) -> String {
    format!("{valeur:.chiffres_apres_virgule$}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(duree(Duration::from_millis(850)), "850 ms");
        assert_eq!(duree(Duration::from_millis(8_420)), "8,4 s");
        assert_eq!(duree(Duration::from_secs(125)), "2 min 05 s");
    }
}

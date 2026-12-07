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
    fn les_durees_choisissent_l_unite_adaptee() {
        assert_eq!(duree(Duration::from_millis(850)), "850 ms");
        assert_eq!(duree(Duration::from_millis(8_420)), "8,4 s");
        assert_eq!(duree(Duration::from_secs(125)), "2 min 05 s");
    }
}

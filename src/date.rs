//! Dates à l'heure locale de la machine : Journal, Évolution, corbeille,
//! Docker. Tout passe par ce module, avec `jiff` (AUDIT L7-2 : il remplace
//! `chrono`, qui n'est plus maintenu).
//!
//! Le fuseau horaire est celui du système : la variable `TZ` si elle est
//! définie (nom comme `Europe/Paris`, ou règle POSIX comme `CET-1CEST…`),
//! sinon `/etc/localtime`. `jiff` le lit une fois et le garde en mémoire.
//! S'il est introuvable, les dates sont en temps universel (UTC).
//!
//! Les formats suivent `strftime` : `%d/%m/%Y %H:%M` → `08/12/2026 22:00`.

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// Format des dates des fichiers `.trashinfo` (spécification freedesktop :
/// heure locale, sans fuseau) : `2026-12-08T22:00:00`.
const FORMAT_TRASHINFO: &str = "%Y-%m-%dT%H:%M:%S";

/// Le moment `secondes` (depuis le 1er janvier 1970, temps universel) dans
/// le fuseau `fuseau`. `None` hors des limites de `jiff` (années -9999 à
/// 9999) : une date absurde lue dans un fichier ne fait pas planter.
pub fn dans(secondes: i64, fuseau: &TimeZone) -> Option<ZonedDateTime> {
    Timestamp::from_second(secondes)
        .ok()
        .map(|t| t.to_zoned_datetime(fuseau.clone()))
}

/// Le moment `secondes` à l'heure locale de la machine.
pub fn locale(secondes: i64) -> Option<ZonedDateTime> {
    dans(secondes, &TimeZone::system())
}

/// `secondes` écrit à l'heure locale selon `format` ; texte vide si la date
/// est hors limites.
pub fn ecrire(secondes: i64, format: &str) -> String {
    locale(secondes)
        .map(|d| d.strftime(format).to_string())
        .unwrap_or_default()
}

/// L'année de `secondes` à l'heure locale.
pub fn annee(secondes: i64) -> Option<i16> {
    locale(secondes).map(|d| d.year())
}

/// Maintenant, à l'heure locale, au format des fichiers `.trashinfo`.
pub fn maintenant_trashinfo() -> String {
    ZonedDateTime::now().strftime(FORMAT_TRASHINFO).to_string()
}

/// Une date de fichier `.trashinfo` réécrite selon `format`. `None` si elle
/// n'a pas la forme attendue (fichier écrit par un autre outil, abîmé…).
pub fn trashinfo(texte: &str, format: &str) -> Option<String> {
    DateTime::strptime(FORMAT_TRASHINFO, texte)
        .ok()
        .map(|d| d.strftime(format).to_string())
}

/// Une date du calendrier (année, mois, jour, heure, minute, seconde) lue en
/// temps universel, en secondes depuis 1970. `None` si elle n'existe pas
/// (31 février, 25 h…).
pub fn secondes_utc(
    annee: i64,
    mois: u32,
    jour: u32,
    heure: u32,
    minute: u32,
    seconde: u32,
) -> Option<i64> {
    let petit = |n: u32| i8::try_from(n).ok();
    let date = DateTime::new(
        i16::try_from(annee).ok()?,
        petit(mois)?,
        petit(jour)?,
        petit(heure)?,
        petit(minute)?,
        petit(seconde)?,
        0,
    )
    .ok()?;
    date.to_zoned_datetime(TimeZone::UTC)
        .ok()
        .map(|d| d.timestamp().as_second())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'heure de Paris écrite en règle POSIX, pour ne pas dépendre de la
    /// base des fuseaux installée : UTC+1 l'hiver, UTC+2 l'été.
    fn paris() -> TimeZone {
        TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap()
    }

    #[test]
    fn une_date_s_ecrit_dans_son_fuseau_heure_d_ete_comprise() {
        // 1er janvier 2026 à 12:00 UTC : 13:00 à Paris (heure d'hiver).
        let hiver = dans(1_767_268_800, &paris()).unwrap();
        assert_eq!(
            hiver.strftime("%d/%m/%Y %H:%M").to_string(),
            "01/01/2026 13:00"
        );
        // 1er juillet 2026 à 12:00 UTC : 14:00 à Paris (heure d'été).
        let ete = dans(1_782_907_200, &paris()).unwrap();
        assert_eq!(
            ete.strftime("%d/%m/%Y %H:%M").to_string(),
            "01/07/2026 14:00"
        );
        // Le 31 décembre à 23:30 UTC est déjà l'année suivante à Paris.
        let nouvel_an = dans(1_767_223_800, &paris()).unwrap();
        assert_eq!(nouvel_an.year(), 2026);
    }

    #[test]
    fn une_date_hors_limites_donne_un_texte_vide_sans_planter() {
        assert_eq!(ecrire(i64::MAX, "%Y"), "");
        assert_eq!(ecrire(i64::MIN, "%Y"), "");
        assert_eq!(annee(i64::MAX), None);
    }

    #[test]
    fn la_date_d_un_trashinfo_est_relue_ou_refusee() {
        assert_eq!(
            trashinfo("2026-12-08T22:00:00", "%d/%m/%Y %H:%M").as_deref(),
            Some("08/12/2026 22:00")
        );
        assert_eq!(trashinfo("hier soir", "%d/%m/%Y"), None);
        assert_eq!(trashinfo("2026-02-30T10:00:00", "%d/%m/%Y"), None);
        // Ce que l'outil écrit, il sait le relire.
        assert!(trashinfo(&maintenant_trashinfo(), "%Y").is_some());
    }

    #[test]
    fn une_date_du_calendrier_devient_des_secondes_si_elle_existe() {
        assert_eq!(secondes_utc(1970, 1, 1, 0, 0, 0), Some(0));
        assert_eq!(secondes_utc(2026, 1, 1, 12, 0, 0), Some(1_767_268_800));
        assert_eq!(secondes_utc(2026, 2, 30, 0, 0, 0), None);
        assert_eq!(secondes_utc(2026, 1, 1, 25, 0, 0), None);
        assert_eq!(secondes_utc(2026, 300, 1, 0, 0, 0), None);
        assert_eq!(secondes_utc(100_000, 1, 1, 0, 0, 0), None);
    }

    /// Le fuseau de la machine est bien suivi : ce test se relance lui-même
    /// dans un processus à part, avec `TZ` fixée (changer `TZ` dans le
    /// processus des tests gênerait les autres tests, qui tournent en
    /// parallèle), et vérifie l'heure qu'y donne `ecrire`.
    #[test]
    fn l_heure_locale_suit_le_fuseau_de_la_machine() {
        const ENFANT: &str = "JDD_TEST_FUSEAU_ENFANT";
        if std::env::var_os(ENFANT).is_some() {
            // Dans le processus relancé : TZ vaut UTC-3, puis UTC+5:30.
            let attendu = std::env::var(ENFANT).unwrap();
            assert_eq!(ecrire(1_767_268_800, "%d/%m %H:%M"), attendu);
            return;
        }
        for (tz, attendu) in [("ART3", "01/01 09:00"), ("IST-5:30", "01/01 17:30")] {
            let sortie = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "date::tests::l_heure_locale_suit_le_fuseau_de_la_machine",
                    "--nocapture",
                ])
                .env("TZ", tz)
                .env(ENFANT, attendu)
                .output()
                .unwrap();
            let texte = String::from_utf8_lossy(&sortie.stdout);
            assert!(sortie.status.success(), "TZ={tz} : {texte}");
            // Le test a bien tourné dans l'enfant (et pas « 0 tests »).
            assert!(texte.contains("1 passed"), "TZ={tz} : {texte}");
        }
    }
}

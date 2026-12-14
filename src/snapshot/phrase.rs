//! La saisie de la phrase de passe de `jdd snapshot --secrets`, dans le
//! terminal, sans l'afficher (comme `sudo` ou `ssh`).
//!
//! Elle se lit sur `/dev/tty`, le terminal de la session, même si l'entrée
//! ou la sortie de `jdd` sont redirigées ; jamais en argument (elle
//! resterait dans l'historique du shell et dans la liste des processus).
//!
//! Le terminal passe en mode « brut » pendant la saisie : sans écho, octet
//! par octet, et sans signaux (Ctrl+C arrive comme un octet, que l'on
//! traite : le terminal est toujours rendu dans son état d'avant, même si
//! l'on abandonne). L'édition de la ligne (effacement, Ctrl+U) est faite
//! ici, par [`Ligne`], testée sans terminal.

use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::os::fd::AsFd;

use age::secrecy::SecretString;
use age::secrecy::zeroize::Zeroizing;

use super::secrets::LONGUEUR_MIN;

/// Ce que devient la saisie après un octet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etat {
    EnCours,
    /// Entrée.
    Finie,
    /// Ctrl+C, ou Ctrl+D sur une ligne vide.
    Abandonnee,
}

/// Une ligne en cours de saisie, effacée de la mémoire à sa destruction.
#[derive(Default)]
pub struct Ligne {
    octets: Zeroizing<Vec<u8>>,
    /// Dans une séquence d'échappement (flèches, touches de fonction) :
    /// `1` après Échap, `2` après `Échap [`, jusqu'à sa lettre finale.
    echappement: u8,
}

impl Ligne {
    /// Traite un octet tapé.
    pub fn taper(&mut self, octet: u8) -> Etat {
        match self.echappement {
            1 => {
                self.echappement = if octet == b'[' || octet == b'O' { 2 } else { 0 };
                return Etat::EnCours;
            }
            2 => {
                // Les paramètres sont des chiffres et `;` ; le reste termine.
                if !(octet.is_ascii_digit() || octet == b';') {
                    self.echappement = 0;
                }
                return Etat::EnCours;
            }
            _ => {}
        }
        match octet {
            b'\r' | b'\n' => return Etat::Finie,
            0x03 => return Etat::Abandonnee,
            0x04 if self.octets.is_empty() => return Etat::Abandonnee,
            0x1b => self.echappement = 1,
            // Retour arrière : un caractère entier, même accentué (en UTF-8,
            // les octets de suite commencent par les bits `10`).
            0x7f | 0x08 => {
                while let Some(o) = self.octets.pop() {
                    if o & 0b1100_0000 != 0b1000_0000 {
                        break;
                    }
                }
            }
            // Ctrl+U : tout effacer.
            0x15 => self.octets.clear(),
            o if o < 0x20 => {}
            o => self.octets.push(o),
        }
        Etat::EnCours
    }

    /// Le texte tapé ; `None` s'il n'est pas de l'UTF-8.
    pub fn texte(&self) -> Option<SecretString> {
        std::str::from_utf8(&self.octets)
            .ok()
            .map(|t| SecretString::from(t.to_string()))
    }
}

/// Le nombre de caractères d'une phrase (pas d'octets : « é » compte pour
/// un).
pub fn longueur(phrase: &SecretString) -> usize {
    use age::secrecy::ExposeSecret;
    phrase.expose_secret().chars().count()
}

/// Pourquoi la saisie n'a pas donné de phrase.
#[derive(Debug)]
pub enum Refus {
    /// Pas de terminal (`jdd` lancé par une tâche planifiée, un script…).
    SansTerminal,
    Abandon,
    /// Trois essais sans succès.
    Essais,
    Io(io::Error),
}

impl From<io::Error> for Refus {
    fn from(e: io::Error) -> Self {
        Refus::Io(e)
    }
}

/// Rend au terminal ses réglages quand elle est détruite, quoi qu'il
/// arrive (retour normal, erreur, `?`).
struct Garde<'a, F: AsFd> {
    terminal: &'a F,
    avant: rustix::termios::Termios,
}

impl<F: AsFd> Drop for Garde<'_, F> {
    fn drop(&mut self) {
        let _ = rustix::termios::tcsetattr(
            self.terminal,
            rustix::termios::OptionalActions::Now,
            &self.avant,
        );
    }
}

/// Lit une ligne sans écho.
fn lire_ligne(terminal: &mut std::fs::File, invite: &str) -> Result<Ligne, Refus> {
    use rustix::termios::{LocalModes, OptionalActions, SpecialCodeIndex, tcgetattr, tcsetattr};
    terminal.write_all(invite.as_bytes())?;
    terminal.flush()?;
    let avant = tcgetattr(&*terminal).map_err(io::Error::from)?;
    let mut brut = avant.clone();
    brut.local_modes
        .remove(LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG);
    brut.special_codes[SpecialCodeIndex::VMIN] = 1;
    brut.special_codes[SpecialCodeIndex::VTIME] = 0;
    tcsetattr(&*terminal, OptionalActions::Now, &brut).map_err(io::Error::from)?;
    let garde = Garde {
        terminal: &*terminal,
        avant,
    };
    let mut ligne = Ligne::default();
    let mut octet = [0u8; 1];
    let etat = loop {
        // `&*garde.terminal` : on lit par la référence gardée (le fichier
        // est emprunté par la garde jusqu'à la fin de la boucle).
        match (&*garde.terminal).read(&mut octet) {
            // Terminal fermé : comme un abandon.
            Ok(0) => break Etat::Abandonnee,
            Ok(_) => match ligne.taper(octet[0]) {
                Etat::EnCours => {}
                fini => break fini,
            },
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Refus::Io(e)),
        }
    };
    drop(garde);
    // L'Entrée n'a pas été affichée : on passe à la ligne.
    terminal.write_all(b"\n")?;
    match etat {
        Etat::Finie => Ok(ligne),
        _ => Err(Refus::Abandon),
    }
}

/// Demande la phrase d'un snapshot à ouvrir (`jdd restore`) : une seule
/// saisie, sans confirmation ; c'est le déchiffrement qui dira si elle est
/// bonne.
pub fn demander_pour_ouvrir() -> Result<SecretString, Refus> {
    let t = crate::textes::t();
    let mut terminal = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|_| Refus::SansTerminal)?;
    if !rustix::termios::isatty(&terminal) {
        return Err(Refus::SansTerminal);
    }
    let ligne = lire_ligne(&mut terminal, t.phrase_invite())?;
    ligne.texte().ok_or(Refus::Abandon)
}

/// Demande la phrase de passe deux fois ; trois essais.
pub fn demander() -> Result<SecretString, Refus> {
    use age::secrecy::ExposeSecret;
    let t = crate::textes::t();
    let mut terminal = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|_| Refus::SansTerminal)?;
    if !rustix::termios::isatty(&terminal) {
        return Err(Refus::SansTerminal);
    }
    writeln!(terminal, "{}", t.phrase_explication(LONGUEUR_MIN))?;
    for _ in 0..3 {
        let premiere = lire_ligne(&mut terminal, t.phrase_invite())?;
        let Some(premiere) = premiere.texte() else {
            writeln!(terminal, "{}", t.phrase_non_utf8())?;
            continue;
        };
        if longueur(&premiere) < LONGUEUR_MIN {
            writeln!(terminal, "{}", t.phrase_trop_courte(LONGUEUR_MIN))?;
            continue;
        }
        let seconde = lire_ligne(&mut terminal, t.phrase_confirmation())?;
        match seconde.texte() {
            Some(s) if s.expose_secret() == premiere.expose_secret() => return Ok(premiere),
            _ => writeln!(terminal, "{}", t.phrase_differentes())?,
        }
    }
    Err(Refus::Essais)
}

#[cfg(test)]
mod tests {
    use super::*;
    use age::secrecy::ExposeSecret;

    fn saisir(octets: &[u8]) -> (Etat, String) {
        let mut ligne = Ligne::default();
        let mut etat = Etat::EnCours;
        for &o in octets {
            etat = ligne.taper(o);
            if etat != Etat::EnCours {
                break;
            }
        }
        let texte = ligne
            .texte()
            .map(|t| t.expose_secret().to_string())
            .unwrap_or_default();
        (etat, texte)
    }

    #[test]
    fn entree_termine_la_phrase() {
        assert_eq!(
            saisir(b"cheval agrafe\r"),
            (Etat::Finie, "cheval agrafe".into())
        );
        assert_eq!(saisir(b"abc\n"), (Etat::Finie, "abc".into()));
    }

    #[test]
    fn retour_arriere_efface_un_caractere_entier_meme_accentue() {
        assert_eq!(saisir(b"abc\x7f\r"), (Etat::Finie, "ab".into()));
        assert_eq!(saisir("aé\x7f\r".as_bytes()), (Etat::Finie, "a".into()));
        assert_eq!(saisir(b"\x08\x08a\r"), (Etat::Finie, "a".into()));
    }

    #[test]
    fn ctrl_u_efface_tout() {
        assert_eq!(saisir(b"faux\x15vrai\r"), (Etat::Finie, "vrai".into()));
    }

    #[test]
    fn ctrl_c_abandonne_ctrl_d_seulement_sur_une_ligne_vide() {
        assert_eq!(saisir(b"abc\x03").0, Etat::Abandonnee);
        assert_eq!(saisir(b"\x04").0, Etat::Abandonnee);
        assert_eq!(saisir(b"a\x04b\r"), (Etat::Finie, "ab".into()));
    }

    #[test]
    fn les_fleches_et_les_touches_de_controle_sont_ignorees() {
        // Flèche gauche (`Échap [ D`), Suppr (`Échap [ 3 ~`), Tab.
        assert_eq!(
            saisir(b"ab\x1b[D\x1b[3~c\td\r"),
            (Etat::Finie, "abcd".into())
        );
    }

    #[test]
    fn la_longueur_compte_les_caracteres() {
        assert_eq!(longueur(&SecretString::from("éèàç".to_string())), 4);
    }
}

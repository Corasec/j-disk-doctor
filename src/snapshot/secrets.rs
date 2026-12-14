//! Les secrets du snapshot (`jdd snapshot --secrets`, D-16,
//! docs/SNAPSHOT.md) : chiffrés par une phrase de passe dans `secrets.age`,
//! au format [age](https://age-encryption.org), que l'outil `age` seul
//! ouvre aussi (`age -d secrets.age | tar xzf -`).
//!
//! Le chiffrement lui-même est celui de la crate `age`, l'implémentation de
//! référence en Rust : rien n'est assemblé ici. Ce module choisit le
//! réglage (le coût de scrypt) et garde les données en clair dans des
//! tampons effacés après usage.
//!
//! Notion Rust : `Zeroizing<Vec<u8>>` est un `Vec<u8>` qui écrit des zéros
//! sur ses octets quand il est détruit (trait `Drop`) : une clé SSH en
//! clair ne traîne pas dans la mémoire libérée.

use std::io::{self, Write};

use age::secrecy::SecretString;
use age::secrecy::zeroize::Zeroizing;
use serde::{Deserialize, Serialize};

use super::Fichier;

/// Le nom du fichier chiffré dans l'archive.
pub const NOM: &str = "secrets.age";

/// La liste des secrets, à l'intérieur de `secrets.age` : leurs noms et
/// leurs empreintes ne sont pas dans le `manifeste.toml` en clair (une
/// empreinte d'un mot de passe court permettrait de le deviner).
pub const LISTE: &str = "manifeste-secrets.toml";

/// Le coût de scrypt, `N = 2^18` : celui de l'outil `age` officiel. Environ
/// une seconde et 256 Mo de mémoire pour chaque essai de phrase de passe,
/// sur toutes les machines (un réglage mesuré sur la machine rapide qui
/// chiffre ralentirait trop une petite machine qui déchiffre).
pub const COUT: u8 = 18;

/// Le coût le plus élevé accepté au déchiffrement (celui de l'outil `age`) :
/// au-delà, un fichier piégé ferait travailler des heures.
pub const COUT_MAX: u8 = 22;

/// La longueur minimale d'une phrase de passe, en caractères.
pub const LONGUEUR_MIN: usize = 8;

/// Ce qu'il faut pour chiffrer.
pub struct Chiffrement {
    pub phrase: SecretString,
    /// Le coût de scrypt (`COUT` ; plus bas dans les tests, pour aller vite).
    pub cout: u8,
}

impl Chiffrement {
    pub fn nouveau(phrase: SecretString) -> Self {
        Chiffrement { phrase, cout: COUT }
    }
}

/// Le contenu de `manifeste-secrets.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ListeSecrets {
    pub fichiers: Vec<Fichier>,
}

/// Chiffre `clair` par la phrase de passe.
pub fn chiffrer(clair: &[u8], chiffrement: &Chiffrement) -> io::Result<Vec<u8>> {
    let mut destinataire = age::scrypt::Recipient::new(chiffrement.phrase.clone());
    destinataire.set_work_factor(chiffrement.cout);
    // `as _` : la référence devient un `&dyn age::Recipient` (objet trait),
    // le type qu'attend `with_recipients`.
    let chiffreur = age::Encryptor::with_recipients(std::iter::once(&destinataire as _))
        .map_err(io::Error::other)?;
    let mut chiffre = Vec::with_capacity(clair.len() + 512);
    let mut flux = chiffreur.wrap_output(&mut chiffre)?;
    flux.write_all(clair)?;
    flux.finish()?;
    Ok(chiffre)
}

/// Pourquoi le déchiffrement a échoué.
#[derive(Debug)]
pub enum EchecDechiffrement {
    /// Mauvaise phrase de passe (ou fichier chiffré autrement).
    Phrase,
    /// Fichier abîmé ou qui n'est pas au format age.
    Abime(String),
}

/// Déchiffre un `secrets.age` (la restauration, et les tests).
pub fn dechiffrer(
    chiffre: &[u8],
    phrase: SecretString,
) -> Result<Zeroizing<Vec<u8>>, EchecDechiffrement> {
    use std::io::Read;
    let abime = |e: &dyn std::fmt::Display| EchecDechiffrement::Abime(e.to_string());
    let dechiffreur = age::Decryptor::new_buffered(chiffre).map_err(|e| abime(&e))?;
    let mut identite = age::scrypt::Identity::new(phrase);
    identite.set_max_work_factor(COUT_MAX);
    let mut flux = dechiffreur
        .decrypt(std::iter::once(&identite as _))
        .map_err(|e| match e {
            age::DecryptError::DecryptionFailed | age::DecryptError::NoMatchingKeys => {
                EchecDechiffrement::Phrase
            }
            autre => abime(&autre),
        })?;
    let mut clair = Zeroizing::new(Vec::new());
    flux.read_to_end(&mut clair).map_err(|e| abime(&e))?;
    Ok(clair)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrase(texte: &str) -> SecretString {
        SecretString::from(texte.to_string())
    }

    fn rapide(texte: &str) -> Chiffrement {
        Chiffrement {
            phrase: phrase(texte),
            cout: 10,
        }
    }

    #[test]
    fn ce_qui_est_chiffre_se_dechiffre_avec_la_meme_phrase() {
        let chiffre = chiffrer(b"CLE PRIVEE", &rapide("cheval agrafe pile")).unwrap();
        assert!(chiffre.starts_with(b"age-encryption.org/v1\n"));
        assert!(!chiffre.windows(10).any(|w| w == b"CLE PRIVEE"));
        let clair = dechiffrer(&chiffre, phrase("cheval agrafe pile")).unwrap();
        assert_eq!(clair.as_slice(), b"CLE PRIVEE");
    }

    #[test]
    fn une_autre_phrase_est_refusee() {
        let chiffre = chiffrer(b"CLE PRIVEE", &rapide("cheval agrafe pile")).unwrap();
        assert!(matches!(
            dechiffrer(&chiffre, phrase("cheval agrafe pila")),
            Err(EchecDechiffrement::Phrase)
        ));
    }

    #[test]
    fn un_fichier_abime_est_dit_abime() {
        let mut chiffre = chiffrer(b"CLE PRIVEE", &rapide("cheval agrafe pile")).unwrap();
        let dernier = chiffre.len() - 1;
        chiffre[dernier] ^= 1;
        assert!(dechiffrer(&chiffre, phrase("cheval agrafe pile")).is_err());
        assert!(matches!(
            dechiffrer(b"pas du tout age", phrase("x")),
            Err(EchecDechiffrement::Abime(_))
        ));
    }

    #[test]
    fn le_cout_par_defaut_est_celui_de_l_outil_age() {
        let chiffre = chiffrer(b"x", &Chiffrement::nouveau(phrase("cheval agrafe pile"))).unwrap();
        let entete = String::from_utf8_lossy(&chiffre[..200.min(chiffre.len())]).into_owned();
        // `-> scrypt <sel> 18` : le coût est écrit en clair dans l'en-tête.
        let ligne = entete
            .lines()
            .find(|l| l.starts_with("-> scrypt "))
            .unwrap();
        assert!(ligne.ends_with(" 18"), "{ligne}");
    }
}

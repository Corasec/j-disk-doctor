//! Les fichiers plist d'Apple (E9-8, D-112) : le dictionnaire du haut d'un
//! `Info.plist`, celui qui décrit une application macOS (`CFBundleName`,
//! `CFBundleIdentifier`…). Seules ses valeurs simples sont gardées : textes,
//! nombres entiers et booléens, rendus en texte. Les listes, dictionnaires
//! imbriqués, dates et données sont sautés.
//!
//! Deux formats : XML (texte) et binaire (`bplist00`, le plus courant dans
//! les applications compilées par Xcode). Lecteur réduit, écrit pour le
//! projet comme celui des fichiers VDF de Steam (D-112) : pas de
//! dépendance pour quelques clés. Le fichier vient d'une application
//! installée, donc d'un tiers : rien ne doit faire planter jdd, toute
//! incohérence donne `None` (ou la valeur est sautée).
//!
//! Format binaire (documenté dans les sources publiques de CoreFoundation,
//! `CFBinaryPList.c`) :
//! - en tête `bplist00` ;
//! - à la fin, 32 octets : taille des positions, taille des références,
//!   nombre d'objets, objet du haut, position de la table des positions ;
//! - chaque objet commence par un octet : 4 bits de type, 4 bits de taille
//!   (`1111` : la taille suit, écrite comme un entier).

use std::collections::HashMap;

/// Le dictionnaire du haut d'un plist, XML ou binaire. `None` si le
/// fichier n'est pas un plist lisible ou si son objet du haut n'est pas un
/// dictionnaire.
pub fn dictionnaire(octets: &[u8]) -> Option<HashMap<String, String>> {
    if octets.starts_with(b"bplist00") {
        Binaire::ouvrir(octets)?.dictionnaire_du_haut()
    } else {
        xml(std::str::from_utf8(octets).ok()?)
    }
}

// --- XML ---------------------------------------------------------------------

/// Le dictionnaire du haut d'un plist XML : les `<key>` de premier niveau
/// suivies d'un `<string>`, `<integer>`, `<true/>` ou `<false/>`.
fn xml(texte: &str) -> Option<HashMap<String, String>> {
    let mut valeurs = HashMap::new();
    // Profondeur des `<dict>` et `<array>` : 1 dans le dictionnaire du haut.
    let mut profondeur = 0usize;
    let mut vu_dict = false;
    let mut cle: Option<String> = None;
    let mut reste = texte;
    while let Some(debut) = reste.find('<') {
        let fin = reste[debut..].find('>')?;
        let balise = &reste[debut + 1..debut + fin];
        let apres = &reste[debut + fin + 1..];
        let contenu = |apres: &str| texte_xml(&apres[..apres.find('<').unwrap_or(apres.len())]);
        match balise {
            "dict" => {
                if profondeur == 0 {
                    vu_dict = true;
                }
                profondeur += 1;
                // Une valeur dictionnaire : la clé ne garde rien.
                if profondeur == 2 {
                    cle = None;
                }
            }
            "array" => {
                profondeur += 1;
                if profondeur == 2 {
                    cle = None;
                }
            }
            "/dict" | "/array" => profondeur = profondeur.saturating_sub(1),
            "key" if profondeur == 1 => cle = Some(contenu(apres)),
            "string" | "integer" if profondeur == 1 => {
                if let Some(c) = cle.take() {
                    valeurs.insert(c, contenu(apres).trim().to_string());
                }
            }
            "true/" | "false/" if profondeur == 1 => {
                if let Some(c) = cle.take() {
                    valeurs.insert(c, balise.trim_end_matches('/').to_string());
                }
            }
            // `<string/>` : un texte vide.
            "string/" if profondeur == 1 => {
                if let Some(c) = cle.take() {
                    valeurs.insert(c, String::new());
                }
            }
            _ => {}
        }
        reste = apres;
    }
    vu_dict.then_some(valeurs)
}

/// Les entités XML d'un texte.
fn texte_xml(brut: &str) -> String {
    brut.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

// --- Binaire -----------------------------------------------------------------

/// Un plist binaire ouvert : ses octets et sa table des positions.
struct Binaire<'a> {
    octets: &'a [u8],
    /// Taille d'une position dans la table (1 à 8 octets).
    taille_position: usize,
    /// Taille d'une référence d'objet (1 à 8 octets).
    taille_reference: usize,
    nombre: u64,
    haut: u64,
    table: usize,
}

/// Un objet simple, ou un dictionnaire (ses références de clés et de
/// valeurs), ou autre chose (sauté).
enum Objet {
    Texte(String),
    Entier(i128),
    Booleen(bool),
    Dictionnaire(Vec<u64>, Vec<u64>),
    Autre,
}

/// Lit un entier gros-boutiste de `taille` octets (1 à 8).
fn entier(octets: &[u8], position: usize, taille: usize) -> Option<u64> {
    if taille == 0 || taille > 8 {
        return None;
    }
    let tranche = octets.get(position..position.checked_add(taille)?)?;
    Some(tranche.iter().fold(0u64, |n, &o| (n << 8) | u64::from(o)))
}

impl<'a> Binaire<'a> {
    fn ouvrir(octets: &'a [u8]) -> Option<Self> {
        let fin = octets.len().checked_sub(32)?;
        if fin < 8 {
            return None;
        }
        let pied = &octets[fin..];
        let plist = Self {
            octets,
            taille_position: usize::from(pied[6]),
            taille_reference: usize::from(pied[7]),
            nombre: entier(pied, 8, 8)?,
            haut: entier(pied, 16, 8)?,
            table: usize::try_from(entier(pied, 24, 8)?).ok()?,
        };
        // La table doit tenir avant le pied.
        let longueur = usize::try_from(plist.nombre)
            .ok()?
            .checked_mul(plist.taille_position)?;
        (plist.haut < plist.nombre && plist.table.checked_add(longueur)? <= fin).then_some(plist)
    }

    /// La position de l'objet `rang` dans le fichier.
    fn position(&self, rang: u64) -> Option<usize> {
        if rang >= self.nombre {
            return None;
        }
        let entree = self.table.checked_add(
            usize::try_from(rang)
                .ok()?
                .checked_mul(self.taille_position)?,
        )?;
        usize::try_from(entier(self.octets, entree, self.taille_position)?).ok()
    }

    /// La taille d'un objet (nombre de caractères, d'éléments…) et la
    /// position de son contenu.
    fn taille(&self, position: usize, info: u8) -> Option<(usize, usize)> {
        if info != 0x0F {
            return Some((usize::from(info), position.checked_add(1)?));
        }
        // La taille suit, écrite comme un objet entier : 0x1n puis 2^n octets.
        let marque = *self.octets.get(position.checked_add(1)?)?;
        if marque >> 4 != 0x1 {
            return None;
        }
        let octets = 1usize.checked_shl(u32::from(marque & 0x0F))?;
        let debut = position.checked_add(2)?;
        let n = usize::try_from(entier(self.octets, debut, octets)?).ok()?;
        Some((n, debut.checked_add(octets)?))
    }

    fn objet(&self, rang: u64) -> Option<Objet> {
        let position = self.position(rang)?;
        let marque = *self.octets.get(position)?;
        let (type_objet, info) = (marque >> 4, marque & 0x0F);
        Some(match (type_objet, info) {
            (0x0, 0x8) => Objet::Booleen(false),
            (0x0, 0x9) => Objet::Booleen(true),
            (0x1, _) => {
                let octets = 1usize.checked_shl(u32::from(info))?;
                let valeur = entier(self.octets, position.checked_add(1)?, octets.min(8))?;
                // 1, 2 et 4 octets : sans signe ; 8 : signé.
                Objet::Entier(if octets == 8 {
                    i128::from(valeur as i64)
                } else {
                    i128::from(valeur)
                })
            }
            (0x5, _) => {
                let (n, debut) = self.taille(position, info)?;
                let tranche = self.octets.get(debut..debut.checked_add(n)?)?;
                // ASCII en principe ; un octet hors ASCII est remplacé.
                Objet::Texte(String::from_utf8_lossy(tranche).into_owned())
            }
            (0x6, _) => {
                let (n, debut) = self.taille(position, info)?;
                let tranche = self
                    .octets
                    .get(debut..debut.checked_add(n.checked_mul(2)?)?)?;
                let unites = tranche
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| u16::from_be_bytes(*p));
                Objet::Texte(
                    char::decode_utf16(unites)
                        .map(|c| c.unwrap_or('\u{FFFD}'))
                        .collect(),
                )
            }
            (0xD, _) => {
                let (n, debut) = self.taille(position, info)?;
                let references = |depart: usize| -> Option<Vec<u64>> {
                    (0..n)
                        .map(|i| {
                            let p = depart.checked_add(i.checked_mul(self.taille_reference)?)?;
                            entier(self.octets, p, self.taille_reference)
                        })
                        .collect()
                };
                let cles = references(debut)?;
                let valeurs =
                    references(debut.checked_add(n.checked_mul(self.taille_reference)?)?)?;
                Objet::Dictionnaire(cles, valeurs)
            }
            _ => Objet::Autre,
        })
    }

    fn dictionnaire_du_haut(&self) -> Option<HashMap<String, String>> {
        let Objet::Dictionnaire(cles, valeurs) = self.objet(self.haut)? else {
            return None;
        };
        let mut resultat = HashMap::new();
        for (cle, valeur) in cles.into_iter().zip(valeurs) {
            let Some(Objet::Texte(cle)) = self.objet(cle) else {
                continue;
            };
            let texte = match self.objet(valeur) {
                Some(Objet::Texte(t)) => t,
                Some(Objet::Entier(n)) => n.to_string(),
                Some(Objet::Booleen(b)) => b.to_string(),
                _ => continue,
            };
            resultat.insert(cle, texte);
        }
        Some(resultat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écrit par `plistlib` de Python (format binaire) : textes ASCII et
    /// UTF-16 (« Lecteur Á »), entier sur 4 octets, booléen, et une liste
    /// de dictionnaires (sautée).
    const BINAIRE: &str = "62706c6973743030d90102030405060708090a0b0f1011121314155f1013434642756e646c65446973706c61794e616d655f1015434642756e646c65446f63756d656e7454797065735f1012434642756e646c654964656e7469666965725c434642756e646c654e616d655f101a434642756e646c6553686f727456657273696f6e537472696e675f100f434642756e646c6556657273696f6e5f10164c534d696e696d756d53797374656d56657273696f6e5f10174e53486967685265736f6c7574696f6e43617061626c65564e6f6d62726569004c006500630074006500750072002000c1a10cd10d0e5f1010434642756e646c65547970654e616d6553446f635f1013636f6d2e6578656d706c652e6c656374657572594c656374657572204155322e342e31533234315431322e300912000111700008001b00310049005e006b0088009a00b300cd00d400e700e900ec00ff0103011901230129012d013201330000000000000201000000000000001600000000000000000000000000000138";

    fn octets(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn un_plist_binaire_donne_ses_valeurs_simples() {
        let d = dictionnaire(&octets(BINAIRE)).unwrap();
        assert_eq!(d["CFBundleIdentifier"], "com.exemple.lecteur");
        assert_eq!(d["CFBundleName"], "Lecteur A");
        assert_eq!(d["CFBundleDisplayName"], "Lecteur Á", "texte UTF-16");
        assert_eq!(d["CFBundleShortVersionString"], "2.4.1");
        assert_eq!(d["Nombre"], "70000");
        assert_eq!(d["NSHighResolutionCapable"], "true");
        assert!(!d.contains_key("CFBundleDocumentTypes"), "liste sautée");
    }

    #[test]
    fn un_plist_xml_donne_ses_valeurs_simples_et_saute_l_imbrique() {
        let texte = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDocumentTypes</key>
	<array><dict><key>CFBundleName</key><string>piège</string></dict></array>
	<key>CFBundleIdentifier</key>
	<string>com.exemple.editeur</string>
	<key>CFBundleName</key>
	<string>Éditeur &amp; co</string>
	<key>Vide</key>
	<string/>
	<key>LSUIElement</key>
	<true/>
	<key>Taille</key>
	<integer>42</integer>
</dict>
</plist>"#;
        let d = dictionnaire(texte.as_bytes()).unwrap();
        assert_eq!(d["CFBundleIdentifier"], "com.exemple.editeur");
        assert_eq!(d["CFBundleName"], "Éditeur & co", "pas la clé imbriquée");
        assert_eq!(d["Vide"], "");
        assert_eq!(d["LSUIElement"], "true");
        assert_eq!(d["Taille"], "42");
    }

    #[test]
    fn un_fichier_qui_n_est_pas_un_plist_ne_donne_rien() {
        assert_eq!(dictionnaire(b"bonjour"), None);
        assert_eq!(dictionnaire(&[0xFF, 0xFE, 0x00]), None);
        assert_eq!(dictionnaire(b"bplist00"), None);
    }

    /// Un fichier tronqué ou abîmé, à n'importe quel endroit, ne fait
    /// jamais planter : il donne `None` ou moins de valeurs.
    #[test]
    fn un_plist_binaire_abime_ne_fait_jamais_planter() {
        let bon = octets(BINAIRE);
        for longueur in 0..bon.len() {
            let _ = dictionnaire(&bon[..longueur]);
        }
        for i in 8..bon.len() {
            for valeur in [0x00, 0x0F, 0x7F, 0xFF] {
                let mut abime = bon.clone();
                abime[i] = valeur;
                let _ = dictionnaire(&abime);
            }
        }
    }
}

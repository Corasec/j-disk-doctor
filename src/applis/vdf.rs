//! Le format texte « KeyValues » de Valve (`.vdf`, `.acf`) : des paires
//! `"clé" "valeur"` et des blocs `"clé" { … }`. Assez pour lire les
//! manifestes et la liste des bibliothèques de Steam.

/// Une valeur : un texte, ou un bloc de paires (dans l'ordre du fichier).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vdf {
    Texte(String),
    Bloc(Vec<(String, Vdf)>),
}

impl Vdf {
    /// La valeur d'une clé d'un bloc (Steam ne respecte pas toujours la
    /// casse : `apps` ou `Apps`).
    pub fn cle(&self, nom: &str) -> Option<&Vdf> {
        match self {
            Vdf::Bloc(paires) => paires
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(nom))
                .map(|(_, v)| v),
            Vdf::Texte(_) => None,
        }
    }

    /// Suit un chemin de clés : `racine.chemin(&["AppState", "name"])`.
    pub fn chemin(&self, cles: &[&str]) -> Option<&Vdf> {
        cles.iter().try_fold(self, |v, c| v.cle(c))
    }

    pub fn texte(&self) -> Option<&str> {
        match self {
            Vdf::Texte(t) => Some(t),
            Vdf::Bloc(_) => None,
        }
    }

    pub fn paires(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Bloc(p) => p,
            Vdf::Texte(_) => &[],
        }
    }
}

/// Lit un fichier entier comme un bloc. `None` si mal formé.
pub fn analyser(texte: &str) -> Option<Vdf> {
    let jetons = jetons(texte)?;
    let mut position = 0;
    let bloc = bloc(&jetons, &mut position, 0)?;
    (position == jetons.len()).then_some(bloc)
}

#[derive(Debug, PartialEq)]
enum Jeton {
    Texte(String),
    Ouvre,
    Ferme,
}

fn jetons(texte: &str) -> Option<Vec<Jeton>> {
    let mut jetons = Vec::new();
    let mut c = texte.chars().peekable();
    while let Some(&x) = c.peek() {
        match x {
            '{' => {
                c.next();
                jetons.push(Jeton::Ouvre);
            }
            '}' => {
                c.next();
                jetons.push(Jeton::Ferme);
            }
            '"' => {
                c.next();
                let mut mot = String::new();
                loop {
                    match c.next()? {
                        '"' => break,
                        '\\' => match c.next()? {
                            'n' => mot.push('\n'),
                            't' => mot.push('\t'),
                            autre => mot.push(autre),
                        },
                        autre => mot.push(autre),
                    }
                }
                jetons.push(Jeton::Texte(mot));
            }
            '/' => {
                // Commentaire « // » jusqu'à la fin de la ligne.
                for y in c.by_ref() {
                    if y == '\n' {
                        break;
                    }
                }
            }
            x if x.is_whitespace() => {
                c.next();
            }
            _ => {
                // Mot sans guillemets.
                let mut mot = String::new();
                while let Some(&y) = c.peek() {
                    if y.is_whitespace() || y == '{' || y == '}' || y == '"' {
                        break;
                    }
                    mot.push(y);
                    c.next();
                }
                jetons.push(Jeton::Texte(mot));
            }
        }
    }
    Some(jetons)
}

/// Lit des paires jusqu'à `}` (ou la fin, au premier niveau). La
/// profondeur est bornée : un fichier piégé ne fait pas déborder la pile.
fn bloc(jetons: &[Jeton], position: &mut usize, profondeur: usize) -> Option<Vdf> {
    if profondeur > 64 {
        return None;
    }
    let mut paires = Vec::new();
    while let Some(jeton) = jetons.get(*position) {
        match jeton {
            Jeton::Ferme if profondeur > 0 => {
                *position += 1;
                return Some(Vdf::Bloc(paires));
            }
            Jeton::Texte(cle) => {
                *position += 1;
                let valeur = match jetons.get(*position)? {
                    Jeton::Texte(v) => {
                        *position += 1;
                        Vdf::Texte(v.clone())
                    }
                    Jeton::Ouvre => {
                        *position += 1;
                        bloc(jetons, position, profondeur + 1)?
                    }
                    Jeton::Ferme => return None,
                };
                paires.push((cle.clone(), valeur));
            }
            _ => return None,
        }
    }
    // Fin du texte : correcte au premier niveau seulement.
    (profondeur == 0).then_some(Vdf::Bloc(paires))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_manifeste_steam_se_lit_par_chemin_de_cles() {
        let texte = r#"
"AppState"
{
	"appid"		"570"
	"name"		"Dota \"2\""
	// commentaire
	"UserConfig" { "language" "french" }
}"#;
        let v = analyser(texte).unwrap();
        assert_eq!(
            v.chemin(&["AppState", "appid"]).unwrap().texte(),
            Some("570")
        );
        assert_eq!(
            v.chemin(&["appstate", "NAME"]).unwrap().texte(),
            Some("Dota \"2\"")
        );
        assert_eq!(
            v.chemin(&["AppState", "UserConfig", "language"])
                .unwrap()
                .texte(),
            Some("french")
        );
    }

    #[test]
    fn un_fichier_mal_ferme_est_refuse() {
        assert_eq!(analyser(r#""a" { "b" "c" "#), None);
        assert_eq!(analyser(r#""a" "b" }"#), None);
        assert_eq!(analyser(&"\"a\" {".repeat(100)), None);
    }
}

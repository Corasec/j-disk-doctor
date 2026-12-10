//! Les colonnes de texte des listes (E9-4) : un nom ou un chemin trop long
//! est coupé pour tenir dans sa colonne, et peut défiler horizontalement
//! (`Maj+→`, `Maj+←`, molette horizontale) d'un bloc pour toutes les lignes.
//!
//! - [`nom`] : coupé à la fin (`Downl…`) ;
//! - [`chemin`] : coupé **au milieu**, en gardant si possible le nom du
//!   fichier en entier (`~/.cache/…/rapport.pdf`) ;
//! - décalé de `d` colonnes, un texte commence par `…` et montre sa suite.
//!
//! Pendant le dessin d'un écran, chaque colonne note de combien son texte
//! dépasse : la barre du bas propose alors de défiler (`▸`), et le décalage
//! ne va jamais au-delà de ce qu'il faut pour tout lire.

use std::cell::Cell;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::vue_explorateur::ajuster;
use crate::format;

/// Colonnes parcourues par `Maj+→` ou un cran de molette.
pub const PAS: usize = 8;

// `thread_local!` : une variable propre à chaque fil d'exécution. L'écran est
// dessiné par un seul fil ; chaque test, qui tourne dans son fil, a la sienne.
// `Cell` permet de la modifier à travers une référence partagée.
thread_local! {
    static DEPASSEMENT: Cell<usize> = const { Cell::new(0) };
}

/// Au début du dessin d'un écran : on oublie les dépassements du précédent.
pub fn nouvel_ecran() {
    DEPASSEMENT.with(|d| d.set(0));
}

/// Le plus grand dépassement (en colonnes) des textes dessinés depuis
/// [`nouvel_ecran`].
pub fn depassement() -> usize {
    DEPASSEMENT.with(Cell::get)
}

fn noter(largeur_texte: usize, largeur: usize) {
    let dep = largeur_texte.saturating_sub(largeur);
    DEPASSEMENT.with(|d| d.set(d.get().max(dep)));
}

/// Le texte privé de ses `decalage` premières colonnes, précédé de `…`.
fn decale(texte: &str, decalage: usize) -> String {
    let mut passe = 0;
    let mut reste = texte.chars().peekable();
    while let Some(c) = reste.peek() {
        if passe >= decalage {
            break;
        }
        passe += c.width().unwrap_or(0);
        reste.next();
    }
    format!("…{}", reste.collect::<String>())
}

/// Un nom dans une colonne de `largeur` : coupé à la fin, décalé si
/// `decalage` n'est pas nul.
pub fn nom(texte: &str, largeur: usize, decalage: usize) -> String {
    let texte = format::nom_affichable(texte);
    noter(texte.width(), largeur);
    if decalage == 0 || texte.width() <= largeur {
        ajuster(&texte, largeur)
    } else {
        ajuster(&decale(&texte, decalage), largeur)
    }
}

/// Un chemin dans une colonne de `largeur` : coupé au milieu, décalé si
/// `decalage` n'est pas nul.
pub fn chemin(texte: &str, largeur: usize, decalage: usize) -> String {
    let texte = format::nom_affichable(texte);
    noter(texte.width(), largeur);
    if texte.width() <= largeur {
        ajuster(&texte, largeur)
    } else if decalage == 0 {
        milieu(&texte, largeur)
    } else {
        ajuster(&decale(&texte, decalage), largeur)
    }
}

/// Coupe un chemin **au milieu** pour tenir dans `largeur` colonnes : le
/// début (où il commence) et la fin restent lisibles. Le dernier élément
/// (`/rapport.pdf`) est gardé en entier s'il laisse au moins 6 colonnes au
/// début ; sinon, deux cinquièmes pour le début et trois pour la fin. Ne
/// compte pas pour le défilement (texte d'une fiche, par exemple).
pub fn milieu(texte: &str, largeur: usize) -> String {
    let texte = format::nom_affichable(texte);
    if texte.width() <= largeur || largeur < 5 {
        return ajuster(&texte, largeur);
    }
    const DEBUT_MINIMUM: usize = 6;
    let dernier = texte
        .trim_end_matches('/')
        .rfind('/')
        .map(|i| &texte[i..])
        .unwrap_or_default();
    let fin_max = if !dernier.is_empty() && dernier.width() + 1 + DEBUT_MINIMUM <= largeur {
        dernier.width()
    } else {
        (largeur - 1) * 3 / 5
    };
    let debut_max = largeur - 1 - fin_max;
    let mut debut = String::new();
    let mut occupe = 0;
    for c in texte.chars() {
        let w = c.width().unwrap_or(0);
        if occupe + w > debut_max {
            break;
        }
        debut.push(c);
        occupe += w;
    }
    let mut fin: Vec<char> = Vec::new();
    let mut occupe_fin = 0;
    for c in texte.chars().rev() {
        let w = c.width().unwrap_or(0);
        if occupe_fin + w > fin_max {
            break;
        }
        fin.push(c);
        occupe_fin += w;
    }
    let fin: String = fin.into_iter().rev().collect();
    ajuster(&format!("{debut}…{fin}"), largeur)
}

/// `texte` replié mot par mot à `largeur` colonnes, chaque ligne précédée de
/// `retrait` espaces : la suite d'une ligne repliée reste alignée sous son
/// début (retrait suspendu, AUDIT C-5). Un mot trop long est coupé.
pub fn avec_retrait(texte: &str, retrait: usize, largeur: usize) -> Vec<String> {
    let place = largeur.saturating_sub(retrait).max(1);
    let marge = " ".repeat(retrait);
    let mut lignes = Vec::new();
    let mut ligne = String::new();
    for mot in texte.split_whitespace() {
        let mut mot = mot.to_string();
        loop {
            let besoin = if ligne.is_empty() {
                0
            } else {
                ligne.width() + 1
            };
            if besoin + mot.width() <= place {
                if !ligne.is_empty() {
                    ligne.push(' ');
                }
                ligne.push_str(&mot);
                break;
            }
            if !ligne.is_empty() {
                lignes.push(format!("{marge}{ligne}"));
                ligne.clear();
                continue;
            }
            // Seul sur sa ligne et trop long : coupé à la place disponible.
            let mut tete = String::new();
            let mut reste = mot.chars();
            for c in reste.by_ref() {
                if tete.width() + c.width().unwrap_or(0) > place {
                    lignes.push(format!("{marge}{tete}"));
                    tete = c.to_string();
                    break;
                }
                tete.push(c);
            }
            let suite: String = reste.collect();
            if suite.is_empty() && tete.width() <= place {
                ligne = tete;
                break;
            }
            mot = format!("{tete}{suite}");
            if mot.width() <= place {
                ligne = mot;
                break;
            }
        }
    }
    if !ligne.is_empty() || lignes.is_empty() {
        lignes.push(format!("{marge}{ligne}"));
    }
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_chemin_trop_long_garde_son_debut_et_le_nom_du_fichier() {
        // Agir
        let coupe = chemin("~/Documents/projet-a/archives/rapport final.pdf", 30, 0);

        // Vérifier
        assert_eq!(coupe.width(), 30);
        assert!(coupe.starts_with("~/Docu"), "{coupe}");
        assert!(coupe.ends_with("…/rapport final.pdf"), "{coupe}");
    }

    #[test]
    fn un_nom_de_fichier_trop_long_est_coupe_au_milieu_quand_meme() {
        // Agir
        let coupe = chemin("/a/un-nom-de-fichier-vraiment-tres-long.txt", 20, 0);

        // Vérifier : deux cinquièmes au début, trois à la fin.
        assert_eq!(coupe.width(), 20);
        assert!(coupe.starts_with("/a/un-n"), "{coupe}");
        assert!(coupe.ends_with("-long.txt"), "{coupe}");
    }

    #[test]
    fn un_texte_qui_tient_est_seulement_complete() {
        assert_eq!(chemin("~/a.pdf", 10, 0), "~/a.pdf   ");
        assert_eq!(nom("abc", 6, 3), "abc   ", "un nom court ne défile pas");
    }

    #[test]
    fn decale_un_nom_commence_par_des_points_et_montre_sa_suite() {
        // Agir
        let d0 = nom("Downloads-de-2026", 8, 0);
        let d8 = nom("Downloads-de-2026", 8, 8);
        let d10 = chemin("Downloads-de-2026", 8, 10);

        // Vérifier : décalé de 8, la suite est encore trop longue et coupée
        // à la fin ; au maximum (dépassement 9 + 1), on lit la fin.
        assert_eq!(d0, "Downloa…");
        assert_eq!(d8, "…s-de-2…");
        assert_eq!(d10, "…de-2026");
    }

    #[test]
    fn le_depassement_le_plus_grand_de_l_ecran_est_retenu() {
        // Préparer
        nouvel_ecran();

        // Agir
        nom("1234567890", 6, 0);
        chemin("12345678", 6, 0);
        nom("123", 6, 0);
        milieu("12345678901234567890", 6);

        // Vérifier : 10 − 6 ; la fiche (`milieu`) ne compte pas.
        assert_eq!(depassement(), 4);
        nouvel_ecran();
        assert_eq!(depassement(), 0);
    }

    #[test]
    fn les_caracteres_larges_sont_comptes_par_colonnes() {
        // Agir
        let d = nom("日本語の長い名前です", 7, 4);

        // Vérifier
        assert_eq!(d.width(), 7);
        assert!(d.starts_with('…'), "{d}");
    }

    #[test]
    fn le_retrait_suspendu_aligne_la_suite_sous_le_debut() {
        let lignes = avec_retrait("dépendances Node · ↻ npm install", 4, 20);

        assert_eq!(lignes, vec!["    dépendances Node", "    · ↻ npm install"]);
    }

    #[test]
    fn un_mot_trop_long_pour_le_retrait_est_coupe() {
        let lignes = avec_retrait("abcdefghij", 2, 6);

        assert_eq!(lignes, vec!["  abcd", "  efgh", "  ij"]);
    }
}

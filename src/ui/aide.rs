//! Contenu de l'onglet Aide : raccourcis, légende des risques, règles de sécurité.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::theme::Palette;
use crate::risque::Risque;
use crate::textes;

/// Construit les lignes de l'aide.
///
/// `Line<'static>` : les textes viennent de constantes du programme, ils vivent
/// donc aussi longtemps que lui.
/// `largeur` : la place disponible ; une description trop longue continue
/// sur les lignes suivantes, alignée sous son début.
pub fn lignes(palette: Palette, largeur: usize) -> Vec<Line<'static>> {
    let t = textes::t();
    let titre = Style::new().add_modifier(Modifier::BOLD);
    let mut lignes = Vec::new();

    for (section, raccourcis) in t.raccourcis() {
        lignes.push(Line::from(Span::styled(*section, titre)));
        for (touche, description) in *raccourcis {
            let morceaux = couper(description, largeur.saturating_sub(RETRAIT));
            for (i, morceau) in morceaux.into_iter().enumerate() {
                // `{:<16}` : aligne la touche à gauche sur 16 colonnes.
                let touche = if i == 0 { *touche } else { "" };
                lignes.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(format!("{touche:<16}"), palette.touche()),
                    Span::raw(morceau),
                ]));
            }
        }
        lignes.push(Line::default());
    }

    lignes.push(Line::from(Span::styled(t.titre_legende(), titre)));
    for risque in Risque::TOUS {
        let retrait = 2 + 2 + 10;
        let morceaux = couper(risque.explication(), largeur.saturating_sub(retrait));
        for (i, morceau) in morceaux.into_iter().enumerate() {
            let mut spans = vec![Span::raw("  ")];
            if i == 0 {
                spans.push(palette.span_risque(risque));
                spans.push(Span::raw(" ".repeat(10 - risque.libelle().width())));
            } else {
                spans.push(Span::raw(" ".repeat(retrait - 2)));
            }
            spans.push(Span::raw(morceau));
            lignes.push(Line::from(spans));
        }
    }
    lignes.push(Line::default());

    lignes.push(Line::from(Span::styled(t.titre_securite(), titre)));
    for regle in t.securite() {
        for morceau in couper(regle, largeur.saturating_sub(2)) {
            lignes.push(Line::from(format!("  {morceau}")));
        }
    }
    lignes.push(Line::default());

    lignes.push(Line::from(Span::styled(t.titre_bon_a_savoir(), titre)));
    for paragraphe in t.bon_a_savoir() {
        for morceau in couper(paragraphe, largeur.saturating_sub(2)) {
            lignes.push(Line::from(format!("  {morceau}")));
        }
    }

    lignes
}

/// Colonnes avant une description : 2 de marge, 16 pour la touche.
const RETRAIT: usize = 18;

/// Coupe un texte en lignes de `largeur` colonnes au plus, entre les mots
/// (un mot plus long que la ligne reste entier).
fn couper(texte: &str, largeur: usize) -> Vec<String> {
    let largeur = largeur.max(10);
    let mut lignes = Vec::new();
    let mut ligne = String::new();
    for mot in texte.split_whitespace() {
        if !ligne.is_empty() && ligne.width() + 1 + mot.width() > largeur {
            lignes.push(std::mem::take(&mut ligne));
        }
        if !ligne.is_empty() {
            ligne.push(' ');
        }
        ligne.push_str(mot);
    }
    lignes.push(ligne);
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le texte brut de toutes les lignes, pour chercher dedans.
    fn texte() -> String {
        lignes(Palette::COULEURS_256, 500)
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn l_aide_contient_la_legende_des_trois_risques() {
        let texte = texte();

        for risque in Risque::TOUS {
            let attendu = format!("{} {}", risque.symbole(), risque.libelle());
            assert!(texte.contains(&attendu), "« {attendu} » absent de l'aide");
        }
    }

    #[test]
    fn une_description_trop_longue_continue_sous_son_debut() {
        let lignes: Vec<String> = lignes(Palette::COULEURS_256, 60)
            .iter()
            .map(|l| l.to_string())
            .collect();
        assert!(lignes.iter().all(|l| l.width() <= 60), "{lignes:#?}");
        // La ligne de `e` continue : la suite commence à la colonne 18.
        let i = lignes.iter().position(|l| l.starts_with("  e ")).unwrap();
        assert!(
            lignes[i + 1].starts_with(&" ".repeat(RETRAIT)),
            "{lignes:#?}"
        );
        assert!(lignes[i + 1].trim_start().len() > 1);
    }

    #[test]
    fn couper_garde_les_mots_entiers() {
        assert_eq!(
            couper("un deux trois quatre", 10),
            ["un deux", "trois", "quatre"]
        );
    }

    #[test]
    fn l_aide_explique_la_date_d_ouverture() {
        let texte = texte();
        assert!(texte.contains("noatime"), "{texte}");
        assert!(texte.contains("antivirus"), "{texte}");
    }

    #[test]
    fn l_aide_explique_les_couleurs_et_no_color() {
        let texte = texte();
        assert!(texte.contains("NO_COLOR"), "{texte}");
        assert!(texte.contains("sans couleur"), "{texte}");
    }

    #[test]
    fn l_aide_rappelle_comment_quitter() {
        assert!(texte().contains("quitter"));
    }

    #[test]
    fn l_aide_rappelle_la_regle_du_panier() {
        assert!(texte().contains("Rien n'est supprimé sans passer par le panier"));
    }
}

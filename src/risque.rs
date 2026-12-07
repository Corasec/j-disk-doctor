//! Niveaux de risque d'un élément proposé au nettoyage (principe 4 de docs/SCOPE.md).
//!
//! Ce module ne dépend pas de l'interface : les règles de caches, le panier,
//! etc. l'utiliseront aussi. Les couleurs, elles, sont dans `ui::theme`.

/// Le niveau de risque d'un élément.
///
/// `Deserialize` (de la bibliothèque `serde`) permet de lire ce type depuis un
/// fichier de règles. `rename_all = "kebab-case"` fixe l'écriture dans le
/// fichier : `regenerable`, `a-verifier`, `protege`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Risque {
    /// Se retélécharge ou se reconstruit : rien de perdu.
    Regenerable,
    /// Peut contenir des données : à vérifier avant de supprimer.
    AVerifier,
    /// Important : jamais proposé au nettoyage.
    Protege,
}

impl Risque {
    pub const TOUS: [Risque; 3] = [Risque::Regenerable, Risque::AVerifier, Risque::Protege];

    /// La forme qui distingue le niveau même sans couleur (voir docs/MAQUETTES.md).
    pub fn symbole(self) -> &'static str {
        match self {
            Risque::Regenerable => "●",
            Risque::AVerifier => "▲",
            Risque::Protege => "■",
        }
    }

    /// Le mot court affiché après le symbole.
    pub fn libelle(self) -> &'static str {
        match self {
            Risque::Regenerable => "régén.",
            Risque::AVerifier => "vérif.",
            Risque::Protege => "protégé",
        }
    }

    /// Une explication en une phrase, pour l'aide et les fiches.
    pub fn explication(self) -> &'static str {
        match self {
            Risque::Regenerable => "se retélécharge ou se reconstruit",
            Risque::AVerifier => "peut contenir des données",
            Risque::Protege => "jamais proposé au nettoyage",
        }
    }

    /// Un élément de ce niveau peut-il être mis dans le panier ?
    pub fn peut_aller_au_panier(self) -> bool {
        // `!=` fonctionne grâce au `derive(PartialEq)` plus haut.
        self != Risque::Protege
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::text::Span;

    #[test]
    fn chaque_symbole_de_risque_occupe_une_seule_colonne() {
        // Un symbole plus large décalerait les colonnes des tableaux.
        for risque in Risque::TOUS {
            let largeur = Span::raw(risque.symbole()).width();

            assert_eq!(largeur, 1, "symbole de {risque:?} trop large");
        }
    }

    #[test]
    fn les_trois_niveaux_ont_des_symboles_differents() {
        let [a, b, c] = Risque::TOUS.map(Risque::symbole);

        assert!(a != b && b != c && a != c, "symboles : {a} {b} {c}");
    }

    #[test]
    fn un_element_protege_ne_peut_jamais_aller_au_panier() {
        assert!(!Risque::Protege.peut_aller_au_panier());
    }

    #[test]
    fn les_elements_regenerables_et_a_verifier_peuvent_aller_au_panier() {
        assert!(Risque::Regenerable.peut_aller_au_panier());
        assert!(Risque::AVerifier.peut_aller_au_panier());
    }
}

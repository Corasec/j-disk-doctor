//! Les onglets de l'interface (voir docs/MAQUETTES.md).

/// Un onglet de l'interface.
///
/// Un `enum` liste toutes les valeurs possibles d'un type : une variable de type
/// `Onglet` ne peut valoir que l'une d'elles. `derive` demande au compilateur
/// d'écrire automatiquement certains comportements :
/// `Copy`/`Clone` (copier la valeur), `PartialEq`/`Eq` (comparer avec `==`),
/// `Debug` (afficher la valeur dans les messages d'erreur des tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Onglet {
    Explorer,
    Treemap,
    GrosFichiers,
    Caches,
    Dev,
    Docker,
    Doublons,
    Journal,
    Applis,
    Aide,
}

impl Onglet {
    /// Tous les onglets, dans l'ordre d'affichage.
    pub const TOUS: [Onglet; 10] = [
        Onglet::Explorer,
        Onglet::Treemap,
        Onglet::GrosFichiers,
        Onglet::Caches,
        Onglet::Dev,
        Onglet::Docker,
        Onglet::Doublons,
        Onglet::Journal,
        Onglet::Applis,
        Onglet::Aide,
    ];

    /// Le nom affiché dans la barre d'onglets.
    ///
    /// `&'static str` : un texte écrit dans le programme lui-même, valable
    /// pendant toute son exécution.
    pub fn titre(self) -> &'static str {
        match self {
            Onglet::Explorer => "Explorer",
            Onglet::Treemap => "Treemap",
            Onglet::GrosFichiers => "Gros fichiers",
            Onglet::Caches => "Caches",
            Onglet::Dev => "Dev",
            Onglet::Docker => "Docker",
            Onglet::Doublons => "Doublons",
            Onglet::Journal => "Journal",
            Onglet::Applis => "Applis",
            Onglet::Aide => "Aide",
        }
    }

    /// Le nom raccourci, quand la barre manque de place (D-26).
    pub fn titre_court(self) -> &'static str {
        match self {
            Onglet::GrosFichiers => "Gros",
            autre => autre.titre(),
        }
    }

    /// Le nom le plus court (5 lettres au plus), pour un terminal de 80
    /// colonnes : la barre entière tient en 77 colonnes.
    pub fn titre_mini(self) -> &'static str {
        match self {
            Onglet::Explorer => "Explo",
            Onglet::Treemap => "Tree",
            Onglet::Caches => "Cache",
            Onglet::Docker => "Dock",
            Onglet::Doublons => "Doubl",
            Onglet::Journal => "Journ",
            Onglet::Applis => "Appli",
            autre => autre.titre_court(),
        }
    }

    /// La touche du clavier qui ouvre cet onglet : `1` à `9`, `?` pour l'aide.
    pub fn touche(self) -> char {
        match self {
            Onglet::Explorer => '1',
            Onglet::Treemap => '2',
            Onglet::GrosFichiers => '3',
            Onglet::Caches => '4',
            Onglet::Dev => '5',
            Onglet::Docker => '6',
            Onglet::Doublons => '7',
            Onglet::Journal => '8',
            Onglet::Applis => '9',
            Onglet::Aide => '?',
        }
    }

    /// L'onglet associé à une touche, s'il y en a un.
    pub fn depuis_touche(touche: char) -> Option<Onglet> {
        // `iter()` parcourt le tableau ; `find` renvoie le premier élément qui
        // vérifie la condition, dans un `Option` (`None` si aucun).
        Onglet::TOUS.iter().copied().find(|o| o.touche() == touche)
    }

    /// Position de l'onglet dans la barre (0 pour le premier).
    pub fn position(self) -> usize {
        // Les variantes sont déclarées dans le même ordre que `TOUS` : la
        // conversion `as usize` donne donc directement la position.
        self as usize
    }

    /// L'onglet suivant, en revenant au premier après le dernier (touche `Tab`).
    pub fn suivant(self) -> Onglet {
        Onglet::TOUS[(self.position() + 1) % Onglet::TOUS.len()]
    }

    /// L'onglet précédent, en revenant au dernier avant le premier (`Maj+Tab`).
    pub fn precedent(self) -> Onglet {
        let n = Onglet::TOUS.len();
        Onglet::TOUS[(self.position() + n - 1) % n]
    }
}

// Tests unitaires : ce module n'est compilé que pour `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_touche_ouvre_son_onglet() {
        for onglet in Onglet::TOUS {
            // Agir
            let trouve = Onglet::depuis_touche(onglet.touche());

            // Vérifier
            assert_eq!(
                trouve,
                Some(onglet),
                "la touche {:?} devrait ouvrir {onglet:?}",
                onglet.touche()
            );
        }
    }

    #[test]
    fn une_touche_sans_onglet_ne_donne_rien() {
        assert_eq!(Onglet::depuis_touche('z'), None);
        assert_eq!(Onglet::depuis_touche('0'), None);
    }

    #[test]
    fn la_position_correspond_a_l_ordre_d_affichage() {
        for (i, onglet) in Onglet::TOUS.iter().enumerate() {
            assert_eq!(onglet.position(), i, "position de {onglet:?}");
        }
    }

    #[test]
    fn tab_apres_le_dernier_onglet_revient_au_premier() {
        // Préparer
        let dernier = Onglet::Aide;

        // Agir
        let suivant = dernier.suivant();

        // Vérifier
        assert_eq!(suivant, Onglet::Explorer);
    }

    #[test]
    fn maj_tab_avant_le_premier_onglet_va_au_dernier() {
        assert_eq!(Onglet::Explorer.precedent(), Onglet::Aide);
    }

    #[test]
    fn suivant_puis_precedent_revient_au_meme_onglet() {
        for onglet in Onglet::TOUS {
            assert_eq!(onglet.suivant().precedent(), onglet);
        }
    }
}

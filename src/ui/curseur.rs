//! Sélection et défilement d'une liste, partagés par les onglets en liste.

/// Où on en est dans une liste de `nombre` lignes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Curseur {
    pub selection: usize,
    /// Première ligne affichée.
    pub defilement: usize,
    /// Nombre de lignes visibles (mis à jour par la vue à chaque dessin).
    pub hauteur: usize,
}

impl Curseur {
    /// Déplace la sélection de `delta` lignes (négatif = vers le haut).
    pub fn deplacer(&mut self, delta: isize, nombre: usize) {
        let cible = self.selection.saturating_add_signed(delta);
        self.aller(cible, nombre);
    }

    /// Sélectionne la ligne `ligne` (ramenée dans la liste).
    pub fn aller(&mut self, ligne: usize, nombre: usize) {
        self.selection = ligne.min(nombre.saturating_sub(1));
        self.assurer_visible(nombre);
    }

    /// Fait défiler pour que la sélection soit visible, sans vide en bas.
    pub fn assurer_visible(&mut self, nombre: usize) {
        self.selection = self.selection.min(nombre.saturating_sub(1));
        let hauteur = self.hauteur.max(1);
        if self.selection < self.defilement {
            self.defilement = self.selection;
        } else if self.selection >= self.defilement + hauteur {
            self.defilement = self.selection + 1 - hauteur;
        }
        self.defilement = self.defilement.min(nombre.saturating_sub(hauteur));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_selection_reste_dans_la_liste_et_visible() {
        let mut c = Curseur {
            hauteur: 5,
            ..Curseur::default()
        };

        c.deplacer(12, 20);
        assert_eq!((c.selection, c.defilement), (12, 8));
        c.deplacer(100, 20);
        assert_eq!((c.selection, c.defilement), (19, 15));
        c.deplacer(-100, 20);
        assert_eq!((c.selection, c.defilement), (0, 0));
        c.aller(3, 0);
        assert_eq!(c.selection, 0, "liste vide");
    }
}

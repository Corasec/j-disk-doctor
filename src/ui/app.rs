//! État de l'interface et réaction aux touches, sans aucun affichage.
//!
//! Séparer l'état (ici) du dessin (`vue.rs`) permet de tester le comportement
//! de l'interface sans ouvrir de terminal.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::onglet::Onglet;

/// L'état de l'application à un instant donné.
#[derive(Debug)]
pub struct App {
    pub onglet_actif: Onglet,
    pub doit_quitter: bool,
}

// `Default` : la valeur « de départ » du type, obtenue avec `App::default()`.
impl Default for App {
    fn default() -> Self {
        Self {
            onglet_actif: Onglet::Explorer,
            doit_quitter: false,
        }
    }
}

impl App {
    /// Met à jour l'état selon la touche pressée.
    ///
    /// `&mut self` : la méthode a le droit de modifier l'`App`. Rust garantit
    /// qu'à ce moment personne d'autre ne la lit ou ne la modifie.
    pub fn gerer_touche(&mut self, touche: KeyEvent) {
        let ctrl = touche.modifiers.contains(KeyModifiers::CONTROL);

        match touche.code {
            KeyCode::Char('q') => self.doit_quitter = true,
            KeyCode::Char('c') if ctrl => self.doit_quitter = true,
            KeyCode::Tab => self.onglet_actif = self.onglet_actif.suivant(),
            KeyCode::BackTab => self.onglet_actif = self.onglet_actif.precedent(),
            // `if let` : exécute le bloc seulement si la valeur correspond au motif.
            KeyCode::Char(c) => {
                if let Some(onglet) = Onglet::depuis_touche(c) {
                    self.onglet_actif = onglet;
                }
            }
            // `_` : tous les autres cas. Les touches inconnues sont ignorées.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fabrique un appui de touche simple, sans modificateur.
    fn appui(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn l_application_demarre_sur_l_explorateur() {
        let app = App::default();

        assert_eq!(app.onglet_actif, Onglet::Explorer);
        assert!(
            !app.doit_quitter,
            "l'application ne doit pas quitter au démarrage"
        );
    }

    #[test]
    fn la_touche_q_demande_de_quitter() {
        // Préparer
        let mut app = App::default();

        // Agir
        app.gerer_touche(appui(KeyCode::Char('q')));

        // Vérifier
        assert!(app.doit_quitter);
    }

    #[test]
    fn ctrl_c_demande_de_quitter() {
        let mut app = App::default();

        app.gerer_touche(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));

        assert!(app.doit_quitter);
    }

    #[test]
    fn une_touche_chiffre_ouvre_l_onglet_correspondant() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Char('5')));

        assert_eq!(app.onglet_actif, Onglet::Dev);
    }

    #[test]
    fn le_point_d_interrogation_ouvre_l_aide() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Char('?')));

        assert_eq!(app.onglet_actif, Onglet::Aide);
    }

    #[test]
    fn tab_passe_a_l_onglet_suivant() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Tab));

        assert_eq!(app.onglet_actif, Onglet::Treemap);
    }

    #[test]
    fn une_touche_inconnue_ne_change_rien() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Char('z')));

        assert_eq!(app.onglet_actif, Onglet::Explorer);
        assert!(!app.doit_quitter);
    }
}

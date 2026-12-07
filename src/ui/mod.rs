//! Interface terminal (Ratatui).
//!
//! - `onglet` : la liste des onglets ;
//! - `app` : l'état de l'interface et la réaction au clavier et à la souris
//!   (testable sans terminal) ;
//! - `vue` : le dessin de l'écran à partir de l'état ;
//! - `zones` : les zones cliquables (quelle cible sous la souris ?) ;
//! - `theme` : couleurs et styles ;
//! - `aide` : le contenu de l'onglet Aide ;
//! - `explorateur` / `vue_explorateur` : navigation dans l'index, et son dessin ;
//! - `tache_scan` : le scan en arrière-plan.

mod aide;
mod app;
pub mod curseur;
pub mod explorateur;
pub mod gros_fichiers;
mod onglet;
pub mod onglet_caches;
mod tache_scan;
mod theme;
mod vue;
mod vue_caches;
mod vue_corbeille;
mod vue_explorateur;
mod vue_gros_fichiers;
mod vue_journal;
mod vue_panier;
mod zones;

pub use app::{App, Config, Fenetre, VueCorbeille};
pub use onglet::Onglet;
pub use theme::Palette;
pub use vue::dessiner;
pub use zones::{Action, Cible, Zones};

use std::io::stdout;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;

/// Ouvre l'interface et la fait tourner jusqu'à ce que l'utilisateur quitte.
pub fn lancer() -> anyhow::Result<()> {
    verifier_pas_root(rustix::process::geteuid().is_root())?;
    let mut app = App::nouvelle()?;

    // `init` passe le terminal en plein écran et installe une protection qui
    // le remet en état si le programme plante.
    let mut terminal = ratatui::init();
    // Demande au terminal de nous envoyer les clics, la molette et les mouvements.
    execute!(stdout(), EnableMouseCapture)?;
    proteger_souris_en_cas_de_plantage();

    let resultat = boucle(&mut terminal, &mut app);
    app.arreter();

    // On restaure le terminal dans tous les cas, avant de renvoyer une erreur éventuelle.
    // `let _ =` : on ignore volontairement une erreur ici, on est déjà en train de sortir.
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    resultat
}

/// L'interface (qui pourra supprimer des fichiers) ne tourne jamais en root (D-11).
fn verifier_pas_root(est_root: bool) -> anyhow::Result<()> {
    if est_root {
        anyhow::bail!(
            "l'interface ne se lance pas en root. Lancez « jdd » sans sudo ; \
             seul « sudo jdd scan --privileged » utilise les droits root, en lecture seule."
        );
    }
    Ok(())
}

/// Si le programme plante, rend la souris au terminal avant tout le reste.
///
/// Sans cela, le terminal continuerait d'afficher des codes bizarres à chaque
/// mouvement de souris après le plantage.
fn proteger_souris_en_cas_de_plantage() {
    let precedent = std::panic::take_hook();
    // `Box::new(move |info| …)` : une fonction anonyme (« closure ») qui
    // emporte avec elle (`move`) le gestionnaire précédent, appelé ensuite.
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        precedent(info);
    }));
}

/// Boucle principale : dessiner, attendre un événement (ou un délai), mettre à jour.
fn boucle(terminal: &mut DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
    while !app.doit_quitter {
        app.verifier_scan();
        terminal.draw(|frame| dessiner(frame, app))?;

        // On attend un événement, mais pas indéfiniment : pendant un scan, on
        // redessine 10 fois par seconde pour animer la progression.
        let attente = if app.scan.is_some() {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(500)
        };
        if !event::poll(attente)? {
            continue;
        }

        // L'opérateur `?` : si `event::read()` échoue, la fonction s'arrête ici
        // et renvoie l'erreur à l'appelant. Sinon on récupère la valeur.
        match event::read()? {
            // Certains terminaux signalent aussi le relâchement des touches : on l'ignore.
            Event::Key(touche) if touche.kind == KeyEventKind::Press => app.gerer_touche(touche),
            Event::Mouse(souris) => app.gerer_souris(souris),
            // Redimensionnement et autres : on redessine simplement au tour suivant.
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_interface_refuse_de_se_lancer_en_root() {
        assert!(verifier_pas_root(true).is_err());
    }

    #[test]
    fn l_interface_se_lance_en_utilisateur_normal() {
        assert!(verifier_pas_root(false).is_ok());
    }
}

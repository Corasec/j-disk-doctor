//! Interface terminal (Ratatui).
//!
//! - `onglet` : la liste des onglets ;
//! - `app` : l'état de l'interface et la réaction au clavier et à la souris
//!   (testable sans terminal) ;
//! - `vue` : le dessin de l'écran à partir de l'état ;
//! - `zones` : les zones cliquables (quelle cible sous la souris ?) ;
//! - `theme` : couleurs et styles ;
//! - `aide` : le contenu de l'onglet Aide.

mod aide;
mod app;
mod onglet;
mod theme;
mod vue;
mod zones;

pub use app::App;
pub use onglet::Onglet;
pub use theme::Palette;
pub use vue::dessiner;
pub use zones::{Action, Cible, Zones};

use std::io::stdout;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;

/// Ouvre l'interface et la fait tourner jusqu'à ce que l'utilisateur quitte.
pub fn lancer() -> anyhow::Result<()> {
    // `init` passe le terminal en plein écran et installe une protection qui
    // le remet en état si le programme plante.
    let mut terminal = ratatui::init();
    // Demande au terminal de nous envoyer les clics, la molette et les mouvements.
    execute!(stdout(), EnableMouseCapture)?;
    proteger_souris_en_cas_de_plantage();

    let resultat = boucle(&mut terminal, &mut App::nouvelle());

    // On restaure le terminal dans tous les cas, avant de renvoyer une erreur éventuelle.
    // `let _ =` : on ignore volontairement une erreur ici, on est déjà en train de sortir.
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    resultat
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

/// Boucle principale : dessiner, attendre un événement, mettre à jour l'état.
fn boucle(terminal: &mut DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
    while !app.doit_quitter {
        terminal.draw(|frame| dessiner(frame, app))?;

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

//! Interface terminal (Ratatui).
//!
//! - `onglet` : la liste des onglets ;
//! - `app` : l'état de l'interface et la réaction aux touches (testable sans terminal) ;
//! - `vue` : le dessin de l'écran à partir de l'état.

mod app;
mod onglet;
mod vue;

pub use app::App;
pub use onglet::Onglet;
pub use vue::dessiner;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};

/// Ouvre l'interface et la fait tourner jusqu'à ce que l'utilisateur quitte.
pub fn lancer() -> anyhow::Result<()> {
    // `init` passe le terminal en plein écran et installe une protection qui
    // le remet en état si le programme plante.
    let mut terminal = ratatui::init();
    let resultat = boucle(&mut terminal, &mut App::default());
    // On restaure le terminal dans tous les cas, avant de renvoyer une erreur éventuelle.
    ratatui::restore();
    resultat
}

/// Boucle principale : dessiner, attendre un événement, mettre à jour l'état.
fn boucle(terminal: &mut DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
    while !app.doit_quitter {
        terminal.draw(|frame| dessiner(frame, app))?;

        // L'opérateur `?` : si `event::read()` échoue, la fonction s'arrête ici
        // et renvoie l'erreur à l'appelant. Sinon on récupère la valeur.
        if let Event::Key(touche) = event::read()? {
            // Certains terminaux signalent aussi le relâchement des touches : on l'ignore.
            if touche.kind == KeyEventKind::Press {
                app.gerer_touche(touche);
            }
        }
    }
    Ok(())
}

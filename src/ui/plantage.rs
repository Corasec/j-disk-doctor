//! Le terminal toujours rendu dans un bon état : plantages et signaux.
//!
//! - **Plantage du fil principal** (celui qui dessine) : l'interface
//!   s'arrête ; on rend la souris, puis `ratatui` remet le terminal en état
//!   (écran normal, clavier normal) et le message du plantage s'affiche.
//! - **Plantage d'un fil d'arrière-plan** (scan, doublons, Dev…, AUDIT
//!   L2-1) : l'interface continue. Le terminal ne doit donc pas être rendu,
//!   et le message ne doit pas s'écrire par-dessus l'écran : il est gardé,
//!   puis affiché dans la barre d'état par la boucle ([`prendre_message`]).
//! - **SIGTERM, SIGHUP** (`kill`, fermeture de la session, AUDIT L2-4) :
//!   au lieu de mourir sur place en laissant le terminal en mode brut,
//!   l'outil note la demande ([`arret_demande`]) et la boucle sort
//!   normalement, en remettant le terminal en état.

use std::io::stdout;
use std::panic::PanicHookInfo;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ratatui::crossterm::event::DisableMouseCapture;
use ratatui::crossterm::execute;

/// Le message du dernier plantage d'un fil d'arrière-plan, pas encore affiché.
static MESSAGE: Mutex<Option<String>> = Mutex::new(None);

/// Un signal d'arrêt est arrivé.
static ARRET: AtomicBool = AtomicBool::new(false);

/// Installe le gestionnaire de plantage, **après** `ratatui::init` (qui
/// installe le sien, appelé ensuite pour le seul fil principal).
pub(super) fn proteger_le_terminal() {
    let precedent = std::panic::take_hook();
    // `Box::new(move |info| …)` : une fonction anonyme (« closure ») qui
    // emporte avec elle (`move`) le gestionnaire précédent.
    std::panic::set_hook(Box::new(move |info| {
        // Un décodeur d'image qui plante est rattrapé (E7-5) : l'image est
        // écartée, l'interface continue. Rien à faire.
        if crate::doublons::images::plantage_rattrape() {
            return;
        }
        if !est_le_fil_principal(std::thread::current().name()) {
            noter(decrire(info));
            return;
        }
        let _ = execute!(stdout(), DisableMouseCapture);
        precedent(info);
    }));
}

/// Le fil principal du programme s'appelle `main` ; ceux qu'on lance n'ont
/// pas de nom (ou un autre).
fn est_le_fil_principal(nom: Option<&str>) -> bool {
    nom == Some("main")
}

/// « fichier:ligne : message », assez pour signaler le problème.
fn decrire(info: &PanicHookInfo) -> String {
    // Le message est un `&str` ou un `String` selon la façon dont le
    // plantage a été déclenché : `downcast_ref` essaie chaque type.
    let texte = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "cause inconnue".into());
    match info.location() {
        Some(lieu) => format!("{texte} ({}:{})", lieu.file(), lieu.line()),
        None => texte,
    }
}

fn noter(message: String) {
    // Un verrou « empoisonné » (un plantage pendant qu'on le tenait) reste
    // utilisable : `into_inner` récupère la valeur quand même.
    let mut garde = MESSAGE.lock().unwrap_or_else(|e| e.into_inner());
    garde.get_or_insert(message);
}

/// Le message à afficher si un fil d'arrière-plan a planté depuis le dernier
/// appel (le premier seulement : les suivants en découlent souvent).
pub(super) fn prendre_message() -> Option<String> {
    let mut garde = MESSAGE.lock().unwrap_or_else(|e| e.into_inner());
    garde.take().map(|cause| {
        format!(
            "Un calcul en arrière-plan s'est arrêté brutalement (défaut à signaler ; le reste continue) : {}",
            crate::format::nom_affichable(&cause)
        )
    })
}

/// Le gestionnaire de signal : il ne fait que lever un drapeau (une écriture
/// atomique, permise dans un gestionnaire de signal).
extern "C" fn demander_arret(_signal: nix::libc::c_int) {
    ARRET.store(true, Ordering::Relaxed);
}

/// SIGTERM et SIGHUP demandent un arrêt propre au lieu de tuer l'outil.
pub(super) fn rattraper_les_signaux_d_arret() {
    use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
    // `SA_RESTART` : une lecture du clavier interrompue par le signal
    // reprend d'elle-même au lieu d'échouer.
    let action = SigAction::new(
        SigHandler::Handler(demander_arret),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    for signal in [Signal::SIGTERM, Signal::SIGHUP] {
        // `unsafe` : le compilateur ne peut pas vérifier qu'un gestionnaire
        // de signal est sûr ; le nôtre ne fait qu'une écriture atomique.
        let _ = unsafe { sigaction(signal, &action) };
    }
}

/// Un signal d'arrêt est-il arrivé ?
pub(super) fn arret_demande() -> bool {
    ARRET.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_le_fil_main_est_le_fil_principal() {
        assert!(est_le_fil_principal(Some("main")));
        assert!(!est_le_fil_principal(None), "fil lancé sans nom (scan…)");
        assert!(!est_le_fil_principal(Some("rayon-1")));
    }

    #[test]
    fn le_premier_plantage_est_affiche_une_seule_fois() {
        noter("index hors limites (src/x.rs:3)".into());
        noter("suite du premier".into());

        let message = prendre_message().unwrap();

        assert!(message.contains("s'est arrêté brutalement"), "{message}");
        assert!(
            message.contains("index hors limites (src/x.rs:3)"),
            "{message}"
        );
        assert!(!message.contains("suite"), "{message}");
        assert_eq!(prendre_message(), None);
    }
}

//! Le terminal toujours rendu dans un bon état : plantages et signaux.
//!
//! - **Plantage du fil principal** (celui qui dessine) : l'interface
//!   s'arrête ; on rend la souris, puis `ratatui` remet le terminal en état
//!   (écran normal, clavier normal) et le message du plantage s'affiche.
//! - **Plantage d'un fil d'arrière-plan** (scan, doublons, Dev…, AUDIT
//!   L2-1) : l'interface continue. Le terminal ne doit donc pas être rendu,
//!   et le message ne doit pas s'écrire par-dessus l'écran : il est gardé,
//!   puis affiché dans la barre d'état par la boucle ([`prendre_message`]).
//! - **SIGTERM** (`kill`, AUDIT L2-4) : au lieu de mourir sur place en
//!   laissant le terminal en mode brut, l'outil note la demande
//!   ([`arret_demande`]) et la boucle sort normalement, en remettant le
//!   terminal en état.
//! - **Terminal fermé** (fenêtre fermée, session coupée) : SIGHUP garde son
//!   effet par défaut, l'arrêt immédiat (il n'y a plus de terminal à remettre
//!   en état). Si le signal n'arrive pas (ignoré, ou envoyé à un autre
//!   programme), l'attente du clavier voit la fermeture
//!   ([`attendre_le_terminal`]) et la boucle sort.
//! - **SIGINT, SIGQUIT** venus de l'extérieur (`kill -INT`, AUDIT L8-6) :
//!   comme SIGTERM. (Au clavier, Ctrl+C est une touche : le mode brut ne
//!   produit pas le signal.)
//! - **Suspension** (Ctrl+Z, SIGTSTP venu de l'extérieur, AUDIT L8-1) : la
//!   boucle rend le terminal, puis l'outil s'arrête vraiment
//!   ([`se_suspendre`]) ; à la reprise (`fg`), elle remet l'interface. Après
//!   un arrêt qu'on ne peut pas rattraper (SIGSTOP), SIGCONT est noté
//!   ([`reprise_notee`]) pour remettre l'interface que le shell a défaite.

use std::io::stdout;
use std::os::fd::AsFd;
use std::panic::PanicHookInfo;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags};
use rustix::io::Errno;

use ratatui::crossterm::event::DisableMouseCapture;
use ratatui::crossterm::execute;

/// Le message du dernier plantage d'un fil d'arrière-plan, pas encore affiché.
static MESSAGE: Mutex<Option<String>> = Mutex::new(None);

/// Un signal d'arrêt est arrivé.
static ARRET: AtomicBool = AtomicBool::new(false);
/// SIGTSTP est arrivé : la boucle doit suspendre l'outil.
static SUSPENSION: AtomicBool = AtomicBool::new(false);
/// SIGCONT est arrivé : l'outil reprend après un arrêt.
static REPRISE: AtomicBool = AtomicBool::new(false);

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

extern "C" fn demander_suspension(_signal: nix::libc::c_int) {
    SUSPENSION.store(true, Ordering::Relaxed);
}

extern "C" fn noter_reprise(_signal: nix::libc::c_int) {
    REPRISE.store(true, Ordering::Relaxed);
}

/// Installe `gestionnaire` pour `signal`. `SA_RESTART` : une lecture
/// interrompue par le signal reprend d'elle-même au lieu d'échouer.
fn installer(signal: nix::sys::signal::Signal, gestionnaire: extern "C" fn(nix::libc::c_int)) {
    use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, sigaction};
    let action = SigAction::new(
        SigHandler::Handler(gestionnaire),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // `unsafe` : le compilateur ne peut pas vérifier qu'un gestionnaire de
    // signal est sûr ; les nôtres ne font qu'une écriture atomique.
    let _ = unsafe { sigaction(signal, &action) };
}

/// SIGTERM, SIGINT et SIGQUIT demandent un arrêt propre au lieu de tuer
/// l'outil ; SIGTSTP une suspension propre ; SIGCONT est noté.
///
/// Pas SIGHUP : rattrapé, il empêchait l'arrêt quand on ferme la fenêtre du
/// terminal, et `crossterm` tournait alors en boucle sur un terminal disparu,
/// en occupant un cœur du processeur (voir [`attendre_le_terminal`]).
pub(super) fn rattraper_les_signaux() {
    use nix::sys::signal::Signal;
    for signal in [Signal::SIGTERM, Signal::SIGINT, Signal::SIGQUIT] {
        installer(signal, demander_arret);
    }
    installer(Signal::SIGTSTP, demander_suspension);
    installer(Signal::SIGCONT, noter_reprise);
}

/// Un SIGTSTP est-il arrivé ? (La demande est consommée.)
pub(super) fn suspension_demandee() -> bool {
    SUSPENSION.swap(false, Ordering::Relaxed)
}

/// Un SIGCONT est-il arrivé ? (La reprise est consommée.)
pub(super) fn reprise_notee() -> bool {
    REPRISE.swap(false, Ordering::Relaxed)
}

/// Peut-on se suspendre ? Il faut un shell qui gère les tâches (`fg`) : il
/// a mis l'outil dans son propre groupe de processus, distinct de la
/// session. Lancé directement par le terminal (`gnome-terminal -- jdd`) ou
/// par `sh -c`, l'outil est dans le groupe de la session : le système
/// ignorerait l'arrêt (groupe « orphelin »), et personne ne pourrait le
/// reprendre.
pub(super) fn suspension_possible() -> bool {
    rustix::process::getsid(None).is_ok_and(|session| session != rustix::process::getpgrp())
}

/// Arrête vraiment l'outil, jusqu'à `fg` (le terminal a été rendu avant).
///
/// Notre gestionnaire de SIGTSTP n'arrête rien : on remet l'effet par
/// défaut (l'arrêt), on s'envoie le signal, et l'exécution reprend ici au
/// retour ; on remet alors notre gestionnaire.
pub(super) fn se_suspendre() {
    use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};
    let defaut = SigAction::new(SigHandler::SigDfl, SaFlags::empty(), SigSet::empty());
    // `unsafe` : l'effet par défaut d'un signal est toujours sûr.
    let _ = unsafe { sigaction(Signal::SIGTSTP, &defaut) };
    let _ = raise(Signal::SIGTSTP);
    installer(Signal::SIGTSTP, demander_suspension);
    // La reprise est traitée par l'appelant : la noter ne servirait à rien.
    REPRISE.store(false, Ordering::Relaxed);
}

/// Pendant une commande lancée hors de l'interface, Ctrl+Z doit arrêter la
/// commande **et** l'outil, comme avant (le shell les reprend ensemble
/// avec `fg`) : SIGTSTP retrouve son effet par défaut le temps de la
/// commande. Notre gestionnaire laisserait l'outil attendre une commande
/// arrêtée, et le shell attendre l'outil.
pub(super) struct SuspensionParDefaut;

impl SuspensionParDefaut {
    pub(super) fn installer() -> Self {
        use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
        let defaut = SigAction::new(SigHandler::SigDfl, SaFlags::empty(), SigSet::empty());
        // `unsafe` : l'effet par défaut d'un signal est toujours sûr.
        let _ = unsafe { sigaction(Signal::SIGTSTP, &defaut) };
        Self
    }
}

impl Drop for SuspensionParDefaut {
    fn drop(&mut self) {
        installer(nix::sys::signal::Signal::SIGTSTP, demander_suspension);
    }
}

/// Attend Entrée après une commande lancée hors de l'interface, sauf si un
/// arrêt est demandé (SIGTERM pendant la commande, AUDIT L8-7) ou si le
/// terminal est fermé. Le terminal est alors en mode ligne : il n'est
/// « prêt à lire » qu'une fois la ligne entière tapée.
pub(super) fn attendre_entree() {
    use std::io::BufRead;
    let entree = std::io::stdin();
    while !arret_demande() {
        match etat_du_terminal(&entree, Duration::from_millis(200)) {
            Ok(Attente::Rien) => {}
            Ok(Attente::Evenement) => {
                let _ = entree.lock().read_line(&mut String::new());
                return;
            }
            Ok(Attente::Ferme) | Err(_) => return,
        }
    }
}

/// Ce qu'a donné l'attente du terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Attente {
    /// Rien pendant le délai (ou un signal l'a interrompue).
    Rien,
    /// Une touche, un clic ou un redimensionnement est prêt à être lu.
    Evenement,
    /// Le terminal a été fermé : il faut sortir.
    Ferme,
}

/// Attend une touche ou un clic, `delai` au plus.
///
/// Pourquoi ne pas simplement appeler `crossterm::event::poll` ? Quand le
/// terminal est fermé, sa lecture répond « fin de fichier » ; `crossterm`
/// (0.29) relit alors **sans fin**, sans jamais rendre la main : l'outil
/// restait en vie, invisible, un cœur du processeur à 100 %. On attend donc
/// d'abord nous-mêmes (`poll`) sur le terminal, qui signale sa fermeture
/// (`POLLHUP`), et on n'appelle `crossterm` que quand il y a quelque chose à
/// lire. Un SIGTERM interrompt aussi cette attente aussitôt.
pub(super) fn attendre_le_terminal(delai: Duration) -> std::io::Result<Attente> {
    use ratatui::crossterm::event;
    use std::io::IsTerminal;
    let entree = std::io::stdin();
    // `crossterm` lit l'entrée standard quand c'est un terminal (sinon
    // `/dev/tty`, qu'on laisse alors à sa seule attente).
    if !entree.is_terminal() {
        return Ok(if event::poll(delai)? {
            Attente::Evenement
        } else {
            Attente::Rien
        });
    }
    // Déjà fermé ? (avant de laisser `crossterm` lire)
    if etat_du_terminal(&entree, Duration::ZERO)? == Attente::Ferme {
        return Ok(Attente::Ferme);
    }
    // Des événements déjà lus et gardés par `crossterm` (il en lit parfois
    // plusieurs d'un coup), ou des octets en attente.
    if event::poll(Duration::ZERO)? {
        return Ok(Attente::Evenement);
    }
    etat_du_terminal(&entree, delai)
}

/// `poll` sur le terminal : prêt, fermé, ou rien pendant `delai`.
fn etat_du_terminal(entree: &impl AsFd, delai: Duration) -> std::io::Result<Attente> {
    let attente = rustix::time::Timespec {
        tv_sec: i64::try_from(delai.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: i64::from(delai.subsec_nanos()),
    };
    let mut attendus = [PollFd::new(entree, PollFlags::IN)];
    match rustix::event::poll(&mut attendus, Some(&attente)) {
        Ok(0) | Err(Errno::INTR) => Ok(Attente::Rien),
        Ok(_) => Ok(attente_d_apres(attendus[0].revents())),
        Err(e) => Err(e.into()),
    }
}

/// Fermeture (`HUP`), erreur ou descripteur invalide l'emportent sur des
/// octets à lire : ce qui reste à lire n'a plus personne pour y répondre.
fn attente_d_apres(revents: PollFlags) -> Attente {
    if revents.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
        Attente::Ferme
    } else if revents.contains(PollFlags::IN) {
        Attente::Evenement
    } else {
        Attente::Rien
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
    fn un_terminal_ferme_l_emporte_sur_ce_qui_reste_a_lire() {
        assert_eq!(
            attente_d_apres(PollFlags::IN | PollFlags::HUP),
            Attente::Ferme
        );
        assert_eq!(attente_d_apres(PollFlags::ERR), Attente::Ferme);
        assert_eq!(attente_d_apres(PollFlags::IN), Attente::Evenement);
        assert_eq!(attente_d_apres(PollFlags::empty()), Attente::Rien);
    }

    #[test]
    fn la_fermeture_de_l_autre_bout_est_vue_sans_attendre() {
        // Un tube dont l'écrivain est fermé : comme un terminal fermé, sa
        // lecture répond « fin de fichier » et `poll` signale `HUP`.
        let (lecture, ecriture) = std::io::pipe().unwrap();
        drop(ecriture);

        let debut = std::time::Instant::now();
        let attente = etat_du_terminal(&lecture, Duration::from_secs(5)).unwrap();

        assert_eq!(attente, Attente::Ferme);
        assert!(debut.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn une_reprise_est_notee_une_seule_fois() {
        // SIGCONT seulement : un SIGTSTP mal rattrapé arrêterait les tests.
        installer(nix::sys::signal::Signal::SIGCONT, noter_reprise);

        nix::sys::signal::raise(nix::sys::signal::Signal::SIGCONT).unwrap();

        assert!(reprise_notee());
        assert!(!reprise_notee(), "consommée");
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

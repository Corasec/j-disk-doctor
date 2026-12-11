//! Les programmes que l'outil interroge en arrière-plan (`git`, `docker`,
//! les gestionnaires de paquets) : toujours avec un délai, et jamais laissés
//! derrière lui (AUDIT L8-2, L8-3).
//!
//! - [`interroger`] lance le programme, lit ses sorties et l'arrête s'il ne
//!   répond pas dans le délai ;
//! - [`arreter_tout`] arrête, à la sortie de l'outil, ceux qui tournent
//!   encore (sinon un `git` bloqué sur un disque réseau survivrait à `jdd`).
//!
//! Les commandes officielles lancées à la demande de l'utilisateur
//! (`commande.rs`) ne passent pas par ici : elles tournent au premier plan,
//! sous ses yeux.

use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Ce qu'a rendu un programme qui a fini à temps.
#[derive(Debug)]
pub struct Sortie {
    pub statut: ExitStatus,
    pub sortie: Vec<u8>,
    pub erreurs: Vec<u8>,
}

/// Pourquoi on n'a pas de [`Sortie`].
#[derive(Debug)]
pub enum Echec {
    /// Le programme n'a pas pu être lancé (absent, droits…).
    Lancement(std::io::Error),
    /// Il n'a pas fini dans le délai : il a été arrêté.
    Delai,
}

/// Les numéros des programmes en cours. Un programme fini mais pas encore
/// « attendu » garde son numéro (le système ne le redonne pas) : on retire
/// donc le numéro **sous le verrou**, au moment même où on l'attend, pour
/// que [`arreter_tout`] ne vise jamais le numéro d'un autre processus.
struct Registre(Mutex<Vec<u32>>);

/// Le registre de l'outil (les tests ont chacun le leur).
static EN_COURS: Registre = Registre(Mutex::new(Vec::new()));

/// Lance `commande`, sans entrée, et attend sa fin, `delai` au plus.
///
/// Les sorties sont lues dans des fils : un programme bavard ne bloque pas
/// en remplissant le tuyau pendant qu'on attend sa fin.
pub fn interroger(commande: &mut Command, delai: Duration) -> Result<Sortie, Echec> {
    EN_COURS.interroger(commande, delai)
}

/// Arrête les programmes encore en cours. Appelé à la sortie de l'outil.
pub fn arreter_tout() {
    EN_COURS.arreter_tout();
}

impl Registre {
    fn interroger(&self, commande: &mut Command, delai: Duration) -> Result<Sortie, Echec> {
        commande
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut enfant = lancer(commande)?;
        let pid = enfant.id();
        self.verrou().push(pid);

        let lire_tout = |flux: Option<Box<dyn Read + Send>>| {
            std::thread::spawn(move || {
                let mut texte = Vec::new();
                if let Some(mut f) = flux {
                    let _ = f.read_to_end(&mut texte);
                }
                texte
            })
        };
        let sortie = lire_tout(enfant.stdout.take().map(|f| Box::new(f) as _));
        let erreurs = lire_tout(enfant.stderr.take().map(|f| Box::new(f) as _));

        let fin = Instant::now() + delai;
        let statut = loop {
            {
                let mut en_cours = self.verrou();
                match enfant.try_wait() {
                    Ok(Some(statut)) => {
                        en_cours.retain(|&p| p != pid);
                        break statut;
                    }
                    Ok(None) if Instant::now() < fin => {}
                    // Trop long (ou attente impossible) : on l'arrête.
                    _ => {
                        let _ = enfant.kill();
                        let _ = enfant.wait();
                        en_cours.retain(|&p| p != pid);
                        // Les fils de lecture ne sont pas attendus : un
                        // sous-processus pourrait garder les tuyaux ouverts.
                        return Err(Echec::Delai);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        Ok(Sortie {
            statut,
            sortie: sortie.join().unwrap_or_default(),
            erreurs: erreurs.join().unwrap_or_default(),
        })
    }

    fn arreter_tout(&self) {
        use nix::sys::signal::{Signal, kill};
        use nix::unistd::Pid;
        let mut en_cours = self.verrou();
        for pid in en_cours.drain(..) {
            if let Ok(pid) = i32::try_from(pid) {
                let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
            }
        }
    }

    /// Le registre, même si un fil a paniqué en le tenant (son contenu, une
    /// simple liste de numéros, reste juste).
    fn verrou(&self) -> std::sync::MutexGuard<'_, Vec<u32>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn lancer(commande: &mut Command) -> Result<Child, Echec> {
    demarrer(commande).map_err(Echec::Lancement)
}

/// `spawn`, en réessayant sur « Text file busy » (ETXTBSY) : un programme
/// tout juste écrit, dont un autre processus garde un instant le descripteur
/// ouvert en écriture. Cas des tests, qui écrivent de faux programmes
/// pendant que d'autres tests, en parallèle, créent des processus (qui
/// héritent un instant de ce descripteur) ; cas aussi d'un programme en
/// cours de mise à jour. À utiliser pour tout lancement (AUDIT L6-1, L6-2).
pub fn demarrer(commande: &mut Command) -> std::io::Result<Child> {
    const ETXTBSY: i32 = 26;
    let mut essais = 0;
    loop {
        match commande.spawn() {
            Err(e) if e.raw_os_error() == Some(ETXTBSY) && essais < 10 => {
                essais += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            resultat => return resultat,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        c
    }

    #[test]
    fn la_sortie_et_le_code_sont_rendus() {
        let s = interroger(
            &mut sh("echo bonjour; echo oups >&2; exit 3"),
            Duration::from_secs(10),
        )
        .unwrap();

        assert_eq!(s.sortie, b"bonjour\n");
        assert_eq!(s.erreurs, b"oups\n");
        assert_eq!(s.statut.code(), Some(3));
    }

    #[test]
    fn un_programme_qui_ne_repond_pas_est_arrete_au_bout_du_delai() {
        let debut = Instant::now();

        let r = interroger(&mut sh("exec sleep 30"), Duration::from_millis(200));

        assert!(matches!(r, Err(Echec::Delai)), "{r:?}");
        assert!(debut.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn un_programme_absent_est_un_echec_de_lancement() {
        let r = interroger(
            &mut Command::new("/chemin/inexistant/programme"),
            Duration::from_secs(1),
        );
        assert!(matches!(r, Err(Echec::Lancement(_))), "{r:?}");
    }

    #[test]
    fn arreter_tout_arrete_les_programmes_en_cours() {
        // Préparer : un registre à part (celui de l'outil sert aux autres
        // tests, en parallèle) et un programme qui ne rendra pas la main
        static REGISTRE: Registre = Registre(Mutex::new(Vec::new()));
        let fil = std::thread::spawn(|| {
            REGISTRE.interroger(&mut sh("exec sleep 30"), Duration::from_secs(60))
        });
        let debut = Instant::now();
        while REGISTRE.verrou().is_empty() && debut.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }

        // Agir
        REGISTRE.arreter_tout();

        // Vérifier : il a fini aussitôt, tué (pas de code de sortie)
        let sortie = fil.join().unwrap().unwrap();
        assert_eq!(sortie.statut.code(), None);
        assert!(debut.elapsed() < Duration::from_secs(10));
        assert!(REGISTRE.verrou().is_empty());
    }
}

//! Interface terminal (Ratatui).
//!
//! - `onglet` : la liste des onglets ;
//! - `app` : l'état de l'interface et la réaction au clavier et à la souris
//!   (testable sans terminal) ;
//! - `vue` : le dessin de l'écran à partir de l'état ;
//! - `zones` : les zones cliquables (quelle cible sous la souris ?) ;
//! - `defilement` : le défilement vertical du texte des fenêtres ;
//! - `theme` : couleurs et styles ;
//! - `aide` : le contenu de l'onglet Aide ;
//! - `explorateur` / `vue_explorateur` : navigation dans l'index, et son dessin ;
//! - `tache_scan` : le scan en arrière-plan ;
//! - `plantage` : le terminal toujours rendu dans un bon état (plantages, signaux).

mod aide;
mod app;
mod colonne;
pub mod curseur;
mod defilement;
pub mod explorateur;
pub mod gros_fichiers;
mod onglet;
pub mod onglet_applis;
pub mod onglet_caches;
pub mod onglet_dev;
pub mod onglet_docker;
pub mod onglet_doublons;
pub mod onglet_journal;
mod plantage;
pub mod reglages;
mod tache_scan;
pub mod theme;
pub mod treemap;
mod vue;
mod vue_applis;
mod vue_caches;
mod vue_commande;
mod vue_corbeille;
mod vue_dev;
mod vue_docker;
mod vue_doublons;
mod vue_evolution;
mod vue_explorateur;
mod vue_gros_fichiers;
mod vue_journal;
mod vue_panier;
mod vue_repartition;
mod vue_treemap;
mod zones;

pub use app::{App, Config, Fenetre, LecturePaquets, VueCorbeille};
pub use onglet::Onglet;
pub use theme::Palette;
pub use vue::dessiner;
pub use zones::{Action, Cible, Zones};

use std::io::{Write, stdout};
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};

use crate::commande::{self, Demande};

/// Ouvre l'interface et la fait tourner jusqu'à ce que l'utilisateur quitte.
pub fn lancer() -> anyhow::Result<()> {
    verifier_pas_root(rustix::process::geteuid().is_root())?;
    {
        use std::io::IsTerminal;
        verifier_terminal(
            std::io::stdout().is_terminal(),
            std::io::stdin().is_terminal() || std::fs::File::open("/dev/tty").is_ok(),
            std::env::var("TERM").ok().as_deref(),
        )?;
    }
    let variable = |nom| std::env::var(nom).ok();
    let avertissement_langue =
        langue_non_utf8(variable("LC_ALL"), variable("LC_CTYPE"), variable("LANG"));
    if let Some(avertissement) = &avertissement_langue {
        // Écrit avant le plein écran : on le retrouve en quittant.
        eprintln!("jdd : {avertissement}");
    }
    let mut app = App::nouvelle()?;
    // Tant que l'interface est ouverte, le scan planifié ne tourne pas
    // (E9-2) : le verrou tombe avec le processus, même s'il plante.
    let _verrou = app
        .config
        .as_ref()
        .and_then(|c| crate::planification::verrou_interface(&c.destination.dossier));
    // Un disque presque plein se dit dès l'ouverture (E9-2), avant le
    // message de bienvenue : quasi instantané (statvfs, aucun fichier lu).
    let seuil = crate::surveillance::Seuil {
        pourcent: app.alerte_pourcent,
        go: app.alerte_go,
    };
    let espaces = crate::surveillance::mesurer(&crate::surveillance::points_a_surveiller());
    if let Some(alerte) = crate::surveillance::message_au_lancement(
        &crate::surveillance::presque_pleines(&espaces, seuil),
    ) {
        app.message = Some(match app.message.take() {
            Some(bienvenue) => format!("{alerte} — {bienvenue}"),
            None => alerte,
        });
    }
    if let Some(avertissement) = avertissement_langue {
        // Message de bienvenue éventuel gardé : les deux se lisent avec M.
        app.message = Some(match app.message.take() {
            Some(bienvenue) => format!("{avertissement} — {bienvenue}"),
            None => avertissement,
        });
    }

    // `init` passe le terminal en plein écran et installe une protection qui
    // le remet en état si le programme plante.
    let mut terminal = ratatui::init();
    // E9-1 : la couleur du fond, demandée en mode brut, avant de lire le
    // clavier et la souris.
    if app.doit_interroger_le_terminal() {
        app.theme_terminal = theme::theme_du_terminal();
        app.appliquer_theme();
    }
    // Demande au terminal de nous envoyer les clics, la molette et les mouvements.
    execute!(stdout(), EnableMouseCapture)?;
    plantage::proteger_le_terminal();
    plantage::rattraper_les_signaux();

    let resultat = boucle(&mut terminal, &mut app);
    app.arreter();
    // git, docker, gestionnaires de paquets encore interrogés : arrêtés,
    // pour ne rien laisser tourner derrière l'outil (AUDIT L8-3).
    crate::externe::arreter_tout();

    // On restaure le terminal dans tous les cas, avant de renvoyer une erreur éventuelle.
    // `let _ =` : on ignore volontairement une erreur ici, on est déjà en train de sortir.
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    resultat
}

/// L'interface (qui pourra supprimer des fichiers) ne tourne jamais en root (D-11).
fn verifier_pas_root(est_root: bool) -> anyhow::Result<()> {
    if est_root {
        anyhow::bail!("{}", crate::textes::t().interface_en_root());
    }
    Ok(())
}

/// L'interface a besoin d'un terminal (AUDIT L3-7) : pour y dessiner
/// (`sortie_terminal` : la sortie standard en est un) et pour lire le
/// clavier (`clavier` : l'entrée standard, ou à défaut `/dev/tty`). Sans
/// cette vérification, `ratatui` plantait avec un message anglais.
///
/// `TERM=dumb` (shell d'Emacs, sortie d'un éditeur…) : un terminal qui ne
/// sait ni déplacer le curseur ni effacer l'écran ; l'interface y serait
/// une bouillie de codes (AUDIT L4-5).
fn verifier_terminal(
    sortie_terminal: bool,
    clavier: bool,
    term: Option<&str>,
) -> anyhow::Result<()> {
    let t = crate::textes::t();
    if !clavier {
        anyhow::bail!(t.pas_de_clavier());
    }
    if !sortie_terminal {
        anyhow::bail!(t.sortie_pas_terminal());
    }
    if term == Some("dumb") {
        anyhow::bail!(t.terminal_dumb());
    }
    Ok(())
}

/// La langue du système dit-elle un autre jeu de caractères que l'UTF-8 ?
/// `jdd` dessine toujours en UTF-8 (cadres, barres, accents) : dans un
/// terminal en latin-1, l'écran serait illisible (AUDIT L4-5). La variable
/// qui compte est la première définie de `LC_ALL`, `LC_CTYPE`, `LANG`.
/// `C` et `POSIX` ne disent rien du terminal, presque toujours en UTF-8 :
/// pas d'avertissement. Un nom sans jeu de caractères (`fr_FR`) est en
/// latin-1 avec glibc : averti.
fn langue_non_utf8(
    lc_all: Option<String>,
    lc_ctype: Option<String>,
    lang: Option<String>,
) -> Option<String> {
    let (nom, valeur) = [("LC_ALL", lc_all), ("LC_CTYPE", lc_ctype), ("LANG", lang)]
        .into_iter()
        // `find_map` : le premier couple dont la valeur existe et n'est pas vide.
        .find_map(|(nom, v)| v.filter(|v| !v.is_empty()).map(|v| (nom, v)))?;
    let minuscules = valeur.to_lowercase();
    if matches!(valeur.as_str(), "C" | "POSIX")
        || minuscules.contains("utf-8")
        || minuscules.contains("utf8")
    {
        return None;
    }
    Some(crate::textes::t().langue_non_utf8(nom, &valeur))
}

/// Boucle principale : dessiner, attendre un événement (ou un délai), mettre à jour.
fn boucle(terminal: &mut DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
    // SIGTERM : on sort comme avec `q` (AUDIT L2-4).
    while !app.doit_quitter && !plantage::arret_demande() {
        // Ctrl+Z ou SIGTSTP : suspendre ; SIGCONT après un arrêt subi
        // (SIGSTOP) : remettre l'interface que le shell a défaite (AUDIT L8-1).
        let ctrl_z = std::mem::take(&mut app.suspendre);
        if ctrl_z || plantage::suspension_demandee() {
            if plantage::suspension_possible() {
                suspendre(terminal)?;
            } else if ctrl_z {
                app.message = Some(crate::textes::t().ctrl_z_sans_effet().into());
            }
            continue;
        }
        if plantage::reprise_notee() {
            // Le shell a remis le terminal en mode ligne sans que `crossterm`
            // le sache : il croit le mode brut toujours actif et
            // `enable_raw_mode` ne ferait rien. On défait donc d'abord.
            quitter_l_interface()?;
            rentrer(terminal)?;
            continue;
        }
        // Une commande confirmée : l'interface s'efface le temps qu'elle tourne.
        if let Some(lot) = app.lot_a_lancer.take() {
            let bilans = lancer_lot_hors_interface(terminal, &lot)?;
            app.lot_docker_termine(bilans);
            continue;
        }
        if let Some(demande) = app.commande_a_lancer.take() {
            let bilan = lancer_hors_interface(terminal, &demande)?;
            app.commande_terminee(bilan);
            continue;
        }
        // `C` : la copie, ici parce qu'OSC 52 s'écrit vers le terminal.
        if let Some(lignes) = app.a_copier.take() {
            let env = crate::presse_papiers::Environnement::actuel();
            let issue = crate::presse_papiers::copier(&lignes, &env, &mut stdout());
            app.message = Some(crate::presse_papiers::message(&issue, &lignes));
        }
        app.verifier_scan();
        app.verifier_doublons();
        app.verifier_images();
        app.verifier_petits();
        app.dev.relever();
        app.docker.relever();
        app.applis.relever();
        app.relever_paquets();
        app.relever_partage_panier();
        // Un fil d'arrière-plan a planté : on le dit, l'interface continue.
        // Après les `verifier_*`, pour remplacer leur message plus vague.
        if let Some(message) = plantage::prendre_message() {
            app.message = Some(message);
        }
        terminal.draw(|frame| dessiner(frame, app))?;

        // On attend un événement, mais pas indéfiniment : pendant un scan, on
        // redessine 10 fois par seconde pour animer la progression.
        let attente = if app.scan.is_some()
            || app.rescan.is_some()
            || app.doublons.recherche.is_some()
            || app.dev.analyse_en_cours()
            || app.docker.en_cours()
            || app.applis.en_cours()
            || app.applis.mesure_en_cours().is_some()
            || app.partage_en_cours()
        {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(500)
        };
        // Notre propre attente, pas celle de `crossterm` : elle voit un
        // terminal fermé (voir `plantage::attendre_le_terminal`).
        match plantage::attendre_le_terminal(attente)? {
            plantage::Attente::Rien => continue,
            plantage::Attente::Evenement => {}
            // Plus de terminal : rien à remettre en état, on sort.
            plantage::Attente::Ferme => break,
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

/// Rend le terminal au shell, s'arrête jusqu'à `fg`, puis remet l'interface.
fn suspendre(terminal: &mut DefaultTerminal) -> anyhow::Result<()> {
    quitter_l_interface()?;
    plantage::se_suspendre();
    rentrer(terminal)
}

/// Écran normal, clavier normal, sans souris.
fn quitter_l_interface() -> anyhow::Result<()> {
    execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen)?;
    disable_raw_mode()?;
    Ok(())
}

/// Plein écran, clavier brut, souris, écran redessiné en entier.
fn rentrer(terminal: &mut DefaultTerminal) -> anyhow::Result<()> {
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    terminal.clear()?;
    Ok(())
}

/// Rend le terminal à la commande (écran normal, clavier normal, sans
/// souris), la lance, attend Entrée, puis remet l'interface.
///
/// `sudo` peut ainsi demander le mot de passe lui-même, et l'utilisateur voit
/// tout ce que la commande affiche.
fn lancer_hors_interface(
    terminal: &mut DefaultTerminal,
    demande: &Demande,
) -> anyhow::Result<commande::Bilan> {
    execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen)?;
    disable_raw_mode()?;

    let t = crate::textes::t();
    println!("\n{}", t.titre_commande(&demande.nom));
    println!("$ {}\n", demande.texte());
    if demande.avec_sudo() {
        println!("{}\n", t.sudo_mot_de_passe());
    }
    let bilan = {
        let _garde = plantage::SuspensionParDefaut::installer();
        commande::executer(demande)
    };
    match bilan.raison_echec() {
        None => println!("\n{}", t.termine()),
        Some(raison) => println!("\n{raison}."),
    }
    if !plantage::arret_demande() {
        print!("{}", t.entree_pour_revenir());
        let _ = stdout().flush();
        plantage::attendre_entree();
    }

    // Retour à l'interface (même pour sortir aussitôt : la sortie remet le
    // terminal en état depuis l'interface).
    rentrer(terminal)?;
    Ok(bilan)
}

/// Comme [`lancer_hors_interface`], pour une suite de commandes : chacune
/// est lancée même si la précédente a échoué (une image refusée n'empêche
/// pas de vider le cache).
fn lancer_lot_hors_interface(
    terminal: &mut DefaultTerminal,
    lot: &[Demande],
) -> anyhow::Result<Vec<commande::Bilan>> {
    execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen)?;
    disable_raw_mode()?;
    let t = crate::textes::t();
    println!("\n{}", t.titre_lot_docker(lot.len()));
    let mut bilans = Vec::new();
    let garde = plantage::SuspensionParDefaut::installer();
    for demande in lot {
        println!("\n· {}\n$ {}\n", demande.nom, demande.texte());
        let bilan = commande::executer(demande);
        if let Some(raison) = bilan.raison_echec() {
            println!("{raison}.");
        }
        bilans.push(bilan);
    }
    drop(garde);
    if !plantage::arret_demande() {
        print!("\n{} {}", t.termine(), t.entree_pour_revenir());
        let _ = stdout().flush();
        plantage::attendre_entree();
    }
    rentrer(terminal)?;
    Ok(bilans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_interface_refuse_de_se_lancer_en_root() {
        assert!(verifier_pas_root(true).is_err());
    }

    #[test]
    fn le_refus_en_root_est_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let erreur = verifier_pas_root(true).unwrap_err().to_string();
        assert!(
            erreur.starts_with("the interface does not run as root. Run \"jdd\" without sudo"),
            "{erreur}"
        );
    }

    #[test]
    fn l_interface_se_lance_en_utilisateur_normal() {
        assert!(verifier_pas_root(false).is_ok());
    }

    #[test]
    fn sans_terminal_l_interface_dit_quoi_faire() {
        let sans_clavier = verifier_terminal(true, false, None)
            .unwrap_err()
            .to_string();
        let sortie_redirigee = verifier_terminal(false, true, None)
            .unwrap_err()
            .to_string();

        assert!(sans_clavier.starts_with("aucun terminal"), "{sans_clavier}");
        assert!(
            sortie_redirigee.starts_with("la sortie n'est pas un terminal"),
            "{sortie_redirigee}"
        );
        for message in [sans_clavier, sortie_redirigee] {
            assert!(message.contains("jdd scan"), "{message}");
        }
        assert!(verifier_terminal(true, true, None).is_ok());
    }

    #[test]
    fn un_terminal_qui_ne_sait_pas_dessiner_est_refuse_avec_un_conseil() {
        let message = verifier_terminal(true, true, Some("dumb"))
            .unwrap_err()
            .to_string();

        assert!(message.contains("TERM=dumb"), "{message}");
        assert!(message.contains("jdd scan"), "{message}");
        for term in [
            "xterm-256color",
            "linux",
            "vt100",
            "screen",
            "tmux-256color",
        ] {
            assert!(verifier_terminal(true, true, Some(term)).is_ok(), "{term}");
        }
    }

    fn langue(lc_all: &str, lc_ctype: &str, lang: &str) -> Option<String> {
        let v = |s: &str| (!s.is_empty()).then(|| s.to_string());
        langue_non_utf8(v(lc_all), v(lc_ctype), v(lang))
    }

    #[test]
    fn une_langue_en_utf8_ou_sans_jeu_de_caracteres_connu_n_avertit_pas() {
        for lang in ["fr_FR.UTF-8", "en_US.utf8", "C.UTF-8", "C", "POSIX", ""] {
            assert_eq!(langue("", "", lang), None, "{lang}");
        }
    }

    #[test]
    fn une_langue_en_latin1_avertit_en_nommant_la_variable() {
        let message = langue("", "", "fr_FR.ISO-8859-1").expect("latin-1 averti");
        assert!(message.contains("LANG=fr_FR.ISO-8859-1"), "{message}");
        assert!(message.contains("LC_ALL=C.UTF-8 jdd"), "{message}");
        // Sans jeu de caractères : latin-1 avec glibc.
        assert!(langue("", "", "fr_FR").is_some());
        assert!(
            langue("", "fr_FR@euro", "fr_FR.UTF-8")
                .unwrap()
                .contains("LC_CTYPE=")
        );
    }

    #[test]
    fn lc_all_l_emporte_sur_les_autres() {
        assert_eq!(langue("C.UTF-8", "", "fr_FR.ISO-8859-1"), None);
        assert!(langue("de_DE.ISO-8859-15", "", "fr_FR.UTF-8").is_some());
    }
}

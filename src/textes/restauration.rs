//! Les textes de la restauration (`jdd restore`, D-17) et du script
//! qu'elle écrit.

use super::{Anglais, Francais};
use crate::restauration::machine::Famille;
use crate::restauration::{Avertissement, Pourquoi, Sorte};

/// Le nom d'une famille, le même dans les deux langues.
fn famille(f: Famille) -> &'static str {
    match f {
        Famille::Debian => "Debian/Ubuntu",
        Famille::Fedora => "Fedora/RHEL",
        Famille::Suse => "openSUSE",
        Famille::Arch => "Arch",
        Famille::Alpine => "Alpine",
        Famille::Gentoo => "Gentoo",
        Famille::Void => "Void",
        Famille::Atomique => "Fedora atomique (rpm-ostree)",
    }
}

/// Les textes de `jdd restore`.
pub trait TextesRestauration {
    // --- Ligne de commande -------------------------------------------------------
    fn cli_restore_a_propos(&self) -> &'static str;
    fn cli_restore_a_propos_long(&self) -> &'static str;
    fn cli_restore_archive(&self) -> &'static str;
    fn cli_restore_script(&self) -> &'static str;
    fn restauration_en_root(&self) -> &'static str;
    fn restauration_archive_illisible(&self, archive: &str, raison: &str) -> String;
    fn restauration_format_recent(&self) -> &'static str;
    fn restauration_sans_manifeste(&self) -> &'static str;
    fn restauration_archive_suspecte(&self, entree: &str) -> String;
    fn cli_restore_plan(&self) -> &'static str;
    fn restauration_rien_lance(&self, archive: &str) -> String;
    fn restauration_sans_terminal(&self, archive: &str) -> String;
    fn restauration_reprise(&self, faites: usize, total: usize) -> String;
    fn restauration_deja_faite(&self, date: &str) -> String;
    fn restauration_deja_faites(&self, nombre: usize) -> String;
    fn restauration_reprise_impossible(&self, erreur: &str) -> String;
    fn restauration_laisse(&self, chemin: &str, raison: &str) -> String;
    fn restauration_etape_ratee(&self) -> &'static str;
    fn restauration_sans_phrase(&self) -> &'static str;
    fn restauration_mauvaise_phrase(&self) -> &'static str;
    fn restauration_trois_essais(&self) -> &'static str;
    fn restauration_script_existe(&self, chemin: &str) -> String;
    fn restauration_script_impossible(&self, chemin: &str, erreur: &str) -> String;
    fn restauration_script_ecrit(&self, chemin: &str, etapes: usize) -> String;

    // --- Plan --------------------------------------------------------------------
    fn restauration_entete(
        &self,
        machine: &str,
        origine: &str,
        date: &str,
        ici: &str,
        famille: Option<Famille>,
    ) -> String;
    fn restauration_avertissement(&self, a: &Avertissement) -> String;
    fn restauration_titre(&self, sorte: &Sorte) -> String;
    fn restauration_a_la_main(&self) -> &'static str;
    fn restauration_pourquoi(&self, pourquoi: &Pourquoi) -> String;
    fn restauration_rien_a_faire(&self) -> &'static str;

    // --- Script ------------------------------------------------------------------
    fn script_entete(&self, entete: &str) -> String;
    fn script_etape(&self) -> &'static str;
    fn script_question(&self) -> &'static str;
    fn script_echec(&self) -> &'static str;
    fn script_quitte(&self) -> &'static str;
    fn script_sautees(&self) -> &'static str;
    fn script_fini(&self) -> &'static str;
    fn script_root(&self) -> &'static str;
    fn script_sans_terminal(&self) -> &'static str;
    fn script_sans_sudo(&self) -> &'static str;
    fn script_archive_absente(&self) -> &'static str;
    fn script_autre_archive(&self) -> &'static str;
    fn script_sans_sha256(&self) -> &'static str;
    fn script_archive_illisible(&self) -> &'static str;
    fn script_a_la_corbeille(&self) -> &'static str;
    fn script_poses(&self) -> &'static str;
    fn script_identiques(&self) -> &'static str;
    fn script_corbeille(&self) -> &'static str;
    fn script_manque(&self) -> &'static str;
    fn script_absents(&self) -> &'static str;
    fn script_deja_la(&self) -> &'static str;
    fn script_un_par_un(&self) -> &'static str;
    fn script_rates(&self) -> &'static str;
}

impl TextesRestauration for Francais {
    fn cli_restore_a_propos(&self) -> &'static str {
        "Restaure un snapshot sur cette machine, étape par étape ; ou montre le plan, ou l'écrit \
         en script"
    }
    fn cli_restore_a_propos_long(&self) -> &'static str {
        "Restaure un snapshot (jdd snapshot) sur cette machine, étape par étape : \
         paquets qui manquent, flatpaks et snaps, fichiers de configuration, secrets, \
         outils, extensions, dépôts git, images. Le plan dépend de la machine : les \
         paquets de la distribution ne sont réinstallés que dans la même famille \
         (Debian/Ubuntu, Fedora/RHEL, Arch…), sinon ils sont listés à installer à la \
         main.\n\n\
         Le plan est montré, puis chaque étape est demandée avant d'être lancée (oui, \
         sauter, tout le reste, quitter ; après un échec : réessayer, sauter, quitter). \
         Rien n'est écrasé : un fichier différent déjà présent part à la corbeille de jdd, \
         noté au journal. Les étapes faites sont notées : relancer reprend à la première \
         non faite.\n\n\
         --plan montre seulement le plan. --script écrit le même plan en script sh, \
         lisible, avec les mêmes questions, pour une machine sans jdd."
    }
    fn cli_restore_archive(&self) -> &'static str {
        "L'archive écrite par jdd snapshot"
    }
    fn cli_restore_script(&self) -> &'static str {
        "Écrit le plan en script sh, sans rien lancer"
    }
    fn restauration_en_root(&self) -> &'static str {
        "jdd restore se lance sous votre compte, pas en root : les étapes qui en ont besoin \
         demandent sudo elles-mêmes."
    }
    fn restauration_archive_illisible(&self, archive: &str, raison: &str) -> String {
        format!("L'archive {archive} ne peut pas être lue : {raison}.")
    }
    fn restauration_format_recent(&self) -> &'static str {
        "elle vient d'une version plus récente de jdd, à mettre à jour"
    }
    fn restauration_sans_manifeste(&self) -> &'static str {
        "pas de manifeste.toml : ce n'est pas un snapshot de jdd"
    }
    fn restauration_archive_suspecte(&self, entree: &str) -> String {
        format!(
            "l'élément « {entree} » sortirait du dossier où l'archive s'ouvre : elle n'est \
             pas utilisée"
        )
    }
    fn cli_restore_plan(&self) -> &'static str {
        "Montre le plan, sans rien lancer"
    }
    fn restauration_rien_lance(&self, archive: &str) -> String {
        format!(
            "Rien n'a été lancé. Pour restaurer étape par étape :\n  jdd restore {archive}\n\
             Ou en script, à relire avant :\n  jdd restore {archive} --script restaurer.sh"
        )
    }
    fn restauration_sans_terminal(&self, archive: &str) -> String {
        format!(
            "pas de terminal pour poser les questions : rien n'a été lancé. Lancez jdd restore \
             {archive} dans un terminal, ou écrivez un script avec --script"
        )
    }
    fn restauration_reprise(&self, faites: usize, total: usize) -> String {
        format!(
            "Reprise : {faites} étape{} sur {total} déjà faite{} lors d'un lancement précédent, \
             sautée{} cette fois.",
            crate::format::pluriel(faites),
            crate::format::pluriel(faites),
            crate::format::pluriel(faites)
        )
    }
    fn restauration_deja_faite(&self, date: &str) -> String {
        format!("déjà faite le {date}")
    }
    fn restauration_deja_faites(&self, nombre: usize) -> String {
        format!(
            "Déjà faite{} avant : {nombre}.",
            crate::format::pluriel(nombre)
        )
    }
    fn restauration_reprise_impossible(&self, erreur: &str) -> String {
        format!("L'étape n'a pas pu être notée pour une reprise : {erreur}.")
    }
    fn restauration_laisse(&self, chemin: &str, raison: &str) -> String {
        format!("laissé en place, le nouveau n'est pas posé : {chemin} ({raison})")
    }
    fn restauration_etape_ratee(&self) -> &'static str {
        "échec de l'étape"
    }
    fn restauration_sans_phrase(&self) -> &'static str {
        "pas de phrase de passe : les secrets ne sont pas ouverts"
    }
    fn restauration_mauvaise_phrase(&self) -> &'static str {
        "Ce n'est pas la bonne phrase."
    }
    fn restauration_trois_essais(&self) -> &'static str {
        "trois essais sans la bonne phrase : les secrets ne sont pas ouverts"
    }
    fn restauration_script_existe(&self, chemin: &str) -> String {
        format!("{chemin} existe déjà : il n'est pas remplacé. Choisissez un autre nom.")
    }
    fn restauration_script_impossible(&self, chemin: &str, erreur: &str) -> String {
        format!("Impossible d'écrire {chemin} : {erreur}.")
    }
    fn restauration_script_ecrit(&self, chemin: &str, etapes: usize) -> String {
        format!(
            "Script écrit : {chemin} ({etapes} étape{}). Lisez-le, puis lancez :\n  sh {chemin}",
            crate::format::pluriel(etapes)
        )
    }

    fn restauration_entete(
        &self,
        machine: &str,
        origine: &str,
        date: &str,
        ici: &str,
        f: Option<Famille>,
    ) -> String {
        let famille = f.map_or_else(
            || "famille inconnue".to_string(),
            |f| format!("famille {}", famille(f)),
        );
        format!(
            "Restauration du snapshot de « {machine} » ({origine}, {date})\n\
             sur cette machine : {ici}, {famille}"
        )
    }
    fn restauration_avertissement(&self, a: &Avertissement) -> String {
        match a {
            Avertissement::Architecture { origine, ici } => format!(
                "Attention : autre architecture ({origine} → {ici}) : certains paquets ou \
                 images peuvent ne pas exister ici."
            ),
            Avertissement::AutreFamille => "Attention : autre famille de distributions : les \
                                             paquets de la distribution sont à installer à la \
                                             main (leurs noms changent)."
                .into(),
            Avertissement::FamilleInconnue => "Attention : distribution non reconnue : les \
                                                paquets de la distribution sont à installer à \
                                                la main."
                .into(),
        }
    }
    fn restauration_titre(&self, sorte: &Sorte) -> String {
        match sorte {
            Sorte::Programme(p) => format!("Installer {p}, pour les étapes suivantes"),
            Sorte::Paquets(g) => format!("Paquets de la distribution ({})", g.nom()),
            Sorte::Flatpaks => "Flatpaks".into(),
            Sorte::Snaps => "Snaps".into(),
            Sorte::Configs => "Fichiers de configuration (rien n'est écrasé)".into(),
            Sorte::Etc => "Fichiers de /etc, déposés à part (rien n'est écrit dans /etc)".into(),
            Sorte::Secrets => "Secrets (phrase de passe du snapshot)".into(),
            Sorte::Dconf => "Réglages du bureau (dconf)".into(),
            Sorte::Crontab => "Crontab (remplace la crontab actuelle)".into(),
            Sorte::Outils => "Versions d'outils".into(),
            Sorte::Crates => "Programmes cargo install".into(),
            Sorte::Extensions => "Extensions d'éditeur".into(),
            Sorte::Depots => "Dépôts git (un dossier déjà là est laissé)".into(),
            Sorte::Images => "Images de conteneurs".into(),
        }
    }
    fn restauration_a_la_main(&self) -> &'static str {
        "À faire à la main"
    }
    fn restauration_pourquoi(&self, pourquoi: &Pourquoi) -> String {
        match pourquoi {
            Pourquoi::AutreFamille(g) => {
                format!(
                    "paquets {} d'une autre distribution (noms à vérifier)",
                    g.nom()
                )
            }
            Pourquoi::FamilleInconnue(g) => format!("paquets {}", g.nom()),
            Pourquoi::Nix => "paquets Nix (nix profile install)".into(),
            Pourquoi::SansProgramme(p) => format!("installer {p}, puis relancer"),
            Pourquoi::Refuse => "noms refusés (caractères inattendus dans le manifeste)".into(),
            Pourquoi::Etc { autre_famille } => format!(
                "/etc de l'ancienne machine, à comparer puis reporter avec sudo{}",
                if *autre_famille {
                    " (autre famille : chemins et formats peuvent différer)"
                } else {
                    ""
                }
            ),
        }
    }
    fn restauration_rien_a_faire(&self) -> &'static str {
        "Rien à faire : tout est déjà là."
    }

    fn script_entete(&self, entete: &str) -> String {
        format!(
            "Script de restauration écrit par J Disk Doctor (jdd restore --script).\n\
             {entete}\n\
             \n\
             Usage : sh restaurer.sh [archive]\n\
             Demande avant chaque étape : o (oui), n (sauter), t (tout le reste), q (quitter).\n\
             Rien n'est écrasé : un fichier différent déjà présent part à la corbeille."
        )
    }
    fn script_etape(&self) -> &'static str {
        "Étape"
    }
    fn script_question(&self) -> &'static str {
        "Lancer ? [o]ui, [n] sauter, [t]out le reste, [q]uitter : "
    }
    fn script_echec(&self) -> &'static str {
        "Échec. [r]éessayer, [s]auter, [q]uitter : "
    }
    fn script_quitte(&self) -> &'static str {
        "Arrêté. Étapes faites :"
    }
    fn script_sautees(&self) -> &'static str {
        "sautées :"
    }
    fn script_fini(&self) -> &'static str {
        "Restauration finie. Étapes faites :"
    }
    fn script_root(&self) -> &'static str {
        "Lancez ce script sous votre compte, pas en root : les étapes qui en ont besoin \
         demandent sudo."
    }
    fn script_sans_terminal(&self) -> &'static str {
        "Ce script pose des questions : lancez-le depuis un terminal."
    }
    fn script_sans_sudo(&self) -> &'static str {
        "  Ni sudo ni doas : cette étape demande les droits d'administration."
    }
    fn script_archive_absente(&self) -> &'static str {
        "Archive introuvable ou illisible (donnez son chemin : sh restaurer.sh <archive>) :"
    }
    fn script_autre_archive(&self) -> &'static str {
        "Ce n'est pas l'archive pour laquelle ce script a été écrit (empreinte différente) : \
         relancez jdd restore <archive> --script."
    }
    fn script_sans_sha256(&self) -> &'static str {
        "sha256sum absent : l'archive n'est pas vérifiée."
    }
    fn script_archive_illisible(&self) -> &'static str {
        "L'archive ne s'ouvre pas (tar)."
    }
    fn script_a_la_corbeille(&self) -> &'static str {
        "à la corbeille (différent) :"
    }
    fn script_poses(&self) -> &'static str {
        "posés :"
    }
    fn script_identiques(&self) -> &'static str {
        "déjà identiques :"
    }
    fn script_corbeille(&self) -> &'static str {
        "anciens à la corbeille :"
    }
    fn script_manque(&self) -> &'static str {
        "absent, à installer d'abord :"
    }
    fn script_absents(&self) -> &'static str {
        "  Introuvables dans les dépôts, à installer à la main :"
    }
    fn script_deja_la(&self) -> &'static str {
        "  Déjà là, laissé :"
    }
    fn script_un_par_un(&self) -> &'static str {
        "  L'installation groupée a échoué : un paquet à la fois."
    }
    fn script_rates(&self) -> &'static str {
        "  Non installés :"
    }
}

impl TextesRestauration for Anglais {
    fn cli_restore_a_propos(&self) -> &'static str {
        "Restores a snapshot on this machine, step by step; or shows the plan, or writes it as \
         a script"
    }
    fn cli_restore_a_propos_long(&self) -> &'static str {
        "Restores a snapshot (jdd snapshot) on this machine, step by step: missing \
         packages, flatpaks and snaps, configuration files, secrets, tools, extensions, \
         git repositories, images. The plan depends on the machine: the distribution's \
         packages are only reinstalled within the same family (Debian/Ubuntu, \
         Fedora/RHEL, Arch…), otherwise they are listed to install by hand.\n\n\
         The plan is shown, then each step is asked before it runs (yes, skip, all the \
         rest, quit; after a failure: retry, skip, quit). Nothing is overwritten: a \
         different file already there goes to jdd's trash first, noted in the log. Done \
         steps are noted: running it again resumes at the first step not done.\n\n\
         --plan only shows the plan. --script writes the same plan as a readable sh \
         script, with the same questions, for a machine without jdd."
    }
    fn cli_restore_archive(&self) -> &'static str {
        "The archive written by jdd snapshot"
    }
    fn cli_restore_script(&self) -> &'static str {
        "Writes the plan as an sh script, without running anything"
    }
    fn restauration_en_root(&self) -> &'static str {
        "Run jdd restore as yourself, not as root: the steps that need it ask for sudo \
         themselves."
    }
    fn restauration_archive_illisible(&self, archive: &str, raison: &str) -> String {
        format!("The archive {archive} cannot be read: {raison}.")
    }
    fn restauration_format_recent(&self) -> &'static str {
        "it comes from a newer version of jdd, update it"
    }
    fn restauration_sans_manifeste(&self) -> &'static str {
        "no manifeste.toml: this is not a jdd snapshot"
    }
    fn restauration_archive_suspecte(&self, entree: &str) -> String {
        format!(
            "the item \"{entree}\" would land outside the folder where the archive is \
             opened: it is not used"
        )
    }
    fn cli_restore_plan(&self) -> &'static str {
        "Shows the plan, without running anything"
    }
    fn restauration_rien_lance(&self, archive: &str) -> String {
        format!(
            "Nothing was run. To restore step by step:\n  jdd restore {archive}\n\
             Or as a script, to read first:\n  jdd restore {archive} --script restore.sh"
        )
    }
    fn restauration_sans_terminal(&self, archive: &str) -> String {
        format!(
            "no terminal to ask the questions: nothing was run. Run jdd restore {archive} in a \
             terminal, or write a script with --script"
        )
    }
    fn restauration_reprise(&self, faites: usize, total: usize) -> String {
        let s = if faites == 1 { "" } else { "s" };
        format!(
            "Resuming: {faites} step{s} out of {total} already done by an earlier run, skipped \
             this time."
        )
    }
    fn restauration_deja_faite(&self, date: &str) -> String {
        format!("already done on {date}")
    }
    fn restauration_deja_faites(&self, nombre: usize) -> String {
        format!("Already done before: {nombre}.")
    }
    fn restauration_reprise_impossible(&self, erreur: &str) -> String {
        format!("The step could not be noted for resuming: {erreur}.")
    }
    fn restauration_laisse(&self, chemin: &str, raison: &str) -> String {
        format!("left in place, the new one is not put: {chemin} ({raison})")
    }
    fn restauration_etape_ratee(&self) -> &'static str {
        "the step failed"
    }
    fn restauration_sans_phrase(&self) -> &'static str {
        "no passphrase: the secrets are not opened"
    }
    fn restauration_mauvaise_phrase(&self) -> &'static str {
        "That is not the right passphrase."
    }
    fn restauration_trois_essais(&self) -> &'static str {
        "three tries without the right passphrase: the secrets are not opened"
    }
    fn restauration_script_existe(&self, chemin: &str) -> String {
        format!("{chemin} already exists: it is not replaced. Choose another name.")
    }
    fn restauration_script_impossible(&self, chemin: &str, erreur: &str) -> String {
        format!("Cannot write {chemin}: {erreur}.")
    }
    fn restauration_script_ecrit(&self, chemin: &str, etapes: usize) -> String {
        format!(
            "Script written: {chemin} ({etapes} step{}). Read it, then run:\n  sh {chemin}",
            crate::format::pluriel(etapes)
        )
    }

    fn restauration_entete(
        &self,
        machine: &str,
        origine: &str,
        date: &str,
        ici: &str,
        f: Option<Famille>,
    ) -> String {
        let famille = f.map_or_else(
            || "unknown family".to_string(),
            |f| format!("{} family", famille(f)),
        );
        format!(
            "Restoring the snapshot of \"{machine}\" ({origine}, {date})\n\
             on this machine: {ici}, {famille}"
        )
    }
    fn restauration_avertissement(&self, a: &Avertissement) -> String {
        match a {
            Avertissement::Architecture { origine, ici } => format!(
                "Warning: other architecture ({origine} → {ici}): some packages or images \
                 may not exist here."
            ),
            Avertissement::AutreFamille => "Warning: other distribution family: the \
                                             distribution's packages are to be installed by \
                                             hand (their names change)."
                .into(),
            Avertissement::FamilleInconnue => "Warning: distribution not recognized: the \
                                                distribution's packages are to be installed \
                                                by hand."
                .into(),
        }
    }
    fn restauration_titre(&self, sorte: &Sorte) -> String {
        match sorte {
            Sorte::Programme(p) => format!("Install {p}, for the next steps"),
            Sorte::Paquets(g) => format!("Distribution packages ({})", g.nom()),
            Sorte::Flatpaks => "Flatpaks".into(),
            Sorte::Snaps => "Snaps".into(),
            Sorte::Configs => "Configuration files (nothing is overwritten)".into(),
            Sorte::Etc => "Files of /etc, set aside (nothing is written into /etc)".into(),
            Sorte::Secrets => "Secrets (passphrase of the snapshot)".into(),
            Sorte::Dconf => "Desktop settings (dconf)".into(),
            Sorte::Crontab => "Crontab (replaces the current crontab)".into(),
            Sorte::Outils => "Tool versions".into(),
            Sorte::Crates => "cargo install programs".into(),
            Sorte::Extensions => "Editor extensions".into(),
            Sorte::Depots => "Git repositories (a folder already there is left alone)".into(),
            Sorte::Images => "Container images".into(),
        }
    }
    fn restauration_a_la_main(&self) -> &'static str {
        "To do by hand"
    }
    fn restauration_pourquoi(&self, pourquoi: &Pourquoi) -> String {
        match pourquoi {
            Pourquoi::AutreFamille(g) => {
                format!(
                    "{} packages from another distribution (check the names)",
                    g.nom()
                )
            }
            Pourquoi::FamilleInconnue(g) => format!("{} packages", g.nom()),
            Pourquoi::Nix => "Nix packages (nix profile install)".into(),
            Pourquoi::SansProgramme(p) => format!("install {p}, then run again"),
            Pourquoi::Refuse => "names refused (unexpected characters in the manifest)".into(),
            Pourquoi::Etc { autre_famille } => format!(
                "/etc of the old machine, compare then carry over with sudo{}",
                if *autre_famille {
                    " (another family: paths and formats may differ)"
                } else {
                    ""
                }
            ),
        }
    }
    fn restauration_rien_a_faire(&self) -> &'static str {
        "Nothing to do: everything is already there."
    }

    fn script_entete(&self, entete: &str) -> String {
        format!(
            "Restore script written by J Disk Doctor (jdd restore --script).\n\
             {entete}\n\
             \n\
             Usage: sh restore.sh [archive]\n\
             Asks before each step: y (yes), n (skip), a (all the rest), q (quit).\n\
             Nothing is overwritten: a different file already there goes to the trash."
        )
    }
    fn script_etape(&self) -> &'static str {
        "Step"
    }
    fn script_question(&self) -> &'static str {
        "Run? [y]es, [n] skip, [a]ll the rest, [q]uit: "
    }
    fn script_echec(&self) -> &'static str {
        "Failed. [r]etry, [s]kip, [q]uit: "
    }
    fn script_quitte(&self) -> &'static str {
        "Stopped. Steps done:"
    }
    fn script_sautees(&self) -> &'static str {
        "skipped:"
    }
    fn script_fini(&self) -> &'static str {
        "Restore finished. Steps done:"
    }
    fn script_root(&self) -> &'static str {
        "Run this script as yourself, not as root: the steps that need it ask for sudo."
    }
    fn script_sans_terminal(&self) -> &'static str {
        "This script asks questions: run it from a terminal."
    }
    fn script_sans_sudo(&self) -> &'static str {
        "  Neither sudo nor doas: this step needs administrator rights."
    }
    fn script_archive_absente(&self) -> &'static str {
        "Archive not found or unreadable (give its path: sh restore.sh <archive>):"
    }
    fn script_autre_archive(&self) -> &'static str {
        "This is not the archive this script was written for (different checksum): run \
         jdd restore <archive> --script again."
    }
    fn script_sans_sha256(&self) -> &'static str {
        "sha256sum missing: the archive is not checked."
    }
    fn script_archive_illisible(&self) -> &'static str {
        "The archive does not open (tar)."
    }
    fn script_a_la_corbeille(&self) -> &'static str {
        "to the trash (different):"
    }
    fn script_poses(&self) -> &'static str {
        "placed:"
    }
    fn script_identiques(&self) -> &'static str {
        "already identical:"
    }
    fn script_corbeille(&self) -> &'static str {
        "old ones to the trash:"
    }
    fn script_manque(&self) -> &'static str {
        "missing, install it first:"
    }
    fn script_absents(&self) -> &'static str {
        "  Not found in the repositories, to install by hand:"
    }
    fn script_deja_la(&self) -> &'static str {
        "  Already there, left alone:"
    }
    fn script_un_par_un(&self) -> &'static str {
        "  Installing them together failed: one package at a time."
    }
    fn script_rates(&self) -> &'static str {
        "  Not installed:"
    }
}

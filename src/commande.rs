//! Lancer la commande officielle d'une règle (E3-7, D-13).
//!
//! Certains nettoyages se font par la commande de l'outil concerné
//! (`sudo apt-get clean`, `pnpm store prune`…), pas par la corbeille. L'outil
//! peut la lancer pour l'utilisateur, avec ces garde-fous :
//!
//! - seules les commandes des **règles fournies** sont lancées ; celles des
//!   règles de l'utilisateur restent à copier (un fichier de règles déposé par
//!   un programme malveillant ne peut pas faire taper le mot de passe pour une
//!   commande de son choix) ;
//! - **pas de shell** : le programme est lancé avec sa liste d'arguments, rien
//!   n'est interprété (règle S-10) ;
//! - l'interface **ne devient jamais root** (D-11) : si la commande commence
//!   par `sudo`, c'est `sudo` qui demande le mot de passe, dans le terminal ;
//!   l'outil ne le voit pas ;
//! - l'espace gagné est **mesuré** sur la partition, avant et après ;
//! - une commande **affichée** (à copier, ou avant de la lancer) est
//!   échappée comme pour un shell ([`texte_shell`], règle S-11) : collée dans
//!   un terminal, elle fait exactement ce qui est écrit dans la règle.
//!
//! Ce module ne touche pas à l'écran : `ui` met l'interface en pause autour
//! de [`executer`].

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::regles::{Methode, Regle};

/// Dossiers où `sudo` cherche les programmes d'administration, en plus du
/// `PATH` de l'utilisateur (leur `secure_path` habituel).
const CHEMINS_ADMIN: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

/// Une commande prête à être lancée, et ce qu'il faut en dire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Demande {
    /// Le nom de la règle (« Paquets téléchargés par apt »).
    pub nom: String,
    /// Le programme lancé, en chemin absolu : celui trouvé à la vérification
    /// (`sudo` lui-même pour une commande `sudo …`). Le relancer par son nom
    /// pourrait trouver un autre programme du même nom.
    pub programme: PathBuf,
    /// La commande complète, telle qu'écrite dans la règle (son premier
    /// élément est le nom de `programme`).
    pub arguments: Vec<String>,
    /// Ce qu'on perd, d'après la règle.
    pub on_perd: String,
    /// Le dossier concerné : sa partition sert à mesurer l'espace gagné, et
    /// il est noté dans le journal.
    pub chemin: PathBuf,
    /// Taille du dossier au dernier scan (0 : inconnue).
    pub taille_estimee: u64,
    /// La commande qui défait celle-ci (réinstaller une version, E5-12),
    /// échappée pour le shell, si elle existe.
    pub reinstaller: Option<String>,
}

impl Demande {
    /// La commande telle qu'on la taperait, échappée (S-11).
    pub fn texte(&self) -> String {
        texte_shell(&self.arguments)
    }

    /// La commande passe-t-elle par `sudo` (mot de passe demandé) ?
    pub fn avec_sudo(&self) -> bool {
        self.arguments.first().is_some_and(|p| p == "sudo")
    }
}

/// Prépare la commande d'une règle, ou dit pourquoi l'outil ne la lance pas.
/// `path` : la variable `PATH` (passée en paramètre pour les tests).
pub fn preparer(
    regle: &Regle,
    chemin: &Path,
    taille_estimee: u64,
    path: Option<&OsStr>,
) -> Result<Demande, String> {
    if regle.methode != Methode::Commande || regle.commande.is_empty() {
        return Err("Pas de commande officielle pour cet élément.".into());
    }
    if !regle.integree {
        return Err(format!(
            "Commande d'une règle personnelle : à lancer vous-même (C pour la copier) : {}",
            texte_shell(&regle.commande)
        ));
    }
    let lance = verifier_programme(&regle.commande, path)?;
    Ok(Demande {
        nom: regle.nom.clone(),
        programme: lance,
        arguments: regle.commande.clone(),
        on_perd: regle.on_perd.clone(),
        chemin: chemin.to_path_buf(),
        taille_estimee,
        reinstaller: None,
    })
}

/// Le programme à lancer pour une commande, en chemin absolu, ou pourquoi
/// elle ne peut pas l'être. Pour `sudo …`, c'est `sudo` qui est lancé ; on
/// vérifie aussi que le programme qu'il lancera existe (dans le `PATH` ou
/// dans les dossiers d'administration), pour prévenir avant.
pub fn verifier_programme(arguments: &[String], path: Option<&OsStr>) -> Result<PathBuf, String> {
    let Some(premier) = arguments.first() else {
        return Err("Commande vide.".into());
    };
    let avec_sudo = premier == "sudo";
    let absent = |nom: &str| {
        format!(
            "« {nom} » n'est pas installé sur ce système : la commande ne peut pas être lancée."
        )
    };
    let Some(lance) = trouver(premier, path.unwrap_or_default()) else {
        return Err(if avec_sudo {
            "« sudo » n'est pas installé : lancez la commande en root vous-même.".into()
        } else {
            absent(premier)
        });
    };
    if avec_sudo {
        // `sudo` cherche lui-même le programme, dans ses dossiers d'administration :
        // on vérifie seulement qu'il existe, pour prévenir avant de lancer.
        let programme = arguments.get(1).map(String::as_str).unwrap_or_default();
        let mut recherche = path.unwrap_or_default().to_os_string();
        recherche.push(":");
        recherche.push(CHEMINS_ADMIN);
        if trouver(programme, &recherche).is_none() {
            return Err(absent(programme));
        }
    }
    Ok(lance)
}

/// Une commande écrite comme on la taperait dans un terminal (S-11) : chaque
/// argument qui n'est pas fait que de caractères sans danger est mis entre
/// apostrophes, une apostrophe intérieure devenant `'\''`. Ce style marche
/// dans tous les shells courants (sh/dash, bash, zsh, fish) : collée, la
/// commande donne exactement la liste d'arguments de la règle, et un nom comme
/// `x; rm -rf ~` reste un seul argument, jamais une seconde commande.
///
/// Les caractères de contrôle (séquences d'échappement du terminal, retour à
/// la ligne…) sont refusés dès la lecture des règles ([`caractere_interdit`]) :
/// ils pourraient masquer une partie de la commande affichée.
pub fn texte_shell(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|a| argument_shell(a))
        .collect::<Vec<_>>()
        .join(" ")
}

fn argument_shell(argument: &str) -> String {
    // Caractères qui ne veulent rien dire pour aucun shell courant. `~` n'y
    // est pas : en tête d'argument, il serait remplacé par le dossier personnel.
    let sans_danger = |c: char| c.is_ascii_alphanumeric() || "_-./=:,+@%".contains(c);
    if !argument.is_empty() && argument.chars().all(sans_danger) {
        argument.to_string()
    } else {
        format!("'{}'", argument.replace('\'', "'\\''"))
    }
}

/// Le premier caractère de contrôle d'un texte (C0, DEL ou C1), s'il y en a :
/// un tel caractère n'a rien à faire dans une commande et pourrait tromper
/// l'affichage du terminal.
pub fn caractere_interdit(texte: &str) -> Option<char> {
    texte.chars().find(|c| c.is_control())
}

/// Le chemin d'un programme exécutable dans une liste de dossiers séparés
/// par `:` (comme `PATH`). Un nom contenant `/` n'est jamais cherché.
pub fn trouver(programme: &str, chemins: &OsStr) -> Option<PathBuf> {
    if programme.is_empty() || programme.contains('/') {
        return None;
    }
    std::env::split_paths(chemins)
        .filter(|dossier| dossier.is_absolute())
        .map(|dossier| dossier.join(programme))
        .find(|candidat| {
            // `metadata` suit les liens : `/usr/bin/x -> ../lib/x` compte.
            candidat
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// L'espace disponible pour l'utilisateur sur la partition de `chemin` (ou
/// de son plus proche parent existant, si la commande a retiré le dossier).
pub fn espace_libre(chemin: &Path) -> Option<u64> {
    let existant = chemin.ancestors().find(|p| p.exists())?;
    let stats = rustix::fs::statvfs(existant).ok()?;
    stats.f_bavail.checked_mul(stats.f_frsize)
}

/// Ce qu'a donné une commande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilan {
    pub demande: Demande,
    pub issue: Issue,
    /// Espace libre avant et après (si mesurable).
    pub avant: Option<u64>,
    pub apres: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    Reussie,
    /// La commande a rendu un code d'erreur (`None` : arrêtée par un signal,
    /// par exemple Ctrl+C).
    Echouee {
        code: Option<i32>,
    },
    /// La commande n'a pas pu démarrer.
    NonLancee {
        erreur: String,
    },
}

impl Bilan {
    /// L'espace gagné, mesuré (0 si la partition s'est remplie entre-temps).
    pub fn gagne(&self) -> Option<u64> {
        Some(self.apres?.saturating_sub(self.avant?))
    }

    /// Une phrase pour le journal et le compte rendu en cas d'échec.
    pub fn raison_echec(&self) -> Option<String> {
        match &self.issue {
            Issue::Reussie => None,
            Issue::Echouee { code: Some(code) } => Some(format!(
                "« {} » a échoué (code {code})",
                self.demande.texte()
            )),
            Issue::Echouee { code: None } => {
                Some(format!("« {} » a été interrompue", self.demande.texte()))
            }
            Issue::NonLancee { erreur } => Some(format!(
                "« {} » n'a pas pu démarrer : {erreur}",
                self.demande.texte()
            )),
        }
    }
}

/// Lance la commande dans le terminal (entrées et sorties partagées) et
/// attend sa fin. L'appelant a rendu le terminal à son état normal.
pub fn executer(demande: &Demande) -> Bilan {
    let avant = espace_libre(&demande.chemin);
    let issue = match demande.arguments.split_first() {
        None => Issue::NonLancee {
            erreur: "commande vide".into(),
        },
        Some((_nom, arguments)) => {
            let _garde = IgnorerInterruptions::installer();
            let statut = crate::externe::demarrer(Command::new(&demande.programme).args(arguments))
                .and_then(|mut enfant| enfant.wait());
            match statut {
                Ok(statut) if statut.success() => Issue::Reussie,
                Ok(statut) => Issue::Echouee {
                    code: statut.code(),
                },
                Err(erreur) => Issue::NonLancee {
                    erreur: crate::erreur::io(&erreur),
                },
            }
        }
    };
    Bilan {
        demande: demande.clone(),
        issue,
        avant,
        apres: espace_libre(&demande.chemin),
    }
}

/// Pendant la commande, Ctrl+C doit arrêter **la commande**, pas l'outil.
///
/// Le terminal envoie le signal SIGINT à tous les programmes au premier plan :
/// la commande et l'outil. On installe chez l'outil un gestionnaire qui ne fait
/// rien. Pourquoi pas simplement « ignorer » le signal ? Un signal ignoré le
/// reste chez le programme lancé, qui ne pourrait plus être interrompu ; un
/// gestionnaire, lui, est remis à zéro au lancement du programme.
///
/// La structure remet l'ancien gestionnaire quand elle disparaît (`Drop`),
/// même si la fonction s'arrête plus tôt que prévu.
struct IgnorerInterruptions {
    anciens: Vec<(nix::sys::signal::Signal, nix::sys::signal::SigAction)>,
}

extern "C" fn rien(_signal: nix::libc::c_int) {}

impl IgnorerInterruptions {
    fn installer() -> Self {
        use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
        let action = SigAction::new(SigHandler::Handler(rien), SaFlags::empty(), SigSet::empty());
        let mut anciens = Vec::new();
        for signal in [Signal::SIGINT, Signal::SIGQUIT] {
            // `unsafe` : le compilateur ne peut pas vérifier qu'un gestionnaire
            // de signal est sûr (il interrompt le programme n'importe où). Le
            // nôtre ne fait rien du tout, ce qui est toujours sûr.
            if let Ok(ancien) = unsafe { sigaction(signal, &action) } {
                anciens.push((signal, ancien));
            }
        }
        Self { anciens }
    }
}

impl Drop for IgnorerInterruptions {
    fn drop(&mut self) {
        for (signal, ancien) in &self.anciens {
            // `unsafe` : on remet le gestionnaire qui était là avant nous.
            let _ = unsafe { nix::sys::signal::sigaction(*signal, ancien) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regles::{Environnement, analyser};
    use std::ffi::OsString;
    use tempfile::TempDir;

    fn regle(commande: &str, integree: bool) -> Regle {
        let texte = format!(
            r#"
[[regle]]
id = "essai"
nom = "Essai"
famille = "Système"
chemins = ["/var/cache/essai"]
risque = "regenerable"
c_est_quoi = "x"
on_perd = "Rien."
methode = "commande"
commande = {commande}
"#
        );
        let env = Environnement::depuis(Path::new("/home/ana"), |_| None);
        let mut regle = analyser(&texte, "essai.toml", &env).unwrap().remove(0);
        regle.integree = integree;
        regle
    }

    /// Un dossier `bin` jetable avec ces programmes (scripts exécutables).
    fn bin(programmes: &[&str]) -> (TempDir, OsString) {
        let tmp = TempDir::new().unwrap();
        for nom in programmes {
            let chemin = tmp.path().join(nom);
            std::fs::write(&chemin, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = tmp.path().as_os_str().to_os_string();
        (tmp, path)
    }

    #[test]
    fn une_commande_fournie_dont_le_programme_existe_est_preparee() {
        let (_tmp, path) = bin(&["nettoyeur"]);

        let demande = preparer(
            &regle(r#"["nettoyeur", "--tout"]"#, true),
            Path::new("/var/cache/essai"),
            42,
            Some(&path),
        )
        .unwrap();

        assert_eq!(demande.texte(), "nettoyeur --tout");
        assert!(!demande.avec_sudo());
        assert_eq!(demande.taille_estimee, 42);
    }

    #[test]
    fn la_commande_d_une_regle_personnelle_n_est_jamais_lancee() {
        let (_tmp, path) = bin(&["nettoyeur"]);

        let refus = preparer(
            &regle(r#"["nettoyeur"]"#, false),
            Path::new("/x"),
            0,
            Some(&path),
        )
        .unwrap_err();

        assert!(refus.contains("règle personnelle"), "{refus}");
        assert!(
            refus.contains("nettoyeur"),
            "la commande reste lisible pour la copier"
        );
    }

    #[test]
    fn un_programme_absent_est_signale_avant_de_lancer() {
        let (_tmp, path) = bin(&["sudo"]);

        let refus = preparer(
            &regle(r#"["sudo", "programme-inexistant-jdd", "clean"]"#, true),
            Path::new("/x"),
            0,
            Some(&path),
        )
        .unwrap_err();

        assert!(
            refus.contains("« programme-inexistant-jdd » n'est pas installé"),
            "{refus}"
        );
    }

    #[test]
    fn sans_sudo_une_commande_sudo_n_est_pas_lancee() {
        let (_tmp, path) = bin(&["nettoyeur"]);

        let refus = preparer(
            &regle(r#"["sudo", "nettoyeur"]"#, true),
            Path::new("/x"),
            0,
            Some(&path),
        )
        .unwrap_err();

        assert!(refus.contains("« sudo » n'est pas installé"), "{refus}");
    }

    #[test]
    fn le_programme_lance_est_celui_trouve_a_la_verification() {
        let (tmp, path) = bin(&["nettoyeur", "sudo"]);

        let simple = preparer(
            &regle(r#"["nettoyeur"]"#, true),
            Path::new("/x"),
            0,
            Some(&path),
        );
        let sudo = preparer(
            &regle(r#"["sudo", "nettoyeur"]"#, true),
            Path::new("/x"),
            0,
            Some(&path),
        );

        assert_eq!(simple.unwrap().programme, tmp.path().join("nettoyeur"));
        assert_eq!(sudo.unwrap().programme, tmp.path().join("sudo"));
    }

    #[test]
    fn trouver_ignore_les_fichiers_non_executables_et_les_noms_avec_barre() {
        let (tmp, path) = bin(&["outil"]);
        std::fs::write(tmp.path().join("texte"), "").unwrap();

        assert!(trouver("outil", &path).is_some());
        assert!(trouver("texte", &path).is_none());
        assert!(trouver("../outil", &path).is_none());
        assert!(trouver("outil", OsStr::new("relatif/bin")).is_none());
    }

    fn demande(arguments: &[&str]) -> Demande {
        let path = std::env::var_os("PATH").unwrap_or_default();
        Demande {
            nom: "Essai".into(),
            // Un programme introuvable garde son nom : son lancement échouera.
            programme: trouver(arguments[0], &path).unwrap_or_else(|| PathBuf::from(arguments[0])),
            arguments: arguments.iter().map(|a| a.to_string()).collect(),
            on_perd: String::new(),
            chemin: std::env::temp_dir(),
            taille_estimee: 0,
            reinstaller: None,
        }
    }

    #[test]
    fn une_commande_reussie_mesure_l_espace_avant_et_apres() {
        let bilan = executer(&demande(&["true"]));

        assert_eq!(bilan.issue, Issue::Reussie);
        assert!(bilan.avant.is_some() && bilan.apres.is_some());
        assert!(bilan.gagne().is_some());
        assert_eq!(bilan.raison_echec(), None);
    }

    #[test]
    fn une_commande_en_echec_donne_son_code() {
        let bilan = executer(&demande(&["false"]));

        assert_eq!(bilan.issue, Issue::Echouee { code: Some(1) });
        assert!(bilan.raison_echec().unwrap().contains("code 1"));
    }

    #[test]
    fn les_arguments_ne_passent_jamais_par_un_shell() {
        // Avec un shell, « ; » séparerait deux commandes et `touch` créerait le fichier.
        let tmp = TempDir::new().unwrap();
        let temoin = tmp.path().join("temoin");
        let piege = format!("x; touch {}", temoin.display());

        // `test -n` réussit si son argument n'est pas vide, sans rien afficher.
        let bilan = executer(&demande(&["test", "-n", &piege]));

        assert_eq!(bilan.issue, Issue::Reussie);
        assert!(!temoin.exists());
    }

    #[test]
    fn un_programme_introuvable_au_lancement_est_un_echec_explique() {
        let bilan = executer(&demande(&["programme-inexistant-jdd"]));

        assert!(matches!(bilan.issue, Issue::NonLancee { .. }));
        assert!(
            bilan
                .raison_echec()
                .unwrap()
                .contains("n'a pas pu démarrer")
        );
    }

    #[test]
    fn l_espace_libre_se_mesure_meme_si_le_dossier_a_disparu() {
        let tmp = TempDir::new().unwrap();

        assert!(espace_libre(&tmp.path().join("parti/sous-dossier")).is_some());
    }
    // --- Échappement (S-11) -------------------------------------------------------

    fn args(liste: &[&str]) -> Vec<String> {
        liste.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn une_commande_simple_s_affiche_telle_quelle() {
        // Préparer
        let commande = args(&["sudo", "apt-get", "clean"]);

        // Agir
        let texte = texte_shell(&commande);

        // Vérifier
        assert_eq!(texte, "sudo apt-get clean");
    }

    #[test]
    fn un_nom_dangereux_reste_un_seul_argument() {
        // Préparer
        let commande = args(&["rm", "x; rm -rf ~"]);

        // Agir
        let texte = texte_shell(&commande);

        // Vérifier
        assert_eq!(texte, "rm 'x; rm -rf ~'");
    }

    #[test]
    fn espaces_apostrophes_tilde_et_vide_sont_echappes() {
        // Préparer / agir / vérifier, cas par cas.
        let cas = [
            ("mon dossier", "'mon dossier'"),
            ("l'été", r"'l'\''été'"),
            ("~/.cache", "'~/.cache'"),
            ("$HOME", "'$HOME'"),
            ("`id`", "'`id`'"),
            ("*", "'*'"),
            ("--max-age=7d", "--max-age=7d"),
        ];
        for (argument, attendu) in cas {
            assert_eq!(texte_shell(&args(&[argument])), attendu, "{argument}");
        }
    }

    #[test]
    fn la_commande_collee_dans_un_shell_redonne_exactement_les_arguments() {
        // Préparer : des arguments piégeux ; `printf '%s\0'` les réaffiche un
        // par un, séparés par un octet nul.
        let pieges = args(&["a b", "l'été", "x; echo PIRATE", "$(id)", "~", "\\n", "é"]);
        let mut commande = args(&["printf", "%s\\0"]);
        commande.extend(pieges.iter().cloned());

        // Agir : le texte affiché, passé tel quel à `sh -c`.
        let sortie = Command::new("sh")
            .arg("-c")
            .arg(texte_shell(&commande))
            .output()
            .expect("sh est présent sur tout système Linux");

        // Vérifier
        let relus: Vec<String> = String::from_utf8(sortie.stdout)
            .unwrap()
            .split_terminator('\0')
            .map(str::to_string)
            .collect();
        assert_eq!(relus, pieges);
    }

    #[test]
    fn un_caractere_de_controle_est_repere() {
        assert_eq!(caractere_interdit("rm\u{1b}[2K"), Some('\u{1b}'));
        assert_eq!(caractere_interdit("a\nb"), Some('\n'));
        assert_eq!(caractere_interdit("\u{9b}"), Some('\u{9b}'), "C1 aussi");
        assert_eq!(caractere_interdit("nettoyage-été"), None);
    }
}

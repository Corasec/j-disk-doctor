//! Copier une commande dans le presse-papiers (E3-10, D-41).
//!
//! L'outil n'exécute pas les commandes des règles de l'utilisateur (S-15) :
//! il les montre, et `C` les copie pour les coller dans un terminal. Trois
//! moyens, essayés dans l'ordre :
//!
//! 1. Wayland (`WAYLAND_DISPLAY`) : `wl-copy` ; macOS : `pbcopy` (D-105,
//!    livré avec le système, jamais essayé sur un Mac) ;
//! 2. X11 (`DISPLAY`) : `xclip`, sinon `xsel` ;
//! 3. la séquence **OSC 52**, envoyée au terminal, qui la range dans le
//!    presse-papiers de la machine où se trouve l'écran (à travers SSH
//!    aussi). On ne peut pas savoir si le terminal l'a acceptée ; les
//!    terminaux VTE (GNOME Terminal, Tilix, Terminator…), reconnus à
//!    `VTE_VERSION`, l'ignorent : le message le dit franchement (E3-12).
//!
//! En session SSH, OSC 52 passe en premier : le presse-papiers de la machine
//! distante ne servirait à rien.
//!
//! Garde-fous : chaque ligne est déjà échappée pour le shell (S-11) et ne
//! contient aucun caractère de contrôle ; le texte passe par l'**entrée
//! standard** du programme, jamais en argument ; le programme est appelé par
//! son chemin absolu, ses sorties sont muettes (l'écran de l'interface reste
//! intact) et il est arrêté s'il ne rend pas la main.

use crate::erreur::Traduite;
use crate::textes::t;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Le temps laissé à `wl-copy`, `xclip` ou `xsel` pour prendre le texte.
const DELAI: Duration = Duration::from_secs(2);

/// Ce qui décide du moyen : le type de session et les programmes présents.
#[derive(Debug, Clone, Default)]
pub struct Environnement {
    pub wayland: bool,
    pub x11: bool,
    pub ssh: bool,
    /// Terminal VTE (GNOME Terminal, Tilix…) : il ignore OSC 52 (E3-12).
    pub vte: bool,
    /// macOS : `pbcopy` (pas de variable de session à regarder).
    pub mac: bool,
    /// Les dossiers où chercher les programmes (la variable `PATH`).
    pub path: OsString,
}

impl Environnement {
    /// L'environnement du processus.
    pub fn actuel() -> Self {
        let defini = |v: &str| std::env::var_os(v).is_some_and(|x| !x.is_empty());
        Environnement {
            wayland: defini("WAYLAND_DISPLAY"),
            x11: defini("DISPLAY"),
            ssh: defini("SSH_CONNECTION") || defini("SSH_TTY"),
            vte: defini("VTE_VERSION"),
            mac: cfg!(target_os = "macos"),
            path: std::env::var_os("PATH").unwrap_or_default(),
        }
    }
}

/// Un moyen de copier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moyen {
    /// Un programme (son chemin absolu), avec ses arguments.
    Programme {
        nom: &'static str,
        chemin: PathBuf,
        arguments: &'static [&'static str],
    },
    /// La séquence OSC 52 écrite vers le terminal.
    Osc52,
}

/// Un programme connu : nom, arguments, session qu'il lui faut.
type Programme = (
    &'static str,
    &'static [&'static str],
    fn(&Environnement) -> bool,
);

const PROGRAMMES: [Programme; 4] = [
    ("pbcopy", &[], |e| e.mac),
    ("wl-copy", &[], |e| e.wayland),
    ("xclip", &["-selection", "clipboard", "-in"], |e| e.x11),
    ("xsel", &["--clipboard", "--input"], |e| e.x11),
];

/// Les moyens à essayer, dans l'ordre. OSC 52 y est toujours, en dernier
/// (en premier sous SSH).
pub fn moyens(env: &Environnement) -> Vec<Moyen> {
    let mut moyens: Vec<Moyen> = PROGRAMMES
        .iter()
        .filter(|(_, _, session)| session(env))
        .filter_map(|(nom, arguments, _)| {
            crate::commande::trouver(nom, &env.path).map(|chemin| Moyen::Programme {
                nom,
                chemin,
                arguments,
            })
        })
        .collect();
    if env.ssh {
        moyens.insert(0, Moyen::Osc52);
    } else {
        moyens.push(Moyen::Osc52);
    }
    moyens
}

/// Ce qu'a donné la copie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// Copiée par ce programme.
    Copiee(&'static str),
    /// Séquence OSC 52 envoyée au terminal : à lui de l'accepter.
    /// `outil_absent` : session graphique sans `wl-copy`, `xclip` ni `xsel`.
    /// `ignoree` : terminal connu pour ignorer OSC 52 (VTE, hors SSH).
    EnvoyeeAuTerminal { outil_absent: bool, ignoree: bool },
}

/// Copie des lignes (des commandes déjà échappées, S-11), séparées par un
/// retour à la ligne. `terminal` reçoit la séquence OSC 52 si on en arrive
/// là. Une ligne qui contient un caractère de contrôle est refusée.
pub fn copier(
    lignes: &[String],
    env: &Environnement,
    terminal: &mut impl Write,
) -> Result<Issue, String> {
    if lignes.is_empty() {
        return Err(t().copie_rien().into());
    }
    if lignes
        .iter()
        .any(|l| crate::commande::caractere_interdit(l).is_some())
    {
        return Err(t().copie_controle().into());
    }
    let texte = lignes.join("\n");
    let liste = moyens(env);
    let programmes = liste
        .iter()
        .filter(|m| matches!(m, Moyen::Programme { .. }))
        .count();
    let mut echecs = Vec::new();
    for moyen in liste {
        match moyen {
            Moyen::Programme {
                nom,
                chemin,
                arguments,
            } => match par_programme(&chemin, arguments, &texte) {
                Ok(()) => return Ok(Issue::Copiee(nom)),
                Err(raison) => echecs.push(t().copie_echec_de(nom, &raison)),
            },
            Moyen::Osc52 => {
                terminal
                    .write_all(sequence_osc52(&texte).as_bytes())
                    .and_then(|()| terminal.flush())
                    .map_err(|e| t().copie_terminal_impossible(&e.texte()))?;
                return Ok(Issue::EnvoyeeAuTerminal {
                    outil_absent: (env.wayland || env.x11) && programmes == 0,
                    // Sous SSH, `VTE_VERSION` viendrait de la machine distante.
                    ignoree: env.vte && !env.ssh,
                });
            }
        }
    }
    // OSC 52 est toujours dans la liste : on n'arrive pas ici.
    Err(echecs.join(t().copie_echecs_separateur()))
}

/// Donne le texte à un programme par son entrée standard et attend qu'il
/// rende la main (`wl-copy`, `xclip`, `xsel` laissent un processus en
/// arrière-plan garder le texte, et rendent la main aussitôt).
fn par_programme(chemin: &PathBuf, arguments: &[&str], texte: &str) -> Result<(), String> {
    let mut enfant = crate::externe::demarrer(
        Command::new(chemin)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    )
    .map_err(|e| t().copie_lancement_impossible(&e.texte()))?;
    // `take` : on prend l'entrée de l'enfant pour la fermer après écriture
    // (fermée, elle lui dit que le texte est fini).
    if let Some(mut entree) = enfant.stdin.take() {
        entree
            .write_all(texte.as_bytes())
            .map_err(|e| t().copie_non_transmise(&e.texte()))?;
    }
    let debut = Instant::now();
    loop {
        match enfant.try_wait() {
            Ok(Some(statut)) if statut.success() => return Ok(()),
            Ok(Some(statut)) => return Err(t().copie_a_echoue(&statut.to_string())),
            Ok(None) if debut.elapsed() > DELAI => {
                let _ = enfant.kill();
                let _ = enfant.wait();
                return Err(t().copie_ne_repond_pas().into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(t().copie_attente_impossible(&e.texte())),
        }
    }
}

/// `ESC ] 52 ; c ; <texte en base64> BEL` : « mets ce texte dans le
/// presse-papiers ». Le base64 ne contient que des lettres, des chiffres,
/// `+`, `/` et `=` : aucune séquence de contrôle ne peut s'y glisser.
pub fn sequence_osc52(texte: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64(texte.as_bytes()))
}

/// Encodage base64 standard (RFC 4648), avec `=` en fin.
pub fn base64(octets: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut sortie = String::with_capacity(octets.len().div_ceil(3) * 4);
    // Chaque groupe de 3 octets (24 bits) donne 4 caractères de 6 bits.
    for groupe in octets.chunks(3) {
        let b = [
            groupe[0],
            groupe.get(1).copied().unwrap_or(0),
            groupe.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= groupe.len() {
                let six_bits = (n >> (18 - 6 * i)) & 0b11_1111;
                sortie.push(char::from(ALPHABET[six_bits as usize]));
            } else {
                sortie.push('=');
            }
        }
    }
    sortie
}

/// Le message à afficher après la copie de ces lignes : la commande, ou
/// la première suivie de `…`.
pub fn message(issue: &Result<Issue, String>, lignes: &[String]) -> String {
    let premiere = lignes.first().map(String::as_str).unwrap_or_default();
    let apercu = if lignes.len() > 1 {
        format!("{premiere} …")
    } else {
        premiere.to_string()
    };
    match issue {
        Ok(Issue::Copiee(nom)) => t().copiee(lignes.len(), nom, &apercu),
        Ok(Issue::EnvoyeeAuTerminal {
            outil_absent,
            ignoree: true,
        }) => t().copie_ignoree(&apercu, *outil_absent),
        Ok(Issue::EnvoyeeAuTerminal {
            outil_absent,
            ignoree: false,
        }) => t().envoyee_au_terminal(&apercu, *outil_absent),
        Err(raison) => t().copie_impossible(raison),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    /// Un faux programme dans un dossier jetable : un script shell.
    fn faux_programme(dossier: &TempDir, nom: &str, script: &str) {
        let chemin = dossier.path().join(nom);
        fs::write(&chemin, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&chemin, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn env(wayland: bool, x11: bool, ssh: bool, dossier: &TempDir) -> Environnement {
        Environnement {
            wayland,
            x11,
            ssh,
            vte: false,
            mac: false,
            path: dossier.path().as_os_str().to_owned(),
        }
    }

    fn noms(moyens: &[Moyen]) -> Vec<&'static str> {
        moyens
            .iter()
            .map(|m| match m {
                Moyen::Programme { nom, .. } => *nom,
                Moyen::Osc52 => "osc52",
            })
            .collect()
    }

    #[test]
    fn le_base64_suit_la_norme() {
        // Les exemples de la RFC 4648.
        for (texte, attendu) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(texte.as_bytes()), attendu, "{texte}");
        }
        assert_eq!(base64("é".as_bytes()), "w6k=");
    }

    #[test]
    fn la_sequence_osc52_ne_laisse_passer_aucun_caractere_de_controle() {
        let sequence = sequence_osc52("rm -rf ~/x\x1b]0;piège\x07");
        let contenu = &sequence["\x1b]52;c;".len()..sequence.len() - 1];
        assert!(sequence.starts_with("\x1b]52;c;") && sequence.ends_with('\x07'));
        assert!(
            contenu
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c))
        );
    }

    #[test]
    fn wayland_passe_avant_x11_et_osc52_en_dernier() {
        let dossier = TempDir::new().unwrap();
        for nom in ["wl-copy", "xclip", "xsel"] {
            faux_programme(&dossier, nom, "cat > /dev/null");
        }
        assert_eq!(
            noms(&moyens(&env(true, true, false, &dossier))),
            ["wl-copy", "xclip", "xsel", "osc52"]
        );
        // Session X11 seule : wl-copy ne sert à rien.
        assert_eq!(
            noms(&moyens(&env(false, true, false, &dossier))),
            ["xclip", "xsel", "osc52"]
        );
        // Pas de session graphique (console, conteneur) : OSC 52 seul.
        assert_eq!(
            noms(&moyens(&env(false, false, false, &dossier))),
            ["osc52"]
        );
    }

    #[test]
    fn sous_ssh_osc52_passe_en_premier() {
        let dossier = TempDir::new().unwrap();
        faux_programme(&dossier, "xclip", "cat > /dev/null");
        assert_eq!(
            noms(&moyens(&env(false, true, true, &dossier))),
            ["osc52", "xclip"]
        );
    }

    #[test]
    fn le_programme_recoit_le_texte_par_son_entree() {
        // Préparer : un faux wl-copy qui garde ce qu'il reçoit
        let dossier = TempDir::new().unwrap();
        let recu = dossier.path().join("recu");
        faux_programme(&dossier, "wl-copy", &format!("cat > '{}'", recu.display()));
        let mut terminal = Vec::new();
        let lignes = [
            "docker image rm -- a".to_string(),
            "docker volume rm -- b".into(),
        ];

        // Agir
        let issue = copier(&lignes, &env(true, false, false, &dossier), &mut terminal);

        // Vérifier : copié par wl-copy, rien n'a été écrit au terminal
        assert_eq!(issue, Ok(Issue::Copiee("wl-copy")));
        assert_eq!(
            fs::read_to_string(recu).unwrap(),
            "docker image rm -- a\ndocker volume rm -- b"
        );
        assert!(terminal.is_empty());
    }

    #[test]
    fn un_programme_en_echec_laisse_la_place_au_suivant() {
        let dossier = TempDir::new().unwrap();
        faux_programme(&dossier, "xclip", "exit 1");
        let recu = dossier.path().join("recu");
        faux_programme(&dossier, "xsel", &format!("cat > '{}'", recu.display()));

        let issue = copier(
            &["pnpm store prune".into()],
            &env(false, true, false, &dossier),
            &mut Vec::new(),
        );

        assert_eq!(issue, Ok(Issue::Copiee("xsel")));
        assert_eq!(fs::read_to_string(recu).unwrap(), "pnpm store prune");
    }

    #[test]
    fn sans_programme_la_sequence_part_au_terminal() {
        let dossier = TempDir::new().unwrap(); // aucun programme
        let mut terminal = Vec::new();

        let issue = copier(
            &["pnpm store prune".into()],
            &env(true, false, false, &dossier),
            &mut terminal,
        );

        assert_eq!(
            issue,
            Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: true,
                ignoree: false,
            })
        );
        assert_eq!(
            String::from_utf8(terminal).unwrap(),
            format!("\x1b]52;c;{}\x07", base64(b"pnpm store prune"))
        );
    }

    #[test]
    fn dans_un_terminal_vte_le_message_dit_que_la_copie_est_sans_doute_ignoree() {
        // Préparer : GNOME Terminal (VTE) sous Wayland, sans wl-copy
        let dossier = TempDir::new().unwrap();
        let mut vte = env(true, false, false, &dossier);
        vte.vte = true;
        let lignes = ["pnpm store prune".to_string()];

        // Agir
        let issue = copier(&lignes, &vte, &mut Vec::new());

        // Vérifier : la séquence part quand même, mais le message est franc
        assert_eq!(
            issue,
            Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: true,
                ignoree: true,
            })
        );
        let texte = message(&issue, &lignes);
        assert!(texte.starts_with("Copie sans doute ignorée"), "{texte}");
        assert!(texte.contains("GNOME Terminal"), "{texte}");
        assert!(texte.contains("Installez wl-clipboard"), "{texte}");
        assert!(texte.ends_with(": pnpm store prune"), "{texte}");
    }

    #[test]
    fn sous_ssh_vte_ne_compte_pas_le_terminal_est_ailleurs() {
        let dossier = TempDir::new().unwrap();
        let mut distant = env(false, false, true, &dossier);
        distant.vte = true;

        let issue = copier(&["ls".into()], &distant, &mut Vec::new());

        assert_eq!(
            issue,
            Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: false,
                ignoree: false,
            })
        );
    }

    #[test]
    fn le_message_vte_sans_outil_absent_commence_par_une_majuscule() {
        let issue = Ok(Issue::EnvoyeeAuTerminal {
            outil_absent: false,
            ignoree: true,
        });
        let texte = message(&issue, &["ls".to_string()]);
        assert!(
            texte.contains("(OSC 52). Sélectionnez la commande"),
            "{texte}"
        );
    }

    #[test]
    fn un_programme_qui_ne_rend_pas_la_main_est_arrete() {
        let dossier = TempDir::new().unwrap();
        faux_programme(&dossier, "wl-copy", "sleep 30");
        let debut = Instant::now();

        let issue = copier(
            &["ls".into()],
            &env(true, false, false, &dossier),
            &mut Vec::new(),
        );

        // OSC 52 prend le relais ; on n'a pas attendu les 30 s.
        assert_eq!(
            issue,
            Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: false,
                ignoree: false,
            })
        );
        assert!(debut.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn un_caractere_de_controle_est_refuse() {
        let dossier = TempDir::new().unwrap();
        let mut terminal = Vec::new();
        for ligne in ["ls\nrm -rf ~", "ls\x1b[2J", "ls\r"] {
            let issue = copier(
                &[ligne.to_string()],
                &env(false, false, false, &dossier),
                &mut terminal,
            );
            assert!(issue.is_err(), "{ligne:?}");
        }
        assert!(terminal.is_empty(), "rien ne doit partir au terminal");
    }

    #[test]
    fn le_message_dit_comment_la_commande_a_ete_copiee() {
        let une = ["pnpm store prune".to_string()];
        assert_eq!(
            message(&Ok(Issue::Copiee("wl-copy")), &une),
            "Commande copiée (wl-copy) : pnpm store prune"
        );
        let trois = ["a".to_string(), "b".into(), "c".into()];
        assert_eq!(
            message(&Ok(Issue::Copiee("xclip")), &trois),
            "3 commandes copiées (xclip) : a …"
        );
        let osc = message(
            &Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: true,
                ignoree: false,
            }),
            &une,
        );
        assert!(
            osc.contains("OSC 52") && osc.contains("wl-clipboard"),
            "{osc}"
        );
    }

    #[test]
    fn le_message_de_copie_est_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let une = ["pnpm store prune".to_string()];
        assert_eq!(
            message(&Ok(Issue::Copiee("wl-copy")), &une),
            "Command copied (wl-copy): pnpm store prune"
        );
        let trois = ["a".to_string(), "b".into(), "c".into()];
        assert_eq!(
            message(&Ok(Issue::Copiee("xclip")), &trois),
            "3 commands copied (xclip): a …"
        );
        let osc = message(
            &Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: true,
                ignoree: false,
            }),
            &une,
        );
        assert!(
            osc.starts_with("Copy requested (OSC 52), not guaranteed"),
            "{osc}"
        );
        assert!(osc.contains("install wl-clipboard"), "{osc}");
        let vte = message(
            &Ok(Issue::EnvoyeeAuTerminal {
                outil_absent: true,
                ignoree: true,
            }),
            &une,
        );
        assert!(vte.starts_with("Copy most likely ignored"), "{vte}");
        assert!(vte.contains("Install wl-clipboard"), "{vte}");
        assert_eq!(
            message(&Err("nothing to copy".into()), &une),
            "Cannot copy: nothing to copy."
        );
    }

    #[test]
    fn sur_macos_pbcopy_passe_en_premier_et_osc52_reste_le_secours() {
        let dossier = TempDir::new().unwrap();
        for nom in ["pbcopy", "xclip"] {
            faux_programme(&dossier, nom, "cat > /dev/null");
        }
        let mut e = env(false, false, false, &dossier);
        e.mac = true;
        assert_eq!(noms(&moyens(&e)), vec!["pbcopy", "osc52"]);
        // Sous SSH, le presse-papiers du Mac distant ne servirait à rien.
        e.ssh = true;
        assert_eq!(noms(&moyens(&e)), vec!["osc52", "pbcopy"]);
        // Sous Linux, un `pbcopy` du PATH n'est jamais pris.
        e.mac = false;
        e.ssh = false;
        assert_eq!(noms(&moyens(&e)), vec!["osc52"]);
    }
}

//! La restauration d'un snapshot (module 8, D-17, docs/SNAPSHOT.md) : le
//! plan est fabriqué **sur la nouvelle machine**, d'après le manifeste de
//! l'archive et ce que la machine a déjà (E8-5, [`machine`]).
//!
//! Un plan est une suite d'[`Etape`]s, chacune avec ce qu'elle montre et
//! son code `sh`. Le même code sert au script (`jdd restore --script`,
//! [`script`]) et à l'exécution pas à pas par jdd ([`execution`]) : une
//! seule source pour les deux (sauf les fichiers de configuration et les
//! secrets, que jdd pose lui-même, par sa corbeille et son journal).
//!
//! **Le manifeste n'est pas sûr** : une archive peut venir d'ailleurs. Tout
//! ce qui en vient et entre dans le code (noms de paquets, adresses,
//! chemins, commandes) est vérifié ([`nom_sur`], [`chemin_du_home`]) puis
//! échappé pour le shell ; ce qui ne passe pas est écarté et listé « à
//! faire à la main ». Et chaque étape est montrée avant d'être lancée.

pub mod afficher;
pub mod execution;
pub mod machine;
pub mod script;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;

use crate::commande::texte_shell;
use crate::snapshot::{Genre, Gestionnaire, Manifeste, Systeme};
use machine::{Famille, Machine};

/// Ce que fait une étape (son titre s'écrit à l'affichage, dans la langue
/// du moment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sorte {
    /// Installer un programme qui manque aux étapes suivantes (`flatpak`,
    /// `snapd`, `git`, `age`).
    Programme(&'static str),
    Paquets(Gestionnaire),
    Flatpaks,
    Snaps,
    Configs,
    /// Les fichiers de `/etc`, déposés à part (`~/etc-de-<machine>/`),
    /// jamais dans `/etc`.
    Etc,
    Secrets,
    Dconf,
    Crontab,
    Outils,
    Crates,
    Extensions,
    Depots,
    Images,
}

/// Une étape du plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etape {
    pub sorte: Sorte,
    /// Ce qu'elle fait, en lignes courtes (commandes, nombres) : montré
    /// avant de demander.
    pub montre: Vec<String>,
    /// Son code `sh`, qui suppose les fonctions de [`script::PRELUDE`].
    pub code: String,
    /// Elle lance des commandes avec `sudo` (ou `doas`).
    pub sudo: bool,
    /// Demandée même après « tout » (la crontab : elle remplace l'actuelle).
    pub toujours_demander: bool,
}

/// Pourquoi quelque chose reste à faire à la main.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pourquoi {
    /// Paquets d'une autre famille de distributions : noms non devinés.
    AutreFamille(Gestionnaire),
    /// La famille de la nouvelle machine n'est pas reconnue.
    FamilleInconnue(Gestionnaire),
    /// Paquets Nix : à réinstaller avec Nix.
    Nix,
    /// Un programme manque, sans paquet sûr pour l'installer.
    SansProgramme(&'static str),
    /// Un nom ou un chemin du manifeste refusé (caractères inattendus).
    Refuse,
    /// Les fichiers de `/etc` déposés à part : à comparer, puis à reporter
    /// avec sudo ce qui convient. `autre_famille` : ils viennent d'une
    /// autre famille de distributions (chemins et formats peuvent
    /// différer).
    Etc { autre_famille: bool },
}

/// Le dossier, dans le dossier personnel, où sont déposés les fichiers de
/// `/etc` de l'ancienne machine.
pub fn dossier_etc(machine: &str) -> String {
    format!("etc-de-{}", crate::snapshot::archive::machine_sure(machine))
}

/// Qui fera le plan : jdd lui-même, ou le script `sh`. Seuls les secrets
/// diffèrent : jdd les déchiffre lui-même, le script a besoin de `age`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Par {
    Jdd,
    Script,
}

/// Ce qui reste à faire à la main.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AFaire {
    pub pourquoi: Pourquoi,
    pub quoi: Vec<String>,
}

/// Ce qu'il faut savoir avant de commencer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Avertissement {
    /// Autre architecture : des images ou paquets peuvent manquer.
    Architecture { origine: String, ici: String },
    /// Autre famille : les paquets de la distribution sont à la main.
    AutreFamille,
    /// Famille de la nouvelle machine inconnue.
    FamilleInconnue,
}

/// Le plan de restauration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub origine: Systeme,
    pub machine_origine: String,
    pub cree: i64,
    pub ici: Systeme,
    pub famille: Option<Famille>,
    pub avertissements: Vec<Avertissement>,
    pub etapes: Vec<Etape>,
    pub a_la_main: Vec<AFaire>,
    /// Les paquets de la distribution que l'étape des paquets installera :
    /// un programme qui en fait partie (`git`) n'a pas besoin de sa propre
    /// étape.
    pub prevus: Vec<String>,
}

/// Un nom venu du manifeste (paquet, extension, image, branche, version)
/// est-il sans danger dans une commande ? Pas d'option (`-` en tête), pas
/// d'espace, de caractère de contrôle, de joker ni de caractère spécial
/// du shell : seulement lettres, chiffres et `._+:@/-=~`. (Il est de toute
/// façon échappé ; ceci écarte un nom qui ne peut pas être honnête.)
pub fn nom_sur(nom: &str) -> bool {
    !nom.is_empty()
        && !nom.starts_with('-')
        && nom.len() <= 512
        && nom
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+:@/-=~".contains(c))
}

/// Une adresse de dépôt : pas d'option, pas de caractère de contrôle ni
/// d'espace.
fn adresse_sure(adresse: &str) -> bool {
    !adresse.is_empty()
        && !adresse.starts_with('-')
        && !adresse.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// `~/chemin` du manifeste → expression `sh` : `"$HOME"/'chemin'`.
/// `None` si ce n'est pas un chemin sous le dossier personnel, ou s'il
/// contient `..`, un composant vide ou un caractère de contrôle.
pub fn chemin_du_home(chemin: &str) -> Option<String> {
    let relatif = chemin.strip_prefix("~/")?;
    if relatif.is_empty()
        || relatif.chars().any(char::is_control)
        || relatif
            .split('/')
            .any(|c| c.is_empty() || c == "." || c == "..")
    {
        return None;
    }
    Some(format!("\"$HOME\"/{}", texte_shell(&[relatif.to_string()])))
}

/// Un mot pour le shell.
fn q(mot: &str) -> String {
    texte_shell(&[mot.to_string()])
}

/// Des mots pour le shell, séparés par des espaces.
fn qs<S: AsRef<str>>(mots: &[S]) -> String {
    mots.iter()
        .map(|m| q(m.as_ref()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// La commande qui installe des paquets de la famille, sur `$liste`
/// (variable du shell) ou sur des noms donnés.
fn installer(famille: Famille, noms: &str) -> String {
    match famille {
        Famille::Debian => format!("$SUDO apt-get install {noms}"),
        Famille::Fedora => format!("$SUDO dnf install {noms}"),
        Famille::Suse => format!("$SUDO zypper install {noms}"),
        Famille::Arch => format!("$SUDO pacman -S --needed {noms}"),
        Famille::Alpine => format!("$SUDO apk add {noms}"),
        Famille::Gentoo => format!("$SUDO emerge --noreplace {noms}"),
        Famille::Void => format!("$SUDO xbps-install {noms}"),
        Famille::Atomique => format!("$SUDO rpm-ostree install {noms}"),
    }
}

/// La même, sans question du gestionnaire : pour l'essai paquet par
/// paquet, l'étape ayant déjà été acceptée.
fn installer_sans_question(famille: Famille, nom: &str) -> String {
    match famille {
        Famille::Debian => format!("$SUDO apt-get install -y {nom}"),
        Famille::Fedora => format!("$SUDO dnf install -y {nom}"),
        Famille::Suse => format!("$SUDO zypper --non-interactive install {nom}"),
        Famille::Arch => format!("$SUDO pacman -S --needed --noconfirm {nom}"),
        Famille::Void => format!("$SUDO xbps-install -y {nom}"),
        Famille::Alpine | Famille::Gentoo | Famille::Atomique => installer(famille, nom),
    }
}

/// Mettre à jour la liste des paquets disponibles (avant de les chercher).
fn rafraichir(famille: Famille) -> Option<&'static str> {
    match famille {
        Famille::Debian => Some("$SUDO apt-get update"),
        Famille::Fedora => Some("$SUDO dnf makecache"),
        Famille::Suse => Some("$SUDO zypper refresh"),
        // Sur Arch, mettre à jour la liste sans le système est déconseillé
        // (mise à jour partielle) : tout le système.
        Famille::Arch => Some("$SUDO pacman -Syu"),
        Famille::Alpine => Some("$SUDO apk update"),
        Famille::Void => Some("$SUDO xbps-install -S"),
        Famille::Gentoo | Famille::Atomique => None,
    }
}

/// Le test « ce paquet existe dans les dépôts » (`$p`), sans rien
/// installer. `None` : pas de test fiable (tous les noms sont passés).
fn disponible(famille: Famille) -> Option<&'static str> {
    match famille {
        Famille::Debian => Some("apt-cache show --no-all-versions \"$p\""),
        Famille::Fedora => Some("dnf -q info \"$p\""),
        Famille::Suse => Some("zypper -q search -x \"$p\""),
        Famille::Arch => Some("pacman -Si \"$p\""),
        Famille::Alpine => Some("[ -n \"$(apk search -x \"$p\" 2>/dev/null)\" ]"),
        Famille::Gentoo => Some("emerge -pq \"$p\""),
        Famille::Void => Some("xbps-query -R \"$p\""),
        Famille::Atomique => None,
    }
}

/// Construit le plan. `secrets` : l'archive contient `secrets.age`.
pub fn construire(manifeste: &Manifeste, machine: &Machine, par: Par) -> Plan {
    let mut plan = Plan {
        origine: manifeste.systeme.clone(),
        machine_origine: manifeste.machine.clone(),
        cree: manifeste.cree,
        ici: machine.systeme.clone(),
        famille: machine.famille,
        avertissements: Vec::new(),
        etapes: Vec::new(),
        a_la_main: Vec::new(),
        prevus: Vec::new(),
    };
    if !manifeste.systeme.architecture.is_empty()
        && manifeste.systeme.architecture != machine.systeme.architecture
    {
        plan.avertissements.push(Avertissement::Architecture {
            origine: manifeste.systeme.architecture.clone(),
            ici: machine.systeme.architecture.clone(),
        });
    }
    let famille_origine = Famille::de(&manifeste.systeme, false);
    match machine.famille {
        None => plan.avertissements.push(Avertissement::FamilleInconnue),
        Some(ici) => {
            let compatibles = famille_origine.is_some_and(|o| {
                o == ici || matches!((o, ici), (Famille::Fedora, Famille::Atomique))
            });
            if !compatibles {
                plan.avertissements.push(Avertissement::AutreFamille);
            }
        }
    }
    let mut refuses = Vec::new();
    paquets(manifeste, machine, &mut plan, &mut refuses);
    flatpaks(manifeste, machine, &mut plan, &mut refuses);
    snaps(manifeste, machine, &mut plan, &mut refuses);
    configs(manifeste, machine, par, &mut plan);
    outils(manifeste, &mut plan, &mut refuses);
    extensions(manifeste, &mut plan, &mut refuses);
    depots(manifeste, machine, &mut plan, &mut refuses);
    images(manifeste, &mut plan, &mut refuses);
    if !refuses.is_empty() {
        plan.a_la_main.push(AFaire {
            pourquoi: Pourquoi::Refuse,
            quoi: refuses,
        });
    }
    plan
}

/// Ajoute l'étape qui installe `programme` s'il manque ; `false` s'il manque
/// sans paquet sûr (noté à la main) : les étapes qui en dépendent sont
/// alors sautées.
fn programme(programme: &'static str, machine: &Machine, plan: &mut Plan) -> bool {
    if machine.a(programme)
        || plan
            .etapes
            .iter()
            .any(|e| e.sorte == Sorte::Programme(programme))
    {
        return true;
    }
    match machine
        .famille
        .and_then(|f| f.paquet_de(programme).map(|p| (f, p)))
    {
        Some((_, paquet)) if plan.prevus.iter().any(|p| p == paquet) => true,
        Some((famille, paquet)) => {
            // La liste des paquets d'abord : sur une installation neuve, elle
            // n'a parfois jamais été chargée.
            let commande = match rafraichir(famille) {
                Some(r) => format!("{r} && {}", installer(famille, paquet)),
                None => installer(famille, paquet),
            };
            plan.etapes.push(Etape {
                sorte: Sorte::Programme(programme),
                montre: vec![commande.replace("$SUDO", "sudo")],
                code: commande,
                sudo: true,
                toujours_demander: false,
            });
            true
        }
        None => {
            plan.a_la_main.push(AFaire {
                pourquoi: Pourquoi::SansProgramme(programme),
                quoi: vec![programme.to_string()],
            });
            false
        }
    }
}

/// Les paquets de la distribution : ceux de la famille de la machine qui
/// manquent, après vérification de leur nom dans les dépôts ; les autres à
/// la main.
fn paquets(manifeste: &Manifeste, machine: &Machine, plan: &mut Plan, refuses: &mut Vec<String>) {
    let ici = machine.famille.map(Famille::gestionnaire);
    let mut a_installer = Vec::new();
    let mut ailleurs: BTreeMap<Gestionnaire, Vec<String>> = BTreeMap::new();
    let mut nix = Vec::new();
    for p in &manifeste.paquets {
        match p.gestionnaire {
            Gestionnaire::Snap | Gestionnaire::Flatpak => continue,
            Gestionnaire::Nix => {
                nix.push(p.nom.clone());
                continue;
            }
            _ => {}
        }
        if !nom_sur(&p.nom) {
            refuses.push(p.nom.clone());
            continue;
        }
        let meme = ici.is_some_and(|g| {
            g == p.gestionnaire
                || matches!(
                    (p.gestionnaire, g),
                    (Gestionnaire::Dnf, Gestionnaire::RpmOstree)
                        | (Gestionnaire::RpmOstree, Gestionnaire::Dnf)
                )
        });
        match (meme, ici) {
            (true, Some(g)) => {
                if !machine.installe(g, &p.nom) {
                    a_installer.push(p.nom.clone());
                }
            }
            _ => ailleurs
                .entry(p.gestionnaire)
                .or_default()
                .push(p.nom.clone()),
        }
    }
    for (gestionnaire, noms) in ailleurs {
        plan.a_la_main.push(AFaire {
            pourquoi: if machine.famille.is_some() {
                Pourquoi::AutreFamille(gestionnaire)
            } else {
                Pourquoi::FamilleInconnue(gestionnaire)
            },
            quoi: noms,
        });
    }
    if !nix.is_empty() {
        plan.a_la_main.push(AFaire {
            pourquoi: Pourquoi::Nix,
            quoi: nix,
        });
    }
    let (Some(famille), false) = (machine.famille, a_installer.is_empty()) else {
        return;
    };
    plan.prevus = a_installer.clone();
    let noms = qs(&a_installer);
    let mut code = String::new();
    let mut montre = Vec::new();
    if let Some(r) = rafraichir(famille) {
        let _ = writeln!(code, "{r} || return 1");
        montre.push(r.replace("$SUDO", "sudo"));
    }
    match disponible(famille) {
        Some(test) => {
            let _ = writeln!(
                code,
                "liste=; absents=\n\
                 for p in {noms}; do\n\
                 \x20 if {test} >/dev/null 2>&1; then liste=\"$liste $p\"; else absents=\"$absents $p\"; fi\n\
                 done\n\
                 [ -z \"$absents\" ] || jdd_dire \"$T_ABSENTS$absents\"\n\
                 [ -z \"$liste\" ] || {} || {{\n\
                 \x20 jdd_dire \"$T_UN_PAR_UN\"; rates=\n\
                 \x20 for p in $liste; do {} || rates=\"$rates $p\"; done\n\
                 \x20 [ -z \"$rates\" ] || {{ jdd_dire \"$T_RATES$rates\"; return 1; }}\n\
                 }}",
                installer(famille, "$liste"),
                installer_sans_question(famille, "\"$p\"")
            );
        }
        None => {
            let _ = writeln!(code, "{}", installer(famille, &noms));
        }
    }
    montre.push(format!(
        "{} ({})",
        installer(famille, &a_installer.join(" ")).replace("$SUDO", "sudo"),
        a_installer.len()
    ));
    plan.etapes.push(Etape {
        sorte: Sorte::Paquets(famille.gestionnaire()),
        montre,
        code,
        sudo: true,
        toujours_demander: false,
    });
}

fn flatpaks(manifeste: &Manifeste, machine: &Machine, plan: &mut Plan, refuses: &mut Vec<String>) {
    let manquants: Vec<_> = manifeste
        .paquets
        .iter()
        .filter(|p| p.gestionnaire == Gestionnaire::Flatpak)
        .filter(|p| !machine.installe(Gestionnaire::Flatpak, &p.nom))
        .filter(|p| {
            nom_sur(&p.nom) || {
                refuses.push(p.nom.clone());
                false
            }
        })
        .collect();
    if manquants.is_empty() || !programme("flatpak", machine, plan) {
        return;
    }
    let mut code = String::new();
    let mut montre = Vec::new();
    for d in &manifeste.depots_flatpak {
        if !nom_sur(&d.nom) || !adresse_sure(&d.url) {
            refuses.push(d.nom.clone());
            continue;
        }
        let (sudo, ou) = if d.systeme {
            ("$SUDO ", "--system")
        } else {
            ("", "--user")
        };
        let ligne = format!(
            "{sudo}flatpak remote-add --if-not-exists {ou} {} {}",
            q(&d.nom),
            q(&d.url)
        );
        let _ = writeln!(code, "{ligne} || return 1");
        montre.push(ligne.replace("$SUDO ", "sudo "));
    }
    for (systeme, ou) in [(false, "--user"), (true, "--system")] {
        let noms: Vec<&str> = manquants
            .iter()
            .filter(|p| p.systeme == systeme)
            .map(|p| p.nom.as_str())
            .collect();
        if noms.is_empty() {
            continue;
        }
        let sudo = if systeme { "$SUDO " } else { "" };
        let ligne = format!("{sudo}flatpak install {ou} {}", qs(&noms));
        let _ = writeln!(code, "{ligne} || return 1");
        montre.push(ligne.replace("$SUDO ", "sudo "));
    }
    plan.etapes.push(Etape {
        sorte: Sorte::Flatpaks,
        montre,
        code,
        sudo: manquants.iter().any(|p| p.systeme),
        toujours_demander: false,
    });
}

fn snaps(manifeste: &Manifeste, machine: &Machine, plan: &mut Plan, refuses: &mut Vec<String>) {
    let manquants: Vec<_> = manifeste
        .paquets
        .iter()
        .filter(|p| p.gestionnaire == Gestionnaire::Snap)
        .filter(|p| !machine.installe(Gestionnaire::Snap, &p.nom))
        .filter(|p| {
            nom_sur(&p.nom) || {
                refuses.push(p.nom.clone());
                false
            }
        })
        .collect();
    if manquants.is_empty() || !programme("snap", machine, plan) {
        return;
    }
    let mut code = String::new();
    let mut montre = Vec::new();
    for p in manquants {
        let classique = if p.classique { " --classic" } else { "" };
        let ligne = format!("$SUDO snap install{classique} {}", q(&p.nom));
        let _ = writeln!(code, "{ligne} || return 1");
        montre.push(ligne.replace("$SUDO", "sudo"));
    }
    plan.etapes.push(Etape {
        sorte: Sorte::Snaps,
        montre,
        code,
        sudo: true,
        toujours_demander: false,
    });
}

fn configs(manifeste: &Manifeste, machine: &Machine, par: Par, plan: &mut Plan) {
    let fichiers = |prefixe: &str| {
        manifeste
            .fichiers
            .iter()
            .filter(|f| f.genre != Genre::Dossier && f.archive.starts_with(prefixe))
            .count()
    };
    let (home, absolu) = (fichiers("configs/home/"), fichiers("configs/absolu/"));
    if home + absolu > 0 {
        let mut code = String::from("poser_arbre \"$X/configs/home\" \"$HOME\"\n");
        let mut montre = vec![format!("configs/home/ → ~/ ({home})")];
        if absolu > 0 {
            code.push_str("poser_arbre \"$X/configs/absolu\" \"\"\n");
            montre.push(format!("configs/absolu/ → / ({absolu})"));
        }
        plan.etapes.push(Etape {
            sorte: Sorte::Configs,
            montre,
            code,
            sudo: false,
            toujours_demander: false,
        });
    }
    // `/etc` : déposé à part, à comparer ; les secrets de `/etc` (réseau)
    // rejoignent ce dossier à l'étape des secrets.
    let dossier = dossier_etc(&manifeste.machine);
    let etc = fichiers("configs/etc/");
    if etc > 0 {
        plan.etapes.push(Etape {
            sorte: Sorte::Etc,
            montre: vec![format!("configs/etc/ → ~/{dossier}/ ({etc})")],
            code: format!(
                "mkdir -p -m 700 \"$HOME/{dossier}\" || return 1\n\
                 poser_arbre \"$X/configs/etc\" \"$HOME/{dossier}\"\n"
            ),
            sudo: false,
            toujours_demander: false,
        });
    }
    let etc_secrets = manifeste.secrets_inclus
        && manifeste
            .configs
            .iter()
            .any(|c| c.secret && c.chemin.starts_with("/etc/"));
    if etc > 0 || etc_secrets {
        let autre_famille = Famille::de(&manifeste.systeme, false) != machine.famille;
        plan.a_la_main.push(AFaire {
            pourquoi: Pourquoi::Etc { autre_famille },
            quoi: vec![format!("diff -ru ~/{dossier} /etc")],
        });
    }
    if manifeste.secrets_inclus && par == Par::Jdd {
        plan.etapes.push(Etape {
            sorte: Sorte::Secrets,
            montre: vec!["secrets.age → ~/".into()],
            // jdd les pose lui-même (`execution`) : pas de code `sh`.
            code: String::new(),
            sudo: false,
            toujours_demander: false,
        });
    } else if manifeste.secrets_inclus && programme("age", machine, plan) {
        plan.etapes.push(Etape {
            sorte: Sorte::Secrets,
            montre: vec![
                "age -d secrets.age | tar xzf -".into(),
                "configs/home/ → ~/".into(),
            ],
            code: format!(
                "mkdir -p \"$X/secrets\" && age -d \"$X/secrets.age\" | (cd \"$X/secrets\" && tar -xzf -) || return 1\n\
                 poser_arbre \"$X/secrets/configs/home\" \"$HOME\"\n\
                 if [ -d \"$X/secrets/configs/etc\" ]; then\n\
                 \x20 mkdir -p -m 700 \"$HOME/{dossier}\" && jdd_poser_arbre \"$X/secrets/configs/etc\" \"$HOME/{dossier}\"\n\
                 fi\n"
            ),
            sudo: false,
            toujours_demander: false,
        });
    }
    let texte = |regle: &str| {
        let archive = format!("configs/texte/{regle}.txt");
        manifeste
            .fichiers
            .iter()
            .any(|f| f.genre == Genre::Texte && f.archive == archive)
    };
    if texte("dconf") && programme("dconf", machine, plan) {
        plan.etapes.push(Etape {
            sorte: Sorte::Dconf,
            montre: vec!["dconf load / < configs/texte/dconf.txt".into()],
            code: "dconf load / < \"$X/configs/texte/dconf.txt\"\n".into(),
            sudo: false,
            toujours_demander: false,
        });
    }
    if texte("crontab") && programme("crontab", machine, plan) {
        plan.etapes.push(Etape {
            sorte: Sorte::Crontab,
            montre: vec!["crontab configs/texte/crontab.txt".into()],
            code: "crontab \"$X/configs/texte/crontab.txt\"\n".into(),
            sudo: false,
            toujours_demander: true,
        });
    }
}

fn outils(manifeste: &Manifeste, plan: &mut Plan, refuses: &mut Vec<String>) {
    let mut code = String::new();
    let mut montre = Vec::new();
    for o in &manifeste.outils {
        if o.reinstaller.is_empty() || !o.reinstaller.iter().all(|a| nom_sur(a)) {
            refuses.push(format!("{} {}", o.outil, o.version));
            continue;
        }
        let programme = &o.reinstaller[0];
        let mut ligne = qs(&o.reinstaller);
        if programme == "nvm" && !o.globaux.is_empty() && nom_sur(&o.version) {
            let globaux: Vec<&String> = o.globaux.iter().filter(|g| nom_sur(g)).collect();
            if !globaux.is_empty() {
                ligne = format!(
                    "{ligne} && nvm exec {} npm install -g {}",
                    q(&o.version),
                    qs(&globaux)
                );
            }
        }
        let _ = writeln!(
            code,
            "if jdd_outil {p}; then {ligne} || echec=1; else jdd_manque {p}; echec=1; fi",
            p = q(programme)
        );
        montre.push(ligne);
    }
    if !montre.is_empty() {
        plan.etapes.push(Etape {
            sorte: Sorte::Outils,
            montre,
            code: format!("echec=0\n{code}[ \"$echec\" = 0 ]\n"),
            sudo: false,
            toujours_demander: false,
        });
    }
    let mut code = String::new();
    let mut montre = Vec::new();
    for c in &manifeste.crates {
        if !nom_sur(&c.nom) || c.git.as_deref().is_some_and(|g| !adresse_sure(g)) {
            refuses.push(c.nom.clone());
            continue;
        }
        let ligne = match &c.git {
            Some(git) => format!("cargo install --git {} {}", q(git), q(&c.nom)),
            None => format!("cargo install {}", q(&c.nom)),
        };
        let _ = writeln!(code, "{ligne} || echec=1");
        montre.push(ligne);
    }
    if !montre.is_empty() {
        plan.etapes.push(Etape {
            sorte: Sorte::Crates,
            montre,
            code: format!(
                "jdd_outil cargo || {{ jdd_manque cargo; return 1; }}\nechec=0\n{code}[ \"$echec\" = 0 ]\n"
            ),
            sudo: false,
            toujours_demander: false,
        });
    }
}

/// La commande d'un éditeur pour installer une extension.
fn editeur(editeur: &str) -> Option<String> {
    Some(match editeur {
        "code" | "code-insiders" | "codium" => editeur.to_string(),
        "flatpak:com.visualstudio.code" => {
            "flatpak run --command=code com.visualstudio.code".to_string()
        }
        "flatpak:com.vscodium.codium" => {
            "flatpak run --command=codium com.vscodium.codium".to_string()
        }
        _ => return None,
    })
}

fn extensions(manifeste: &Manifeste, plan: &mut Plan, refuses: &mut Vec<String>) {
    let mut par_editeur: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in &manifeste.extensions {
        if nom_sur(&e.id) && editeur(&e.editeur).is_some() {
            par_editeur.entry(&e.editeur).or_default().push(&e.id);
        } else {
            refuses.push(e.id.clone());
        }
    }
    if par_editeur.is_empty() {
        return;
    }
    let mut code = String::from("echec=0\n");
    let mut montre = Vec::new();
    for (nom, ids) in par_editeur {
        let commande = editeur(nom).unwrap_or_default();
        let programme = commande.split(' ').next().unwrap_or_default().to_string();
        let mut lignes = String::new();
        for id in &ids {
            let _ = write!(
                lignes,
                "{commande} --install-extension {} || echec=1; ",
                q(id)
            );
        }
        let _ = writeln!(
            code,
            "if jdd_outil {p}; then {lignes}else jdd_manque {p}; echec=1; fi",
            p = q(&programme)
        );
        montre.push(format!("{commande} --install-extension … ({})", ids.len()));
    }
    code.push_str("[ \"$echec\" = 0 ]\n");
    plan.etapes.push(Etape {
        sorte: Sorte::Extensions,
        montre,
        code,
        sudo: false,
        toujours_demander: false,
    });
}

fn depots(manifeste: &Manifeste, machine: &Machine, plan: &mut Plan, refuses: &mut Vec<String>) {
    let mut code = String::from("echec=0\n");
    let mut montre = Vec::new();
    for d in &manifeste.depots_git {
        let (Some(chemin), true) = (chemin_du_home(&d.chemin), adresse_sure(&d.distant)) else {
            refuses.push(d.chemin.clone());
            continue;
        };
        if d.branche.as_deref().is_some_and(|b| !nom_sur(b)) {
            refuses.push(d.chemin.clone());
            continue;
        }
        let branche = d
            .branche
            .as_deref()
            .map(|b| format!("--branch {} ", q(b)))
            .unwrap_or_default();
        let _ = writeln!(
            code,
            "if [ -e {chemin} ]; then jdd_dire \"$T_DEJA_LA \"{}; \
             else git clone {branche}-- {} {chemin} || echec=1; fi",
            q(&d.chemin),
            q(&d.distant)
        );
        montre.push(format!("git clone {branche}{} {}", d.distant, d.chemin));
    }
    if montre.is_empty() || !programme("git", machine, plan) {
        return;
    }
    code.push_str("[ \"$echec\" = 0 ]\n");
    plan.etapes.push(Etape {
        sorte: Sorte::Depots,
        montre,
        code,
        sudo: false,
        toujours_demander: false,
    });
}

fn images(manifeste: &Manifeste, plan: &mut Plan, refuses: &mut Vec<String>) {
    let mut code = String::from("echec=0\n");
    let mut montre = Vec::new();
    for i in &manifeste.images {
        if !matches!(i.moteur.as_str(), "docker" | "podman") || !nom_sur(&i.nom) {
            refuses.push(i.nom.clone());
            continue;
        }
        let ligne = format!("{} pull {}", i.moteur, q(&i.nom));
        let _ = writeln!(
            code,
            "if jdd_outil {m}; then {ligne} || echec=1; else jdd_manque {m}; echec=1; fi",
            m = i.moteur
        );
        montre.push(ligne);
    }
    if montre.is_empty() {
        return;
    }
    code.push_str("[ \"$echec\" = 0 ]\n");
    plan.etapes.push(Etape {
        sorte: Sorte::Images,
        montre,
        code,
        sudo: false,
        toujours_demander: false,
    });
}

/// `jdd restore <archive> [--plan | --script <fichier>]`. `Ok(false)` :
/// arrêtée avant la fin (« quitter »).
pub fn lancer(archive: &Path, script: Option<&Path>, plan_seul: bool) -> anyhow::Result<bool> {
    let t = crate::textes::t();
    if rustix::process::geteuid().is_root() {
        anyhow::bail!("{}", t.restauration_en_root());
    }
    let manifeste = lire_manifeste(archive)?;
    let env = crate::regles::Environnement::actuel()
        .ok_or_else(|| anyhow::anyhow!("{}", t.dossier_personnel_inconnu()))?;
    let sources = crate::applis::Sources {
        racine: "/".into(),
        env: env.clone(),
        path: std::env::var_os("PATH").unwrap_or_default(),
    };
    let machine = Machine::lire(&sources);
    if let Some(chemin) = script {
        let plan = construire(&manifeste, &machine, Par::Script);
        let absolu = std::fs::canonicalize(archive)?;
        let texte = script::ecrire(
            &plan,
            &absolu.to_string_lossy(),
            &empreinte_sha256(&absolu)?,
        );
        ecrire_script(chemin, &texte)?;
        print!("{}", afficher::entete(&plan));
        println!();
        for a in &plan.avertissements {
            println!("{}", t.restauration_avertissement(a));
        }
        println!(
            "{}",
            t.restauration_script_ecrit(&q(&chemin.display().to_string()), plan.etapes.len())
        );
        return Ok(true);
    }
    let plan = construire(&manifeste, &machine, Par::Jdd);
    print!("{}", afficher::plan(&plan));
    let nom = q(&archive.display().to_string());
    if plan_seul {
        println!("\n{}", t.restauration_rien_lance(&nom));
        return Ok(true);
    }
    if plan.etapes.is_empty() {
        return Ok(true);
    }
    if !rustix::termios::isatty(std::io::stdin()) {
        anyhow::bail!("{}", t.restauration_sans_terminal(&nom));
    }
    executer_ici(archive, &plan, &env)
}

/// L'exécution par jdd : l'archive ouverte dans un dossier temporaire
/// (supprimé à la fin, même après une erreur), la reprise, le journal, puis
/// les étapes.
fn executer_ici(
    archive: &Path,
    plan: &Plan,
    env: &crate::regles::Environnement,
) -> anyhow::Result<bool> {
    use std::io::{Seek, Write as _};
    let t = crate::textes::t();
    let illisible = |e: &dyn std::fmt::Display| {
        anyhow::anyhow!(
            "{}",
            t.restauration_archive_illisible(&archive.display().to_string(), &e.to_string())
        )
    };
    // L'empreinte et l'ouverture lisent le même fichier ouvert : une
    // archive remplacée entre les deux ne passe pas inaperçue.
    let mut fichier =
        std::fs::File::open(archive).map_err(|e| illisible(&crate::erreur::io(&e)))?;
    let empreinte = {
        use sha2::{Digest, Sha256};
        let mut hacheur = Sha256::new();
        std::io::copy(&mut fichier, &mut hacheur).map_err(|e| illisible(&crate::erreur::io(&e)))?;
        hacheur
            .finalize()
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect::<String>()
    };
    fichier
        .rewind()
        .map_err(|e| illisible(&crate::erreur::io(&e)))?;

    let dossier = crate::index::emplacement::destination_utilisateur()?.dossier;
    crate::index::emplacement::creer_dossier(&dossier, None)?;
    crate::index::emplacement::ouvrir_dossier_prive(&dossier, None)?;
    let journal = crate::journal::Journal::ouvrir(&dossier)?;
    let mut reprise = execution::Reprise::ouvrir(&dossier, &empreinte);
    let deja = reprise.deja_faites(plan);
    if deja > 0 {
        println!("\n{}", t.restauration_reprise(deja, plan.etapes.len()));
    }

    // `tempfile` crée le dossier en 700 et le supprime quand `ouverte`
    // disparaît, à la fin de la fonction.
    let ouverte = tempfile::Builder::new()
        .prefix("jdd-restauration-")
        .tempdir()?;
    execution::ouvrir_archive(&mut fichier, ouverte.path())
        .map_err(|e| illisible(&crate::erreur::chaine(&e)))?;
    let corbeille = crate::corbeille::Contexte::actuel()?;
    // `.ok()` : une erreur (pas de terminal, Ctrl+C) devient « pas de phrase ».
    let mut phrase = || crate::snapshot::phrase::demander_pour_ouvrir().ok();
    let mut ctx = execution::Contexte {
        plan,
        archive,
        ouverte: ouverte.path(),
        home: &env.home,
        corbeille: &corbeille,
        journal: &journal,
        phrase: &mut phrase,
        shell: Path::new("/bin/sh"),
    };
    let mut sortie = std::io::stdout();
    let bilan = execution::executer(
        &mut ctx,
        &mut reprise,
        &mut std::io::stdin().lock(),
        &mut sortie,
    )?;
    println!();
    if bilan.arretee {
        println!(
            "{} {}, {} {}.",
            t.script_quitte(),
            bilan.faites,
            t.script_sautees(),
            bilan.sautees
        );
    } else {
        let main = afficher::a_la_main(plan);
        if !main.is_empty() {
            println!("{main}");
        }
        println!(
            "{} {}, {} {}.",
            t.script_fini(),
            bilan.faites,
            t.script_sautees(),
            bilan.sautees
        );
    }
    if bilan.deja > 0 {
        println!("{}", t.restauration_deja_faites(bilan.deja));
    }
    sortie.flush()?;
    Ok(!bilan.arretee)
}

/// Le SHA-256 d'un fichier, en hexadécimal (comme `sha256sum`).
pub fn empreinte_sha256(chemin: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut fichier = std::fs::File::open(chemin)?;
    let mut hacheur = Sha256::new();
    std::io::copy(&mut fichier, &mut hacheur)?;
    Ok(hacheur
        .finalize()
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect())
}

/// Écrit le script, exécutable et lisible par soi seul, sans jamais
/// remplacer un fichier.
fn ecrire_script(chemin: &Path, texte: &str) -> anyhow::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let t = crate::textes::t();
    let nom = chemin.display().to_string();
    let mut fichier = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(chemin)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                anyhow::anyhow!("{}", t.restauration_script_existe(&nom))
            } else {
                anyhow::anyhow!(
                    "{}",
                    t.restauration_script_impossible(&nom, &crate::erreur::io(&e))
                )
            }
        })?;
    fichier
        .write_all(texte.as_bytes())
        .and_then(|()| fichier.sync_all())
        .map_err(|e| {
            let _ = std::fs::remove_file(chemin);
            anyhow::anyhow!(
                "{}",
                t.restauration_script_impossible(&nom, &crate::erreur::io(&e))
            )
        })
}

/// Lit le `manifeste.toml` d'une archive de snapshot, après avoir vérifié
/// que rien dans l'archive ne s'ouvrirait hors de son dossier (chemin
/// absolu, `..`, élément sous un lien).
pub fn lire_manifeste(archive: &Path) -> anyhow::Result<Manifeste> {
    let t = crate::textes::t();
    let fichier = std::fs::File::open(archive).map_err(|e| {
        anyhow::anyhow!(
            "{}",
            t.restauration_archive_illisible(
                &archive.display().to_string(),
                &crate::erreur::io(&e)
            )
        )
    })?;
    let illisible = |raison: String| {
        anyhow::anyhow!(
            "{}",
            t.restauration_archive_illisible(&archive.display().to_string(), &raison)
        )
    };
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(fichier));
    let entrees = tar
        .entries()
        .map_err(|e| illisible(crate::erreur::io(&e)))?;
    let mut manifeste_lu = None;
    // Les liens de l'archive : un élément rangé « sous » un lien serait
    // écrit à travers lui, hors du dossier où le script ouvre l'archive.
    let mut liens: Vec<std::path::PathBuf> = Vec::new();
    for entree in entrees {
        let mut entree = entree.map_err(|e| illisible(crate::erreur::io(&e)))?;
        let chemin = entree
            .path()
            .map_err(|e| illisible(crate::erreur::io(&e)))?
            .into_owned();
        let sort = chemin.components().any(|c| {
            !matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }) || liens.iter().any(|l| chemin.starts_with(l) && chemin != *l);
        if sort {
            return Err(illisible(
                t.restauration_archive_suspecte(&chemin.display().to_string()),
            ));
        }
        if entree.header().entry_type().is_symlink() || entree.header().entry_type().is_hard_link()
        {
            liens.push(chemin.clone());
        }
        if chemin.as_os_str() == "manifeste.toml" {
            // Un manifeste se compte en Ko : 16 Mo au plus.
            let mut texte = String::new();
            entree
                .by_ref()
                .take(16 << 20)
                .read_to_string(&mut texte)
                .map_err(|e| illisible(crate::erreur::io(&e)))?;
            let manifeste =
                Manifeste::depuis_toml(&texte).map_err(|e| illisible(e.message().to_string()))?;
            if manifeste.format > crate::snapshot::FORMAT {
                return Err(illisible(t.restauration_format_recent().to_string()));
            }
            // Pas de retour tout de suite : les éléments suivants sont
            // vérifiés aussi.
            manifeste_lu = Some(manifeste);
        }
    }
    manifeste_lu.ok_or_else(|| illisible(t.restauration_sans_manifeste().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_nom_sur_n_a_ni_option_ni_caractere_special() {
        for bon in [
            "jq",
            "app-misc/jq",
            "g++",
            "python3.12",
            "org.gnome.Maps",
            "node@20",
            "v1.2~rc",
        ] {
            assert!(nom_sur(bon), "{bon}");
        }
        for mauvais in ["", "-y", "a b", "a;rm", "$(x)", "a`b`", "a*", "a\nb", "a'b"] {
            assert!(!nom_sur(mauvais), "{mauvais:?}");
        }
    }

    #[test]
    fn un_chemin_reste_sous_le_dossier_personnel() {
        assert_eq!(
            chemin_du_home("~/projets/projet-a").as_deref(),
            Some("\"$HOME\"/projets/projet-a")
        );
        assert_eq!(
            chemin_du_home("~/mes projets/a'b").as_deref(),
            Some("\"$HOME\"/'mes projets/a'\\''b'")
        );
        for mauvais in [
            "/etc",
            "~",
            "~/",
            "~/../x",
            "~/a/../../x",
            "~/a//b",
            "projets",
            "~/a\nb",
        ] {
            assert_eq!(chemin_du_home(mauvais), None, "{mauvais:?}");
        }
    }
}

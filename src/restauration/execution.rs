//! L'exécution du plan par jdd lui-même (`jdd restore <archive>`, E8-7,
//! D-17) : étape par étape, avec les mêmes questions que le script (oui,
//! sauter, tout, quitter ; après un échec : réessayer, sauter, quitter).
//!
//! - Les étapes de **commandes** (paquets, flatpaks, outils, `git clone`…)
//!   lancent le même code `sh` que le script ([`super::script::PRELUDE`]) :
//!   une seule source, essayée sur plusieurs distributions.
//! - Les **fichiers de configuration** et les **secrets** sont posés par
//!   jdd : un fichier différent déjà présent part à **la corbeille de jdd**
//!   (mêmes vérifications que le panier, noté au journal, restaurable depuis
//!   l'onglet Corbeille), puis le nouveau est posé. Rien n'est écrasé.
//! - Les étapes faites sont notées dans les données de jdd, sous l'empreinte
//!   SHA-256 de l'archive ([`Reprise`]) : relancer `jdd restore` reprend à
//!   la première étape non faite, même si l'archive a été déplacée ou est
//!   sur une clé en lecture seule.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Etape, Plan, Sorte};
use crate::corbeille;
use crate::journal::{Entree, Journal};
use crate::panier::{Element, Identite};

/// Le dossier des reprises, dans le dossier de données de jdd.
const DOSSIER_REPRISES: &str = "restaurations";

/// Ce qui est noté pour une archive : les étapes faites, avec leur date.
#[derive(Debug, Default, Serialize, Deserialize)]
struct EtatReprise {
    /// Clé de l'étape ([`cle`]) → date (secondes depuis 1970).
    #[serde(default)]
    faites: BTreeMap<String, i64>,
}

/// Les étapes déjà faites pour une archive, lues et notées dans
/// `<données de jdd>/restaurations/<sha256>.toml`.
#[derive(Debug)]
pub struct Reprise {
    chemin: PathBuf,
    etat: EtatReprise,
}

impl Reprise {
    /// Lit la reprise d'une archive (son empreinte SHA-256). Un fichier
    /// absent ou illisible : rien n'est encore fait.
    pub fn ouvrir(dossier_donnees: &Path, empreinte: &str) -> Self {
        let chemin = dossier_donnees
            .join(DOSSIER_REPRISES)
            .join(format!("{empreinte}.toml"));
        let etat = fs::read_to_string(&chemin)
            .ok()
            .and_then(|texte| toml::from_str(&texte).ok())
            .unwrap_or_default();
        Self { chemin, etat }
    }

    /// La date où l'étape a été faite, si elle l'a été.
    pub fn faite(&self, etape: &Etape) -> Option<i64> {
        self.etat.faites.get(&cle(etape)).copied()
    }

    /// Combien d'étapes du plan sont déjà faites.
    pub fn deja_faites(&self, plan: &Plan) -> usize {
        plan.etapes
            .iter()
            .filter(|e| self.faite(e).is_some())
            .count()
    }

    /// Note une étape faite. Écrit dans un fichier à côté, puis le renomme :
    /// une coupure au milieu laisse l'ancienne version entière.
    pub fn noter(&mut self, etape: &Etape, date: i64) -> io::Result<()> {
        self.etat.faites.insert(cle(etape), date);
        let dossier = self.chemin.parent().unwrap_or(Path::new("."));
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dossier)?;
        let texte = toml::to_string(&self.etat).map_err(io::Error::other)?;
        let provisoire = self.chemin.with_extension("toml.tmp");
        let _ = fs::remove_file(&provisoire);
        let mut fichier = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&provisoire)?;
        fichier.write_all(texte.as_bytes())?;
        fichier.sync_all()?;
        fs::rename(&provisoire, &self.chemin)
    }
}

/// La clé d'une étape : sa sorte et l'empreinte de son code. Le plan est
/// recalculé à chaque lancement : une étape dont le code a changé (des
/// paquets installés entre-temps) n'est plus la même, et reste à faire.
pub fn cle(etape: &Etape) -> String {
    use sha2::{Digest, Sha256};
    let mut hacheur = Sha256::new();
    hacheur.update(format!("{:?}\n{}", etape.sorte, etape.code).as_bytes());
    hacheur.finalize()[..8]
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

/// Ouvre une archive tar.gz dans `dossier`, après avoir vérifié chaque
/// élément : rien ne doit s'ouvrir hors du dossier (chemin absolu, `..`,
/// élément rangé sous un lien). Les droits sont gardés, sans `setuid`.
pub fn ouvrir_archive(lecteur: impl Read, dossier: &Path) -> anyhow::Result<()> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(lecteur));
    tar.set_preserve_permissions(true);
    tar.set_preserve_mtime(true);
    tar.set_unpack_xattrs(false);
    tar.set_overwrite(false);
    let mut liens: Vec<PathBuf> = Vec::new();
    for entree in tar.entries()? {
        let mut entree = entree?;
        let chemin = entree.path()?.into_owned();
        let sort = chemin.components().any(|c| {
            !matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }) || liens.iter().any(|l| chemin.starts_with(l) && chemin != *l);
        let genre = entree.header().entry_type();
        if sort || !(genre.is_file() || genre.is_dir() || genre.is_symlink()) {
            anyhow::bail!(
                "{}",
                crate::textes::t().restauration_archive_suspecte(&chemin.display().to_string())
            );
        }
        if genre.is_symlink() {
            liens.push(chemin.clone());
        }
        if !entree.unpack_in(dossier)? {
            anyhow::bail!(
                "{}",
                crate::textes::t().restauration_archive_suspecte(&chemin.display().to_string())
            );
        }
    }
    Ok(())
}

/// La pose d'un arbre de fichiers, et ce qu'elle a donné.
pub struct Pose<'a, W: Write> {
    ctx: &'a corbeille::Contexte,
    journal: &'a Journal,
    sortie: &'a mut W,
    pub poses: usize,
    pub identiques: usize,
    pub corbeille: usize,
    /// Les éléments laissés en place ou pas posés, avec la raison.
    pub echecs: usize,
}

impl<'a, W: Write> Pose<'a, W> {
    pub fn new(ctx: &'a corbeille::Contexte, journal: &'a Journal, sortie: &'a mut W) -> Self {
        Self {
            ctx,
            journal,
            sortie,
            poses: 0,
            identiques: 0,
            corbeille: 0,
            echecs: 0,
        }
    }

    /// Pose le contenu de `source` dans `destination` sans rien écraser :
    /// absent, posé ; identique, laissé ; différent, l'ancien à la corbeille
    /// de jdd, puis le nouveau posé. Un dossier absent est copié d'un coup,
    /// avec ses droits (`~/.ssh` en 700) ; les liens restent des liens.
    /// Les fichiers de `/etc` de l'archive, déposés dans
    /// `~/etc-de-<machine>/` (créé en 700 : ils peuvent contenir des
    /// réglages privés), jamais dans `/etc`.
    pub fn vers_etc(&mut self, source: &Path, home: &Path, machine: &str) {
        if !source.is_dir() {
            return;
        }
        let destination = home.join(super::dossier_etc(machine));
        let creation = fs::DirBuilder::new().mode(0o700).create(&destination);
        match creation {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && destination.is_dir() => {}
            Err(e) => return self.echec(&destination, &crate::erreur::io(&e)),
        }
        self.arbre(source, &destination);
    }

    pub fn arbre(&mut self, source: &Path, destination: &Path) {
        let Ok(lecture) = fs::read_dir(source) else {
            return;
        };
        let mut noms: Vec<_> = lecture
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect();
        noms.sort();
        for nom in noms {
            self.element(&source.join(&nom), &destination.join(&nom));
        }
    }

    fn element(&mut self, s: &Path, d: &Path) {
        let Ok(meta_s) = fs::symlink_metadata(s) else {
            return;
        };
        let meta_d = fs::symlink_metadata(d).ok();
        let genre = meta_s.file_type();
        if genre.is_symlink() {
            let Ok(cible) = fs::read_link(s) else {
                return;
            };
            if meta_d.as_ref().is_some_and(|m| m.file_type().is_symlink())
                && fs::read_link(d).is_ok_and(|c| c == cible)
            {
                self.identiques += 1;
                return;
            }
            if let Some(m) = &meta_d
                && !self.a_la_corbeille(d, m)
            {
                return;
            }
            match std::os::unix::fs::symlink(&cible, d) {
                Ok(()) => self.poses += 1,
                Err(e) => self.echec(d, &crate::erreur::io(&e)),
            }
        } else if genre.is_dir() {
            if meta_d.as_ref().is_some_and(|m| m.file_type().is_dir()) {
                self.arbre(s, d);
                return;
            }
            if let Some(m) = &meta_d
                && !self.a_la_corbeille(d, m)
            {
                return;
            }
            match copier_dossier(s, d) {
                Ok(n) => self.poses += n,
                Err(e) => self.echec(d, &crate::erreur::io(&e)),
            }
        } else if genre.is_file() {
            if meta_d.as_ref().is_some_and(|m| m.file_type().is_file())
                && memes_contenus(s, d).unwrap_or(false)
            {
                self.identiques += 1;
                return;
            }
            if let Some(m) = &meta_d
                && !self.a_la_corbeille(d, m)
            {
                return;
            }
            match copier_fichier(s, d, &meta_s) {
                Ok(()) => self.poses += 1,
                Err(e) => self.echec(d, &crate::erreur::io(&e)),
            }
        }
    }

    /// Met l'élément déjà présent à la corbeille, par le même chemin que le
    /// panier (vérifications S-4 à S-9, journal). `false` : il reste en
    /// place, et le nouveau n'est pas posé.
    fn a_la_corbeille(&mut self, chemin: &Path, meta: &fs::Metadata) -> bool {
        let element = Element {
            chemin: chemin.to_path_buf(),
            identite: Identite::de(meta),
            taille: meta.len(),
            est_dossier: meta.is_dir(),
            risque: None,
            regle: None,
            fermer_avant: Vec::new(),
            depots: Vec::new(),
            ignore_dans: None,
            avertissement: None,
            doublon: None,
            reinstaller: None,
        };
        let resultat = corbeille::mettre(&element, self.ctx);
        let _ = self.journal.noter(&Entree::maintenant(
            "corbeille",
            chemin.to_path_buf(),
            meta.len(),
            match &resultat {
                Ok(destination) => Ok(Some(destination.clone())),
                Err(blocage) => Err(blocage.explication()),
            },
        ));
        match resultat {
            Ok(_) => {
                self.corbeille += 1;
                let _ = writeln!(
                    self.sortie,
                    "  {} {}",
                    crate::textes::t().script_a_la_corbeille(),
                    chemin.display()
                );
                true
            }
            Err(blocage) => {
                self.echec(chemin, &blocage.explication());
                false
            }
        }
    }

    fn echec(&mut self, chemin: &Path, raison: &str) {
        self.echecs += 1;
        let _ = writeln!(
            self.sortie,
            "  {}",
            crate::textes::t().restauration_laisse(&chemin.display().to_string(), raison)
        );
    }

    /// La ligne de bilan : posés, identiques, à la corbeille.
    pub fn bilan(&mut self) {
        let t = crate::textes::t();
        let _ = writeln!(
            self.sortie,
            "  {} {}, {} {}, {} {}",
            t.script_poses(),
            self.poses,
            t.script_identiques(),
            self.identiques,
            t.script_corbeille(),
            self.corbeille
        );
    }
}

/// Les deux fichiers ont-ils le même contenu ?
fn memes_contenus(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut fa, mut fb) = (fs::File::open(a)?, fs::File::open(b)?);
    if fa.metadata()?.len() != fb.metadata()?.len() {
        return Ok(false);
    }
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    loop {
        let n = fa.read(&mut ba)?;
        if n == 0 {
            return Ok(true);
        }
        fb.read_exact(&mut bb[..n])?;
        if ba[..n] != bb[..n] {
            return Ok(false);
        }
    }
}

/// Copie un fichier là où il n'y a rien (`create_new` : jamais de
/// remplacement), avec ses droits (sans `setuid`) et sa date.
fn copier_fichier(s: &Path, d: &Path, meta: &fs::Metadata) -> io::Result<()> {
    let mut entree = fs::File::open(s)?;
    let mut sortie = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(meta.permissions().mode() & 0o777)
        .open(d)?;
    let resultat = io::copy(&mut entree, &mut sortie).and_then(|_| {
        // `mode` ci-dessus passe par le masque (umask) : on le remet.
        sortie.set_permissions(fs::Permissions::from_mode(
            meta.permissions().mode() & 0o777,
        ))?;
        sortie.set_modified(meta.modified()?)
    });
    if resultat.is_err() {
        let _ = fs::remove_file(d);
    }
    resultat
}

/// Copie un dossier là où il n'y a rien ; renvoie le nombre d'éléments
/// posés (fichiers et liens). Le dossier est créé fermé (700), rempli, puis
/// reçoit ses droits : `~/.ssh` n'est jamais ouvert aux autres, même un
/// instant.
fn copier_dossier(s: &Path, d: &Path) -> io::Result<usize> {
    fs::DirBuilder::new().mode(0o700).create(d)?;
    let mut n = 0;
    let mut noms: Vec<_> = fs::read_dir(s)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name())
        .collect();
    noms.sort();
    for nom in noms {
        let (si, di) = (s.join(&nom), d.join(&nom));
        let meta = fs::symlink_metadata(&si)?;
        if meta.file_type().is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(&si)?, &di)?;
            n += 1;
        } else if meta.is_dir() {
            n += copier_dossier(&si, &di)?;
        } else if meta.is_file() {
            copier_fichier(&si, &di, &meta)?;
            n += 1;
        }
    }
    let mode = fs::symlink_metadata(s)?.permissions().mode() & 0o777;
    fs::set_permissions(d, fs::Permissions::from_mode(mode))?;
    Ok(n)
}

/// La réponse à une question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reponse {
    Oui,
    Sauter,
    Tout,
    Quitter,
    Reessayer,
}

/// Pose la question jusqu'à une réponse permise. Fin de l'entrée : quitter.
fn demander<R: BufRead, W: Write>(
    questions: &mut R,
    sortie: &mut W,
    question: &str,
    permises: &[(char, Reponse)],
) -> io::Result<Reponse> {
    loop {
        write!(sortie, "{question}")?;
        sortie.flush()?;
        let mut ligne = String::new();
        if questions.read_line(&mut ligne)? == 0 {
            writeln!(sortie)?;
            return Ok(Reponse::Quitter);
        }
        let mot = ligne.trim().to_lowercase();
        if let Some((_, r)) = permises.iter().find(|(c, _)| mot == c.to_string()) {
            return Ok(*r);
        }
    }
}

const AVANT: &[(char, Reponse)] = &[
    ('o', Reponse::Oui),
    ('y', Reponse::Oui),
    ('n', Reponse::Sauter),
    ('t', Reponse::Tout),
    ('a', Reponse::Tout),
    ('q', Reponse::Quitter),
];
const APRES_ECHEC: &[(char, Reponse)] = &[
    ('r', Reponse::Reessayer),
    ('s', Reponse::Sauter),
    ('q', Reponse::Quitter),
];

/// Ce qu'il faut pour lancer les étapes.
pub struct Contexte<'a> {
    pub plan: &'a Plan,
    /// L'archive (pour le journal).
    pub archive: &'a Path,
    /// Le dossier où l'archive est ouverte.
    pub ouverte: &'a Path,
    /// Le dossier personnel, où vont les fichiers de `configs/home/`.
    pub home: &'a Path,
    pub corbeille: &'a corbeille::Contexte,
    pub journal: &'a Journal,
    /// Demande la phrase des secrets (le terminal en vrai, autre chose
    /// dans les essais).
    pub phrase: &'a mut dyn FnMut() -> Option<age::secrecy::SecretString>,
    /// Le shell des étapes de commandes (`/bin/sh`).
    pub shell: &'a Path,
}

/// Comment s'est terminée l'exécution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bilan {
    pub faites: usize,
    pub sautees: usize,
    /// Déjà faites lors d'un lancement précédent.
    pub deja: usize,
    /// Arrêtée par « quitter » avant la fin.
    pub arretee: bool,
}

/// Lance le plan étape par étape.
pub fn executer<R: BufRead, W: Write>(
    ctx: &mut Contexte,
    reprise: &mut Reprise,
    questions: &mut R,
    sortie: &mut W,
) -> io::Result<Bilan> {
    let t = crate::textes::t();
    let total = ctx.plan.etapes.len();
    let mut bilan = Bilan {
        faites: 0,
        sautees: 0,
        deja: 0,
        arretee: false,
    };
    let mut tout = false;
    'etapes: for (i, etape) in ctx.plan.etapes.iter().enumerate() {
        let mut titre = t.restauration_titre(&etape.sorte);
        if etape.sudo {
            titre.push_str(" (sudo)");
        }
        if let Some(date) = reprise.faite(etape) {
            writeln!(
                sortie,
                "\n{} {}/{total} · {titre} : {}",
                t.script_etape(),
                i + 1,
                t.restauration_deja_faite(&crate::date::ecrire(date, "%Y-%m-%d %H:%M"))
            )?;
            bilan.deja += 1;
            continue;
        }
        writeln!(sortie, "\n{} {}/{total} · {titre}", t.script_etape(), i + 1)?;
        for ligne in &etape.montre {
            writeln!(sortie, "  {ligne}")?;
        }
        if !tout || etape.toujours_demander {
            match demander(questions, sortie, t.script_question(), AVANT)? {
                Reponse::Sauter => {
                    bilan.sautees += 1;
                    continue 'etapes;
                }
                Reponse::Tout => tout = true,
                Reponse::Quitter => {
                    bilan.arretee = true;
                    return Ok(bilan);
                }
                Reponse::Oui | Reponse::Reessayer => {}
            }
        }
        loop {
            sortie.flush()?;
            let issue = lancer(ctx, etape, sortie);
            noter_au_journal(ctx, etape, &issue);
            match issue {
                Ok(()) => {
                    bilan.faites += 1;
                    if let Err(e) = reprise.noter(etape, crate::format::maintenant()) {
                        writeln!(
                            sortie,
                            "  {}",
                            t.restauration_reprise_impossible(&crate::erreur::io(&e))
                        )?;
                    }
                    continue 'etapes;
                }
                Err(raison) => {
                    if !raison.is_empty() {
                        writeln!(sortie, "  {raison}")?;
                    }
                    match demander(questions, sortie, t.script_echec(), APRES_ECHEC)? {
                        Reponse::Reessayer => {}
                        Reponse::Quitter => {
                            bilan.arretee = true;
                            return Ok(bilan);
                        }
                        _ => {
                            bilan.sautees += 1;
                            continue 'etapes;
                        }
                    }
                }
            }
        }
    }
    Ok(bilan)
}

/// Le journal : une ligne par étape lancée, avec ce qu'elle fait.
fn noter_au_journal(ctx: &Contexte, etape: &Etape, issue: &Result<(), String>) {
    let mut entree = Entree::maintenant(
        "snapshot",
        ctx.archive.to_path_buf(),
        0,
        match issue {
            Ok(()) => Ok(None),
            Err(raison) if raison.is_empty() => {
                Err(crate::textes::t().restauration_etape_ratee().to_string())
            }
            Err(raison) => Err(raison.clone()),
        },
    );
    // Les fichiers sont posés par jdd : pas de commande à montrer (leurs
    // mises à la corbeille ont chacune leur ligne).
    if !matches!(etape.sorte, Sorte::Configs | Sorte::Etc | Sorte::Secrets) {
        entree.commande = Some(etape.montre.join(" ; "));
    }
    let _ = ctx.journal.noter(&entree);
}

/// Lance une étape. `Err` : la raison de l'échec (vide quand la commande
/// l'a déjà dite).
fn lancer<W: Write>(ctx: &mut Contexte, etape: &Etape, sortie: &mut W) -> Result<(), String> {
    match etape.sorte {
        Sorte::Configs => {
            // Ctrl+C ne coupe pas une copie en deux : la pose est courte.
            let _garde = crate::commande::IgnorerInterruptions::installer();
            let mut pose = Pose::new(ctx.corbeille, ctx.journal, sortie);
            pose.arbre(&ctx.ouverte.join("configs/home"), ctx.home);
            pose.arbre(&ctx.ouverte.join("configs/absolu"), Path::new("/"));
            pose.bilan();
            if pose.echecs == 0 {
                Ok(())
            } else {
                Err(String::new())
            }
        }
        Sorte::Etc => {
            let _garde = crate::commande::IgnorerInterruptions::installer();
            let mut pose = Pose::new(ctx.corbeille, ctx.journal, sortie);
            pose.vers_etc(
                &ctx.ouverte.join("configs/etc"),
                ctx.home,
                &ctx.plan.machine_origine,
            );
            pose.bilan();
            if pose.echecs == 0 {
                Ok(())
            } else {
                Err(String::new())
            }
        }
        Sorte::Secrets => secrets(ctx, sortie),
        _ => commande(ctx, etape),
    }
}

/// Les secrets : la phrase (trois essais), le déchiffrement en mémoire,
/// l'ouverture dans le dossier temporaire, puis la pose comme les autres
/// fichiers.
fn secrets<W: Write>(ctx: &mut Contexte, sortie: &mut W) -> Result<(), String> {
    use crate::snapshot::secrets::{self, EchecDechiffrement};
    let t = crate::textes::t();
    let chiffre = fs::read(ctx.ouverte.join(secrets::NOM)).map_err(|e| crate::erreur::io(&e))?;
    let mut clair = None;
    for _ in 0..3 {
        let Some(phrase) = (ctx.phrase)() else {
            return Err(t.restauration_sans_phrase().to_string());
        };
        match secrets::dechiffrer(&chiffre, phrase) {
            Ok(c) => {
                clair = Some(c);
                break;
            }
            Err(EchecDechiffrement::Phrase) => {
                let _ = writeln!(sortie, "  {}", t.restauration_mauvaise_phrase());
            }
            Err(EchecDechiffrement::Abime(raison)) => return Err(raison),
        }
    }
    let Some(clair) = clair else {
        return Err(t.restauration_trois_essais().to_string());
    };
    let dossier = ctx.ouverte.join("secrets");
    // Un essai précédent a pu l'ouvrir en partie : c'est notre dossier
    // temporaire, on le vide.
    if dossier.exists() {
        fs::remove_dir_all(&dossier).map_err(|e| crate::erreur::io(&e))?;
    }
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&dossier)
        .map_err(|e| crate::erreur::io(&e))?;
    ouvrir_archive(&clair[..], &dossier).map_err(|e| crate::erreur::chaine(&e))?;
    drop(clair);
    let _garde = crate::commande::IgnorerInterruptions::installer();
    let mut pose = Pose::new(ctx.corbeille, ctx.journal, sortie);
    pose.arbre(&dossier.join("configs/home"), ctx.home);
    pose.vers_etc(
        &dossier.join("configs/etc"),
        ctx.home,
        &ctx.plan.machine_origine,
    );
    pose.bilan();
    let echecs = pose.echecs;
    // Les secrets en clair ne restent pas dans le dossier temporaire.
    let _ = fs::remove_dir_all(&dossier);
    if echecs == 0 {
        Ok(())
    } else {
        Err(String::new())
    }
}

/// Une étape de commandes : le code `sh` du plan, avec le prélude du
/// script. La sortie des commandes va au terminal ; Ctrl+C arrête la
/// commande, pas jdd.
fn commande(ctx: &Contexte, etape: &Etape) -> Result<(), String> {
    let texte = super::script::pour_une_etape(etape, &ctx.ouverte.to_string_lossy());
    let _garde = crate::commande::IgnorerInterruptions::installer();
    let statut = std::process::Command::new(ctx.shell)
        .arg("-c")
        .arg(&texte)
        .status()
        .map_err(|e| crate::erreur::io(&e))?;
    if statut.success() {
        Ok(())
    } else {
        Err(String::new())
    }
}

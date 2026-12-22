//! L'archive du snapshot (E8-4, docs/SNAPSHOT.md) :
//! `jdd-snapshot-<machine>-<AAAA-MM-JJ>.tar.gz`, qui s'ouvre sans jdd
//! (`tar xzf`).
//!
//! - `LISEZMOI.txt` et `README.txt` : comment restaurer, avec jdd ou à la
//!   main ;
//! - `configs/home/…` : les fichiers de configuration, rangés comme dans le
//!   dossier personnel (`configs/absolu/…` pour un dossier XDG placé
//!   ailleurs) ; `configs/texte/<règle>.txt` : les réglages notés en texte ;
//! - `manifeste.toml`, écrit en dernier : l'inventaire et la liste des
//!   fichiers, avec leurs droits et leur empreinte.
//!
//! - `secrets.age`, avec `--secrets` seulement : les secrets, dans une
//!   archive `.tar.gz` chiffrée par la phrase de passe (module
//!   [`secrets`](super::secrets)), rangés eux aussi sous `configs/home/…`,
//!   avec leur propre liste (`manifeste-secrets.toml`).
//!
//! Sans `--secrets`, les secrets ne sont pas dans l'archive. L'archive est
//! écrite à côté sous un nom provisoire, lisible par l'utilisateur seul
//! (600), puis prend son nom sans jamais en remplacer une autre : si le nom
//! est pris, `-2`, `-3`… Un fichier illisible est signalé et sauté.
//!
//! `tar` et `flate2` (Rust pur) : le même résultat sur toutes les
//! distributions, sans dépendre du `tar` du système (GNU ou BusyBox).

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use xxhash_rust::xxh3::xxh3_128;

use super::configs::{APrendre, Contenu};
use super::secrets::{self, Chiffrement, ListeSecrets};
use super::{Fichier, Genre, Manifeste, Raison, Signale, relatif_au_home};

/// Ce qui a été écrit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ecrite {
    pub chemin: PathBuf,
    /// Taille de l'archive, en octets.
    pub taille: u64,
}

/// `jdd-snapshot-<machine>-<AAAA-MM-JJ>` : le nom de la machine réduit à
/// des caractères sûrs dans un nom de fichier.
pub fn nom_de_base(machine: &str, date: &str) -> String {
    format!("jdd-snapshot-{}-{date}", machine_sure(machine))
}

/// Le nom de la machine, sûr dans un nom de fichier : lettres, chiffres,
/// `.`, `-`, `_` ; ni vide, ni caché, ni `..`.
pub fn machine_sure(machine: &str) -> String {
    let mut sur: String = machine
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Ni vide, ni caché (`.`), ni `..`.
    if sur.trim_matches('.').is_empty() || sur.starts_with('.') {
        sur = format!("machine{sur}");
    }
    sur
}

/// Le dossier et le nom de base de l'archive : `--output` peut être un
/// dossier existant ou un nom de fichier (`.tar.gz` ajouté s'il manque).
pub fn destination(sortie: Option<&Path>, base: &str, courant: &Path) -> (PathBuf, String) {
    match sortie {
        None => (courant.to_path_buf(), base.to_string()),
        Some(s) if s.is_dir() => (courant.join(s), base.to_string()),
        Some(s) => {
            let dossier = match s.parent() {
                Some(p) if !p.as_os_str().is_empty() => courant.join(p),
                _ => courant.to_path_buf(),
            };
            let nom = s.file_name().unwrap_or_default().to_string_lossy();
            let nom = nom.strip_suffix(".tar.gz").unwrap_or(&nom).to_string();
            (dossier, nom)
        }
    }
}

/// Les noms à essayer, dans l'ordre : `base.tar.gz`, `base-2.tar.gz`…
fn noms(base: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::once(format!("{base}.tar.gz"))
        .chain((2..).map(move |n| format!("{base}-{n}.tar.gz")))
}

/// Le premier nom libre dans `dossier`.
pub fn premier_libre(dossier: &Path, base: &str) -> String {
    noms(base)
        .find(|n| dossier.join(n).symlink_metadata().is_err())
        .unwrap_or_default()
}

/// Le chemin dans l'archive d'un élément gardé.
fn dans_l_archive(chemin: &Path, home: &Path) -> PathBuf {
    match chemin.strip_prefix(home) {
        Ok(relatif) => Path::new("configs/home").join(relatif),
        Err(_) => Path::new("configs/absolu").join(chemin.strip_prefix("/").unwrap_or(chemin)),
    }
}

/// Le `LISEZMOI.txt` (français) ou le `README.txt` (anglais) : les deux
/// sont toujours écrits, quelle que soit la langue de l'interface.
/// Copier les réglages à la main, sans rien remplacer de ce qui est déjà
/// là : fichier par fichier, comme le script de `jdd restore --script`.
/// Pas `cp -an configs/home/. ~/` : le `cp` de BusyBox (Alpine) saute alors
/// tout le dossier, qui existe déjà, et sort avec 0 sans rien copier ; pas
/// `tar -k` non plus, que BusyBox arrête au premier fichier présent (AUDIT
/// P-22). Essayée avec les outils de GNU et de BusyBox ; liens copiés comme
/// liens (`-P`), droits et dates gardés (`-p`).
pub const COPIER_A_LA_MAIN: &str = "\
\x20 (cd configs/home &&
   find . -type d -exec sh -c 'for d; do mkdir -p \"$HOME/$d\"; done' sh {} + &&
   find . ! -type d -exec sh -c 'for f; do [ -e \"$HOME/$f\" ] || [ -L \"$HOME/$f\" ] ||
     cp -Pp \"$f\" \"$HOME/$f\"; done' sh {} +)
";

pub fn lisezmoi(anglais: bool, machine: &str, date: &str, archive: &str, secrets: bool) -> String {
    let copier = COPIER_A_LA_MAIN;
    if secrets {
        return lisezmoi_avec_secrets(anglais, machine, date, archive);
    }
    if anglais {
        format!(
            "J Disk Doctor snapshot of the machine \"{machine}\", {date}.\n\
             \n\
             What it holds\n\
             \x20 manifeste.toml   what is to be reinstalled (packages, git repositories,\n\
             \x20                  tools, extensions, images) and the list of the files below\n\
             \x20 configs/home/    the configuration files, laid out as in the home folder\n\
             \x20 configs/texte/   settings saved as text (dconf, crontab)\n\
             \x20 configs/etc/     the modified or added files of /etc, if any: to compare\n\
             \x20                  (diff -ru configs/etc /etc), not to copy as they are (sudo)\n\
             \n\
             Restore with jdd (on the new machine)\n\
             \x20 jdd restore {archive}\n\
             \n\
             Restore by hand, without jdd\n\
             \x20 tar xzf {archive}\n\
             \x20 then, to copy the settings without replacing anything already there:\n\
             {copier}\
             \x20 dconf load / < configs/texte/dconf.txt\n\
             \x20 crontab configs/texte/crontab.txt          (replaces the current crontab)\n\
             \x20 The packages and tools to reinstall are listed in manifeste.toml.\n\
             \n\
             Secrets (SSH keys, tokens) are only included if the archive was made with\n\
             --secrets: they are then in secrets.age, encrypted.\n"
        )
    } else {
        format!(
            "Snapshot J Disk Doctor de la machine « {machine} », {date}.\n\
             \n\
             Ce qu'il contient\n\
             \x20 manifeste.toml   ce qui est à réinstaller (paquets, dépôts git, outils,\n\
             \x20                  extensions, images) et la liste des fichiers ci-dessous\n\
             \x20 configs/home/    les fichiers de configuration, rangés comme dans le\n\
             \x20                  dossier personnel\n\
             \x20 configs/texte/   des réglages notés en texte (dconf, crontab)\n\
             \x20 configs/etc/     les fichiers de /etc modifiés ou ajoutés, s'il y en a :\n\
             \x20                  à comparer (diff -ru configs/etc /etc), à ne pas copier\n\
             \x20                  tels quels (sudo)\n\
             \n\
             Restaurer avec jdd (sur la nouvelle machine)\n\
             \x20 jdd restore {archive}\n\
             \n\
             Restaurer à la main, sans jdd\n\
             \x20 tar xzf {archive}\n\
             \x20 puis, pour copier les réglages sans rien remplacer de ce qui est déjà là :\n\
             {copier}\
             \x20 dconf load / < configs/texte/dconf.txt\n\
             \x20 crontab configs/texte/crontab.txt          (remplace la crontab actuelle)\n\
             \x20 Les paquets et outils à réinstaller sont listés dans manifeste.toml.\n\
             \n\
             Les secrets (clés SSH, jetons) ne sont là que si l'archive a été faite avec\n\
             --secrets : ils sont alors dans secrets.age, chiffrés.\n"
        )
    }
}

/// Le mode d'emploi d'une archive faite avec `--secrets` : le
/// déchiffrement à la main passe par l'outil `age`.
fn lisezmoi_avec_secrets(anglais: bool, machine: &str, date: &str, archive: &str) -> String {
    let copier = COPIER_A_LA_MAIN;
    if anglais {
        format!(
            "J Disk Doctor snapshot of the machine \"{machine}\", {date}.\n\
             \n\
             What it holds\n\
             \x20 manifeste.toml   what is to be reinstalled (packages, git repositories,\n\
             \x20                  tools, extensions, images) and the list of the files below\n\
             \x20 configs/home/    the configuration files, laid out as in the home folder\n\
             \x20 configs/texte/   settings saved as text (dconf, crontab)\n\
             \x20 configs/etc/     the modified or added files of /etc, if any: to compare\n\
             \x20                  (diff -ru configs/etc /etc), not to copy as they are (sudo)\n\
             \x20 secrets.age      the secrets (SSH keys, tokens), encrypted with the\n\
             \x20                  passphrase chosen when the snapshot was made\n\
             \n\
             Restore with jdd (on the new machine)\n\
             \x20 jdd restore {archive}\n\
             \n\
             Restore by hand, without jdd\n\
             \x20 tar xzf {archive}\n\
             \x20 age -d secrets.age | tar xzf -           asks for the passphrase (tool: age)\n\
             \x20 then, to copy the settings without replacing anything already there:\n\
             {copier}\
             \x20 dconf load / < configs/texte/dconf.txt\n\
             \x20 crontab configs/texte/crontab.txt          (replaces the current crontab)\n\
             \x20 The packages and tools to reinstall are listed in manifeste.toml.\n\
             \n\
             Without the passphrase, the secrets cannot be read: nobody can recover them.\n"
        )
    } else {
        format!(
            "Snapshot J Disk Doctor de la machine « {machine} », {date}.\n\
             \n\
             Ce qu'il contient\n\
             \x20 manifeste.toml   ce qui est à réinstaller (paquets, dépôts git, outils,\n\
             \x20                  extensions, images) et la liste des fichiers ci-dessous\n\
             \x20 configs/home/    les fichiers de configuration, rangés comme dans le\n\
             \x20                  dossier personnel\n\
             \x20 configs/texte/   des réglages notés en texte (dconf, crontab)\n\
             \x20 configs/etc/     les fichiers de /etc modifiés ou ajoutés, s'il y en a :\n\
             \x20                  à comparer (diff -ru configs/etc /etc), à ne pas copier\n\
             \x20                  tels quels (sudo)\n\
             \x20 secrets.age      les secrets (clés SSH, jetons), chiffrés par la phrase\n\
             \x20                  de passe choisie à la création du snapshot\n\
             \n\
             Restaurer avec jdd (sur la nouvelle machine)\n\
             \x20 jdd restore {archive}\n\
             \n\
             Restaurer à la main, sans jdd\n\
             \x20 tar xzf {archive}\n\
             \x20 age -d secrets.age | tar xzf -           demande la phrase (outil : age)\n\
             \x20 puis, pour copier les réglages sans rien remplacer de ce qui est déjà là :\n\
             {copier}\
             \x20 dconf load / < configs/texte/dconf.txt\n\
             \x20 crontab configs/texte/crontab.txt          (remplace la crontab actuelle)\n\
             \x20 Les paquets et outils à réinstaller sont listés dans manifeste.toml.\n\
             \n\
             Sans la phrase de passe, les secrets sont illisibles : personne ne peut les\n\
             retrouver.\n"
        )
    }
}

/// Un en-tête tar : droits, date, taille ; propriétaire 0 (sans nom) :
/// à l'extraction, les fichiers sont à qui extrait.
fn entete(genre: tar::EntryType, droits: u32, date: i64, taille: u64) -> tar::Header {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(genre);
    h.set_mode(droits & 0o7777);
    h.set_mtime(date.max(0) as u64);
    h.set_uid(0);
    h.set_gid(0);
    h.set_size(taille);
    h
}

/// Ajoute un élément gardé à l'archive, rangé à `archive`, qui ira à
/// `vers` ; `Err` : illisible, sauté.
fn ajouter<W: Write>(
    tar: &mut tar::Builder<W>,
    chemin: &Path,
    archive: &Path,
    vers: String,
) -> io::Result<Option<Fichier>> {
    let (Some(texte_archive), Some(_)) = (archive.to_str(), chemin.to_str()) else {
        // Le manifeste est en TOML, qui n'écrit que de l'UTF-8.
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            crate::textes::t().snapshot_nom_non_utf8(),
        ));
    };
    let infos = chemin.symlink_metadata()?;
    let droits = infos.mode() & 0o7777;
    let mut fichier = Fichier {
        archive: texte_archive.to_string(),
        vers: Some(vers),
        genre: Genre::Fichier,
        droits: Some(format!("{droits:04o}")),
        taille: 0,
        empreinte: None,
        cible: None,
    };
    let genre = infos.file_type();
    if genre.is_dir() {
        let mut h = entete(tar::EntryType::Directory, droits, infos.mtime(), 0);
        tar.append_data(&mut h, archive, io::empty())?;
        fichier.genre = Genre::Dossier;
    } else if genre.is_symlink() {
        let cible = fs::read_link(chemin)?;
        let mut h = entete(tar::EntryType::Symlink, 0o777, infos.mtime(), 0);
        tar.append_link(&mut h, archive, &cible)?;
        fichier.genre = Genre::Lien;
        fichier.droits = None;
        fichier.cible = Some(cible.to_string_lossy().into_owned());
    } else if genre.is_file() {
        // Lu en entier puis écrit : la taille annoncée est celle lue, même
        // si le fichier change pendant la lecture. Petit (plafond).
        let mut contenu = Vec::with_capacity(infos.len() as usize);
        crate::atime::ouvrir_sans_trace(chemin)?.read_to_end(&mut contenu)?;
        let mut h = entete(
            tar::EntryType::Regular,
            droits,
            infos.mtime(),
            contenu.len() as u64,
        );
        tar.append_data(&mut h, archive, contenu.as_slice())?;
        fichier.taille = contenu.len() as u64;
        fichier.empreinte = Some(format!("{:032x}", xxh3_128(&contenu)));
    } else {
        // Devenu entre-temps un fichier spécial : rien à garder.
        return Ok(None);
    }
    Ok(Some(fichier))
}

/// Ajoute un texte (LISEZMOI, sortie de commande, manifeste).
fn ajouter_texte<W: Write>(
    tar: &mut tar::Builder<W>,
    archive: &str,
    texte: &str,
    date: i64,
) -> io::Result<()> {
    let mut h = entete(tar::EntryType::Regular, 0o644, date, texte.len() as u64);
    tar.append_data(&mut h, archive, texte.as_bytes())
}

/// Écrit l'archive dans `dossier` ; complète `manifeste` (fichiers,
/// signalés) avant de l'y mettre. Avec `chiffrement`, les secrets partent
/// aussi, dans `secrets.age`.
pub fn ecrire(
    manifeste: &mut Manifeste,
    a_prendre: &[APrendre],
    home: &Path,
    dossier: &Path,
    base: &str,
    chiffrement: Option<&Chiffrement>,
) -> io::Result<Ecrite> {
    let provisoire = dossier.join(format!(".{base}.partiel-{}", std::process::id()));
    let fichier = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&provisoire)?;
    let resultat = ecrire_dans(
        fichier,
        manifeste,
        a_prendre,
        home,
        dossier,
        base,
        chiffrement,
    )
    .and_then(|()| nommer(&provisoire, dossier, base));
    if resultat.is_err() || provisoire.symlink_metadata().is_ok() {
        let _ = fs::remove_file(&provisoire);
    }
    let chemin = resultat?;
    let taille = fs::metadata(&chemin)?.len();
    Ok(Ecrite { chemin, taille })
}

fn ecrire_dans(
    fichier: File,
    manifeste: &mut Manifeste,
    a_prendre: &[APrendre],
    home: &Path,
    dossier: &Path,
    base: &str,
    chiffrement: Option<&Chiffrement>,
) -> io::Result<()> {
    let date = manifeste.cree;
    let jour = crate::date::ecrire(date, "%Y-%m-%d");
    let nom = premier_libre(dossier, base);
    let avec_secrets = chiffrement.is_some() && a_prendre.iter().any(|p| p.config.secret);
    let mut tar = tar::Builder::new(GzEncoder::new(
        BufWriter::new(fichier),
        Compression::default(),
    ));
    for (anglais, archive) in [(false, "LISEZMOI.txt"), (true, "README.txt")] {
        let texte = lisezmoi(anglais, &manifeste.machine, &jour, &nom, avec_secrets);
        ajouter_texte(&mut tar, archive, &texte, date)?;
    }
    let gardes = a_prendre.iter().filter(|p| !p.config.secret);
    manifeste.fichiers = ajouter_tout(&mut tar, gardes, home, date, &mut manifeste.signales)?;
    if let Some(chiffrement) = chiffrement.filter(|_| avec_secrets) {
        let secrets = a_prendre.iter().filter(|p| p.config.secret);
        let chiffre = chiffrer_secrets(secrets, home, date, &mut manifeste.signales, chiffrement)?;
        let mut h = entete(tar::EntryType::Regular, 0o600, date, chiffre.len() as u64);
        tar.append_data(&mut h, secrets::NOM, chiffre.as_slice())?;
        manifeste.secrets_inclus = true;
    }
    let texte = manifeste.en_toml().map_err(io::Error::other)?;
    ajouter_texte(&mut tar, "manifeste.toml", &texte, date)?;
    let mut tampon = tar.into_inner()?.finish()?;
    tampon.flush()?;
    tampon.get_ref().sync_all()
}

/// Ajoute à `tar` ce qui part de `a_prendre` ; renvoie la liste des
/// fichiers ajoutés. Un élément illisible est noté dans `signales`.
fn ajouter_tout<'a, W: Write>(
    tar: &mut tar::Builder<W>,
    a_prendre: impl Iterator<Item = &'a APrendre>,
    home: &Path,
    date: i64,
    signales: &mut Vec<Signale>,
) -> io::Result<Vec<Fichier>> {
    let mut fichiers = Vec::new();
    for prendre in a_prendre {
        match &prendre.contenu {
            Contenu::Texte(texte) => {
                let archive = format!("configs/texte/{}.txt", prendre.config.regle);
                ajouter_texte(tar, &archive, texte, date)?;
                fichiers.push(Fichier {
                    archive,
                    vers: None,
                    genre: Genre::Texte,
                    droits: None,
                    taille: texte.len() as u64,
                    empreinte: Some(format!("{:032x}", xxh3_128(texte.as_bytes()))),
                    cible: None,
                });
            }
            Contenu::Entrees(entrees) => {
                for chemin in entrees {
                    let resultat = ajouter(
                        tar,
                        chemin,
                        &dans_l_archive(chemin, home),
                        relatif_au_home(chemin, home),
                    );
                    noter(
                        resultat,
                        relatif_au_home(chemin, home),
                        &mut fichiers,
                        signales,
                    );
                }
            }
            Contenu::Systeme(entrees) => {
                for (chemin, logique) in entrees {
                    let archive = Path::new("configs").join(logique.trim_start_matches('/'));
                    let resultat = ajouter(tar, chemin, &archive, logique.clone());
                    noter(resultat, logique.clone(), &mut fichiers, signales);
                }
            }
        }
    }
    Ok(fichiers)
}

/// Le résultat de [`ajouter`] : le fichier noté, ou l'erreur signalée.
fn noter(
    resultat: io::Result<Option<Fichier>>,
    quoi: String,
    fichiers: &mut Vec<Fichier>,
    signales: &mut Vec<Signale>,
) {
    match resultat {
        Ok(Some(f)) => fichiers.push(f),
        Ok(None) => {}
        // Un fichier disparu entre l'inventaire et l'écriture : rien à dire.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => signales.push(Signale {
            quoi,
            raison: Raison::Illisible(crate::erreur::io(&e)),
        }),
    }
}

/// Les secrets dans un `.tar.gz` en mémoire (quelques Ko : des clés et des
/// jetons), avec leur liste, puis chiffré. Le `.tar.gz` en clair est
/// effacé de la mémoire une fois chiffré (`Zeroizing`).
fn chiffrer_secrets<'a>(
    secrets: impl Iterator<Item = &'a APrendre>,
    home: &Path,
    date: i64,
    signales: &mut Vec<Signale>,
    chiffrement: &Chiffrement,
) -> io::Result<Vec<u8>> {
    use age::secrecy::zeroize::Zeroizing;
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
    let fichiers = ajouter_tout(&mut tar, secrets, home, date, signales)?;
    let liste = toml::to_string(&ListeSecrets { fichiers }).map_err(io::Error::other)?;
    let mut h = entete(tar::EntryType::Regular, 0o600, date, liste.len() as u64);
    tar.append_data(&mut h, secrets::LISTE, liste.as_bytes())?;
    let clair = Zeroizing::new(tar.into_inner()?.finish()?);
    secrets::chiffrer(&clair, chiffrement)
}

/// Donne au fichier provisoire le premier nom libre, sans jamais en
/// remplacer un : un lien dur échoue si le nom est pris (même si une autre
/// archive apparaît entre-temps). Un système de fichiers sans liens durs
/// (FAT, certains montages réseau) : renommage, après avoir vérifié que le
/// nom est libre.
fn nommer(provisoire: &Path, dossier: &Path, base: &str) -> io::Result<PathBuf> {
    for nom in noms(base).take(1000) {
        let chemin = dossier.join(&nom);
        match fs::hard_link(provisoire, &chemin) {
            Ok(()) => {
                fs::remove_file(provisoire)?;
                return Ok(chemin);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                if chemin.symlink_metadata().is_ok() {
                    continue;
                }
                fs::rename(provisoire, &chemin)?;
                return Ok(chemin);
            }
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_nom_de_la_machine_est_rendu_sur_pour_un_nom_de_fichier() {
        assert_eq!(
            nom_de_base("portable-a", "2026-12-14"),
            "jdd-snapshot-portable-a-2026-12-14"
        );
        assert_eq!(
            nom_de_base("a/b c", "2026-12-14"),
            "jdd-snapshot-a_b_c-2026-12-14"
        );
        assert_eq!(
            nom_de_base("..", "2026-12-14"),
            "jdd-snapshot-machine..-2026-12-14"
        );
        assert_eq!(
            nom_de_base("", "2026-12-14"),
            "jdd-snapshot-machine-2026-12-14"
        );
    }

    #[test]
    fn output_est_un_dossier_ou_un_nom_de_fichier() {
        let courant = Path::new("/home/ana/travail");
        let base = "jdd-snapshot-a-2026-12-14";
        assert_eq!(
            destination(None, base, courant),
            (courant.to_path_buf(), base.to_string())
        );
        assert_eq!(
            destination(Some(Path::new("/tmp")), base, courant),
            (PathBuf::from("/tmp"), base.to_string())
        );
        assert_eq!(
            destination(Some(Path::new("cle/mon-pc.tar.gz")), base, courant),
            (PathBuf::from("/home/ana/travail/cle"), "mon-pc".to_string())
        );
        assert_eq!(
            destination(Some(Path::new("mon-pc")), base, courant),
            (courant.to_path_buf(), "mon-pc".to_string())
        );
    }

    #[test]
    fn un_chemin_hors_du_dossier_personnel_va_dans_absolu() {
        let home = Path::new("/home/ana");
        assert_eq!(
            dans_l_archive(Path::new("/home/ana/.bashrc"), home),
            PathBuf::from("configs/home/.bashrc")
        );
        assert_eq!(
            dans_l_archive(Path::new("/cfg/git/config"), home),
            PathBuf::from("configs/absolu/cfg/git/config")
        );
    }
}

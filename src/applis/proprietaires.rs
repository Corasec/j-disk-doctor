//! À quel paquet appartient un fichier (S-13, E10-1) : la liste complète
//! des fichiers déclarés par les gestionnaires de paquets, gardée en
//! mémoire sous une forme compacte.
//!
//! Lus par leurs fichiers : dpkg (Debian, Ubuntu, Mint…), pacman (Arch,
//! Manjaro, EndeavourOS…), apk (Alpine, postmarketOS), portage (Gentoo),
//! pkgtools (Slackware), xbps (Void), eopkg (Solus). Par sa commande :
//! rpm (Fedora, openSUSE, RHEL, Mageia…), dont la base n'est pas lisible
//! directement. Snap, Flatpak, Nix, Guix et Homebrew rangent leurs
//! logiciels dans des zones à eux, protégées par des règles intégrées.
//!
//! **Forme compacte** : tous les chemins sont mis bout à bout dans un seul
//! `Vec<u8>`, et une table de positions triée par chemin permet de
//! chercher par dichotomie. Sur une Ubuntu de bureau : environ 300 000
//! chemins, 20 Mo, lus en une fraction de seconde.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::Sources;

/// Un fichier de base a au plus cette taille lue (garde-fou).
const MAXIMUM_FICHIER: u64 = 256 * 1024 * 1024;

/// Nombre de paquets nommés au plus pour un dossier.
pub const PAQUETS_NOMMES: usize = 3;

/// Un chemin de la liste : sa place dans `texte`, et son paquet.
#[derive(Debug, Clone, Copy)]
struct Entree {
    debut: u32,
    fin: u32,
    paquet: u32,
}

/// Un paquet : son nom et son gestionnaire (« dpkg », « rpm »…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paquet {
    pub nom: String,
    pub gestionnaire: &'static str,
}

/// Tous les fichiers déclarés par les paquets installés.
#[derive(Debug, Default)]
pub struct Proprietaires {
    texte: Vec<u8>,
    /// Triées par chemin (ordre des octets).
    entrees: Vec<Entree>,
    paquets: Vec<Paquet>,
    /// Les gestionnaires lus.
    pub gestionnaires: Vec<&'static str>,
    /// Ce qui n'a pas pu être lu, en clair.
    pub avertissements: Vec<String>,
    /// Pendant la lecture : le numéro de chaque paquet déjà vu (un paquet
    /// de deux architectures, `foo:amd64` et `foo:i386`, n'en fait qu'un).
    numeros: HashMap<(String, &'static str), u32>,
}

/// Ce que les paquets possèdent dans un chemin : lui-même, ou des fichiers
/// à l'intérieur s'il s'agit d'un dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Possession<'a> {
    /// Les premiers paquets trouvés (au plus [`PAQUETS_NOMMES`]).
    pub paquets: Vec<&'a Paquet>,
    /// D'autres paquets encore ?
    pub autres: bool,
}

impl Possession<'_> {
    /// « gimp (dpkg) », « gimp (dpkg), gimp-data (dpkg) et d'autres ».
    pub fn texte(&self) -> String {
        let mut texte = self
            .paquets
            .iter()
            .map(|p| format!("{} ({})", p.nom, p.gestionnaire))
            .collect::<Vec<_>>()
            .join(", ");
        if self.autres {
            texte.push_str(crate::textes::t().et_d_autres());
        }
        texte
    }
}

impl Proprietaires {
    /// Lit les bases de tous les gestionnaires présents sous la racine.
    /// Peut prendre une seconde ou deux (rpm) : à lancer dans un autre fil.
    pub fn lire(sources: &Sources) -> Self {
        let mut c = Self::default();
        dpkg(sources, &mut c);
        pacman(sources, &mut c);
        apk(sources, &mut c);
        portage(sources, &mut c);
        pkgtools(sources, &mut c);
        xbps(sources, &mut c);
        eopkg(sources, &mut c);
        rpm(sources, &mut c);
        c.terminer();
        c
    }

    /// Nombre de chemins connus.
    pub fn len(&self) -> usize {
        self.entrees.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entrees.is_empty()
    }

    /// Le numéro d'un paquet, ajouté s'il est nouveau.
    fn paquet(&mut self, nom: &str, gestionnaire: &'static str) -> u32 {
        if let Some(&p) = self.numeros.get(&(nom.to_string(), gestionnaire)) {
            return p;
        }
        if !self.gestionnaires.contains(&gestionnaire) {
            self.gestionnaires.push(gestionnaire);
        }
        self.paquets.push(Paquet {
            nom: nom.to_string(),
            gestionnaire,
        });
        let p = u32::try_from(self.paquets.len() - 1).unwrap_or(u32::MAX);
        self.numeros.insert((nom.to_string(), gestionnaire), p);
        p
    }

    /// Ajoute un chemin absolu d'un paquet. Le `/` final d'un dossier est
    /// retiré ; un chemin relatif ou vide est ignoré.
    fn fichier(&mut self, paquet: u32, chemin: &[u8]) {
        let mut chemin = chemin;
        while chemin.len() > 1 && chemin.ends_with(b"/") {
            chemin = &chemin[..chemin.len() - 1];
        }
        if !chemin.starts_with(b"/") || chemin == b"/" || chemin == b"/." {
            return;
        }
        let debut = self.texte.len();
        let fin = debut + chemin.len();
        // Au-delà de 4 Go de chemins, les positions ne tiennent plus : on
        // s'arrête (aucune machine réelle n'en approche).
        let (Ok(debut), Ok(fin)) = (u32::try_from(debut), u32::try_from(fin)) else {
            return;
        };
        self.texte.extend_from_slice(chemin);
        self.entrees.push(Entree { debut, fin, paquet });
    }

    fn chemin(&self, e: &Entree) -> &[u8] {
        &self.texte[e.debut as usize..e.fin as usize]
    }

    /// Trie la table (une fois toutes les bases lues) et retire les
    /// doublons exacts (même chemin, même paquet).
    fn terminer(&mut self) {
        let texte = &self.texte;
        let cle = |e: &Entree| &texte[e.debut as usize..e.fin as usize];
        self.entrees
            .sort_unstable_by(|a, b| cle(a).cmp(cle(b)).then(a.paquet.cmp(&b.paquet)));
        self.entrees
            .dedup_by(|a, b| a.paquet == b.paquet && cle(a) == cle(b));
        self.entrees.shrink_to_fit();
        self.texte.shrink_to_fit();
        self.numeros = HashMap::new();
    }

    /// Les paquets qui possèdent ce chemin (réel, absolu), ou des fichiers
    /// à l'intérieur ; `None` : aucun.
    pub fn possession(&self, chemin: &Path) -> Option<Possession<'_>> {
        let mut octets = chemin.as_os_str().as_bytes();
        while octets.len() > 1 && octets.ends_with(b"/") {
            octets = &octets[..octets.len() - 1];
        }
        let mut trouves: Vec<u32> = Vec::new();
        let mut autres = false;
        // Note un paquet ; renvoie `true` quand il y en a plus qu'on n'en
        // nomme (inutile de chercher plus loin).
        let mut noter = |paquet: u32| {
            if !trouves.contains(&paquet) {
                if trouves.len() < PAQUETS_NOMMES {
                    trouves.push(paquet);
                } else {
                    autres = true;
                }
            }
            autres
        };
        // Le chemin lui-même.
        let i = self.entrees.partition_point(|e| self.chemin(e) < octets);
        for e in self.entrees[i..]
            .iter()
            .take_while(|e| self.chemin(e) == octets)
        {
            noter(e.paquet);
        }
        // Son contenu : « chemin/… » forme une tranche contiguë dans l'ordre
        // des octets (« chemin-x » ou « chemin.x » se rangent avant ou après,
        // jamais au milieu).
        let mut prefixe = octets.to_vec();
        if !prefixe.ends_with(b"/") {
            prefixe.push(b'/');
        }
        let j = self
            .entrees
            .partition_point(|e| self.chemin(e) < prefixe.as_slice());
        for e in self.entrees[j..]
            .iter()
            .take_while(|e| self.chemin(e).starts_with(&prefixe))
        {
            if noter(e.paquet) {
                break;
            }
        }
        (!trouves.is_empty()).then(|| Possession {
            paquets: trouves.iter().map(|&p| &self.paquets[p as usize]).collect(),
            autres,
        })
    }
}

/// Le contenu d'un fichier en octets, borné : un nom de fichier n'est pas
/// forcément de l'UTF-8, et il doit être protégé quand même.
fn lire_octets(chemin: &Path) -> Option<Vec<u8>> {
    let mut octets = Vec::new();
    fs::File::open(chemin)
        .ok()?
        .take(MAXIMUM_FICHIER)
        .read_to_end(&mut octets)
        .ok()?;
    Some(octets)
}

/// Les lignes d'un texte en octets, sans `\r` final.
fn lignes(octets: &[u8]) -> impl Iterator<Item = &[u8]> {
    octets
        .split(|&o| o == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
}

/// Les entrées d'un dossier, triées (lecture reproductible).
fn entrees(dossier: &Path) -> Vec<std::path::PathBuf> {
    let mut liste: Vec<_> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    liste.sort();
    liste
}

/// `/` suivi d'un chemin relatif (pacman, Slackware, eopkg).
fn absolu(relatif: &[u8]) -> Vec<u8> {
    let relatif = relatif.strip_prefix(b"./").unwrap_or(relatif);
    let mut chemin = Vec::with_capacity(relatif.len() + 1);
    chemin.push(b'/');
    chemin.extend_from_slice(relatif);
    chemin
}

/// dpkg : `/var/lib/dpkg/info/<paquet>[:<arch>].list`, un chemin absolu
/// par ligne.
fn dpkg(sources: &Sources, c: &mut Proprietaires) {
    for liste in entrees(&sources.sys("/var/lib/dpkg/info")) {
        if liste.extension().is_none_or(|e| e != "list") {
            continue;
        }
        let nom = liste.file_stem().unwrap_or_default().to_string_lossy();
        let nom = nom.split(':').next().unwrap_or_default().to_string();
        let Some(octets) = lire_octets(&liste) else {
            c.avertissements
                .push(crate::textes::t().dpkg_illisible(&liste.display().to_string()));
            continue;
        };
        let p = c.paquet(&nom, "dpkg");
        for ligne in lignes(&octets) {
            c.fichier(p, ligne);
        }
    }
}

/// pacman : `/var/lib/pacman/local/<paquet-version>/files`, section
/// `%FILES%`, chemins relatifs ; le nom est dans `desc` (`%NAME%`).
fn pacman(sources: &Sources, c: &mut Proprietaires) {
    for dossier in entrees(&sources.sys("/var/lib/pacman/local")) {
        let Some(fichiers) = lire_octets(&dossier.join("files")) else {
            continue;
        };
        let desc = lire_octets(&dossier.join("desc")).unwrap_or_default();
        let mut nom = None;
        let mut suivante_est_nom = false;
        for ligne in lignes(&desc) {
            if suivante_est_nom {
                nom = Some(String::from_utf8_lossy(ligne).into_owned());
                break;
            }
            suivante_est_nom = ligne == b"%NAME%";
        }
        let nom = nom.unwrap_or_else(|| {
            dossier
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        let p = c.paquet(&nom, "pacman");
        let mut dans_fichiers = false;
        for ligne in lignes(&fichiers) {
            if ligne.starts_with(b"%") && ligne.ends_with(b"%") {
                dans_fichiers = ligne == b"%FILES%";
            } else if dans_fichiers && !ligne.is_empty() {
                c.fichier(p, &absolu(ligne));
            }
        }
    }
}

/// apk : `/lib/apk/db/installed` (ou `/usr/lib/apk/db/installed`, apk 3) :
/// blocs `P:` (paquet), `F:` (dossier), `R:` (fichier de ce dossier).
fn apk(sources: &Sources, c: &mut Proprietaires) {
    let Some(base) = ["/lib/apk/db/installed", "/usr/lib/apk/db/installed"]
        .iter()
        .find_map(|b| lire_octets(&sources.sys(b)))
    else {
        return;
    };
    let mut paquet = None;
    let mut dossier: Vec<u8> = Vec::new();
    for ligne in lignes(&base) {
        if ligne.is_empty() {
            paquet = None;
            continue;
        }
        let (cle, valeur) = (ligne.first(), ligne.get(2..).unwrap_or_default());
        if ligne.get(1) != Some(&b':') {
            continue;
        }
        match cle {
            Some(b'P') => paquet = Some(c.paquet(&String::from_utf8_lossy(valeur), "apk")),
            Some(b'F') => {
                dossier = absolu(valeur);
                if let Some(p) = paquet {
                    c.fichier(p, &dossier);
                }
            }
            Some(b'R') => {
                if let Some(p) = paquet {
                    let mut chemin = dossier.clone();
                    if !chemin.ends_with(b"/") {
                        chemin.push(b'/');
                    }
                    chemin.extend_from_slice(valeur);
                    c.fichier(p, &chemin);
                }
            }
            _ => {}
        }
    }
}

/// portage (Gentoo) : `/var/db/pkg/<catégorie>/<paquet-version>/CONTENTS`,
/// lignes `obj <chemin> <md5> <date>`, `dir <chemin>`,
/// `sym <chemin> -> <cible> <date>`. Un chemin peut contenir des espaces :
/// on retire les champs de fin.
fn portage(sources: &Sources, c: &mut Proprietaires) {
    for categorie in entrees(&sources.sys("/var/db/pkg")) {
        for dossier in entrees(&categorie) {
            let Some(contenu) = lire_octets(&dossier.join("CONTENTS")) else {
                continue;
            };
            let nom = format!(
                "{}/{}",
                categorie.file_name().unwrap_or_default().to_string_lossy(),
                dossier.file_name().unwrap_or_default().to_string_lossy()
            );
            let p = c.paquet(&nom, "portage");
            for ligne in lignes(&contenu) {
                let chemin = if let Some(reste) = ligne.strip_prefix(b"dir ") {
                    Some(reste)
                } else if let Some(reste) = ligne.strip_prefix(b"obj ") {
                    // Retire « <md5> <date> ».
                    let mut morceaux = reste.rsplitn(3, |&o| o == b' ');
                    morceaux.nth(2)
                } else if let Some(reste) = ligne.strip_prefix(b"sym ") {
                    reste
                        .windows(4)
                        .position(|w| w == b" -> ")
                        .map(|i| &reste[..i])
                } else {
                    None
                };
                if let Some(chemin) = chemin {
                    c.fichier(p, chemin);
                }
            }
        }
    }
}

/// pkgtools (Slackware) : un fichier par paquet dans
/// `/var/lib/pkgtools/packages` (anciennement `/var/log/packages`) ; les
/// chemins relatifs suivent la ligne `FILE LIST:`.
fn pkgtools(sources: &Sources, c: &mut Proprietaires) {
    let dossier = ["/var/lib/pkgtools/packages", "/var/log/packages"]
        .iter()
        .map(|d| sources.sys(d))
        .find(|d| d.is_dir());
    let Some(dossier) = dossier else {
        return;
    };
    for fiche in entrees(&dossier) {
        let Some(contenu) = lire_octets(&fiche) else {
            continue;
        };
        let nom = fiche.file_name().unwrap_or_default().to_string_lossy();
        let p = c.paquet(&nom, "pkgtools");
        let mut liste = false;
        for ligne in lignes(&contenu) {
            if ligne == b"FILE LIST:" {
                liste = true;
            } else if liste
                && !ligne.is_empty()
                && ligne != b"./"
                && !ligne.starts_with(b"install/")
            {
                c.fichier(p, &absolu(ligne));
            }
        }
    }
}

/// Le texte entre deux balises XML, entités de base remplacées.
fn texte_xml(brut: &[u8]) -> Vec<u8> {
    let mut sortie = Vec::with_capacity(brut.len());
    let mut i = 0;
    while i < brut.len() {
        let reste = &brut[i..];
        let entite = [
            (&b"&amp;"[..], b'&'),
            (b"&lt;", b'<'),
            (b"&gt;", b'>'),
            (b"&quot;", b'"'),
            (b"&apos;", b'\''),
        ]
        .into_iter()
        .find(|(e, _)| reste.starts_with(e));
        match entite {
            Some((e, o)) => {
                sortie.push(o);
                i += e.len();
            }
            None => {
                sortie.push(brut[i]);
                i += 1;
            }
        }
    }
    sortie
}

/// Chaque texte entre `ouvrante` et `fermante` dans un document.
fn balises<'a>(
    document: &'a [u8],
    ouvrante: &'a [u8],
    fermante: &'a [u8],
) -> impl Iterator<Item = &'a [u8]> + 'a {
    let mut reste = document;
    std::iter::from_fn(move || {
        let debut = reste.windows(ouvrante.len()).position(|w| w == ouvrante)? + ouvrante.len();
        let apres = &reste[debut..];
        let fin = apres.windows(fermante.len()).position(|w| w == fermante)?;
        let trouve = &apres[..fin];
        reste = &apres[fin + fermante.len()..];
        Some(trouve)
    })
}

/// xbps (Void) : `/var/db/xbps/.<paquet>-files.plist`, chaque fichier sous
/// `<key>file</key><string>/chemin</string>`.
fn xbps(sources: &Sources, c: &mut Proprietaires) {
    for plist in entrees(&sources.sys("/var/db/xbps")) {
        let nom = plist.file_name().unwrap_or_default().to_string_lossy();
        let Some(nom) = nom
            .strip_prefix('.')
            .and_then(|n| n.strip_suffix("-files.plist"))
        else {
            continue;
        };
        let Some(document) = lire_octets(&plist) else {
            continue;
        };
        let p = c.paquet(nom, "xbps");
        for apres_cle in balises(&document, b"<key>file</key>", b"</string>") {
            if let Some(i) = apres_cle.windows(8).position(|w| w == b"<string>") {
                c.fichier(p, &texte_xml(&apres_cle[i + 8..]));
            }
        }
    }
}

/// eopkg (Solus) : `/var/lib/eopkg/package/<paquet>/files.xml`, chemins
/// relatifs dans `<Path>…</Path>`.
fn eopkg(sources: &Sources, c: &mut Proprietaires) {
    for dossier in entrees(&sources.sys("/var/lib/eopkg/package")) {
        let Some(document) = lire_octets(&dossier.join("files.xml")) else {
            continue;
        };
        let nom = dossier.file_name().unwrap_or_default().to_string_lossy();
        let p = c.paquet(&nom, "eopkg");
        for chemin in balises(&document, b"<Path>", b"</Path>") {
            c.fichier(p, &absolu(&texte_xml(chemin)));
        }
    }
}

/// rpm : sa base (SQLite ou Berkeley DB selon la version) se lit par sa
/// commande, `rpm -qa` listant chaque fichier de chaque paquet.
fn rpm(sources: &Sources, c: &mut Proprietaires) {
    let base = ["/var/lib/rpm", "/usr/lib/sysimage/rpm"]
        .iter()
        .any(|d| sources.sys(d).is_dir());
    if !base {
        return;
    }
    let Some(programme) = crate::commande::trouver("rpm", &sources.path) else {
        return;
    };
    let Some(sortie) =
        super::executer(&programme, &["-qa", "--qf", "[%{=NAME}\\t%{FILENAMES}\\n]"])
    else {
        c.avertissements
            .push(crate::textes::t().rpm_muet_fichiers().into());
        return;
    };
    for ligne in sortie.lines() {
        let Some((nom, chemin)) = ligne.split_once('\t') else {
            continue;
        };
        let p = c.paquet(nom, "rpm");
        c.fichier(p, chemin.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn table(fichiers: &[(&str, &str)]) -> Proprietaires {
        let mut c = Proprietaires::default();
        for (paquet, chemin) in fichiers {
            let p = c.paquet(paquet, "dpkg");
            c.fichier(p, chemin.as_bytes());
        }
        c.terminer();
        c
    }

    fn noms(p: Option<Possession>) -> Vec<String> {
        p.map(|p| p.paquets.iter().map(|p| p.nom.clone()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn un_fichier_et_le_dossier_qui_le_contient_appartiennent_au_paquet() {
        // Préparer
        let t = table(&[("gimp", "/usr/bin/gimp"), ("vlc", "/opt/vlc/greffon")]);

        // Agir et vérifier
        assert_eq!(noms(t.possession(Path::new("/usr/bin/gimp"))), ["gimp"]);
        assert_eq!(noms(t.possession(Path::new("/opt/vlc"))), ["vlc"]);
        assert_eq!(noms(t.possession(Path::new("/opt/vlc/"))), ["vlc"]);
        assert_eq!(noms(t.possession(Path::new("/opt"))), ["vlc"]);
        assert!(t.possession(Path::new("/opt/autre")).is_none());
    }

    #[test]
    fn un_nom_voisin_n_est_pas_confondu() {
        // Préparer : « /opt/vlc-x » et « /opt/vlc.x » se rangent autour de
        // « /opt/vlc/… » dans l'ordre des octets.
        let t = table(&[
            ("a", "/opt/vlc-x/f"),
            ("b", "/opt/vlc.x/f"),
            ("c", "/opt/vlc/f"),
            ("d", "/opt/vlc0/f"),
        ]);

        // Agir et vérifier
        assert_eq!(noms(t.possession(Path::new("/opt/vlc"))), ["c"]);
        assert!(t.possession(Path::new("/opt/vl")).is_none());
    }

    #[test]
    fn un_dossier_partage_nomme_trois_paquets_et_dit_qu_il_y_en_a_d_autres() {
        // Préparer
        let t = table(&[
            ("a", "/usr/share/a"),
            ("b", "/usr/share/b"),
            ("c", "/usr/share/c"),
            ("d", "/usr/share/d"),
            ("a", "/usr/share/a2"),
        ]);

        // Agir
        let p = t.possession(Path::new("/usr/share")).unwrap();

        // Vérifier
        assert_eq!(p.paquets.len(), PAQUETS_NOMMES);
        assert!(p.autres);
        assert_eq!(p.texte(), "a (dpkg), b (dpkg), c (dpkg) et d'autres");
    }

    #[test]
    fn un_nom_qui_n_est_pas_de_l_utf8_est_retrouve() {
        // Préparer
        let mut c = Proprietaires::default();
        let p = c.paquet("x", "dpkg");
        c.fichier(p, b"/opt/caf\xe9/f");
        c.terminer();
        let chemin = PathBuf::from(std::ffi::OsStr::from_bytes(b"/opt/caf\xe9"));

        // Agir et vérifier
        assert_eq!(noms(c.possession(&chemin)), ["x"]);
    }

    #[test]
    fn les_chemins_relatifs_ou_vides_et_la_racine_sont_ignores() {
        // Préparer
        let t = table(&[("a", ""), ("a", "relatif"), ("a", "/"), ("a", "/.")]);

        // Vérifier
        assert!(t.is_empty());
    }

    #[test]
    fn le_xml_et_ses_entites_sont_lus() {
        // Agir
        let doc = b"<Path>usr/bin/a&amp;b</Path><x/><Path>usr/lib/c</Path>";
        let chemins: Vec<Vec<u8>> = balises(doc, b"<Path>", b"</Path>").map(texte_xml).collect();

        // Vérifier
        assert_eq!(chemins, [b"usr/bin/a&b".to_vec(), b"usr/lib/c".to_vec()]);
    }
}

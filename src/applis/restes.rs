//! Restes d'applis désinstallées (E3-6, partie C) : les dossiers du
//! premier niveau de la configuration, du cache et des données
//! (`~/.config`, `~/.cache`, `~/.local/share`) qu'aucune appli installée
//! ne réclame.
//!
//! C'est une **supposition** : un dossier peut appartenir à un logiciel que
//! l'inventaire ne voit pas. D'où des garde-fous du côté prudent : un nom
//! qui ressemble à un paquet installé (dépendances comprises), à un lanceur
//! du menu ou à un programme du `PATH` n'est pas un reste ; les dossiers du
//! bureau et du système non plus ; ni ce qu'une règle explique déjà. Tout
//! reste est « à vérifier » (▲), jamais coché d'avance, avec la date de sa
//! dernière modification pour aider à juger.
//!
//! Sur macOS, aussi les entrées de `~/Library` (D-113,
//! [`super::bibliotheque`]) : en plus, `com.apple.*` et les dossiers du
//! système sont écartés, et un identifiant de bundle (ou un de ses
//! sous-identifiants) d'une appli installée n'est jamais un reste.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::{Appli, Origine, Repertoire, Trace, reduit};
use crate::regles::Regles;
use crate::risque::Risque;

/// En dessous, un reste ne vaut pas qu'on s'y arrête.
pub const TAILLE_MINIMUM: u64 = 1024 * 1024;

/// Les règles qui couvrent tout un dossier de configuration, de cache, de
/// journaux ou de conteneurs (`~/.config`, `~/Library/Caches`,
/// `~/Library/Containers`…) : elles n'expliquent rien d'un dossier précis.
const REGLES_GENERIQUES: [&str; 4] = [
    "config-utilisateur",
    "cache-utilisateur",
    "journaux-macos",
    "conteneurs-applis",
];

/// Des dossiers du bureau et du système, partagés ou sans paquet à leur
/// nom : jamais des restes. Un `*` final couvre toute une famille
/// (`gtk-*` : `gtk-3.0`, `gtk-4.0`). Comparés sans tenir compte de la casse.
const DU_BUREAU: &[&str] = &[
    // Communs à tous les bureaux (freedesktop.org).
    "applications",
    "autostart",
    "dconf",
    "desktop-directories",
    "environment.d",
    "fontconfig",
    "fonts",
    "icons",
    "menus",
    "mime",
    "recently-used*",
    "sounds",
    "systemd",
    "themes",
    "thumbnails",
    "trash",
    "user-dirs*",
    "xdg-desktop-portal*",
    // Son, saisie, sessions, index.
    "pulse",
    "pipewire",
    "wireplumber",
    "ibus",
    "fcitx*",
    "session*",
    "tracker*",
    "gvfs-metadata",
    "keyrings",
    "goa-1.0",
    "enchant",
    "mesa_shader_cache*",
    "vulkan",
    // Boîtes à outils et bureaux.
    "gtk-*",
    "gnome*",
    "kde*",
    "plasma*",
    "kwin*",
    "kactivitymanagerd*",
    "akonadi*",
    "baloo*",
    "xfce4*",
    "lxqt*",
    "lxsession*",
    "cinnamon*",
    "mate*",
    "budgie*",
    "cosmic*",
    // Gestionnaires de logiciels de l'utilisateur.
    "flatpak",
    "nix",
    "containers",
    // J Disk Doctor lui-même.
    "j-disk-doctor",
];

/// Le nom d'un dossier est-il dans [`DU_BUREAU`] ?
fn du_bureau(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    DU_BUREAU.iter().any(|motif| match motif.strip_suffix('*') {
        Some(debut) => nom.starts_with(debut),
        None => nom == *motif,
    })
}

/// Les noms (réduits, voir [`reduit`]) de ce qui est installé : paquets,
/// dépendances comprises, lanceurs du menu, programmes du `PATH`.
#[derive(Debug, Default, Clone)]
pub struct Installes {
    noms: HashSet<String>,
    /// macOS : les identifiants de bundle (`com.exemple.lecteur`).
    bundles: Vec<String>,
}

impl Installes {
    pub fn ajouter(&mut self, nom: &str) {
        let n = reduit(nom);
        if n.chars().count() >= 3 {
            // `libgegl` couvre aussi un dossier `gegl`.
            if let Some(sans) = n.strip_prefix("lib")
                && sans.chars().count() >= 3
            {
                self.noms.insert(sans.to_string());
            }
            self.noms.insert(n);
        }
    }

    /// macOS : l'identifiant de bundle d'une appli installée.
    pub fn ajouter_bundle(&mut self, identifiant: &str) {
        if super::bibliotheque::est_identifiant(identifiant)
            && !self.bundles.iter().any(|b| b == identifiant)
        {
            self.bundles.push(identifiant.to_string());
        }
    }

    /// Ce nom est-il l'identifiant d'une appli installée, ou un de ses
    /// sous-identifiants (`com.exemple.lecteur.assistant`) ? Le dernier
    /// morceau d'un identifiant (`lecteur`) est aussi comparé aux noms
    /// installés, du côté prudent.
    pub fn reclame_bundle(&self, nom: &str) -> bool {
        super::bibliotheque::est_identifiant(nom)
            && (self
                .bundles
                .iter()
                .any(|b| super::bibliotheque::meme_famille(nom, b))
                || nom
                    .rsplit('.')
                    .next()
                    .is_some_and(|fin| reduit(fin).chars().count() >= 3 && self.reclame(fin)))
    }

    /// Les programmes de chaque dossier du `PATH`.
    pub fn ajouter_path(&mut self, path: &std::ffi::OsStr) {
        for dossier in std::env::split_paths(path) {
            for entree in fs::read_dir(dossier).into_iter().flatten().flatten() {
                self.ajouter(&entree.file_name().to_string_lossy());
            }
        }
    }

    /// Un dossier de ce nom peut-il appartenir à ce qui est installé ? Du
    /// côté prudent : même nom, nom installé qui commence par celui du
    /// dossier (`libreoffice` pour `libreoffice-core`), ou nom du dossier
    /// suivi d'un numéro de version (`appli-a2` pour `appli-a`).
    pub fn reclame(&self, dossier: &str) -> bool {
        let d = reduit(dossier);
        if d.chars().count() < 3 {
            return true;
        }
        self.noms.iter().any(|n| {
            *n == d
                || (d.chars().count() >= 4 && n.starts_with(&d))
                || d.strip_prefix(n.as_str())
                    .is_some_and(|reste| reste.chars().all(|c| c.is_ascii_digit()))
        })
    }
}

/// Taille d'un dossier et date (Unix) de la modification la plus récente
/// de tout son contenu, sans suivre de lien ni changer de disque.
pub fn mesurer(chemin: &Path) -> (u64, i64) {
    let Ok(infos) = fs::symlink_metadata(chemin) else {
        return (0, 0);
    };
    let mut total = infos.blocks() * 512;
    let mut recent = infos.mtime();
    if infos.is_dir() {
        let disque = infos.dev();
        let mut pile = vec![chemin.to_path_buf()];
        while let Some(dossier) = pile.pop() {
            let Ok(entrees) = fs::read_dir(&dossier) else {
                continue;
            };
            for entree in entrees.flatten() {
                let Ok(m) = entree.metadata() else { continue };
                total += m.blocks() * 512;
                recent = recent.max(m.mtime());
                if m.is_dir() && m.dev() == disque {
                    pile.push(entree.path());
                }
            }
        }
    }
    (total, recent)
}

/// Les restes : un par nom (le même nom dans `~/.config`, `~/.cache` et
/// `~/.local/share` fait un seul reste), du plus lourd au plus léger.
pub fn trouver(
    repertoire: &Repertoire,
    applis: &[&Appli],
    installes: &Installes,
    regles: &Regles,
) -> Vec<Appli> {
    // Ce que les applis réclament déjà : leurs traces et leurs dossiers.
    let reclames: Vec<&Path> = applis
        .iter()
        .flat_map(|a| {
            a.traces
                .iter()
                .map(|t| t.chemin.as_path())
                .chain(a.chemin.as_deref())
        })
        .collect();
    let mut restes: Vec<Appli> = Vec::new();
    for (chemin, nom, profondeur, _, nature) in &repertoire.entrees {
        if *profondeur != 1
            || *nature == super::Nature::DossierCache
            || !chemin.is_dir()
            || chemin.is_symlink()
            || du_bureau(nom)
            || installes.reclame(nom)
            || reclames
                .iter()
                .any(|r| r.starts_with(chemin) || chemin.starts_with(r))
            || explique(regles, chemin)
        {
            continue;
        }
        ajouter(&mut restes, nom, chemin, *nature);
    }
    for entree in &repertoire.bibliotheque {
        let nom = &entree.nom;
        if super::bibliotheque::du_systeme(nom)
            || installes.reclame(nom)
            || installes.reclame_bundle(nom)
            || reclames
                .iter()
                .any(|r| r.starts_with(&entree.chemin) || entree.chemin.starts_with(r))
            || explique(regles, &entree.chemin)
        {
            continue;
        }
        ajouter(&mut restes, nom, &entree.chemin, entree.nature);
    }
    restes.retain(|r| r.taille >= TAILLE_MINIMUM);
    restes.sort_by(|a, b| b.taille.cmp(&a.taille).then(a.nom.cmp(&b.nom)));
    restes
}

/// Ajoute un dossier (ou fichier) aux restes : au reste du même nom (une
/// fois réduit) s'il y en a un, sinon à un nouveau. Toujours ▲.
fn ajouter(restes: &mut Vec<Appli>, nom: &str, chemin: &Path, nature: super::Nature) {
    let (taille, modifie) = mesurer(chemin);
    let trace = Trace {
        chemin: chemin.to_path_buf(),
        taille,
        risque: Risque::AVerifier,
        nature,
    };
    let cle = reduit(nom);
    match restes.iter_mut().find(|r| reduit(&r.id) == cle) {
        Some(reste) => {
            reste.taille += taille;
            reste.modifie = reste.modifie.max(Some(modifie));
            reste.traces.push(trace);
        }
        None => {
            let mut reste = Appli::nouvelle(
                nom,
                nom,
                Origine::Reste,
                crate::textes::t().reste_sans_appli().into(),
            );
            reste.taille = taille;
            reste.modifie = Some(modifie);
            reste.traces.push(trace);
            restes.push(reste);
        }
    }
}

/// Une règle précise explique-t-elle déjà ce dossier (un cache connu, un
/// élément protégé dedans) ? Il est alors présenté par elle, pas ici.
fn explique(regles: &Regles, chemin: &Path) -> bool {
    let precise = regles
        .pour(chemin)
        .is_some_and(|c| !REGLES_GENERIQUES.contains(&c.regle.id.as_str()));
    precise || regles.protege_a_l_interieur(chemin).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_dossiers_du_bureau_sont_reconnus_sans_tenir_compte_de_la_casse() {
        for nom in [
            "dconf",
            "gtk-3.0",
            "GNOME-Shell",
            "kdeconnect",
            "xfce4",
            "Trash",
        ] {
            assert!(du_bureau(nom), "{nom}");
        }
        for nom in ["appli-a", "editeur-b", "gtk"] {
            assert!(!du_bureau(nom), "{nom}");
        }
    }

    #[test]
    fn un_nom_proche_d_un_paquet_installe_est_reclame() {
        let mut installes = Installes::default();
        for nom in ["editeur-b-core", "libgegl", "appli-c", "x"] {
            installes.ajouter(nom);
        }

        assert!(installes.reclame("Editeur-B"), "préfixe d'un paquet");
        assert!(installes.reclame("gegl"), "bibliothèque sans « lib »");
        assert!(installes.reclame("appli-c2"), "numéro de version");
        assert!(installes.reclame("ab"), "nom trop court : prudence");
        assert!(!installes.reclame("appli-z"));
        assert!(!installes.reclame("app"), "trois lettres : pas de préfixe");
    }
}

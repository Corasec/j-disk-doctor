//! Les projets de l'utilisateur (E5-1, E5-2, maquette 6b).
//!
//! **Où ?** Partout où le scan est passé (D-15) : un projet est un dossier qui
//! contient un dépôt git (`.git`) ou un fichier repère de projet
//! (`package.json`, `Cargo.toml`, `wp-settings.php`…, voir
//! [`super::reperes`]). Rien à configurer : la même règle vaut sur toute
//! machine. Un projet situé dans un autre (sous-module, paquet d'un monorepo)
//! est rattaché au plus haut.
//!
//! **Quoi ?** Pour chaque projet : sa taille, sa dernière activité, ses
//! dossiers **régénérables** (`node_modules`, `target`, `venv`…) et, pour un
//! dépôt git, la date du dernier commit et le travail non commité ou non
//! poussé (principe 5 : ce travail n'est jamais mis en danger).

use std::path::{Path, PathBuf};

use super::reperes::{MASQUE_PROJETS, Reperes};
use crate::doublons::zone_exclue;
use crate::index::Index;
use crate::panier::Identite;
use crate::panier::admissibilite::{git, probleme_depot};

/// Un dossier qu'un outil sait recréer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regenerable {
    pub chemin: PathBuf,
    /// Identifiant du dossier dans l'index.
    pub id: i64,
    pub identite: Identite,
    pub taille_disque: u64,
    /// Ce que c'est, et comment le recréer.
    pub sorte: Sorte,
}

impl Regenerable {
    /// La commande exacte qui le recrée, d'après les fichiers de son projet
    /// (E5-12).
    pub fn recette(&self) -> super::recettes::Recette {
        let nom = self
            .chemin
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let projet = self.chemin.parent().unwrap_or(&self.chemin);
        super::recettes::recette(self.sorte, projet, &nom)
    }
}

/// Les sortes de dossiers régénérables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    /// `node_modules` d'un projet Node.
    ModulesNode,
    /// Cache de construction d'un outil web (`.next`, `.nuxt`, `.turbo`…).
    CacheWeb,
    /// `target/` d'un projet Rust.
    CibleCargo,
    /// Environnement virtuel Python (contient `pyvenv.cfg`).
    EnvironnementPython,
    /// `build/` ou `.gradle/` d'un projet Gradle.
    Gradle,
    /// `build/` ou `.dart_tool/` d'un projet Flutter / Dart.
    Dart,
    /// `vendor/` d'un projet PHP Composer.
    VendorComposer,
    /// Dossier marqué `CACHEDIR.TAG` : un cache, d'après la convention.
    CacheMarque,
}

impl Sorte {
    pub fn libelle(self) -> &'static str {
        match self {
            Sorte::ModulesNode => "dépendances Node",
            Sorte::CacheWeb => "cache de construction web",
            Sorte::CibleCargo => "compilation Rust",
            Sorte::EnvironnementPython => "environnement Python",
            Sorte::Gradle => "construction Gradle",
            Sorte::Dart => "construction Dart / Flutter",
            Sorte::VendorComposer => "dépendances PHP",
            Sorte::CacheMarque => "cache (CACHEDIR.TAG)",
        }
    }

    /// Comment le recréer.
    pub fn recreer(self) -> &'static str {
        match self {
            Sorte::ModulesNode => "npm install (ou yarn, pnpm install)",
            Sorte::CacheWeb => "recréé à la prochaine construction",
            Sorte::CibleCargo => "cargo build",
            Sorte::EnvironnementPython => "python -m venv, puis pip install -r requirements.txt",
            Sorte::Gradle => "./gradlew build",
            Sorte::Dart => "flutter pub get / flutter build",
            Sorte::VendorComposer => "composer install",
            Sorte::CacheMarque => "recréé par l'outil qui l'a marqué",
        }
    }

    /// La sorte d'un sous-dossier `nom` (de repères `reperes`) d'un dossier
    /// de repères `parent`, s'il est régénérable. Le nom seul ne suffit
    /// jamais : `build/` n'est pris que si le dossier parent est un projet
    /// Gradle ou Dart, `vendor/` que s'il est un projet Composer.
    pub fn de(nom: &[u8], reperes: Reperes, parent: Reperes) -> Option<Sorte> {
        let node = parent.contient("package.json");
        let gradle = [
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
            "gradlew",
        ]
        .iter()
        .any(|r| parent.contient(r));
        let dart = parent.contient("pubspec.yaml");
        if reperes.contient("pyvenv.cfg") {
            return Some(Sorte::EnvironnementPython);
        }
        let sorte = match nom {
            b"node_modules" if node => Sorte::ModulesNode,
            b".next" | b".nuxt" | b".svelte-kit" | b".angular" | b".parcel-cache" | b".turbo"
                if node =>
            {
                Sorte::CacheWeb
            }
            b"target" if parent.contient("Cargo.toml") => Sorte::CibleCargo,
            b"build" | b".gradle" if gradle => Sorte::Gradle,
            b"build" | b".dart_tool" if dart => Sorte::Dart,
            b"vendor" if parent.contient("composer.json") => Sorte::VendorComposer,
            _ if reperes.contient("CACHEDIR.TAG") => Sorte::CacheMarque,
            _ => return None,
        };
        Some(sorte)
    }
}

/// Un projet de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projet {
    pub chemin: PathBuf,
    pub id: i64,
    pub taille_disque: u64,
    /// Date la plus récente trouvée dans le projet (index).
    pub plus_recent: i64,
    pub reperes: Reperes,
    /// Le projet est un dépôt git.
    pub git: bool,
    /// Ses dossiers régénérables, du plus gros au plus petit.
    pub regenerables: Vec<Regenerable>,
}

impl Projet {
    pub fn nom(&self) -> String {
        self.chemin
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.chemin.display().to_string())
    }

    /// Taille totale de ses dossiers régénérables.
    pub fn regenerable(&self) -> u64 {
        self.regenerables.iter().map(|r| r.taille_disque).sum()
    }
}

/// Les projets de l'index, du plus gros régénérable au plus petit. `home` :
/// le dossier personnel, jamais pris pour un projet (un `Makefile` posé là
/// n'en fait pas un), pas plus que ses parents.
pub fn lister(index: &Index, home: Option<&Path>) -> anyhow::Result<Vec<Projet>> {
    let mut candidats: Vec<(PathBuf, crate::index::lecture::LigneDossier, bool)> = index
        .projets_candidats(MASQUE_PROJETS)?
        .into_iter()
        .map(|(ligne, git)| Ok((index.chemin(ligne.id)?, ligne, git)))
        .collect::<anyhow::Result<_>>()?;
    // Par chemin : un dossier vient juste avant ce qu'il contient.
    candidats.sort_by(|a, b| a.0.cmp(&b.0));
    let mut projets: Vec<Projet> = Vec::new();
    for (chemin, ligne, git) in candidats {
        let personnel = home.is_some_and(|h| h.starts_with(&chemin)) || chemin.parent().is_none();
        if personnel || zone_exclue(&chemin, home) {
            continue;
        }
        if projets
            .last()
            .is_some_and(|p| chemin.starts_with(&p.chemin))
        {
            continue;
        }
        let regenerables = regenerables(index, ligne.id, &chemin, ligne.reperes)?;
        projets.push(Projet {
            chemin,
            id: ligne.id,
            taille_disque: ligne.totaux.taille_disque,
            plus_recent: ligne.plus_recent,
            reperes: ligne.reperes,
            git,
            regenerables,
        });
    }
    projets.sort_by(|a, b| {
        b.regenerable()
            .cmp(&a.regenerable())
            .then_with(|| a.chemin.cmp(&b.chemin))
    });
    Ok(projets)
}

/// Les dossiers régénérables d'un projet, à toute profondeur (un monorepo a
/// un `node_modules` par paquet). On ne descend ni dans un dossier
/// régénérable trouvé, ni dans `.git`.
fn regenerables(
    index: &Index,
    id: i64,
    chemin: &Path,
    reperes: Reperes,
) -> anyhow::Result<Vec<Regenerable>> {
    let mut trouves = Vec::new();
    let mut a_voir = vec![(id, chemin.to_path_buf(), reperes)];
    while let Some((id, chemin, reperes_parent)) = a_voir.pop() {
        for sous in index.sous_dossiers(id)? {
            let nom = sous.nom.as_encoded_bytes();
            if nom == b".git" {
                continue;
            }
            let chemin_sous = chemin.join(&sous.nom);
            match Sorte::de(nom, sous.reperes, reperes_parent) {
                Some(sorte) => trouves.push(Regenerable {
                    chemin: chemin_sous,
                    id: sous.id,
                    identite: Identite {
                        peripherique: sous.peripherique,
                        inode: sous.inode,
                    },
                    taille_disque: sous.totaux.taille_disque,
                    sorte,
                }),
                None => a_voir.push((sous.id, chemin_sous, sous.reperes)),
            }
        }
    }
    trouves.sort_by(|a, b| {
        b.taille_disque
            .cmp(&a.taille_disque)
            .then_with(|| a.chemin.cmp(&b.chemin))
    });
    Ok(trouves)
}

/// Ce que l'onglet Dev sait d'un chemin quand aucune règle écrite ne le
/// connaît (AUDIT A-2, A-3) : l'Explorateur, la fiche et le panier montrent
/// alors le même risque que l'onglet Dev.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reconnu<'a> {
    /// Un dossier régénérable d'un projet, ou quelque chose dedans
    /// (`exact` faux).
    Regenerable {
        projet: &'a Projet,
        dossier: &'a Regenerable,
        exact: bool,
    },
    /// Le dossier `.git` d'un dépôt (`exact`), ou quelque chose dedans.
    HistoriqueGit { depot: PathBuf, exact: bool },
}

impl Reconnu<'_> {
    /// Le risque montré : un dossier régénérable se recrée ; l'historique git
    /// n'existe ailleurs que si tout est poussé, ce que l'ajout au panier
    /// vérifie : à regarder de près.
    pub fn risque(&self) -> crate::risque::Risque {
        match self {
            Reconnu::Regenerable { .. } => crate::risque::Risque::Regenerable,
            Reconnu::HistoriqueGit { .. } => crate::risque::Risque::AVerifier,
        }
    }

    /// Le chemin lui-même (et non quelque chose dedans) ?
    pub fn exact(&self) -> bool {
        match *self {
            Reconnu::Regenerable { exact, .. } | Reconnu::HistoriqueGit { exact, .. } => exact,
        }
    }

    /// Un libellé court, pour le panier (« dépendances Node », « historique git »).
    pub fn libelle(&self) -> &'static str {
        match self {
            Reconnu::Regenerable { dossier, .. } => dossier.sorte.libelle(),
            Reconnu::HistoriqueGit { .. } => "historique git",
        }
    }
}

/// Ce que l'onglet Dev sait de `chemin` (voir [`Reconnu`]). L'historique git
/// passe devant : un `node_modules` rangé dans `.git` reste de l'historique.
pub fn reconnaitre<'a>(projets: &'a [Projet], chemin: &Path) -> Option<Reconnu<'a>> {
    if let Some((depot, exact)) = dans_historique_git(chemin) {
        return Some(Reconnu::HistoriqueGit {
            depot: depot.to_path_buf(),
            exact,
        });
    }
    projets
        .iter()
        .filter(|p| chemin.starts_with(&p.chemin))
        .find_map(|projet| {
            projet
                .regenerables
                .iter()
                .find(|r| chemin.starts_with(&r.chemin))
                .map(|dossier| Reconnu::Regenerable {
                    projet,
                    dossier,
                    exact: dossier.chemin == chemin,
                })
        })
}

/// Si `chemin` est un dossier `.git` ou se trouve dedans : le dépôt (le
/// dossier qui contient `.git`) et si c'est `.git` lui-même. Le premier
/// `.git` du chemin compte (un dépôt rangé dans un autre `.git` reste de
/// l'historique).
pub fn dans_historique_git(chemin: &Path) -> Option<(&Path, bool)> {
    // `ancestors` va du chemin vers la racine ; `rev` part de la racine.
    let ancetres: Vec<&Path> = chemin.ancestors().collect();
    ancetres
        .into_iter()
        .rev()
        .find(|a| a.file_name().is_some_and(|n| n == ".git"))
        .map(|git| (git.parent().unwrap_or(git), git == chemin))
}

/// Ce que dit git d'un projet (lecture seule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EtatGit {
    /// Date du dernier commit (secondes), s'il y en a un.
    pub dernier_commit: Option<i64>,
    /// Le travail en danger (non commité, stash, non poussé), ou ce qui a
    /// empêché de vérifier. `None` : propre et poussé.
    pub probleme: Option<String>,
}

/// Interroge git sur un dépôt : dernier commit et travail en danger.
pub fn etat_git(depot: &Path) -> EtatGit {
    let dernier_commit = git(depot, &["log", "-1", "--format=%ct"])
        .ok()
        .and_then(|sortie| sortie.trim().parse().ok());
    let probleme = probleme_depot(depot).map(|refus| refus.explication());
    EtatGit {
        dernier_commit,
        probleme,
    }
}

/// Le dépôt `depot` suit-il des fichiers dans `dossier` ? Un dossier suivi
/// (un `vendor/` commité, par exemple) n'est pas régénérable : le retirer
/// modifierait le dépôt. En cas de doute (git muet), on répond oui.
pub fn suivi_par_git(depot: &Path, dossier: &Path) -> bool {
    let Ok(relatif) = dossier.strip_prefix(depot) else {
        return true;
    };
    let relatif = relatif.to_string_lossy();
    match git(depot, &["ls-files", "--", &relatif]) {
        Ok(sortie) => !sortie.trim().is_empty(),
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_dossier_git_lui_meme_est_reconnu_avec_son_depot() {
        let chemin = Path::new("/home/ana/projet-a/.git");

        assert_eq!(
            dans_historique_git(chemin),
            Some((Path::new("/home/ana/projet-a"), true))
        );
    }

    #[test]
    fn ce_qui_est_dans_git_en_fait_partie() {
        let chemin = Path::new("/home/ana/projet-a/.git/objects/pack");

        assert_eq!(
            dans_historique_git(chemin),
            Some((Path::new("/home/ana/projet-a"), false))
        );
    }

    #[test]
    fn le_premier_git_du_chemin_compte() {
        // Un dépôt rangé dans un `.git` (module) reste de l'historique du premier
        let chemin = Path::new("/home/ana/projet-a/.git/modules/lib/.git");

        assert_eq!(
            dans_historique_git(chemin),
            Some((Path::new("/home/ana/projet-a"), false))
        );
    }

    #[test]
    fn un_nom_qui_ressemble_a_git_n_en_est_pas() {
        assert_eq!(dans_historique_git(Path::new("/home/ana/.gitconfig")), None);
        assert_eq!(
            dans_historique_git(Path::new("/home/ana/projet-a/src")),
            None
        );
    }
}

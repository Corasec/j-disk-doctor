//! Les dépôts git du dossier personnel (E8-3) : de quoi les recloner.
//!
//! Un parcours dédié, et non l'index : un dépôt créé depuis le dernier scan
//! ne doit pas être oublié. Il ne lit que des noms de dossiers, saute les
//! caches (règles régénérables), les exclusions de l'utilisateur et
//! `node_modules`, et ne franchit pas les points de montage (un dossier sur
//! une autre partition est signalé).
//!
//! L'adresse et la branche sont lues dans `.git/config` et `.git/HEAD`
//! (sans git) ; git sert seulement à savoir s'il reste du travail qui n'est
//! que sur cette machine (comme pour le panier, D-64).

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use super::{Contexte, DepotGit, Manifeste, Raison, Signale, relatif_au_home};
use crate::applis::lire_texte;
use crate::panier::admissibilite::{Refus, probleme_depot};
use crate::risque::Risque;

/// Des dossiers sans dépôt à chercher dedans, quel que soit l'endroit.
const SAUTES: &[&str] = &["node_modules", "__pycache__"];

/// Remplit `manifeste.depots_git` et signale ce qu'un clone ne rendrait pas.
pub fn lire(contexte: &Contexte, manifeste: &mut Manifeste) {
    let home = &contexte.sources.env.home;
    let trouves = chercher(contexte, home);
    for dossier in &trouves.autres_partitions {
        manifeste.signales.push(Signale {
            quoi: relatif_au_home(dossier, home),
            raison: Raison::AutrePartition,
        });
    }
    // git est lancé pour chaque dépôt : en parallèle (un gros dépôt peut
    // demander quelques secondes à `git status`).
    let examines: Vec<(DepotLu, Option<Refus>)> = trouves
        .depots
        .par_iter()
        .map(|depot| (lire_depot(depot), probleme_depot(depot)))
        .collect();
    for (depot, probleme) in examines {
        let quoi = relatif_au_home(&depot.chemin, home);
        match probleme {
            None => {}
            Some(Refus::DepotGit { raison, .. }) => manifeste.signales.push(Signale {
                quoi: quoi.clone(),
                raison: Raison::TravailLocal(raison.texte()),
            }),
            Some(autre) => manifeste.signales.push(Signale {
                quoi: quoi.clone(),
                raison: Raison::Illisible(autre.explication()),
            }),
        }
        match depot.distant {
            Some(distant) => manifeste.depots_git.push(DepotGit {
                chemin: quoi,
                distant,
                branche: depot.branche,
            }),
            None => manifeste.signales.push(Signale {
                quoi,
                raison: Raison::SansDistant,
            }),
        }
    }
    manifeste.depots_git.sort_by(|a, b| a.chemin.cmp(&b.chemin));
}

/// Ce que donne le parcours.
#[derive(Debug, Default)]
pub struct Trouves {
    /// Les dossiers qui contiennent un dossier `.git`.
    pub depots: Vec<PathBuf>,
    /// Les dossiers sur une autre partition, non parcourus.
    pub autres_partitions: Vec<PathBuf>,
}

/// Cherche les dépôts sous `racine`. Un dépôt peut en contenir d'autres
/// (rangés dans ses dossiers) : on continue de descendre, sans entrer dans
/// `.git`. Un `.git` qui est un **fichier** (sous-module, `git worktree`)
/// n'est pas un dépôt à part : il vient avec le sien.
///
/// Niveau par niveau, chaque niveau en parallèle (rayon) : un dossier
/// personnel compte souvent près de cent mille dossiers, et les lire un à
/// un prenait plusieurs secondes.
pub fn chercher(contexte: &Contexte, racine: &Path) -> Trouves {
    let mut trouves = Trouves::default();
    let Ok(infos) = fs::symlink_metadata(racine) else {
        return trouves;
    };
    let parcours = Parcours {
        regles: contexte.regles,
        exclusions: contexte.exclusions,
        peripherique: infos.dev(),
        corbeille: contexte.sources.env.donnees.join("Trash"),
    };
    let mut niveau = vec![racine.to_path_buf()];
    while !niveau.is_empty() {
        let lus: Vec<Lu> = niveau.par_iter().map(|d| parcours.lire(d)).collect();
        niveau = Vec::new();
        for lu in lus {
            trouves.depots.extend(lu.depot);
            trouves.autres_partitions.extend(lu.autres_partitions);
            niveau.extend(lu.enfants);
        }
    }
    trouves.depots.sort();
    trouves.autres_partitions.sort();
    trouves
}

/// Ce que le parcours doit savoir (partagé entre les fils).
struct Parcours<'a> {
    regles: &'a crate::regles::Regles,
    exclusions: &'a crate::scan::exclusions::Exclusions,
    peripherique: u64,
    corbeille: PathBuf,
}

/// Ce que donne la lecture d'un dossier.
#[derive(Default)]
struct Lu {
    /// Le dossier lui-même, s'il contient un dossier `.git`.
    depot: Option<PathBuf>,
    autres_partitions: Vec<PathBuf>,
    /// Les sous-dossiers à lire ensuite.
    enfants: Vec<PathBuf>,
}

impl Parcours<'_> {
    fn lire(&self, dossier: &Path) -> Lu {
        let mut lu = Lu::default();
        let Ok(entrees) = fs::read_dir(dossier) else {
            return lu;
        };
        for entree in entrees.flatten() {
            let Ok(type_) = entree.file_type() else {
                continue;
            };
            // `file_type` ne suit pas les liens : un lien vers un dossier
            // n'est pas parcouru (pas de boucle, pas de sortie du dossier).
            if !type_.is_dir() {
                continue;
            }
            let nom = entree.file_name();
            let chemin = entree.path();
            if nom == ".git" {
                lu.depot = Some(dossier.to_path_buf());
                continue;
            }
            if SAUTES.iter().any(|s| nom == *s)
                || chemin == self.corbeille
                || self.exclusions.exclut(&chemin)
                || self.est_un_cache(&chemin)
            {
                continue;
            }
            match entree.metadata() {
                Ok(m) if m.dev() != self.peripherique => lu.autres_partitions.push(chemin),
                Ok(_) => lu.enfants.push(chemin),
                Err(_) => {}
            }
        }
        lu
    }

    /// Une règle régénérable désigne ce dossier : un cache, des
    /// téléchargements (`~/.cargo/git` contient des clones, qui ne sont pas
    /// à vous).
    fn est_un_cache(&self, chemin: &Path) -> bool {
        self.regles
            .pour(chemin)
            .is_some_and(|c| c.exacte && c.regle.risque == Risque::Regenerable)
    }
}

/// Ce qu'on lit d'un dépôt sans git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepotLu {
    pub chemin: PathBuf,
    pub distant: Option<String>,
    pub branche: Option<String>,
}

/// Lit `.git/config` (le dépôt `origin`, sinon le premier) et `.git/HEAD`.
pub fn lire_depot(depot: &Path) -> DepotLu {
    let git = depot.join(".git");
    let depots = lire_texte(&git.join("config"), 1 << 20)
        .map(|t| super::depots_ini(&t))
        .unwrap_or_default();
    let distant = depots
        .iter()
        .find(|(nom, _)| nom == "origin")
        .or_else(|| depots.first())
        .map(|(_, url)| sans_identifiants(url));
    let branche = lire_texte(&git.join("HEAD"), 4096).and_then(|t| {
        t.trim()
            .strip_prefix("ref:")
            .and_then(|r| r.trim().strip_prefix("refs/heads/"))
            .map(str::to_string)
    });
    DepotLu {
        chemin: depot.to_path_buf(),
        distant,
        branche,
    }
}

/// L'adresse sans identifiants : un jeton ou un mot de passe glissé dans
/// une adresse `https://` (`https://jeton@hote/…`) ne doit pas partir en
/// clair dans le manifeste. En `ssh://`, l'utilisateur reste (c'est souvent
/// `git`), seul un mot de passe part.
pub fn sans_identifiants(url: &str) -> String {
    let Some((schema, reste)) = url.split_once("://") else {
        // `git@hote:chemin` : pas de mot de passe possible.
        return url.to_string();
    };
    let fin_autorite = reste.find('/').unwrap_or(reste.len());
    let (autorite, chemin) = reste.split_at(fin_autorite);
    let Some((identifiants, hote)) = autorite.rsplit_once('@') else {
        return url.to_string();
    };
    let schema_bas = schema.to_ascii_lowercase();
    if schema_bas.starts_with("http") || schema_bas == "ftp" || schema_bas == "ftps" {
        return format!("{schema}://{hote}{chemin}");
    }
    let utilisateur = identifiants.split(':').next().unwrap_or_default();
    format!("{schema}://{utilisateur}@{hote}{chemin}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_jeton_dans_une_adresse_https_n_est_pas_garde() {
        assert_eq!(
            sans_identifiants("https://ana:jeton-secret@example.invalid/ana/a.git"),
            "https://example.invalid/ana/a.git"
        );
        assert_eq!(
            sans_identifiants("https://jeton-secret@example.invalid/ana/a.git"),
            "https://example.invalid/ana/a.git"
        );
    }

    #[test]
    fn en_ssh_l_utilisateur_reste_mais_pas_le_mot_de_passe() {
        assert_eq!(
            sans_identifiants("ssh://git:secret@example.invalid:22/ana/a.git"),
            "ssh://git@example.invalid:22/ana/a.git"
        );
        assert_eq!(
            sans_identifiants("ssh://git@example.invalid/ana/a.git"),
            "ssh://git@example.invalid/ana/a.git"
        );
    }

    #[test]
    fn une_adresse_sans_identifiants_reste_telle_quelle() {
        for url in [
            "git@example.invalid:ana/a.git",
            "https://example.invalid/ana/a.git",
            "https://example.invalid/chemin/avec@arobase.git",
            "/srv/depots/a.git",
        ] {
            assert_eq!(sans_identifiants(url), url);
        }
    }

    #[test]
    fn origin_est_prefere_et_la_branche_lue_dans_head() {
        let dossier = tempfile::tempdir().unwrap();
        let git = dossier.path().join(".git");
        fs::create_dir_all(&git).unwrap();
        fs::write(
            git.join("config"),
            "[core]\n\tbare = false\n[remote \"amont\"]\n\turl = https://example.invalid/amont/a.git\n\
             [remote \"origin\"]\n\turl = git@example.invalid:ana/a.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
        )
        .unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/travail\n").unwrap();

        let lu = lire_depot(dossier.path());
        assert_eq!(lu.distant.as_deref(), Some("git@example.invalid:ana/a.git"));
        assert_eq!(lu.branche.as_deref(), Some("travail"));
    }

    #[test]
    fn une_tete_detachee_n_a_pas_de_branche_et_un_depot_seul_pas_de_distant() {
        let dossier = tempfile::tempdir().unwrap();
        let git = dossier.path().join(".git");
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("config"), "[core]\n\tbare = false\n").unwrap();
        fs::write(
            git.join("HEAD"),
            "4b825dc642cb6eb9a060e54bf8d69288fbee4904\n",
        )
        .unwrap();

        let lu = lire_depot(dossier.path());
        assert_eq!(lu.distant, None);
        assert_eq!(lu.branche, None);
    }
}

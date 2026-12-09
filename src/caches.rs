//! Les caches présents sur le disque : les règles « régénérables », retrouvées
//! dans l'index du dernier scan (onglet Caches).
//!
//! Une règle peut désigner plusieurs dossiers : un motif avec `*`
//! (`$XDG_CONFIG_HOME/*/Cache`) en trouve un par application. On les cherche
//! dans l'index, sans toucher au disque.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use crate::index::Index;
use crate::index::lecture::{LigneDossier, Racine};
use crate::regles::motif::{JOKER, nom_correspond};
use crate::regles::{Regle, Regles};
use crate::risque::Risque;

/// Un dossier trouvé pour une règle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emplacement {
    pub chemin: PathBuf,
    pub dossier: LigneDossier,
}

/// Un cache : une règle et les dossiers qu'elle désigne sur ce disque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    pub regle: Regle,
    pub emplacements: Vec<Emplacement>,
}

impl Cache {
    /// La taille de tous ses dossiers, ce qu'ils contiennent compris.
    pub fn taille(&self) -> u64 {
        self.emplacements
            .iter()
            .map(|e| e.dossier.totaux.taille_disque)
            .sum()
    }

    /// La taille sans ce qui, dans ses dossiers, est listé à part par un
    /// autre cache de `caches` (AUDIT A-7) : `~/.cache` sans pip, Yarn,
    /// Firefox… Additionnées, les tailles propres donnent [`total`].
    pub fn taille_propre(&self, caches: &[Cache]) -> u64 {
        self.emplacements
            .iter()
            .map(|e| taille_propre(caches, e))
            .sum()
    }

    /// Ce qui, dans ses dossiers, est listé à part (0 : rien).
    pub fn liste_a_part(&self, caches: &[Cache]) -> u64 {
        self.taille() - self.taille_propre(caches)
    }
}

/// La taille d'un emplacement sans les emplacements listés qu'il contient
/// directement (ceux qui ne sont pas eux-mêmes dans un autre emplacement
/// contenu dans celui-ci).
pub fn taille_propre(caches: &[Cache], emplacement: &Emplacement) -> u64 {
    let tous: Vec<&Emplacement> = caches.iter().flat_map(|c| &c.emplacements).collect();
    let dedans =
        |e: &Emplacement, parent: &Path| e.chemin != parent && e.chemin.starts_with(parent);
    let directs: u64 = tous
        .iter()
        .filter(|e| dedans(e, &emplacement.chemin))
        .filter(|e| {
            !tous
                .iter()
                .any(|m| dedans(m, &emplacement.chemin) && dedans(e, &m.chemin))
        })
        .map(|e| e.dossier.totaux.taille_disque)
        .sum();
    emplacement
        .dossier
        .totaux
        .taille_disque
        .saturating_sub(directs)
}

/// Les caches présents dans l'index, groupés par famille (la plus lourde
/// d'abord), puis du plus gros au plus petit.
pub fn detecter(index: &Index, regles: &Regles) -> anyhow::Result<Vec<Cache>> {
    Ok(detecter_tout(index, regles)?.0)
}

/// Les caches (comme [`detecter`]) et les données d'applis
/// ([`REGLE_DONNEES_APPLIS`]), en un seul parcours de l'index.
pub fn detecter_tout(index: &Index, regles: &Regles) -> anyhow::Result<(Vec<Cache>, Vec<Cache>)> {
    let racines = index.racines()?;
    let mut arbre = Arbre::nouveau(index);
    let mut caches = trouver_avec(&mut arbre, &racines, regles, |r| {
        r.risque == Risque::Regenerable
    })?;
    trier(&mut caches);
    let donnees = trouver_avec(&mut arbre, &racines, regles, |r| {
        r.id == REGLE_DONNEES_APPLIS
    })?;
    Ok((caches, donnees))
}

/// Les dossiers de l'index désignés par les règles que `garder` retient,
/// là où c'est bien cette règle qui s'applique.
pub fn trouver(
    index: &Index,
    regles: &Regles,
    garder: impl Fn(&Regle) -> bool,
) -> anyhow::Result<Vec<Cache>> {
    let racines = index.racines()?;
    trouver_avec(&mut Arbre::nouveau(index), &racines, regles, garder)
}

fn trouver_avec(
    arbre: &mut Arbre,
    racines: &[Racine],
    regles: &Regles,
    garder: impl Fn(&Regle) -> bool,
) -> anyhow::Result<Vec<Cache>> {
    let mut caches = Vec::new();
    for regle in regles.iter().filter(|r| garder(r)) {
        let mut emplacements = Vec::new();
        for motif in regle.motifs() {
            for (chemin, dossier) in developper_avec(arbre, racines, motif.composants())? {
                // Seulement si c'est bien cette règle qui s'applique ici (une
                // règle protégée ou plus précise passe avant).
                let a_nous = regles
                    .pour(&chemin)
                    .is_some_and(|c| c.exacte && c.regle.id == regle.id);
                let deja = emplacements
                    .iter()
                    .any(|e: &Emplacement| e.chemin == chemin);
                if a_nous && !deja {
                    emplacements.push(Emplacement { chemin, dossier });
                }
            }
        }
        if !emplacements.is_empty() {
            emplacements.sort_by_key(|e| std::cmp::Reverse(e.dossier.totaux.taille_disque));
            caches.push(Cache {
                regle: regle.clone(),
                emplacements,
            });
        }
    }

    Ok(caches)
}

/// Range les caches : famille la plus lourde d'abord, puis plus gros cache.
fn trier(caches: &mut [Cache]) {
    // Poids de chaque famille, pour les ranger de la plus lourde à la plus légère.
    let tailles: Vec<u64> = caches.iter().map(|c| c.taille_propre(caches)).collect();
    let mut poids: HashMap<String, u64> = HashMap::new();
    for (cache, taille) in caches.iter().zip(&tailles) {
        *poids.entry(cache.regle.famille.clone()).or_default() += taille;
    }
    let propre: HashMap<String, u64> = caches
        .iter()
        .zip(&tailles)
        .map(|(c, t)| (c.regle.id.clone(), *t))
        .collect();
    // Famille la plus lourde d'abord (à poids égal, par nom), puis plus gros cache d'abord.
    caches.sort_by(|a, b| {
        let (fa, fb) = (&a.regle.famille, &b.regle.famille);
        poids[fb]
            .cmp(&poids[fa])
            .then(fa.cmp(fb))
            .then(propre[&b.regle.id].cmp(&propre[&a.regle.id]))
    });
}

/// La règle des données d'applis (bases des sites, espaces de travail) :
/// montrées à part dans la répartition d'un dossier (E2-7).
pub const REGLE_DONNEES_APPLIS: &str = "donnees-applis";

/// Le total récupérable, sans compter deux fois un dossier qui est dans un
/// autre (les miniatures sont dans `~/.cache`, lui-même listé).
pub fn total(caches: &[Cache]) -> u64 {
    let tous: Vec<&Emplacement> = caches.iter().flat_map(|c| &c.emplacements).collect();
    tous.iter()
        .filter(|e| {
            !tous
                .iter()
                .any(|autre| autre.chemin != e.chemin && e.chemin.starts_with(&autre.chemin))
        })
        .map(|e| e.dossier.totaux.taille_disque)
        .sum()
}

/// Le dossier de cet emplacement qui le contient dans la liste, s'il y en a un.
pub fn contenu_dans<'a>(caches: &'a [Cache], chemin: &Path) -> Option<&'a Path> {
    caches
        .iter()
        .flat_map(|c| &c.emplacements)
        .map(|e| e.chemin.as_path())
        .find(|autre| *autre != chemin && chemin.starts_with(autre))
}

/// Les sous-arbres de l'index déjà lus : une douzaine de motifs
/// `$XDG_CONFIG_HOME/**/…` parcourent le même `~/.config`, il n'est lu
/// qu'une fois.
pub(crate) struct Arbre<'a> {
    index: &'a Index,
    /// Pour un dossier (par son id) : tous les dossiers en dessous, avec
    /// leur chemin. `Rc` (*reference counted*) partage la même liste entre
    /// plusieurs motifs sans la recopier : cloner un `Rc` ne copie qu'un
    /// pointeur et augmente un compteur.
    sous_arbres: HashMap<i64, Rc<Vec<(PathBuf, LigneDossier)>>>,
    /// Les enfants directs des dossiers des sous-arbres déjà lus : les
    /// motifs sans `**` (`*/*/Cache`) n'interrogent plus l'index pour eux.
    enfants: HashMap<i64, Vec<LigneDossier>>,
}

impl<'a> Arbre<'a> {
    pub(crate) fn nouveau(index: &'a Index) -> Self {
        Self {
            index,
            sous_arbres: HashMap::new(),
            enfants: HashMap::new(),
        }
    }

    /// Les sous-dossiers directs, sans relire l'index s'ils sont connus.
    fn sous_dossiers(&mut self, id: i64) -> anyhow::Result<Vec<LigneDossier>> {
        match self.enfants.get(&id) {
            Some(enfants) => Ok(enfants.clone()),
            None => self.index.sous_dossiers(id),
        }
    }

    /// Tous les dossiers sous `dossier` (pas lui-même), lus une fois.
    fn sous_arbre(
        &mut self,
        chemin: &Path,
        dossier: &LigneDossier,
    ) -> anyhow::Result<Rc<Vec<(PathBuf, LigneDossier)>>> {
        if let Some(tous) = self.sous_arbres.get(&dossier.id) {
            return Ok(Rc::clone(tous));
        }
        // Les chemins se reconstruisent par les parents, en remontant
        // jusqu'à un dossier dont le chemin est déjà connu.
        let lignes = self.index.descendants(dossier.id)?;
        let parents: HashMap<i64, (i64, &std::ffi::OsStr)> = lignes
            .iter()
            .map(|(parent, d)| (d.id, (*parent, d.nom.as_os_str())))
            .collect();
        let mut chemins: HashMap<i64, PathBuf> = HashMap::new();
        chemins.insert(dossier.id, chemin.to_path_buf());
        let mut tous = Vec::with_capacity(lignes.len());
        for (_, sous) in &lignes {
            let mut a_faire = Vec::new();
            let mut id = sous.id;
            while !chemins.contains_key(&id) {
                let Some(&(parent, _)) = parents.get(&id) else {
                    break;
                };
                a_faire.push(id);
                id = parent;
            }
            while let Some(id) = a_faire.pop() {
                let (parent, nom) = parents[&id];
                if let Some(chemin) = chemins.get(&parent).map(|p| p.join(nom)) {
                    chemins.insert(id, chemin);
                }
            }
            if let Some(chemin) = chemins.get(&sous.id) {
                tous.push((chemin.clone(), sous.clone()));
            }
        }
        // Chaque dossier lu a ses enfants notés (une liste vide pour une
        // feuille, pour ne pas la redemander à l'index).
        self.enfants.entry(dossier.id).or_default();
        for (parent, sous) in &lignes {
            self.enfants.entry(sous.id).or_default();
            self.enfants.entry(*parent).or_default().push(sous.clone());
        }
        let tous = Rc::new(tous);
        self.sous_arbres.insert(dossier.id, Rc::clone(&tous));
        Ok(tous)
    }
}

/// Les dossiers de l'index qui correspondent à un motif.
///
/// On part de la partition dont le point de montage est le plus profond
/// préfixe du motif (`/home` plutôt que `/` pour `~/.cache`), puis on descend
/// composant par composant.
pub(crate) fn developper(
    index: &Index,
    racines: &[Racine],
    composants: &[OsString],
) -> anyhow::Result<Vec<(PathBuf, LigneDossier)>> {
    developper_avec(&mut Arbre::nouveau(index), racines, composants)
}

/// Comme [`developper`], en gardant les dossiers lus dans `arbre`.
pub(crate) fn developper_avec(
    arbre: &mut Arbre,
    racines: &[Racine],
    composants: &[OsString],
) -> anyhow::Result<Vec<(PathBuf, LigneDossier)>> {
    let depart = racines
        .iter()
        .filter_map(|r| {
            let noms: Vec<&std::ffi::OsStr> = r
                .chemin
                .components()
                .filter_map(|c| match c {
                    Component::Normal(n) => Some(n),
                    _ => None,
                })
                .collect();
            // Une partition montée sous le `**` n'est pas un point de départ :
            // on part de celle qui contient la partie fixe du motif.
            let fixes = composants
                .iter()
                .position(|c| c.as_os_str() == JOKER)
                .unwrap_or(composants.len());
            let correspond = noms.len() <= fixes
                && noms
                    .iter()
                    .zip(composants)
                    .all(|(nom, motif)| nom_correspond(motif, nom));
            correspond.then_some((r, noms.len()))
        })
        .max_by_key(|(_, profondeur)| *profondeur);
    let Some((racine, profondeur)) = depart else {
        return Ok(Vec::new());
    };
    descendre(
        arbre,
        vec![(racine.chemin.clone(), racine.dossier.clone())],
        &composants[profondeur..],
    )
}

/// Descend depuis `courants` en suivant les composants du motif. Un `**`
/// cherche la suite du motif à la fin du chemin de chaque dossier du
/// sous-arbre (lui compris) ; ce qui est dans un dossier déjà trouvé n'est
/// pas gardé.
fn descendre(
    arbre: &mut Arbre,
    mut courants: Vec<(PathBuf, LigneDossier)>,
    composants: &[OsString],
) -> anyhow::Result<Vec<(PathBuf, LigneDossier)>> {
    for (rang, motif) in composants.iter().enumerate() {
        if motif.as_os_str() == JOKER {
            let reste = &composants[rang + 1..];
            let mut trouves: Vec<(PathBuf, LigneDossier)> = Vec::new();
            for (depart, dossier) in &courants {
                let tous = arbre.sous_arbre(depart, dossier)?;
                let niveaux_depart = depart.iter().count();
                for (chemin, sous) in tous.iter() {
                    // Les derniers noms du chemin, lus à l'envers (`rev`)
                    // sans rien allouer, et tous sous le départ.
                    let correspond = reste
                        .iter()
                        .rev()
                        .zip(chemin.iter().rev())
                        .all(|(m, n)| nom_correspond(m, n));
                    if correspond && chemin.iter().count() >= niveaux_depart + reste.len() {
                        trouves.push((chemin.clone(), sous.clone()));
                    }
                }
            }
            // Le parcours va du haut vers le bas : un dossier trouvé à
            // l'intérieur d'un autre déjà trouvé est écarté.
            trouves.sort_by(|a, b| a.0.cmp(&b.0));
            let mut gardes: Vec<(PathBuf, LigneDossier)> = Vec::new();
            for (chemin, dossier) in trouves {
                if !gardes.last().is_some_and(|(g, _)| chemin.starts_with(g)) {
                    gardes.push((chemin, dossier));
                }
            }
            return Ok(gardes);
        }
        let mut suivants = Vec::new();
        for (chemin, dossier) in &courants {
            for sous in arbre.sous_dossiers(dossier.id)? {
                if nom_correspond(motif, &sous.nom) {
                    suivants.push((chemin.join(&sous.nom), sous));
                }
            }
        }
        courants = suivants;
        if courants.is_empty() {
            break;
        }
    }
    Ok(courants)
}

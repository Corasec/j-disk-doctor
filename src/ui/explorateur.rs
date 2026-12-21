//! L'Explorateur : naviguer dans l'index du dernier scan, dossier par dossier.
//!
//! Ce module ne dessine rien : il tient l'état (où on est, quelle ligne est
//! sélectionnée, quel tri) et lit l'index à la demande. Le dessin est dans
//! `vue_explorateur.rs`. On peut ainsi tester la navigation sans terminal.
//!
//! Le premier niveau liste les partitions scannées. S'il n'y en a qu'une, on
//! l'ouvre directement.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::index::Index;
use crate::index::lecture::LigneDossier;
use crate::panier::Identite;
use crate::panier::admissibilite::{Candidat, Refus};
use crate::regles::Regles;
use crate::scan::arbre::{Fichier, Totaux};

/// Une ligne du tableau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ligne {
    /// Une partition scannée (premier niveau).
    Partition {
        chemin: PathBuf,
        type_fs: String,
        dossier: LigneDossier,
    },
    Dossier(LigneDossier),
    /// Un gros fichier, enregistré un par un dans l'index.
    Fichier(Fichier),
    /// Les petits fichiers du dossier, résumés en une ligne (D-21).
    PetitsFichiers(Totaux),
}

impl Ligne {
    /// Le nom affiché.
    pub fn nom(&self) -> String {
        match self {
            Ligne::Partition { chemin, .. } => chemin.display().to_string(),
            // `to_string_lossy` : un nom non UTF-8 s'affiche avec des `�`,
            // mais le vrai nom (en octets) est conservé dans l'index.
            Ligne::Dossier(d) => d.nom.to_string_lossy().into_owned(),
            Ligne::Fichier(f) => f.nom.to_string_lossy().into_owned(),
            Ligne::PetitsFichiers(t) => crate::textes::t().petits_fichiers(t.fichiers),
        }
    }

    /// Taille occupée sur le disque.
    pub fn taille(&self) -> u64 {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => {
                dossier.totaux.taille_disque
            }
            Ligne::Fichier(f) => f.taille_disque,
            Ligne::PetitsFichiers(t) => t.taille_disque,
        }
    }

    /// Nombre de fichiers contenus (1 pour un fichier).
    pub fn fichiers(&self) -> u64 {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => dossier.totaux.fichiers,
            Ligne::Fichier(_) => 1,
            Ligne::PetitsFichiers(t) => t.fichiers,
        }
    }

    /// Date de modification la plus récente (0 si inconnue).
    pub fn recent(&self) -> i64 {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => dossier.plus_recent,
            Ligne::Fichier(f) => f.modifie,
            Ligne::PetitsFichiers(_) => 0,
        }
    }

    /// Peut-on entrer dedans ?
    pub fn est_ouvrable(&self) -> bool {
        matches!(self, Ligne::Partition { .. } | Ligne::Dossier(_))
    }

    /// Identité sur le disque au moment du scan (absente pour les petits fichiers).
    pub fn identite(&self) -> Option<Identite> {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => Some(Identite {
                peripherique: dossier.peripherique,
                inode: dossier.inode,
                naissance: dossier.naissance,
            }),
            Ligne::Fichier(f) => Some(Identite {
                peripherique: f.peripherique,
                inode: f.inode,
                naissance: f.naissance,
            }),
            Ligne::PetitsFichiers(_) => None,
        }
    }

    /// Le dossier a été exclu du scan (E1-9) : son contenu n'a pas été lu.
    pub fn est_exclu(&self) -> bool {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => dossier.exclu,
            _ => false,
        }
    }

    /// Instantané non monté (AUDIT P-3) : non parcouru, jamais au panier.
    pub fn est_instantane(&self) -> bool {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => dossier.instantane,
            _ => false,
        }
    }

    /// Le dossier n'a pas pu être lu entièrement (droits insuffisants).
    pub fn est_illisible(&self) -> bool {
        match self {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => dossier.illisible,
            _ => false,
        }
    }
}

/// L'ordre des lignes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tri {
    /// Du plus lourd au plus léger (par défaut : c'est ce qui compte ici).
    #[default]
    Taille,
    /// Ordre alphabétique, sans tenir compte des majuscules.
    Nom,
    /// Du plus de fichiers au moins.
    Fichiers,
    /// Du plus récemment modifié au plus ancien.
    Recent,
}

impl Tri {
    pub const TOUS: [Tri; 4] = [Tri::Taille, Tri::Nom, Tri::Fichiers, Tri::Recent];

    pub fn libelle(self) -> &'static str {
        crate::textes::t().tri(self)
    }

    pub fn suivant(self) -> Tri {
        let i = Tri::TOUS.iter().position(|&t| t == self).unwrap_or(0);
        Tri::TOUS[(i + 1) % Tri::TOUS.len()]
    }
}

/// Un dossier ouvert : de quoi le relire et y revenir.
#[derive(Debug, Clone)]
struct Niveau {
    dossier: LigneDossier,
    /// Chemin complet sur le disque.
    chemin: PathBuf,
    /// Texte du fil d'Ariane.
    libelle: String,
    /// Ligne sélectionnée dans le niveau parent au moment d'entrer, pour la
    /// resélectionner en remontant.
    selection_parent: usize,
}

/// La place de l'utilisateur dans l'Explorateur (voir [`Explorateur::place`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    ouverts: Vec<PathBuf>,
    selection: Option<PathBuf>,
}

/// L'état de l'Explorateur.
#[derive(Default)]
pub struct Explorateur {
    index: Option<Index>,
    /// Les dossiers ouverts, du premier niveau au dossier courant.
    pile: Vec<Niveau>,
    /// Les lignes du niveau courant, dans l'ordre affiché.
    pub lignes: Vec<Ligne>,
    pub selection: usize,
    /// Première ligne visible.
    pub defilement: usize,
    /// Nombre de lignes visibles (donné par la vue au dessin).
    pub hauteur: usize,
    pub tri: Tri,
    /// Mode détaillé (`d`) ou épuré.
    pub detaille: bool,
    /// Dernière erreur de lecture de l'index.
    pub erreur: Option<String>,
    /// Éléments mis à la corbeille depuis le scan : on ne les montre plus.
    masques: Vec<PathBuf>,
    /// Le contenu des dossiers du niveau courant déjà lus, par identifiant
    /// dans l'index, du plus gros au plus petit : la Treemap détaillée en
    /// montre un niveau de plus (E2-2) et se redessine souvent.
    ///
    /// `RefCell` : de la « mutabilité intérieure ». Le dessin n'a qu'un
    /// accès en lecture (`&self`) à l'Explorateur, mais doit pouvoir remplir
    /// ce cache ; `RefCell` vérifie à l'exécution, et non à la compilation,
    /// qu'on n'emprunte jamais le contenu en écriture pendant qu'il est lu.
    contenus: RefCell<HashMap<i64, Vec<Ligne>>>,
}

// `Index` contient une connexion SQLite qui ne sait pas s'afficher en
// `Debug` : on écrit donc cet affichage à la main, sans elle.
impl std::fmt::Debug for Explorateur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Explorateur")
            .field("charge", &self.index.is_some())
            .field("profondeur", &self.pile.len())
            .field("lignes", &self.lignes.len())
            .field("selection", &self.selection)
            .field("tri", &self.tri)
            .finish_non_exhaustive()
    }
}

impl Explorateur {
    /// Prend un index ouvert et affiche son premier niveau. Le tri et le mode
    /// choisis sont gardés.
    pub fn charger(&mut self, index: Index) {
        *self = Self {
            index: Some(index),
            tri: self.tri,
            detaille: self.detaille,
            ..Self::default()
        };
        self.relire();
        // Une seule partition : on l'ouvre tout de suite.
        if self.lignes.len() == 1 {
            self.ouvrir_selection();
        }
    }

    /// Un index est-il chargé ?
    pub fn est_charge(&self) -> bool {
        self.index.is_some()
    }

    /// Profondeur : 0 = liste des partitions.
    pub fn profondeur(&self) -> usize {
        self.pile.len()
    }

    /// Le fil d'Ariane : « Partitions », puis un libellé par dossier ouvert.
    pub fn fil(&self) -> Vec<String> {
        std::iter::once(crate::textes::t().partitions().to_string())
            .chain(self.pile.iter().map(|n| n.libelle.clone()))
            .collect()
    }

    /// La ligne sélectionnée.
    pub fn ligne_selectionnee(&self) -> Option<&Ligne> {
        self.lignes.get(self.selection)
    }

    /// Le dossier courant (`None` au niveau des partitions).
    pub fn dossier_courant(&self) -> Option<(&PathBuf, &LigneDossier)> {
        self.pile.last().map(|n| (&n.chemin, &n.dossier))
    }

    /// Chemin complet de la ligne sélectionnée sur le disque.
    pub fn chemin_selection(&self) -> Option<PathBuf> {
        self.chemin_de(self.ligne_selectionnee()?)
    }

    /// Chemin complet d'une ligne du niveau courant. Pour le résumé des
    /// petits fichiers, c'est le dossier courant qui les contient.
    pub fn chemin_de(&self, ligne: &Ligne) -> Option<PathBuf> {
        match ligne {
            Ligne::Partition { chemin, .. } => Some(chemin.clone()),
            Ligne::Dossier(d) => Some(self.pile.last()?.chemin.join(&d.nom)),
            Ligne::Fichier(f) => Some(self.pile.last()?.chemin.join(&f.nom)),
            Ligne::PetitsFichiers(_) => self.pile.last().map(|n| n.chemin.clone()),
        }
    }

    /// Le contenu du dossier d'une ligne du niveau courant (partition ou
    /// dossier), du plus gros au plus petit, passé à `f`. Lu dans l'index
    /// la première fois, puis gardé jusqu'au prochain changement de niveau.
    /// `None` pour un fichier, ou si l'index ne se lit pas.
    ///
    /// Une fonction plutôt qu'une liste renvoyée : le contenu reste dans le
    /// cache, sans copie, le temps que `f` s'en serve.
    pub fn avec_contenu<R>(&self, ligne: &Ligne, f: impl FnOnce(&[Ligne]) -> R) -> Option<R> {
        let dossier = match ligne {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => dossier,
            _ => return None,
        };
        if !self.contenus.borrow().contains_key(&dossier.id) {
            let chemin = self.chemin_de(ligne)?;
            let mut lignes = lire_dossier(self.index.as_ref()?, dossier).ok()?;
            lignes.retain(|l| {
                chemin_enfant(&chemin, l)
                    .is_none_or(|c| !self.masques.iter().any(|m| c.starts_with(m)))
            });
            trier(&mut lignes, Tri::Taille);
            self.contenus.borrow_mut().insert(dossier.id, lignes);
        }
        let contenus = self.contenus.borrow();
        contenus.get(&dossier.id).map(|lignes| f(lignes))
    }

    /// Choisit, dans le niveau courant, la ligne de même sorte et de même
    /// nom que `cible` (après un clic sur un sous-bloc de la Treemap).
    pub fn choisir_comme(&mut self, cible: &Ligne) {
        let sorte = std::mem::discriminant(cible);
        let nom = cible.nom();
        if let Some(i) = self
            .lignes
            .iter()
            .position(|l| std::mem::discriminant(l) == sorte && l.nom() == nom)
        {
            self.selectionner(i);
        }
    }

    /// Les dépôts git qui partiraient avec cette ligne. Une ligne `.git`
    /// elle-même : c'est le dépôt du dossier courant.
    /// L'index chargé, pour les autres onglets.
    pub fn index(&self) -> Option<&Index> {
        self.index.as_ref()
    }

    /// Ce que cette ligne proposerait au panier.
    pub fn candidat(&self, ligne: &Ligne) -> Option<Candidat> {
        // Un dossier exclu : son contenu est inconnu, il ne peut pas aller
        // au panier.
        if ligne.est_exclu() {
            return None;
        }
        let id_dossier = match ligne {
            Ligne::Partition { dossier, .. } | Ligne::Dossier(dossier) => Some(dossier.id),
            Ligne::Fichier(_) | Ligne::PetitsFichiers(_) => None,
        };
        Some(Candidat {
            chemin: self.chemin_de(ligne)?,
            identite: ligne.identite(),
            taille: ligne.taille(),
            est_dossier: ligne.est_ouvrable(),
            id_dossier,
            est_partition: matches!(ligne, Ligne::Partition { .. }),
            est_petits_fichiers: matches!(ligne, Ligne::PetitsFichiers(_)),
        })
    }

    /// Le refus qui se décide sans toucher au disque (règles, type de ligne).
    pub fn refus_immediat(&self, ligne: &Ligne, regles: &Regles) -> Option<Refus> {
        self.candidat(ligne)?.refus_immediat(regles)
    }

    /// Taille totale du niveau courant (pour les proportions).
    pub fn taille_totale(&self) -> u64 {
        self.lignes.iter().map(Ligne::taille).sum()
    }

    // --- Navigation ---------------------------------------------------------

    /// Entre dans la ligne sélectionnée, si c'est un dossier ou une partition.
    pub fn ouvrir_selection(&mut self) {
        let Some(ligne) = self.ligne_selectionnee().cloned() else {
            return;
        };
        let niveau = match ligne {
            Ligne::Partition {
                chemin, dossier, ..
            } => Niveau {
                libelle: chemin.display().to_string(),
                chemin,
                dossier,
                selection_parent: self.selection,
            },
            Ligne::Dossier(dossier) => {
                let Some(parent) = self.pile.last() else {
                    return;
                };
                Niveau {
                    libelle: dossier.nom.to_string_lossy().into_owned(),
                    chemin: parent.chemin.join(&dossier.nom),
                    dossier,
                    selection_parent: self.selection,
                }
            }
            Ligne::Fichier(_) | Ligne::PetitsFichiers(_) => return,
        };
        self.pile.push(niveau);
        self.selection = 0;
        self.defilement = 0;
        self.relire();
    }

    /// Remonte d'un niveau ; le dossier d'où l'on vient est resélectionné.
    pub fn remonter(&mut self) {
        // `pop` retire et renvoie le dernier élément de la pile.
        if let Some(niveau) = self.pile.pop() {
            self.relire();
            self.selection = niveau
                .selection_parent
                .min(self.lignes.len().saturating_sub(1));
            self.assurer_visible();
        }
    }

    /// Remonte jusqu'à garder `profondeur` dossiers ouverts (clic sur le fil d'Ariane).
    pub fn aller_a(&mut self, profondeur: usize) {
        if profondeur >= self.pile.len() {
            return;
        }
        // On remonte d'un coup : seule la sélection du dernier niveau retiré compte.
        let selection = self.pile[profondeur].selection_parent;
        self.pile.truncate(profondeur);
        self.relire();
        self.selection = selection.min(self.lignes.len().saturating_sub(1));
        self.assurer_visible();
    }

    /// Déplace la sélection de `delta` lignes (négatif = vers le haut).
    pub fn deplacer(&mut self, delta: isize) {
        let dernier = self.lignes.len().saturating_sub(1);
        self.selection = self.selection.saturating_add_signed(delta).min(dernier);
        self.assurer_visible();
    }

    pub fn aller_au_debut(&mut self) {
        self.selection = 0;
        self.assurer_visible();
    }

    pub fn aller_a_la_fin(&mut self) {
        self.selection = self.lignes.len().saturating_sub(1);
        self.assurer_visible();
    }

    /// Sélectionne une ligne précise (clic).
    pub fn selectionner(&mut self, ligne: usize) {
        if ligne < self.lignes.len() {
            self.selection = ligne;
            self.assurer_visible();
        }
    }

    /// Change le tri. La ligne sélectionnée reste sélectionnée.
    pub fn trier_par(&mut self, tri: Tri) {
        let selection = self.ligne_selectionnee().cloned();
        self.tri = tri;
        trier(&mut self.lignes, tri);
        if let Some(selection) = selection {
            self.selection = self
                .lignes
                .iter()
                .position(|l| *l == selection)
                .unwrap_or(0);
        }
        self.assurer_visible();
    }

    /// Ne plus montrer ces éléments (partis à la corbeille). Les tailles des
    /// dossiers parents, elles, restent celles du scan.
    pub fn masquer(&mut self, chemins: Vec<PathBuf>) {
        if chemins.is_empty() {
            return;
        }
        self.masques.extend(chemins);
        self.relire();
        self.assurer_visible();
    }

    /// Montrer de nouveau `chemin` (restauré depuis la corbeille) et ce qu'il
    /// contient : sans cela, il resterait masqué partout jusqu'à la relance
    /// (AUDIT A-5). Les autres onglets reprennent les masques d'ici à chaque
    /// rechargement de l'index.
    pub fn demasquer(&mut self, chemin: &Path) {
        let avant = self.masques.len();
        self.masques.retain(|m| !m.starts_with(chemin));
        if self.masques.len() != avant {
            self.relire();
            self.assurer_visible();
        }
    }

    /// Les éléments masqués (partis à la corbeille depuis le scan).
    pub fn masques(&self) -> &[PathBuf] {
        &self.masques
    }

    /// Où en est l'utilisateur : les dossiers ouverts et la ligne choisie,
    /// pour la retrouver après un rechargement de l'index.
    pub fn place(&self) -> Place {
        Place {
            ouverts: self.pile.iter().map(|n| n.chemin.clone()).collect(),
            selection: self.chemin_selection(),
        }
    }

    /// Rouvre les dossiers d'une [`Place`] (aussi loin qu'ils existent encore
    /// dans l'index) et resélectionne sa ligne si elle y est toujours.
    pub fn retrouver_place(&mut self, place: &Place) {
        for (profondeur, chemin) in place.ouverts.iter().enumerate() {
            if self
                .pile
                .get(profondeur)
                .is_some_and(|n| &n.chemin == chemin)
            {
                continue; // déjà ouvert (une seule partition s'ouvre seule)
            }
            self.pile.truncate(profondeur);
            self.relire();
            let Some(i) = self.position_de(chemin) else {
                break;
            };
            self.selection = i;
            self.ouvrir_selection();
        }
        if let Some(i) = place.selection.as_ref().and_then(|c| self.position_de(c)) {
            self.selection = i;
        }
        self.assurer_visible();
    }

    /// La ligne du niveau courant qui désigne ce chemin.
    fn position_de(&self, chemin: &Path) -> Option<usize> {
        self.lignes.iter().position(|l| {
            !matches!(l, Ligne::PetitsFichiers(_)) && self.chemin_de(l).as_deref() == Some(chemin)
        })
    }

    pub fn basculer_details(&mut self) {
        self.detaille = !self.detaille;
    }

    /// Fait défiler pour que la ligne sélectionnée soit visible.
    pub fn assurer_visible(&mut self) {
        let hauteur = self.hauteur.max(1);
        if self.selection < self.defilement {
            self.defilement = self.selection;
        } else if self.selection >= self.defilement + hauteur {
            self.defilement = self.selection + 1 - hauteur;
        }
        // Pas de vide en bas de liste quand on peut l'éviter.
        let max = self.lignes.len().saturating_sub(hauteur);
        self.defilement = self.defilement.min(max);
    }

    /// Relit dans l'index les lignes du niveau courant.
    fn relire(&mut self) {
        // `get_mut` : avec `&mut self`, pas besoin de vérifier les emprunts.
        self.contenus.get_mut().clear();
        let Some(index) = &self.index else { return };
        let resultat = match self.pile.last() {
            None => lire_partitions(index),
            Some(niveau) => lire_dossier(index, &niveau.dossier),
        };
        match resultat {
            Ok(mut lignes) => {
                // `is_none_or` : vrai si `None`, sinon le test sur la valeur.
                lignes.retain(|l| {
                    self.chemin_de(l)
                        .is_none_or(|c| !self.masques.iter().any(|m| c.starts_with(m)))
                });
                trier(&mut lignes, self.tri);
                self.lignes = lignes;
                self.erreur = None;
            }
            Err(erreur) => {
                self.lignes.clear();
                self.erreur = Some(
                    crate::textes::t().lecture_index_impossible(&crate::erreur::chaine(&erreur)),
                );
            }
        }
        self.selection = self.selection.min(self.lignes.len().saturating_sub(1));
    }
}

/// Le chemin d'une ligne contenue dans le dossier `parent` ; pour le
/// résumé des petits fichiers, le dossier lui-même.
pub fn chemin_enfant(parent: &Path, ligne: &Ligne) -> Option<PathBuf> {
    match ligne {
        Ligne::Partition { chemin, .. } => Some(chemin.clone()),
        Ligne::Dossier(d) => Some(parent.join(&d.nom)),
        Ligne::Fichier(f) => Some(parent.join(&f.nom)),
        Ligne::PetitsFichiers(_) => Some(parent.to_path_buf()),
    }
}

fn lire_partitions(index: &Index) -> anyhow::Result<Vec<Ligne>> {
    Ok(index
        .racines()?
        .into_iter()
        .map(|r| Ligne::Partition {
            chemin: r.chemin,
            type_fs: r.type_fs,
            dossier: r.dossier,
        })
        .collect())
}

fn lire_dossier(index: &Index, dossier: &LigneDossier) -> anyhow::Result<Vec<Ligne>> {
    let mut lignes: Vec<Ligne> = index
        .sous_dossiers(dossier.id)?
        .into_iter()
        .map(Ligne::Dossier)
        .collect();
    lignes.extend(
        index
            .gros_fichiers(dossier.id)?
            .into_iter()
            .map(Ligne::Fichier),
    );
    if dossier.petits_fichiers.fichiers > 0 {
        lignes.push(Ligne::PetitsFichiers(dossier.petits_fichiers));
    }
    Ok(lignes)
}

/// Trie les lignes. Le résumé des petits fichiers reste toujours en dernier.
fn trier(lignes: &mut [Ligne], tri: Tri) {
    // `sort_by_key` avec un tuple : on compare d'abord le premier élément,
    // puis le suivant en cas d'égalité. `Reverse` inverse l'ordre (décroissant).
    // Le tri est « stable » : à égalité parfaite, l'ordre précédent est gardé.
    // `sort_by_cached_key` calcule la clé une seule fois par ligne (le nom en
    // minuscules demande une copie du texte : inutile de la refaire à chaque comparaison).
    lignes.sort_by_cached_key(|l| {
        let dernier = matches!(l, Ligne::PetitsFichiers(_));
        let nom = l.nom().to_lowercase();
        match tri {
            Tri::Taille => (dernier, Reverse(l.taille()), 0, String::new()),
            Tri::Nom => (dernier, Reverse(0), 0, nom),
            Tri::Fichiers => (dernier, Reverse(l.fichiers()), 0, nom),
            Tri::Recent => (dernier, Reverse(0), -l.recent(), nom),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn dossier(nom: &str, taille: u64, fichiers: u64, recent: i64) -> Ligne {
        Ligne::Dossier(LigneDossier {
            id: 0,
            nom: OsString::from(nom),
            totaux: Totaux {
                fichiers,
                dossiers: 0,
                taille_apparente: taille,
                taille_disque: taille,
            },
            petits_fichiers: Totaux::default(),
            plus_recent: recent,
            illisible: false,
            peripherique: 0,
            inode: 0,
            naissance: None,
            reperes: Default::default(),
            exclu: false,
            instantane: false,
        })
    }

    fn noms(lignes: &[Ligne]) -> Vec<String> {
        lignes.iter().map(Ligne::nom).collect()
    }

    fn exemple() -> Vec<Ligne> {
        vec![
            Ligne::PetitsFichiers(Totaux {
                fichiers: 3,
                taille_disque: 999_999,
                ..Totaux::default()
            }),
            dossier("beta", 10, 300, 50),
            dossier("Alpha", 30, 100, 10),
            dossier("gamma", 20, 200, 90),
        ]
    }

    #[test]
    fn le_tri_par_taille_met_le_plus_lourd_en_premier() {
        let mut lignes = exemple();
        trier(&mut lignes, Tri::Taille);
        assert_eq!(noms(&lignes)[..3], ["Alpha", "gamma", "beta"]);
    }

    #[test]
    fn le_tri_par_nom_ignore_les_majuscules() {
        let mut lignes = exemple();
        trier(&mut lignes, Tri::Nom);
        assert_eq!(noms(&lignes)[..3], ["Alpha", "beta", "gamma"]);
    }

    #[test]
    fn le_tri_par_fichiers_et_par_date() {
        let mut lignes = exemple();
        trier(&mut lignes, Tri::Fichiers);
        assert_eq!(noms(&lignes)[..3], ["beta", "gamma", "Alpha"]);
        trier(&mut lignes, Tri::Recent);
        assert_eq!(noms(&lignes)[..3], ["gamma", "beta", "Alpha"]);
    }

    #[test]
    fn les_petits_fichiers_restent_en_dernier_quel_que_soit_le_tri() {
        for tri in Tri::TOUS {
            let mut lignes = exemple();
            trier(&mut lignes, tri);
            assert!(
                matches!(lignes.last(), Some(Ligne::PetitsFichiers(_))),
                "tri {tri:?}"
            );
        }
    }

    #[test]
    fn le_nom_des_petits_fichiers_s_accorde() {
        let un = Ligne::PetitsFichiers(Totaux {
            fichiers: 1,
            ..Totaux::default()
        });
        assert_eq!(un.nom(), "(1 petit fichier)");
        assert_eq!(exemple()[0].nom(), "(3 petits fichiers)");
    }

    #[test]
    fn le_tri_suivant_fait_le_tour() {
        let mut tri = Tri::Taille;
        for _ in 0..Tri::TOUS.len() {
            tri = tri.suivant();
        }
        assert_eq!(tri, Tri::Taille);
    }

    #[test]
    fn la_selection_reste_visible_en_descendant() {
        let mut ex = Explorateur {
            lignes: (0..50).map(|i| dossier(&i.to_string(), 1, 1, 0)).collect(),
            hauteur: 10,
            ..Explorateur::default()
        };

        ex.deplacer(15);
        assert_eq!(ex.selection, 15);
        assert_eq!(ex.defilement, 6, "la ligne 15 est la dernière visible");

        ex.deplacer(-100);
        assert_eq!((ex.selection, ex.defilement), (0, 0));

        ex.aller_a_la_fin();
        assert_eq!((ex.selection, ex.defilement), (49, 40));
    }

    #[test]
    fn deplacer_dans_une_liste_vide_ne_plante_pas() {
        let mut ex = Explorateur::default();
        ex.deplacer(5);
        ex.ouvrir_selection();
        ex.remonter();
        assert_eq!(ex.selection, 0);
    }
}

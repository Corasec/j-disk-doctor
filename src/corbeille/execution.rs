//! Exécuter le panier : chaque élément, l'un après l'autre, puis le journal.

use std::path::PathBuf;

use super::vidage::{self, Bilan};
use super::{Blocage, Contexte, emplacement, mettre};
use crate::journal::{Entree, Journal, Resultat};
use crate::panier::Element;

/// Ce qu'est devenu un élément.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub element: Element,
    /// `Ok` : là où il est dans la corbeille ; `Err` : pourquoi il est resté.
    pub resultat: Result<PathBuf, Blocage>,
}

/// Le compte rendu d'une exécution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompteRendu {
    pub issues: Vec<Issue>,
    /// Une écriture du journal a échoué (les actions, elles, sont faites).
    pub erreur_journal: Option<String>,
}

impl CompteRendu {
    pub fn reussis(&self) -> impl Iterator<Item = &Issue> {
        self.issues.iter().filter(|i| i.resultat.is_ok())
    }

    pub fn taille_deplacee(&self) -> u64 {
        self.reussis().map(|i| i.element.taille).sum()
    }

    pub fn nombre_bloques(&self) -> usize {
        self.issues.iter().filter(|i| i.resultat.is_err()).count()
    }
}

/// Met chaque élément à la corbeille et note le résultat dans le journal.
/// Un élément bloqué n'empêche pas les suivants.
pub fn executer(elements: &[Element], ctx: &Contexte, journal: &Journal) -> CompteRendu {
    let mut compte_rendu = CompteRendu::default();
    for element in elements {
        let resultat = mettre(element, ctx);
        let entree = Entree {
            date: crate::format::maintenant(),
            action: "corbeille".into(),
            chemin: element.chemin.clone(),
            taille: element.taille,
            reinstaller: element.reinstaller.clone(),
            commande: None,
            resultat: match &resultat {
                Ok(destination) => Resultat::Fait {
                    destination: Some(destination.clone()),
                },
                Err(blocage) => Resultat::Refuse {
                    raison: blocage.explication(),
                },
            },
        };
        if let Err(erreur) = journal.noter(&entree) {
            compte_rendu.erreur_journal = Some(crate::erreur::chaine(&erreur));
        }
        compte_rendu.issues.push(Issue {
            element: element.clone(),
            resultat,
        });
    }
    compte_rendu
}

/// Ce que donnerait l'exécution (E4-8) : pour chaque élément, la corbeille
/// qui le recevrait, ou ce qui le laisserait en place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Simulation {
    pub issues: Vec<(Element, Result<super::emplacement::Prevue, Blocage>)>,
}

impl Simulation {
    /// Les éléments qui partiraient.
    pub fn partiraient(&self) -> impl Iterator<Item = &Element> {
        self.issues
            .iter()
            .filter(|(_, r)| r.is_ok())
            .map(|(e, _)| e)
    }

    pub fn taille(&self) -> u64 {
        self.partiraient().map(|e| e.taille).sum()
    }

    pub fn nombre_bloques(&self) -> usize {
        self.issues.iter().filter(|(_, r)| r.is_err()).count()
    }
}

/// Simule [`executer`] : les mêmes vérifications, sans rien déplacer, sans
/// rien créer ni noter au journal.
pub fn simuler(elements: &[Element], ctx: &Contexte) -> Simulation {
    Simulation {
        issues: elements
            .iter()
            .map(|e| (e.clone(), super::simuler(e, ctx)))
            .collect(),
    }
}

/// Blocs du panier partagés avec autre chose (AUDIT P-1) : un instantané
/// btrfs (snapper, Timeshift) ou APFS, une copie reflink. Ils ne seront
/// peut-être pas libérés, même une fois la corbeille vidée.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BilanPartage {
    /// Octets partagés, tous éléments réunis.
    pub partages: u64,
    /// Éléments dont le partage n'a pas pu être vérifié (ZFS, trop gros,
    /// illisible).
    pub non_verifies: usize,
}

impl BilanPartage {
    /// Rien à dire : tout sera libéré, comme annoncé.
    pub fn est_vide(&self) -> bool {
        self.partages == 0 && self.non_verifies == 0
    }
}

/// Mesure la part partagée de chaque élément du panier, dans les bornes
/// données (lent sur un gros dossier btrfs : à lancer hors du fil de
/// l'interface).
pub fn partage_du_panier(elements: &[Element], bornes: crate::partage::Bornes) -> BilanPartage {
    use crate::partage::{Part, part_partagee};
    let mut bilan = BilanPartage::default();
    for element in elements {
        match part_partagee(&element.chemin, bornes) {
            Part::Aucune => {}
            // Jamais plus que la taille annoncée pour l'élément.
            Part::Partagee(octets) => bilan.partages += octets.min(element.taille),
            Part::NonVerifiee => bilan.non_verifies += 1,
        }
    }
    bilan
}

/// Ce qu'a donné « Libérer l'espace maintenant ».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Liberation {
    /// Chaque élément et ce qu'il a rendu, ou pourquoi il est resté dans la corbeille.
    pub issues: Vec<(Element, Result<Bilan, String>)>,
    pub erreur_journal: Option<String>,
}

impl Liberation {
    /// Le total rendu au disque.
    pub fn total(&self) -> Bilan {
        let mut total = Bilan::default();
        for bilan in self.issues.iter().filter_map(|(_, r)| r.as_ref().ok()) {
            total += *bilan;
        }
        total
    }

    pub fn nombre_echecs(&self) -> usize {
        self.issues.iter().filter(|(_, r)| r.is_err()).count()
    }
}

/// Supprime définitivement de la corbeille **les seuls éléments que cette
/// exécution y a mis** (D-12), jamais le reste de la corbeille.
pub fn liberer(compte_rendu: &CompteRendu, journal: &Journal) -> Liberation {
    let mut liberation = Liberation::default();
    for issue in &compte_rendu.issues {
        let Ok(destination) = &issue.resultat else {
            continue;
        };
        let resultat = supprimer_de_la_corbeille(destination, issue);
        let entree = Entree {
            date: crate::format::maintenant(),
            action: "suppression".into(),
            chemin: issue.element.chemin.clone(),
            taille: issue.element.taille,
            reinstaller: issue.element.reinstaller.clone(),
            commande: None,
            resultat: match &resultat {
                Ok(_) => Resultat::Fait { destination: None },
                Err(raison) => Resultat::Refuse {
                    raison: raison.clone(),
                },
            },
        };
        if let Err(erreur) = journal.noter(&entree) {
            liberation.erreur_journal = Some(crate::erreur::chaine(&erreur));
        }
        liberation.issues.push((issue.element.clone(), resultat));
    }
    liberation
}

/// `destination` est `<corbeille>/files/<nom>` (macOS : `<corbeille>/<nom>`) :
/// on retrouve la corbeille et le nom.
fn supprimer_de_la_corbeille(
    destination: &std::path::Path,
    issue: &Issue,
) -> Result<Bilan, String> {
    let (Some(nom), Some(dossier)) = (
        destination.file_name(),
        emplacement::dossier_de_ici(destination),
    ) else {
        return Err(crate::textes::t().emplacement_corbeille_inconnu().into());
    };
    let corbeille =
        emplacement::ouvrir_existante(dossier, None).map_err(|e| crate::erreur::chaine(&e))?;
    vidage::supprimer(&corbeille, nom, Some(issue.element.identite))
}

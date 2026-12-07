//! Exécuter le panier : chaque élément, l'un après l'autre, puis le journal.

use std::path::PathBuf;

use super::{Blocage, Contexte, mettre};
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
            resultat: match &resultat {
                Ok(destination) => Resultat::Fait {
                    destination: destination.clone(),
                },
                Err(blocage) => Resultat::Refuse {
                    raison: blocage.explication(),
                },
            },
        };
        if let Err(erreur) = journal.noter(&entree) {
            compte_rendu.erreur_journal = Some(format!("{erreur:#}"));
        }
        compte_rendu.issues.push(Issue {
            element: element.clone(),
            resultat,
        });
    }
    compte_rendu
}

//! Les dossiers exclus des scans (E1-9, D-38) : **jamais parcourus**, ils
//! n'entrent pas dans l'index (vitesse, vie privée, disque de sauvegarde).
//!
//! À ne pas confondre avec une règle « protégé » : un dossier protégé est
//! parcouru et compté, mais jamais proposé au nettoyage.
//!
//! Les chemins s'écrivent comme dans les règles : `~/Archives`,
//! `/mnt/sauvegardes`, `$XDG_DATA_HOME/Steam`, avec des `*` dans un nom
//! (`~/VMs/*/disques`). Un chemin exclu exclut tout ce qu'il contient.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use crate::regles::Environnement;
use crate::regles::motif::{Motif, nom_correspond};

/// Les exclusions, prêtes à être vérifiées pendant le parcours.
#[derive(Debug, Clone, Default)]
pub struct Exclusions {
    /// Les chemins sans `*` : une recherche en table, quasi gratuite.
    exactes: HashSet<PathBuf>,
    /// Les chemins avec `*`, et leur nombre de composants.
    motifs: Vec<(Motif, usize)>,
    /// Les entrées refusées, une phrase chacune.
    pub refusees: Vec<String>,
}

impl Exclusions {
    /// Résout les chemins écrits par l'utilisateur. Un chemin invalide, `/`
    /// ou le dossier personnel entier sont refusés (ils videraient le scan
    /// sans qu'on comprenne pourquoi) ; les autres sont gardés.
    pub fn depuis(textes: &[String], env: &Environnement) -> Self {
        let mut exclusions = Self::default();
        for texte in textes {
            let motif = match Motif::analyser(texte.trim(), env) {
                Ok(motif) => motif,
                Err(raison) => {
                    exclusions
                        .refusees
                        .push(crate::textes::t().exclusion_refusee(&raison));
                    continue;
                }
            };
            let composants = motif.composants();
            if composants
                .iter()
                .any(|c| c.as_encoded_bytes().contains(&b'*'))
            {
                let profondeur = motif.profondeur();
                exclusions.motifs.push((motif, profondeur));
                continue;
            }
            let chemin: PathBuf = Path::new("/").join(composants.iter().collect::<PathBuf>());
            if chemin == env.home {
                exclusions
                    .refusees
                    .push(crate::textes::t().exclusion_du_dossier_personnel(texte));
                continue;
            }
            exclusions.exactes.insert(chemin);
        }
        exclusions
    }

    pub fn est_vide(&self) -> bool {
        self.exactes.is_empty() && self.motifs.is_empty()
    }

    /// Ce dossier est-il exclu ? On ne pose la question que pour un dossier
    /// qu'on s'apprête à parcourir : ses ancêtres, eux, ne sont pas exclus.
    pub fn exclut(&self, chemin: &Path) -> bool {
        if self.exactes.contains(chemin) {
            return true;
        }
        if self.motifs.is_empty() {
            return false;
        }
        // D'abord le dernier nom, comparé au dernier élément du motif : la
        // plupart des dossiers s'arrêtent là, sans rien allouer. Ensuite
        // seulement la profondeur, puis le chemin entier.
        let Some(nom) = chemin.file_name() else {
            return false;
        };
        self.motifs.iter().any(|(motif, p)| {
            motif
                .composants()
                .last()
                .is_some_and(|dernier| nom_correspond(dernier, nom))
                // Avec `**`, la profondeur varie : seul le chemin entier compte.
                && (motif.a_joker()
                    || chemin
                        .components()
                        .filter(|c| matches!(c, Component::Normal(_)))
                        .count()
                        == *p)
                && motif.couvre(chemin) == Some(true)
        })
    }

    /// Ce dossier est-il dans un dossier exclu (ou exclu lui-même) ? Pour
    /// les racines d'un scan : une partition exclue n'est pas parcourue.
    pub fn couvre(&self, chemin: &Path) -> bool {
        chemin.ancestors().any(|a| self.exclut(a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Environnement {
        Environnement::depuis(Path::new("/home/ana"), |_| None)
    }

    fn exclusions(textes: &[&str]) -> Exclusions {
        let textes: Vec<String> = textes.iter().map(|t| t.to_string()).collect();
        Exclusions::depuis(&textes, &env())
    }

    #[test]
    fn un_chemin_exact_exclut_ce_dossier_seulement() {
        // Préparer
        let e = exclusions(&["~/Archives", "/mnt/sauvegardes"]);

        // Vérifier
        assert!(e.exclut(Path::new("/home/ana/Archives")));
        assert!(e.exclut(Path::new("/mnt/sauvegardes")));
        assert!(!e.exclut(Path::new("/home/ana")));
        assert!(!e.exclut(Path::new("/home/ana/Archives-2")));
        assert!(e.refusees.is_empty());
    }

    #[test]
    fn un_motif_avec_etoile_exclut_les_dossiers_de_sa_profondeur() {
        // Préparer
        let e = exclusions(&["~/VMs/*/disques", "$XDG_DATA_HOME/Steam"]);

        // Vérifier
        assert!(e.exclut(Path::new("/home/ana/VMs/debian/disques")));
        assert!(!e.exclut(Path::new("/home/ana/VMs/debian")));
        assert!(!e.exclut(Path::new("/home/ana/VMs/debian/disques/a")));
        assert!(e.exclut(Path::new("/home/ana/.local/share/Steam")));
    }

    #[test]
    fn la_racine_le_dossier_personnel_et_un_chemin_relatif_sont_refuses() {
        // Préparer
        let e = exclusions(&[
            "/",
            "~",
            "~/",
            "Documents",
            "$HOME/x",
            "~/a/../b",
            "~/garde",
        ]);

        // Vérifier : six refus, la dernière est gardée.
        assert_eq!(e.refusees.len(), 6, "{:?}", e.refusees);
        assert!(
            e.refusees[1].contains("dossier personnel"),
            "{:?}",
            e.refusees
        );
        assert!(e.exclut(Path::new("/home/ana/garde")));
    }

    #[test]
    fn une_racine_dans_un_dossier_exclu_est_couverte() {
        // Préparer
        let e = exclusions(&["/mnt"]);

        // Vérifier
        assert!(e.couvre(Path::new("/mnt/disque")));
        assert!(e.couvre(Path::new("/mnt")));
        assert!(!e.couvre(Path::new("/")));
    }

    #[test]
    fn une_exclusion_refusee_le_dit_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let e = exclusions(&["~", "~/../x"]);
        assert_eq!(
            e.refusees,
            [
                "exclusion refused: \"~\" is the whole home folder",
                "exclusion refused: \"~/../x\": \"..\" is not allowed in a path",
            ]
        );
    }
}

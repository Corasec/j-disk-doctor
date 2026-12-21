//! Le panier : ce que l'utilisateur a choisi d'enlever, avant revue et
//! confirmation (principe 1 de docs/SCOPE.md).
//!
//! Le panier vit en mémoire pour la session (D-27) : il est vidé en quittant.
//! Il ne touche jamais au disque : c'est `crate::corbeille` qui déplace.
//!
//! - `admissibilite` : ce qui peut entrer dans le panier, et sinon pourquoi.

pub mod admissibilite;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::doublons::presque::Verification;

use crate::risque::Risque;

/// L'identité d'un fichier ou dossier sur le disque : numéro du système de
/// fichiers et inode. Un autre élément mis à la même place en aurait une autre.
///
/// Un numéro d'inode libéré peut pourtant être redonné à un nouveau fichier
/// (E4-17) : la **date de naissance** (`btime`), quand le système de
/// fichiers la donne, est revérifiée elle aussi avant d'agir (S-4,
/// `corbeille::verifier`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Identite {
    pub peripherique: u64,
    pub inode: u64,
    /// Date de naissance, en nanosecondes depuis le 1er janvier 1970 ;
    /// `None` : inconnue (NFS, beaucoup de FUSE, noyau d'avant 4.11).
    pub naissance: Option<i64>,
}

impl Identite {
    /// L'identité lue sur le disque (métadonnées d'un `stat`, sans suivre
    /// de lien si elles viennent de `symlink_metadata`).
    pub fn de(meta: &std::fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Identite {
            peripherique: meta.dev(),
            inode: meta.ino(),
            naissance: naissance(meta),
        }
    }
    /// Ce qui est lu maintenant sur le disque (`peripherique`, `inode`,
    /// `naissance`) désigne-t-il encore cet élément ? Même inode, et même
    /// périphérique ; ou, sur btrfs (`sur_btrfs`), une date de naissance
    /// connue et identique : btrfs redonne d'autres numéros de périphérique
    /// à chaque montage (AUDIT P-4, décidé le 2026-12-21), l'inode et la
    /// naissance à la nanoseconde, eux, ne changent pas.
    pub fn designe(
        &self,
        peripherique: u64,
        inode: u64,
        naissance: Option<i64>,
        sur_btrfs: impl FnOnce() -> bool,
    ) -> bool {
        inode == self.inode
            && (peripherique == self.peripherique
                || (self.naissance.is_some() && naissance == self.naissance && sur_btrfs()))
    }
}

/// Le dossier ou fichier ouvert est-il sur btrfs ? (AUDIT P-4)
#[cfg(target_os = "linux")]
#[allow(clippy::useless_conversion)]
pub fn sur_btrfs(ouvert: impl std::os::fd::AsFd) -> bool {
    const BTRFS: u32 = 0x9123_683e;
    // `i64::from` : le type de `f_type` dépend de l'architecture (D-23).
    rustix::fs::fstatfs(ouvert).is_ok_and(|s| i64::from(s.f_type) as u32 == BTRFS)
}

/// Ailleurs que sous Linux : pas de btrfs.
#[cfg(not(target_os = "linux"))]
pub fn sur_btrfs(_ouvert: impl std::os::fd::AsFd) -> bool {
    false
}

// Deux identités sont égales quand elles désignent le même objet sur le
// disque : même système de fichiers, même inode (liens physiques des
// doublons, `HashSet`). La naissance n'en fait pas partie : elle ne sert
// qu'à la vérification avant d'agir. `impl` écrits à la main plutôt que
// `#[derive]`, qui compterait tous les champs ; `Hash` doit suivre `Eq`.
impl PartialEq for Identite {
    fn eq(&self, autre: &Self) -> bool {
        (self.peripherique, self.inode) == (autre.peripherique, autre.inode)
    }
}
impl Eq for Identite {}
impl std::hash::Hash for Identite {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        (self.peripherique, self.inode).hash(h);
    }
}

/// La date de naissance (`btime`) d'un fichier, en nanosecondes depuis le
/// 1er janvier 1970, si le système de fichiers la donne. La bibliothèque
/// standard la lit par `statx` (Linux 4.11 et plus) et renvoie une erreur
/// quand elle manque : `ok()` la change en `None`.
pub fn naissance(meta: &std::fs::Metadata) -> Option<i64> {
    let date = meta.created().ok()?;
    match date.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).ok(),
        // Avant 1970 (date fausse, mais possible) : négatif.
        Err(e) => i64::try_from(e.duration().as_nanos()).ok().map(|n| -n),
    }
}

/// Un élément du panier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub chemin: PathBuf,
    /// Identité au moment du scan, revérifiée avant l'action (S-4).
    pub identite: Identite,
    /// Taille sur le disque, d'après l'index.
    pub taille: u64,
    pub est_dossier: bool,
    /// Le risque donné par la règle qui s'applique, s'il y en a une.
    pub risque: Option<Risque>,
    /// Le nom de la règle (ou de son dossier, si elle est héritée).
    pub regle: Option<String>,
    /// Programmes à fermer avant (d'après la règle), revérifiés à l'action.
    pub fermer_avant: Vec<String>,
    /// Dépôts git à revérifier à l'action : ceux trouvés à l'intérieur à
    /// l'ajout, et celui qui le contient s'il n'est pas ignoré par git ; tous
    /// doivent rester propres et poussés.
    pub depots: Vec<PathBuf>,
    /// Le dépôt qui le contient, s'il y est ignoré par git sans fichier
    /// suivi (AUDIT D-1) : à l'action, il doit l'être encore.
    pub ignore_dans: Option<PathBuf>,
    /// Ce que l'utilisateur doit savoir en le mettant au panier (dépôt au
    /// travail non poussé, par exemple), montré sur sa ligne.
    pub avertissement: Option<String>,
    /// Si l'élément est la copie d'un doublon : l'exemplaire gardé. Il doit
    /// rester en place, et être encore identique au moment d'agir (S-14).
    pub doublon: Option<ExemplaireGarde>,
    /// La commande qui le recrée (dossier régénérable, E5-12), calculée à
    /// l'entrée au panier : après la suppression, il serait trop tard.
    pub reinstaller: Option<String>,
}

/// L'exemplaire gardé d'un groupe de doublons, ou l'autre version d'un
/// dossier presque identique (E7-9) : dans les deux cas, il doit rester.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExemplaireGarde {
    pub chemin: PathBuf,
    pub identite: Identite,
    /// Dossier presque identique : ses fichiers tels que mesurés, pour la
    /// confirmation et la revérification avant la corbeille. `Arc` : partagé
    /// sans recopie quand le panier est cloné.
    pub presque: Option<Arc<Verification>>,
    /// Images similaires (E7-5) : on ne peut pas comparer octet par octet
    /// des fichiers différents ; avant la corbeille, les deux images sont
    /// redécodées et doivent toujours se ressembler.
    pub image: bool,
}

/// Où en est un chemin par rapport au panier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Etat {
    Absent,
    /// Le chemin lui-même est dans le panier.
    Coche,
    /// Un de ses dossiers parents est dans le panier : il partira avec lui.
    Couvert(PathBuf),
}

/// Ce qu'a donné un ajout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ajout {
    Ajoute {
        /// Les éléments déjà présents à l'intérieur, retirés car désormais
        /// couverts par le nouvel élément.
        remplaces: usize,
    },
    /// Déjà couvert par ce dossier du panier : rien à faire.
    DejaCouvert(PathBuf),
    DejaPresent,
    /// Refusé : l'exemplaire gardé d'un groupe de doublons partirait aussi
    /// (S-14 : jamais toutes les copies). Le chemin est cet exemplaire.
    GardeMenace(PathBuf),
}

/// Le panier.
#[derive(Debug, Default, Clone)]
pub struct Panier {
    elements: Vec<Element>,
}

impl Panier {
    /// Ajoute un élément. Aucun élément du panier n'est jamais à l'intérieur
    /// d'un autre : le total ne compte rien deux fois.
    pub fn ajouter(&mut self, element: Element) -> Ajout {
        match self.etat(&element.chemin) {
            Etat::Coche => return Ajout::DejaPresent,
            Etat::Couvert(parent) => return Ajout::DejaCouvert(parent),
            Etat::Absent => {}
        }
        // S-14 : la copie d'un doublon n'entre pas si son exemplaire gardé
        // est déjà dans le panier (ou dans un dossier du panier)…
        if let Some(garde) = &element.doublon
            && (self.etat(&garde.chemin) != Etat::Absent
                || garde.chemin.starts_with(&element.chemin))
        {
            return Ajout::GardeMenace(garde.chemin.clone());
        }
        // … et rien n'entre qui contiendrait l'exemplaire gardé d'une copie
        // déjà dans le panier.
        if let Some(garde) = self
            .elements
            .iter()
            .filter_map(|e| e.doublon.as_ref())
            .find(|g| g.chemin.starts_with(&element.chemin))
        {
            return Ajout::GardeMenace(garde.chemin.clone());
        }
        let avant = self.elements.len();
        // `retain` garde les éléments pour lesquels la condition est vraie.
        // `Path::starts_with` compare composant par composant : `/a/bc` ne
        // commence pas par `/a/b`.
        self.elements
            .retain(|e| !e.chemin.starts_with(&element.chemin));
        let remplaces = avant - self.elements.len();
        self.elements.push(element);
        Ajout::Ajoute { remplaces }
    }

    /// Retire un élément. Renvoie `true` s'il était dans le panier.
    pub fn retirer(&mut self, chemin: &Path) -> bool {
        let avant = self.elements.len();
        self.elements.retain(|e| e.chemin != chemin);
        avant != self.elements.len()
    }

    pub fn etat(&self, chemin: &Path) -> Etat {
        for e in &self.elements {
            if e.chemin == chemin {
                return Etat::Coche;
            }
            if chemin.starts_with(&e.chemin) {
                return Etat::Couvert(e.chemin.clone());
            }
        }
        Etat::Absent
    }

    /// Taille totale, en octets.
    pub fn total(&self) -> u64 {
        self.elements.iter().map(|e| e.taille).sum()
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// Nombre d'éléments marqués « à vérifier ».
    pub fn a_verifier(&self) -> usize {
        self.elements
            .iter()
            .filter(|e| e.risque == Some(Risque::AVerifier))
            .count()
    }

    /// Donne un risque et un libellé à un élément qu'aucune règle ne
    /// décrit (trace d'une appli, E10-5). Ce que dit une règle l'emporte.
    pub fn completer(&mut self, chemin: &Path, risque: Risque, libelle: &str) {
        if let Some(e) = self.elements.iter_mut().find(|e| e.chemin == chemin) {
            if e.risque.is_none() {
                e.risque = Some(risque);
            }
            if e.regle.is_none() {
                e.regle = Some(libelle.to_string());
            }
        }
    }

    pub fn vider(&mut self) {
        self.elements.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- AUDIT P-4 : numéros de périphérique de btrfs ---

    fn id(peripherique: u64, inode: u64, naissance: Option<i64>) -> Identite {
        Identite {
            peripherique,
            inode,
            naissance,
        }
    }

    #[test]
    fn meme_peripherique_et_meme_inode_designent_l_element() {
        assert!(id(40, 7, Some(5)).designe(40, 7, Some(5), || false));
    }

    #[test]
    fn un_autre_inode_ne_designe_jamais_l_element() {
        assert!(!id(40, 7, Some(5)).designe(40, 8, Some(5), || true));
    }

    #[test]
    fn sur_btrfs_un_autre_peripherique_avec_la_meme_naissance_designe_l_element() {
        assert!(id(40, 7, Some(5)).designe(43, 7, Some(5), || true));
    }

    #[test]
    fn hors_de_btrfs_un_autre_peripherique_ne_designe_pas_l_element() {
        assert!(!id(40, 7, Some(5)).designe(43, 7, Some(5), || false));
    }

    #[test]
    fn sur_btrfs_sans_naissance_connue_un_autre_peripherique_est_refuse() {
        assert!(!id(40, 7, None).designe(43, 7, None, || true));
        assert!(!id(40, 7, Some(5)).designe(43, 7, None, || true));
    }

    #[test]
    fn sur_btrfs_une_autre_naissance_est_refusee() {
        assert!(!id(40, 7, Some(5)).designe(43, 7, Some(6), || true));
    }

    fn element(chemin: &str, taille: u64) -> Element {
        Element {
            chemin: PathBuf::from(chemin),
            identite: Identite::default(),
            taille,
            est_dossier: true,
            risque: None,
            regle: None,
            fermer_avant: Vec::new(),
            depots: Vec::new(),
            ignore_dans: None,
            avertissement: None,
            doublon: None,
            reinstaller: None,
        }
    }

    fn copie(chemin: &str, garde: &str) -> Element {
        Element {
            est_dossier: false,
            doublon: Some(ExemplaireGarde {
                chemin: PathBuf::from(garde),
                identite: Identite::default(),
                presque: None,
                image: false,
            }),
            ..element(chemin, 4)
        }
    }

    #[test]
    fn la_copie_d_un_doublon_n_entre_pas_si_l_exemplaire_garde_est_au_panier() {
        let mut p = Panier::default();
        p.ajouter(element("/h/Photos", 100));

        let ajout = p.ajouter(copie("/h/Downloads/img.jpg", "/h/Photos/img.jpg"));

        assert_eq!(
            ajout,
            Ajout::GardeMenace(PathBuf::from("/h/Photos/img.jpg"))
        );
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn un_dossier_qui_contient_l_exemplaire_garde_d_une_copie_du_panier_est_refuse() {
        let mut p = Panier::default();
        p.ajouter(copie("/h/Downloads/img.jpg", "/h/Photos/img.jpg"));

        assert_eq!(
            p.ajouter(element("/h/Photos", 100)),
            Ajout::GardeMenace(PathBuf::from("/h/Photos/img.jpg"))
        );
        assert_eq!(
            p.ajouter(element("/h", 1000)),
            Ajout::GardeMenace(PathBuf::from("/h/Photos/img.jpg")),
            "même en remplaçant la copie, le dossier emporterait l'exemplaire gardé"
        );
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn plusieurs_copies_d_un_meme_groupe_peuvent_partir_ensemble() {
        let mut p = Panier::default();
        p.ajouter(copie("/h/Downloads/img.jpg", "/h/Photos/img.jpg"));

        let ajout = p.ajouter(copie("/h/Downloads/img (1).jpg", "/h/Photos/img.jpg"));

        assert_eq!(ajout, Ajout::Ajoute { remplaces: 0 });
    }

    #[test]
    fn ajouter_puis_retirer() {
        let mut p = Panier::default();

        assert_eq!(
            p.ajouter(element("/h/.cache", 10)),
            Ajout::Ajoute { remplaces: 0 }
        );
        assert_eq!(p.total(), 10);
        assert!(p.retirer(Path::new("/h/.cache")));
        assert!(p.is_empty());
        assert!(!p.retirer(Path::new("/h/.cache")), "déjà retiré");
    }

    #[test]
    fn ajouter_deux_fois_ne_compte_qu_une_fois() {
        let mut p = Panier::default();
        p.ajouter(element("/h/a", 10));

        assert_eq!(p.ajouter(element("/h/a", 10)), Ajout::DejaPresent);
        assert_eq!(p.total(), 10);
    }

    #[test]
    fn un_dossier_remplace_les_elements_qu_il_contient() {
        let mut p = Panier::default();
        p.ajouter(element("/h/.cache/pip", 3));
        p.ajouter(element("/h/.cache/yarn", 4));
        p.ajouter(element("/h/autre", 1));

        let ajout = p.ajouter(element("/h/.cache", 20));

        assert_eq!(ajout, Ajout::Ajoute { remplaces: 2 });
        assert_eq!(p.len(), 2);
        assert_eq!(p.total(), 21, "rien n'est compté deux fois");
    }

    #[test]
    fn un_element_dans_un_dossier_du_panier_est_deja_couvert() {
        let mut p = Panier::default();
        p.ajouter(element("/h/.cache", 20));

        let ajout = p.ajouter(element("/h/.cache/pip", 3));

        assert_eq!(ajout, Ajout::DejaCouvert(PathBuf::from("/h/.cache")));
        assert_eq!(p.total(), 20);
        assert_eq!(
            p.etat(Path::new("/h/.cache/pip/x")),
            Etat::Couvert(PathBuf::from("/h/.cache"))
        );
    }

    #[test]
    fn un_nom_qui_commence_pareil_n_est_pas_a_l_interieur() {
        // `/h/.cachette` n'est pas dans `/h/.cache`.
        let mut p = Panier::default();
        p.ajouter(element("/h/.cache", 20));

        assert_eq!(p.etat(Path::new("/h/.cachette")), Etat::Absent);
        assert_eq!(
            p.ajouter(element("/h/.cachette", 1)),
            Ajout::Ajoute { remplaces: 0 }
        );
    }

    #[test]
    fn compter_les_elements_a_verifier() {
        let mut p = Panier::default();
        p.ajouter(Element {
            risque: Some(Risque::AVerifier),
            ..element("/h/a", 1)
        });
        p.ajouter(Element {
            risque: Some(Risque::Regenerable),
            ..element("/h/b", 1)
        });

        assert_eq!(p.a_verifier(), 1);
    }

    #[test]
    fn completer_donne_un_risque_sans_ecraser_celui_d_une_regle() {
        // Préparer : une trace sans règle, un cache décrit par une règle.
        let mut panier = Panier::default();
        panier.ajouter(element("/h/.config/appli", 10));
        let mut regle = element("/h/.cache/appli", 10);
        regle.risque = Some(Risque::Regenerable);
        regle.regle = Some("Cache".into());
        panier.ajouter(regle);

        // Agir
        panier.completer(
            Path::new("/h/.config/appli"),
            Risque::AVerifier,
            "configuration de Appli",
        );
        panier.completer(
            Path::new("/h/.cache/appli"),
            Risque::AVerifier,
            "cache de Appli",
        );

        // Vérifier
        let e = panier.elements();
        assert_eq!(e[0].risque, Some(Risque::AVerifier));
        assert_eq!(e[0].regle.as_deref(), Some("configuration de Appli"));
        assert_eq!(e[1].risque, Some(Risque::Regenerable));
        assert_eq!(e[1].regle.as_deref(), Some("Cache"));
    }
}

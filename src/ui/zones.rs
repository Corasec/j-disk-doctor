//! Zones cliquables : relier une position de l'écran à ce qui s'y trouve.
//!
//! Ratatui dessine l'écran mais ne sait pas ce qui est cliquable. À chaque
//! dessin, la vue enregistre ici les rectangles des éléments cliquables, avec
//! leur « cible ». Quand la souris clique en (colonne, ligne), on cherche la
//! zone qui contient ce point.

use ratatui::layout::Rect;

use super::explorateur::Tri;
use super::onglet::Onglet;
use super::onglet_applis::SousOngletApplis;
use super::onglet_dev::SousOnglet;
use super::onglet_docker::SousOngletDocker;

/// Ce qu'il y a sous la souris.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cible {
    /// Un onglet de la barre.
    Onglet(Onglet),
    /// Une action de la barre du bas.
    Action(Action),
    /// La zone de contenu de l'onglet (pour la molette).
    Contenu,
    /// Une ligne d'un tableau, par sa position dans la liste complète.
    Ligne(usize),
    /// Un élément du fil d'Ariane : le nombre de dossiers ouverts à garder.
    Fil(usize),
    /// Un en-tête de colonne : trier selon cette colonne.
    Colonne(Tri),
    /// La case `[ ]` d'une ligne du tableau : ajouter ou retirer du panier.
    Case(usize),
    /// Un bloc de la treemap : la ligne de l'Explorateur qu'il représente.
    Bloc(usize),
    /// Un sous-bloc de la treemap détaillée (E2-2) : le rang du bloc dans les
    /// lignes de l'Explorateur, puis celui de l'élément dans son contenu
    /// (du plus gros au plus petit, `Explorateur::avec_contenu`).
    SousBloc(usize, usize),
    /// Une ligne de la fenêtre du panier.
    LignePanier(usize),
    /// Une ligne de la vue corbeille.
    LigneCorbeille(usize),
    /// Le fond derrière une fenêtre : un clic dessus ne fait rien.
    Fond,
    /// Un sous-onglet de l'onglet Dev.
    SousOngletDev(SousOnglet),
    /// Un sous-onglet de l'onglet Docker.
    SousOngletDocker(SousOngletDocker),
    SousOngletApplis(SousOngletApplis),
    /// Un sous-onglet du Journal : Actions ou Évolution (E1-8).
    SousOngletJournal(super::onglet_journal::SousOngletJournal),
    /// Une ligne de la fenêtre Réglages (les réglages, puis les exclusions).
    LigneReglage(usize),
    /// Le bouton `✕` d'une exclusion, dans la fenêtre Réglages.
    RetirerExclusion(usize),
}

/// Les actions déclenchables depuis la barre du bas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OngletSuivant,
    Aide,
    Quitter,
    /// La fenêtre Réglages (E9-9).
    OuvrirReglages,
    FermerReglages,
    /// Défilement horizontal des noms coupés (E9-4).
    DefilerGauche,
    DefilerDroite,
    LancerScan,
    AnnulerScan,
    /// Entrer dans le dossier sélectionné.
    Ouvrir,
    /// Remonter au dossier parent.
    Remonter,
    TriSuivant,
    /// Basculer entre mode épuré et mode détaillé.
    Details,
    /// Onglet Gros fichiers : type suivant.
    FiltreType,
    /// Onglet Gros fichiers : seuil de taille suivant.
    FiltreTaille,
    /// Onglet Gros fichiers : seuil d'âge suivant.
    FiltreAge,
    /// Onglet Gros fichiers : ordre suivant.
    TriGros,
    /// Ajouter au panier la ligne sélectionnée, ou l'en retirer.
    BasculerPanier,
    /// Proposer de lancer la commande officielle de l'élément choisi.
    LancerCommande,
    /// Copier la commande de l'élément choisi dans le presse-papiers (E3-10).
    CopierCommande,
    /// Changer ce que dit la couleur des blocs de la treemap.
    CouleurTreemap,
    /// Rescanner le dossier choisi (E1-7).
    Rescanner,
    /// Évolution : la partition suivante (E1-8).
    PartitionSuivante,
    /// Lancer (ou relancer) la recherche de doublons.
    ChercherDoublons,
    AnnulerDoublons,
    /// Chercher les images similaires (E7-5).
    ChercherImages,
    /// Petits fichiers en double (AUDIT D-2) : ouvrir la fenêtre qui
    /// prévient de la durée, puis lancer ou renoncer.
    DemanderPetits,
    LancerPetits,
    AnnulerPetits,
    /// E1-11 : lancer quand même le scan qui remplace un index privilégié.
    RemplacerPrivilegie,
    AnnulerRemplacer,
    /// Garder la copie choisie à la place de l'exemplaire actuel.
    GarderCopie,
    /// Toutes les copies supprimables de tous les groupes au panier.
    ToutAuPanier,
    /// Ouvrir l'élément choisi avec l'application par défaut.
    OuvrirAppli,
    /// Montrer l'élément choisi dans son dossier.
    OuvrirDossier,
    ConfirmerCommande,
    AnnulerCommande,
    OuvrirPanier,
    FermerPanier,
    /// Retirer du panier l'élément sélectionné dans sa fenêtre.
    RetirerDuPanier,
    ViderPanier,
    /// Passer à la confirmation.
    Executer,
    /// Simuler l'exécution du panier, sans rien toucher (E4-8).
    Simuler,
    /// Confirmer : mettre le panier à la corbeille.
    Confirmer,
    /// Renoncer : revenir au panier.
    AnnulerConfirmation,
    FermerCompteRendu,
    /// Fermer la liste des fichiers qu'une version perdrait (E7-9).
    FermerPerdus,
    /// Ouvrir la répartition complète du dossier choisi (E2-7).
    Repartition,
    FermerRepartition,
    /// Lire en entier le dernier message, coupé dans la barre (AUDIT L3-3).
    LireMessage,
    FermerMessage,
    /// Changer le tri des projets (onglet Dev).
    TriDev,
    /// Réinterroger le moteur de conteneurs (onglet Docker).
    ActualiserDocker,
    /// Durée de rétention suivante du cache de construction.
    RetentionCache,
    /// Applications : réinterroger les gestionnaires.
    ActualiserApplis,
    /// Applications : tous les paquets demandés, ou ceux du menu.
    TousPaquets,
    /// Nombre suivant de tags gardés par dépôt (Docker, E6-2).
    TagsGardes,
    /// Docker et Podman ensemble : passer à l'autre moteur (AUDIT P-19).
    MoteurSuivant,
    /// Depuis le compte rendu : « Libérer l'espace maintenant… » (D-12).
    Liberer,
    ConfirmerLiberation,
    AnnulerLiberation,
    /// Depuis l'onglet Journal : ouvrir la vue corbeille.
    OuvrirCorbeille,
    /// Depuis l'onglet Journal : ouvrir la vue corbeille et proposer de tout vider.
    ViderLaCorbeille,
    RestaurerCorbeille,
    /// Supprimer définitivement l'élément choisi (après confirmation).
    SupprimerCorbeille,
    /// Tout supprimer (après confirmation).
    ViderCorbeille,
    FermerCorbeille,
    ConfirmerCorbeille,
    AnnulerCorbeille,
}

/// La liste des zones cliquables d'un écran.
#[derive(Debug, Default)]
pub struct Zones {
    // `Vec` : un tableau qui peut grandir. Chaque élément est un couple
    // (rectangle, cible), appelé « tuple ».
    zones: Vec<(Rect, Cible)>,
}

impl Zones {
    /// Enregistre une zone. Une zone ajoutée plus tard passe devant les
    /// précédentes (utile pour une fenêtre dessinée par-dessus l'écran).
    pub fn ajouter(&mut self, rect: Rect, cible: Cible) {
        if rect.width > 0 && rect.height > 0 {
            self.zones.push((rect, cible));
        }
    }

    /// La cible située en (colonne, ligne), s'il y en a une.
    pub fn cible_en(&self, colonne: u16, ligne: u16) -> Option<Cible> {
        self.zones
            .iter()
            .rev() // de la dernière ajoutée à la première : celle du dessus d'abord
            .find(|(rect, _)| contient(*rect, colonne, ligne))
            .map(|(_, cible)| *cible)
    }

    /// Le rectangle d'une cible, s'il est à l'écran (utile pour les tests).
    pub fn rect_de(&self, cible: Cible) -> Option<Rect> {
        self.zones
            .iter()
            .find(|(_, c)| *c == cible)
            .map(|(rect, _)| *rect)
    }
}

/// Le point (colonne, ligne) est-il dans le rectangle ?
fn contient(rect: Rect, colonne: u16, ligne: u16) -> bool {
    // Les bords droit et bas sont exclus : un rectangle qui commence en x=10
    // et fait 3 de large couvre les colonnes 10, 11 et 12.
    colonne >= rect.x
        && colonne < rect.x.saturating_add(rect.width)
        && ligne >= rect.y
        && ligne < rect.y.saturating_add(rect.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV: Cible = Cible::Onglet(Onglet::Dev);

    #[test]
    fn un_clic_dans_une_zone_renvoie_sa_cible() {
        // Préparer
        let mut zones = Zones::default();
        zones.ajouter(Rect::new(10, 2, 5, 1), DEV);

        // Agir et vérifier : premier et dernier point couverts
        assert_eq!(zones.cible_en(10, 2), Some(DEV));
        assert_eq!(zones.cible_en(14, 2), Some(DEV));
    }

    #[test]
    fn un_clic_juste_a_cote_d_une_zone_ne_renvoie_rien() {
        let mut zones = Zones::default();
        zones.ajouter(Rect::new(10, 2, 5, 1), DEV);

        assert_eq!(zones.cible_en(9, 2), None, "à gauche");
        assert_eq!(zones.cible_en(15, 2), None, "à droite (bord exclu)");
        assert_eq!(zones.cible_en(12, 3), None, "en dessous");
    }

    #[test]
    fn la_zone_ajoutee_en_dernier_passe_devant() {
        // Préparer : une grande zone, puis une petite par-dessus
        let mut zones = Zones::default();
        zones.ajouter(Rect::new(0, 0, 100, 30), Cible::Contenu);
        zones.ajouter(Rect::new(40, 10, 10, 3), Cible::Action(Action::Quitter));

        // Vérifier
        assert_eq!(zones.cible_en(45, 11), Some(Cible::Action(Action::Quitter)));
        assert_eq!(zones.cible_en(5, 5), Some(Cible::Contenu));
    }

    #[test]
    fn une_zone_vide_n_est_pas_enregistree() {
        let mut zones = Zones::default();
        zones.ajouter(Rect::new(10, 2, 0, 1), DEV);

        assert_eq!(zones.cible_en(10, 2), None);
    }

    #[test]
    fn une_zone_au_bord_de_l_ecran_ne_deborde_pas() {
        // `saturating_add` évite un dépassement de capacité des entiers u16.
        let mut zones = Zones::default();
        zones.ajouter(Rect::new(u16::MAX - 1, 0, 5, 1), DEV);

        assert_eq!(zones.cible_en(u16::MAX - 1, 0), Some(DEV));
    }
}

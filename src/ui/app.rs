//! État de l'interface et réaction au clavier et à la souris, sans aucun affichage.
//!
//! Séparer l'état (ici) du dessin (`vue.rs`) permet de tester le comportement
//! de l'interface sans ouvrir de terminal.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use std::path::PathBuf;

use super::onglet::Onglet;
use super::tache_scan::TacheScan;
use super::theme::Palette;
use super::zones::{Action, Cible, Zones};
use crate::format;
use crate::index::emplacement::Destination;
use crate::index::{Index, Resume};

/// Nombre de lignes défilées par cran de molette.
const LIGNES_PAR_CRAN: i32 = 3;
/// Nombre de lignes défilées par `PgUp` / `PgDn`.
const LIGNES_PAR_PAGE: i32 = 10;

/// L'état de l'application à un instant donné.
#[derive(Debug)]
pub struct App {
    pub onglet_actif: Onglet,
    pub doit_quitter: bool,
    pub palette: Palette,
    /// Ce qui est sous la souris, pour le mettre en valeur.
    pub survol: Option<Cible>,
    /// Les zones cliquables du dernier écran dessiné (remplies par la vue).
    pub zones: Zones,
    /// Première ligne affichée du contenu défilable.
    pub defilement: u16,
    /// Valeur maximale de `defilement` (calculée par la vue selon la place disponible).
    pub defilement_max: u16,
    /// Où lire et écrire l'index, et quoi scanner. `None` : le scan est
    /// désactivé (cas des tests qui ne doivent jamais scanner le vrai disque).
    pub config: Option<Config>,
    /// Le scan en cours, s'il y en a un.
    pub scan: Option<TacheScan>,
    /// Vue d'ensemble du dernier scan enregistré.
    pub resume: Option<Resume>,
    /// Dernier message à afficher (fin de scan, erreur…).
    pub message: Option<String>,
}

/// Réglages de l'application.
#[derive(Debug, Clone)]
pub struct Config {
    /// Où se trouve l'index.
    pub destination: Destination,
    /// `None` : scanner tout le disque. `Some` : ce dossier seulement (tests).
    pub racine_scan: Option<PathBuf>,
}

// `Default` : la valeur « de départ » du type, obtenue avec `App::default()`.
impl Default for App {
    fn default() -> Self {
        Self {
            onglet_actif: Onglet::Explorer,
            doit_quitter: false,
            palette: Palette::Couleurs256,
            survol: None,
            zones: Zones::default(),
            defilement: 0,
            defilement_max: 0,
            config: None,
            scan: None,
            resume: None,
            message: None,
        }
    }
}

impl App {
    /// L'application réelle : palette adaptée au terminal, index de l'utilisateur.
    pub fn nouvelle() -> anyhow::Result<Self> {
        let config = Config {
            destination: crate::index::emplacement::destination_utilisateur()?,
            racine_scan: None,
        };
        let mut app = Self::avec_config(config);
        app.palette = Palette::detecter();
        Ok(app)
    }

    /// Une application avec cette configuration ; l'index existant est chargé.
    pub fn avec_config(config: Config) -> Self {
        let mut app = Self {
            config: Some(config),
            ..Self::default() // « le reste comme dans `default()` »
        };
        app.charger_resume();
        app
    }

    /// Relit la vue d'ensemble du dernier scan dans l'index (s'il existe).
    pub fn charger_resume(&mut self) {
        self.resume = self.config.as_ref().and_then(|c| {
            Index::ouvrir(&c.destination.fichier_index())
                .and_then(|index| index.resume())
                .ok()
        });
    }

    /// Lance un scan en arrière-plan, s'il n'y en a pas déjà un.
    pub fn lancer_scan(&mut self) {
        if self.scan.is_some() {
            return;
        }
        let Some(config) = &self.config else {
            self.message = Some("Scan indisponible.".into());
            return;
        };
        match crate::scan::planifier(config.racine_scan.as_deref()) {
            Ok(plan) => {
                self.scan = Some(TacheScan::demarrer(plan, Some(config.destination.clone())));
                self.message = None;
            }
            Err(erreur) => self.message = Some(format!("Scan impossible : {erreur:#}")),
        }
    }

    /// Demande l'arrêt du scan en cours.
    pub fn annuler_scan(&mut self) {
        if let Some(scan) = &self.scan {
            scan.annuler();
        }
    }

    /// Si le scan est terminé : récupère son bilan, prépare le message et
    /// recharge l'index. À appeler régulièrement (à chaque tour de boucle).
    pub fn verifier_scan(&mut self) {
        if !self.scan.as_ref().is_some_and(TacheScan::est_fini) {
            return;
        }
        // `take` sort la tâche de l'`Option` (qui devient `None`).
        let Some(scan) = self.scan.take() else { return };
        self.message = Some(match scan.terminer() {
            Ok(bilan) if bilan.interrompu => {
                "Scan annulé : l'index précédent est conservé.".to_string()
            }
            Ok(bilan) => format!(
                "Scan terminé en {} : {} fichiers, {} sur disque.",
                format::duree(bilan.duree),
                format::nombre(bilan.total.fichiers),
                format::taille(bilan.total.taille_disque)
            ),
            Err(erreur) => format!("Échec du scan : {erreur:#}"),
        });
        self.charger_resume();
    }

    /// À la fermeture : arrête proprement un scan en cours.
    pub fn arreter(&mut self) {
        if let Some(scan) = self.scan.take() {
            scan.annuler();
            let _ = scan.terminer();
        }
    }

    /// Met à jour l'état selon la touche pressée.
    ///
    /// `&mut self` : la méthode a le droit de modifier l'`App`. Rust garantit
    /// qu'à ce moment personne d'autre ne la lit ou ne la modifie.
    pub fn gerer_touche(&mut self, touche: KeyEvent) {
        let ctrl = touche.modifiers.contains(KeyModifiers::CONTROL);

        match touche.code {
            KeyCode::Char('q') => self.doit_quitter = true,
            KeyCode::Char('c') if ctrl => self.doit_quitter = true,
            KeyCode::Char('r') => self.lancer_scan(),
            KeyCode::Esc => self.annuler_scan(),
            KeyCode::Tab => self.ouvrir(self.onglet_actif.suivant()),
            KeyCode::BackTab => self.ouvrir(self.onglet_actif.precedent()),
            KeyCode::Down => self.defiler(1),
            KeyCode::Up => self.defiler(-1),
            KeyCode::PageDown => self.defiler(LIGNES_PAR_PAGE),
            KeyCode::PageUp => self.defiler(-LIGNES_PAR_PAGE),
            KeyCode::Home => self.defilement = 0,
            KeyCode::End => self.defilement = self.defilement_max,
            // `if let` : exécute le bloc seulement si la valeur correspond au motif.
            KeyCode::Char(c) => {
                if let Some(onglet) = Onglet::depuis_touche(c) {
                    self.ouvrir(onglet);
                }
            }
            // `_` : tous les autres cas. Les touches inconnues sont ignorées.
            _ => {}
        }
    }

    /// Met à jour l'état selon l'action de la souris.
    pub fn gerer_souris(&mut self, souris: MouseEvent) {
        let cible = self.zones.cible_en(souris.column, souris.row);

        match souris.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(cible) = cible {
                    self.activer(cible);
                }
            }
            MouseEventKind::Moved => self.survol = cible,
            // La molette ne fait défiler que si la souris est sur le contenu.
            MouseEventKind::ScrollDown if cible == Some(Cible::Contenu) => {
                self.defiler(LIGNES_PAR_CRAN);
            }
            MouseEventKind::ScrollUp if cible == Some(Cible::Contenu) => {
                self.defiler(-LIGNES_PAR_CRAN);
            }
            _ => {}
        }
    }

    /// Déclenche ce que fait un clic sur une cible.
    fn activer(&mut self, cible: Cible) {
        match cible {
            Cible::Onglet(onglet) => self.ouvrir(onglet),
            Cible::Action(Action::OngletSuivant) => self.ouvrir(self.onglet_actif.suivant()),
            Cible::Action(Action::Aide) => self.ouvrir(Onglet::Aide),
            Cible::Action(Action::Quitter) => self.doit_quitter = true,
            Cible::Action(Action::LancerScan) => self.lancer_scan(),
            Cible::Action(Action::AnnulerScan) => self.annuler_scan(),
            Cible::Contenu => {}
        }
    }

    /// Change d'onglet ; le défilement repart du haut.
    fn ouvrir(&mut self, onglet: Onglet) {
        if onglet != self.onglet_actif {
            self.onglet_actif = onglet;
            self.defilement = 0;
            self.defilement_max = 0;
        }
    }

    /// Fait défiler le contenu de `delta` lignes (négatif = vers le haut),
    /// sans sortir des limites.
    fn defiler(&mut self, delta: i32) {
        let nouveau = (i32::from(self.defilement) + delta).clamp(0, i32::from(self.defilement_max));
        // La conversion ne peut pas échouer : `nouveau` est entre 0 et un u16.
        self.defilement = u16::try_from(nouveau).unwrap_or(self.defilement_max);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    /// Fabrique un appui de touche simple, sans modificateur.
    fn appui(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    /// Fabrique un événement souris à la position (colonne, ligne).
    fn souris(kind: MouseEventKind, colonne: u16, ligne: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column: colonne,
            row: ligne,
            modifiers: KeyModifiers::NONE,
        }
    }

    fn clic(colonne: u16, ligne: u16) -> MouseEvent {
        souris(MouseEventKind::Down(MouseButton::Left), colonne, ligne)
    }

    /// Une application avec un onglet « Dev » cliquable en (20..25, 1)
    /// et une zone de contenu de 100×20 à partir de la ligne 2.
    fn app_avec_zones() -> App {
        let mut app = App::default();
        app.zones
            .ajouter(Rect::new(20, 1, 5, 1), Cible::Onglet(Onglet::Dev));
        app.zones.ajouter(Rect::new(0, 2, 100, 20), Cible::Contenu);
        app
    }

    // --- Clavier -----------------------------------------------------------

    #[test]
    fn l_application_demarre_sur_l_explorateur() {
        let app = App::default();

        assert_eq!(app.onglet_actif, Onglet::Explorer);
        assert!(
            !app.doit_quitter,
            "l'application ne doit pas quitter au démarrage"
        );
    }

    #[test]
    fn la_touche_q_demande_de_quitter() {
        // Préparer
        let mut app = App::default();

        // Agir
        app.gerer_touche(appui(KeyCode::Char('q')));

        // Vérifier
        assert!(app.doit_quitter);
    }

    #[test]
    fn ctrl_c_demande_de_quitter() {
        let mut app = App::default();

        app.gerer_touche(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));

        assert!(app.doit_quitter);
    }

    #[test]
    fn une_touche_chiffre_ouvre_l_onglet_correspondant() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Char('5')));

        assert_eq!(app.onglet_actif, Onglet::Dev);
    }

    #[test]
    fn le_point_d_interrogation_ouvre_l_aide() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Char('?')));

        assert_eq!(app.onglet_actif, Onglet::Aide);
    }

    #[test]
    fn tab_passe_a_l_onglet_suivant() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Tab));

        assert_eq!(app.onglet_actif, Onglet::Treemap);
    }

    #[test]
    fn une_touche_inconnue_ne_change_rien() {
        let mut app = App::default();

        app.gerer_touche(appui(KeyCode::Char('z')));

        assert_eq!(app.onglet_actif, Onglet::Explorer);
        assert!(!app.doit_quitter);
    }

    // --- Souris : clics ----------------------------------------------------

    #[test]
    fn un_clic_sur_un_onglet_l_ouvre() {
        // Préparer
        let mut app = app_avec_zones();

        // Agir
        app.gerer_souris(clic(22, 1));

        // Vérifier
        assert_eq!(app.onglet_actif, Onglet::Dev);
    }

    #[test]
    fn un_clic_hors_de_toute_zone_ne_change_rien() {
        let mut app = app_avec_zones();

        app.gerer_souris(clic(22, 40));

        assert_eq!(app.onglet_actif, Onglet::Explorer);
        assert!(!app.doit_quitter);
    }

    #[test]
    fn un_clic_droit_sur_un_onglet_ne_l_ouvre_pas() {
        let mut app = app_avec_zones();

        app.gerer_souris(souris(MouseEventKind::Down(MouseButton::Right), 22, 1));

        assert_eq!(app.onglet_actif, Onglet::Explorer);
    }

    #[test]
    fn un_clic_sur_l_action_quitter_ferme_l_application() {
        let mut app = App::default();
        app.zones
            .ajouter(Rect::new(80, 23, 9, 1), Cible::Action(Action::Quitter));

        app.gerer_souris(clic(82, 23));

        assert!(app.doit_quitter);
    }

    // --- Souris : survol ---------------------------------------------------

    #[test]
    fn le_survol_d_un_onglet_est_memorise_puis_oublie_en_sortant() {
        let mut app = app_avec_zones();

        app.gerer_souris(souris(MouseEventKind::Moved, 21, 1));
        assert_eq!(app.survol, Some(Cible::Onglet(Onglet::Dev)));

        app.gerer_souris(souris(MouseEventKind::Moved, 21, 40));
        assert_eq!(app.survol, None);
    }

    // --- Défilement --------------------------------------------------------

    #[test]
    fn la_molette_sur_le_contenu_fait_defiler() {
        // Préparer
        let mut app = app_avec_zones();
        app.defilement_max = 50;

        // Agir
        app.gerer_souris(souris(MouseEventKind::ScrollDown, 10, 5));

        // Vérifier
        assert_eq!(app.defilement, LIGNES_PAR_CRAN as u16);
    }

    #[test]
    fn la_molette_hors_du_contenu_ne_fait_pas_defiler() {
        let mut app = app_avec_zones();
        app.defilement_max = 50;

        app.gerer_souris(souris(MouseEventKind::ScrollDown, 22, 1));

        assert_eq!(app.defilement, 0);
    }

    #[test]
    fn le_defilement_ne_depasse_jamais_la_fin() {
        let mut app = App {
            defilement_max: 5,
            ..App::default()
        };

        app.gerer_touche(appui(KeyCode::PageDown));

        assert_eq!(app.defilement, 5);
    }

    #[test]
    fn le_defilement_ne_remonte_jamais_avant_le_debut() {
        let mut app = App {
            defilement: 2,
            defilement_max: 50,
            ..App::default()
        };

        app.gerer_touche(appui(KeyCode::PageUp));

        assert_eq!(app.defilement, 0);
    }

    #[test]
    fn debut_et_fin_vont_aux_extremites() {
        let mut app = App {
            defilement: 10,
            defilement_max: 40,
            ..App::default()
        };

        app.gerer_touche(appui(KeyCode::End));
        assert_eq!(app.defilement, 40);

        app.gerer_touche(appui(KeyCode::Home));
        assert_eq!(app.defilement, 0);
    }

    #[test]
    fn changer_d_onglet_remet_le_defilement_en_haut() {
        let mut app = App {
            defilement: 12,
            defilement_max: 40,
            ..App::default()
        };

        app.gerer_touche(appui(KeyCode::Char('?')));

        assert_eq!(app.defilement, 0);
    }
}

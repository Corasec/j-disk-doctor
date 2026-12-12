//! État de l'interface et réaction au clavier et à la souris, sans aucun affichage.
//!
//! Séparer l'état (ici) du dessin (`vue.rs`) permet de tester le comportement
//! de l'interface sans ouvrir de terminal.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use super::explorateur::{Explorateur, Ligne};
use super::gros_fichiers::GrosFichiers;
use super::onglet::Onglet;
use super::onglet_applis::{LectureApplis, LigneApplis, OngletApplis, SousOngletApplis};
use super::onglet_caches::{self, OngletCaches};
use super::onglet_dev::{LigneDev, OngletDev, SousOnglet};
use super::onglet_docker::{Lecture, OngletDocker, SousOngletDocker};
use super::onglet_doublons::{
    LigneDoublons, OngletDoublons, Recherche, RechercheImages, RecherchePetits,
};
use super::reglages::Reglage;
use super::tache_scan::TacheScan;
use super::theme::Palette;
use super::treemap::{self, Coloration};
use super::zones::{Action, Cible, Zones};
use crate::applis::proprietaires::Proprietaires;
use crate::commande::{self, Demande};
use crate::corbeille::Contexte;
use crate::corbeille::contenu::{self, EntreeCorbeille};
use crate::corbeille::execution::{self, CompteRendu, Liberation, Simulation};
use crate::corbeille::vidage::{self, Bilan};
use crate::doublons::Preferences;
use crate::format;
use crate::index::emplacement::{self, Destination};
use crate::index::{Index, Resume};
use crate::journal::{self, Journal};
use crate::panier::admissibilite::{self, Candidat, DepotContenant, Refus};
use crate::panier::{Ajout, Element, Etat, ExemplaireGarde, Panier};
use crate::preferences as prefs;
use crate::regles::{self, Environnement, Regles};

/// Nombre de lignes défilées par cran de molette.
const LIGNES_PAR_CRAN: i32 = 3;
/// Nombre de lignes défilées par `PgUp` / `PgDn`.
const LIGNES_PAR_PAGE: i32 = 10;
/// Délai maximal entre deux clics pour faire un double-clic.
const DELAI_DOUBLE_CLIC: Duration = Duration::from_millis(400);
/// Copies d'un groupe de doublons ouvertes d'un coup (pas cinquante fenêtres).
const OUVERTES_MAX: usize = 8;

/// L'état de l'application à un instant donné.
#[derive(Debug)]
pub struct App {
    pub onglet_actif: Onglet,
    pub doit_quitter: bool,
    /// Ctrl+Z : suspendre l'outil (AUDIT L8-1) ; la boucle s'en charge.
    pub suspendre: bool,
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
    /// Le rescan ciblé en cours (E1-7) : l'interface reste utilisable.
    pub rescan: Option<TacheScan>,
    /// Les dossiers qui attendent leur rescan (la fin du scan ou du rescan
    /// en cours).
    pub(super) rescans_en_attente: Vec<PathBuf>,
    /// Vue d'ensemble du dernier scan enregistré.
    pub resume: Option<Resume>,
    /// Dernier message à afficher (fin de scan, erreur…).
    pub message: Option<String>,
    /// Navigation dans l'index du dernier scan.
    pub explorateur: Explorateur,
    /// Onglet Gros fichiers.
    pub gros: GrosFichiers,
    /// Onglet Caches.
    pub caches: OngletCaches,
    /// Onglet Doublons.
    pub doublons: OngletDoublons,
    /// L'onglet Dev : les projets (E5).
    pub dev: OngletDev,
    /// L'onglet Docker (E6).
    pub docker: OngletDocker,
    pub applis: OngletApplis,
    /// La racine du système pour l'onglet Applications (`/` ; un dossier
    /// jetable dans les tests).
    pub racine_systeme: PathBuf,
    /// Ce que dit la couleur des blocs de la treemap.
    pub couleur_treemap: Coloration,
    /// La bande de treemap en bas de l'Explorateur est-elle affichée (`t`) ?
    pub bande_treemap: bool,
    /// Ce que l'outil sait des dossiers connus (risque, explications).
    pub regles: Regles,
    /// Le dossier personnel et les dossiers XDG, où l'onglet Dev cherche les
    /// outils installés (remplaçable dans les tests).
    pub environnement: Option<Environnement>,
    /// Le panier, en mémoire pour la session (D-27).
    pub panier: Panier,
    /// La fenêtre ouverte par-dessus l'écran, s'il y en a une.
    pub fenetre: Option<Fenetre>,
    /// Corbeille et montages à utiliser ; `None` : ceux de l'utilisateur.
    /// Les tests y mettent une fausse corbeille.
    pub contexte_corbeille: Option<Contexte>,
    /// Ligne sélectionnée dans la fenêtre du panier.
    pub selection_panier: usize,
    /// Commande confirmée, à lancer par la boucle principale : elle seule
    /// peut mettre l'interface en pause pour rendre le terminal à la commande.
    pub commande_a_lancer: Option<Demande>,
    /// Les commandes à copier dans le presse-papiers (E3-10) : la boucle
    /// principale s'en charge au prochain tour (elle seule écrit vers le
    /// terminal).
    pub a_copier: Option<Vec<String>>,
    /// Le nettoyage Docker confirmé : la boucle principale le lance hors de
    /// l'interface, commande après commande.
    pub lot_a_lancer: Option<Vec<Demande>>,
    /// La désinstallation d'un paquet en cours de confirmation : son
    /// identifiant et la commande. Au retour de cette commande (réussie),
    /// le paquet reste affiché pour proposer ses traces (D-35).
    pub appli_en_desinstallation: Option<(String, Vec<String>)>,
    /// Les fichiers déclarés par les paquets installés (S-13), lus au
    /// premier besoin : fiche de l'Explorateur, ajout au panier hors du
    /// dossier personnel.
    pub paquets: LecturePaquets,
    /// Défilement horizontal des colonnes de noms (E9-4), en colonnes ; le
    /// même pour toutes les lignes de la liste affichée.
    pub decalage: usize,
    /// La vue où ce décalage a été choisi : il revient à zéro quand elle
    /// change (onglet, sous-onglet, dossier, fenêtre).
    pub(super) decalage_vue: u64,
    /// De combien le plus long texte de l'écran dépassait de sa colonne, au
    /// dernier dessin.
    pub depassement: usize,
    /// Le défilement horizontal est-il permis (réglage, E9-9) ?
    pub defilement_horizontal: bool,
    /// Le défilement vertical du texte de la fenêtre ouverte : sa première
    /// ligne montrée. Revient à zéro quand une autre fenêtre s'ouvre.
    pub defilement_fenetre: usize,
    /// Ce que le texte de la fenêtre permettait au dernier dessin.
    pub(super) mesure_fenetre: super::defilement::Mesure,
    /// La sorte de fenêtre pour laquelle `defilement_fenetre` vaut.
    pub(super) fenetre_vue: Option<std::mem::Discriminant<Fenetre>>,
    /// Les dossiers exclus des scans (E1-9), tels qu'écrits dans les
    /// préférences.
    pub exclusions: Vec<String>,
    /// Les mêmes, résolues (`~` remplacé…), pour savoir si un dossier est exclu.
    pub exclusions_resolues: crate::scan::exclusions::Exclusions,
    /// Le fichier de préférences (E9-9) ; `None` : rien n'est enregistré
    /// (tests qui ne le demandent pas).
    pub preferences: Option<prefs::Fichier>,
    /// Les préférences au dernier enregistrement : un changement se voit
    /// en les comparant à l'état actuel.
    pub(super) preferences_vues: prefs::Preferences,
    /// Pourquoi le dernier enregistrement a échoué.
    pub erreur_preferences: Option<String>,
    /// Où chercher les programmes des commandes ; `None` : la variable `PATH`.
    /// Les tests y mettent un dossier jetable.
    pub chemins_programmes: Option<OsString>,
    /// Une session graphique est-elle là (pour ouvrir un fichier) ?
    pub session_graphique: bool,
    /// Les dernières lignes du journal, lues à l'ouverture de l'onglet Journal.
    pub journal: Vec<journal::Entree>,
    /// Le sous-onglet du Journal affiché : Actions ou Évolution (E1-8).
    pub sous_onglet_journal: super::onglet_journal::SousOngletJournal,
    /// L'historique des scans (sous-onglet Évolution).
    pub evolution: super::onglet_journal::Evolution,
    /// Ce que vaut la date d'ouverture des fichiers, partition par partition
    /// (E1-10). Vide (« peu fiable ») sauf dans le vrai programme.
    pub atime: crate::atime::Montages,
    /// De quoi répartir l'espace de n'importe quel dossier (E2-7).
    pub repartitions: crate::repartition::Repartitions,
    /// Le thème choisi dans les Réglages (E9-1).
    pub choix_theme: prefs::ChoixTheme,
    /// La langue choisie dans les Réglages (E9-7).
    pub choix_langue: prefs::ChoixLangue,
    /// La langue de l'environnement (`LC_ALL`, `LC_MESSAGES`, `LANG`), lue
    /// au lancement : celle du choix automatique.
    pub langue_environnement: crate::textes::Langue,
    /// Changer de langue change celle de tout le programme (le vrai
    /// programme), ou seulement celle du fil en cours (les tests, qui
    /// tournent en parallèle : chacun garde la sienne).
    pub langue_globale: bool,
    /// Le thème qui convient au fond du terminal, demandé au lancement.
    pub theme_terminal: super::theme::Theme,
    /// La variable `NO_COLOR` est posée (et non vide) : pas de couleurs en
    /// automatique.
    pub no_color: bool,
    /// Le dernier clic (sa cible et son heure), pour reconnaître un double-clic.
    /// `pub(super)` : visible dans le module `ui` (la vue et ses tests), pas au-delà.
    pub(super) dernier_clic: Option<(Cible, Instant)>,
}

impl Fenetre {
    /// Une fenêtre de texte (compte rendu, confirmation, liste de ce que
    /// perdrait un dossier) : ↑↓ et la molette font défiler son texte. Les
    /// autres (panier, corbeille, réglages) ont une ligne choisie, que ↑↓
    /// et la molette déplacent.
    pub fn a_texte_defilant(&self) -> bool {
        !matches!(
            self,
            Fenetre::Panier | Fenetre::Corbeille(_) | Fenetre::Reglages { .. }
        )
    }
}

/// Une fenêtre affichée par-dessus l'écran. Une seule à la fois.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fenetre {
    /// Le dernier message en entier (`M`, ou clic sur le message coupé ;
    /// AUDIT L3-3). `retour` : la fenêtre qu'il recouvre, rouverte à sa
    /// fermeture. `Box` : une fenêtre ne peut pas en contenir une autre
    /// directement (sa taille serait infinie) ; une `Box` la range ailleurs
    /// en mémoire et n'en garde que l'adresse.
    Message {
        texte: String,
        retour: Option<Box<Fenetre>>,
    },
    Panier,
    /// « Mettre à la corbeille ? ». `confirmer_choisi` : le bouton qui réagit
    /// à Entrée ; au départ, c'est « Annuler ».
    Confirmation {
        confirmer_choisi: bool,
    },
    /// Ce qu'a donné l'exécution, élément par élément.
    CompteRendu(CompteRendu),
    /// Ce que donnerait l'exécution (E4-8) : rien n'a été touché.
    Simulation(Simulation),
    /// « Supprimer définitivement de la corbeille ce qu'on vient d'y mettre ? »
    /// (D-12). On garde le compte rendu pour y revenir si on annule.
    ConfirmerLiberation {
        compte_rendu: CompteRendu,
        confirmer_choisi: bool,
    },
    /// L'espace rendu au disque.
    Liberation(Liberation),
    /// Le contenu des corbeilles (E4-7).
    Corbeille(VueCorbeille),
    /// « Supprimer définitivement ? » depuis la vue corbeille : l'élément
    /// choisi, ou tout (`tout`).
    ConfirmerCorbeille {
        vue: VueCorbeille,
        tout: bool,
        confirmer_choisi: bool,
    },
    /// « Lancer la commande officielle ? » (E3-7).
    ConfirmerCommande {
        demande: Demande,
        confirmer_choisi: bool,
    },
    /// Ce qu'a donné la commande : réussite, espace mesuré.
    BilanCommande(commande::Bilan),
    /// « Nettoyer Docker ? » : les commandes exactes ; s'il y a des volumes,
    /// une seconde étape les nomme un par un (D-33).
    ConfirmerDocker {
        lot: Vec<Demande>,
        volumes: Vec<String>,
        etape_volumes: bool,
        confirmer_choisi: bool,
    },
    /// Ce qu'a donné chaque commande du nettoyage Docker.
    BilanDocker(Vec<commande::Bilan>),
    /// La liste complète des fichiers que perdrait un dossier presque
    /// identique (E7-9) : paire, dossier (`a` ou non). La première ligne
    /// montrée est `App::defilement_fenetre`.
    Perdus {
        paire: usize,
        part_a: bool,
    },
    /// « Relire le dossier personnel pour les petits fichiers ? » (AUDIT
    /// D-2) : la recherche est lente, elle ne part jamais toute seule.
    /// `lancer_choisi` : le bouton qui réagit à Entrée (« Lancer » au
    /// départ : rien n'est modifié, seulement lu).
    LancerPetits {
        lancer_choisi: bool,
    },
    /// La répartition complète d'un dossier par catégorie (E2-7). La
    /// première ligne montrée est `App::defilement_fenetre`.
    Repartition {
        chemin: PathBuf,
        repartition: crate::repartition::Repartition,
    },
    /// Les réglages (E9-9), et celui qui est choisi.
    Reglages {
        selection: usize,
    },
}

/// Où en est la lecture des fichiers des paquets (S-13).
#[derive(Debug, Default)]
pub enum LecturePaquets {
    #[default]
    AFaire,
    EnCours(Receiver<Arc<Proprietaires>>),
    /// `Arc` : un pointeur partagé, pour passer la liste d'un fil à
    /// l'autre sans la recopier.
    Prete(Arc<Proprietaires>),
}

/// La vue corbeille : son contenu, lu à l'ouverture, et la ligne choisie.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VueCorbeille {
    pub entrees: Vec<EntreeCorbeille>,
    pub selection: usize,
    /// Le résultat de la dernière restauration ou suppression, écrit dans la
    /// fenêtre : la barre d'état est cachée dessous (AUDIT C-13).
    pub message: Option<String>,
}

impl VueCorbeille {
    pub fn taille(&self) -> u64 {
        self.entrees.iter().map(|e| e.taille).sum()
    }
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
            suspendre: false,
            palette: Palette::COULEURS_256,
            survol: None,
            zones: Zones::default(),
            defilement: 0,
            defilement_max: 0,
            config: None,
            scan: None,
            rescan: None,
            rescans_en_attente: Vec::new(),
            resume: None,
            message: None,
            explorateur: Explorateur::default(),
            regles: Regles::default(),
            panier: Panier::default(),
            gros: GrosFichiers::default(),
            caches: OngletCaches::default(),
            doublons: OngletDoublons::default(),
            dev: OngletDev::default(),
            docker: OngletDocker::default(),
            applis: OngletApplis::default(),
            racine_systeme: PathBuf::from("/"),
            environnement: Environnement::actuel(),
            couleur_treemap: Coloration::default(),
            bande_treemap: true,
            fenetre: None,
            contexte_corbeille: None,
            selection_panier: 0,
            commande_a_lancer: None,
            a_copier: None,
            lot_a_lancer: None,
            appli_en_desinstallation: None,
            paquets: LecturePaquets::default(),
            decalage: 0,
            decalage_vue: 0,
            defilement_horizontal: true,
            defilement_fenetre: 0,
            mesure_fenetre: super::defilement::Mesure::default(),
            fenetre_vue: None,
            exclusions: Vec::new(),
            exclusions_resolues: Default::default(),
            preferences: None,
            preferences_vues: prefs::Preferences::default(),
            erreur_preferences: None,
            depassement: 0,
            chemins_programmes: None,
            session_graphique: crate::ouvrir::session_graphique(),
            journal: Vec::new(),
            sous_onglet_journal: Default::default(),
            evolution: Default::default(),
            atime: Default::default(),
            repartitions: Default::default(),
            choix_theme: Default::default(),
            choix_langue: Default::default(),
            langue_environnement: crate::textes::Langue::Francais,
            langue_globale: false,
            theme_terminal: Default::default(),
            no_color: false,
            dernier_clic: None,
        }
    }
}

/// Ce que les vérifications git d'un ajout laissent au panier.
/// `#[derive(Default)]` : `VerifGit::default()` donne une liste vide et deux
/// `None`, sans avoir à l'écrire.
#[derive(Debug, Default)]
struct VerifGit {
    depots: Vec<PathBuf>,
    ignore_dans: Option<PathBuf>,
    avertissement: Option<String>,
}

impl App {
    /// L'application réelle : palette adaptée au terminal, index de l'utilisateur.
    pub fn nouvelle() -> anyhow::Result<Self> {
        let config = Config {
            destination: crate::index::emplacement::destination_utilisateur()?,
            // Pour les essais de bout en bout (CONTRIBUTING.md) : ne scanner
            // que ce dossier. Ne peut que réduire ce qui est lu.
            racine_scan: std::env::var_os("JDD_RACINE_SCAN")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
        };
        let mut app = Self::avec_config(config);
        app.palette = Palette::detecter();
        // https://no-color.org : posée et non vide, elle demande de se passer
        // de couleurs.
        app.no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        app.appliquer_theme();
        app.langue_environnement = crate::textes::detecter_dans_l_environnement();
        app.langue_globale = true;
        app.atime = crate::atime::Montages::actuels();
        // Les règles fournies, plus celles de l'utilisateur.
        if let Some(env) = Environnement::actuel() {
            let (regles, avertissements) =
                Regles::charger(&env, Some(&regles::dossier_utilisateur(&env)));
            app.regles = regles;
            if let Some(premier) = avertissements.first() {
                let autres = avertissements.len() - 1;
                app.message = Some(if autres > 0 {
                    format!("Règle ignorée : {premier} (+{autres} autres)")
                } else {
                    format!("Règle ignorée : {premier}")
                });
            }
            app.charger_preferences(prefs::chemin(&env.config));
        }
        Ok(app)
    }

    /// Une application avec cette configuration ; l'index existant est chargé.
    pub fn avec_config(config: Config) -> Self {
        let mut app = Self {
            config: Some(config),
            // Les règles fournies seulement : résultat identique sur toutes
            // les machines, quelles que soient les règles de l'utilisateur.
            regles: Environnement::actuel()
                .map(|env| Regles::integrees(&env))
                .unwrap_or_default(),
            ..Self::default() // « le reste comme dans `default()` »
        };
        app.charger_index();
        app
    }

    /// Ouvre l'index du dernier scan (s'il existe) : sa vue d'ensemble pour
    /// l'en-tête, et l'Explorateur.
    pub fn charger_index(&mut self) {
        let Some(config) = &self.config else { return };
        let fichier = config.destination.fichier_index();
        if !fichier.exists() {
            return;
        }
        match Index::ouvrir(&fichier) {
            Ok(index) => {
                // L'historique (E1-8) : ce scan y est noté s'il ne l'est pas
                // encore (un scan fait avec sudo, par exemple).
                if let Err(erreur) =
                    crate::historique::Historique::ouvrir(&config.destination.dossier)
                        .and_then(|mut h| h.importer(&index))
                {
                    self.message = Some(format!(
                        "Historique non mis à jour : {}",
                        self.decrire_base(&erreur, crate::historique::NOM_HISTORIQUE)
                    ));
                }
                self.relire_evolution();
                self.resume = index.resume().ok();
                self.explorateur.charger(index);
                // Les autres onglets lisent le même index (un seul est ouvert).
                if let Some(index) = self.explorateur.index() {
                    self.gros.charger(index);
                    if let Ok(ctx) = self.contexte() {
                        let corbeilles = contenu::corbeilles_connues(&ctx)
                            .into_iter()
                            .map(|c| c.dossier)
                            .collect();
                        self.gros.ignorer_corbeilles(corbeilles);
                    }
                    self.caches.charger(index, &self.regles);
                    self.dev.charger(index, self.environnement.as_ref());
                    self.repartitions = self.construire_repartitions(index);
                }
                // Les doublons trouvés portaient sur l'index précédent.
                self.doublons.oublier();
            }
            Err(erreur) => {
                self.resume = None;
                self.explorateur = Explorateur::default();
                self.repartitions = Default::default();
                self.message = Some(format!(
                    "Index illisible : {}",
                    self.decrire_base(&erreur, crate::index::emplacement::NOM_INDEX)
                ));
            }
        }
    }

    /// Les zones reconnues par leur usage et les totaux par type de l'index,
    /// pour la répartition (E2-7). Les onglets Caches et Dev sont déjà
    /// chargés ; les corbeilles sont cherchées dans l'index.
    fn construire_repartitions(
        &self,
        index: &crate::index::Index,
    ) -> crate::repartition::Repartitions {
        use crate::repartition::{Repartitions, Usage, Zone};
        let mut zones = Vec::new();
        for (liste, usage) in [
            (&self.caches.caches, Usage::Caches),
            (&self.caches.donnees, Usage::DonneesApplis),
        ] {
            for e in liste.iter().flat_map(|c| &c.emplacements) {
                zones.push(Zone {
                    chemin: e.chemin.clone(),
                    id: Some(e.dossier.id),
                    usage,
                    taille: e.dossier.totaux.taille_disque,
                });
            }
        }
        for r in self.dev.projets.iter().flat_map(|p| &p.regenerables) {
            zones.push(Zone {
                chemin: r.chemin.clone(),
                id: Some(r.id),
                usage: Usage::DevRegenerable,
                taille: r.taille_disque,
            });
        }
        for v in self.dev.outils.iter().flat_map(|g| &g.versions) {
            zones.push(Zone {
                chemin: v.chemin.clone(),
                id: Some(v.id),
                usage: Usage::OutilsDev,
                taille: v.taille_disque,
            });
        }
        if let Ok(ctx) = self.contexte() {
            for corbeille in contenu::corbeilles_connues(&ctx) {
                // La corbeille entière : ses fichiers et leurs fiches.
                let dossier = corbeille.dossier;
                if let Ok(Some((id, _))) = index.retrouver(&dossier)
                    && let Ok(taille) = index.taille_disque(id)
                {
                    zones.push(Zone {
                        chemin: dossier,
                        id: Some(id),
                        usage: Usage::Corbeille,
                        taille,
                    });
                }
            }
        }
        Repartitions::nouvelles(zones, index.types_des_dossiers().unwrap_or_default())
    }

    /// L'onglet Gros fichiers est-il à l'écran et utilisable ?
    pub fn gros_actif(&self) -> bool {
        self.onglet_actif == Onglet::GrosFichiers
            && self.scan.is_none()
            && self.fenetre.is_none()
            && self.explorateur.est_charge()
    }

    /// L'onglet Dev est-il à l'écran et utilisable ?
    pub fn dev_actif(&self) -> bool {
        self.onglet_actif == Onglet::Dev
            && self.scan.is_none()
            && self.fenetre.is_none()
            && self.explorateur.est_charge()
    }

    /// L'onglet Docker est-il à l'écran et utilisable ? (Il ne dépend pas
    /// de l'index : le moteur est interrogé directement.)
    pub fn docker_actif(&self) -> bool {
        self.onglet_actif == Onglet::Docker && self.scan.is_none() && self.fenetre.is_none()
    }

    /// Interroge (ou réinterroge) le moteur de conteneurs.
    pub fn charger_docker(&mut self) {
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        self.docker.charger(&path, &self.dev.projets);
    }

    /// L'onglet Applications est-il à l'écran et utilisable ?
    pub fn applis_actif(&self) -> bool {
        self.onglet_actif == Onglet::Applis && self.scan.is_none() && self.fenetre.is_none()
    }

    /// Lit les applications installées en arrière-plan (lecture seule).
    pub fn charger_applis(&mut self) {
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        let Some(env) = self.environnement.clone() else {
            self.message =
                Some("Dossier personnel inconnu ($HOME) : applications non lues.".into());
            return;
        };
        self.applis.charger(
            crate::applis::Sources {
                racine: self.racine_systeme.clone(),
                env,
                path,
            },
            self.regles.clone(),
        );
    }

    /// L'onglet Caches est-il à l'écran et utilisable ?
    pub fn caches_actif(&self) -> bool {
        self.onglet_actif == Onglet::Caches
            && self.scan.is_none()
            && self.fenetre.is_none()
            && self.explorateur.est_charge()
    }

    /// L'onglet Doublons est-il à l'écran et utilisable ?
    pub fn doublons_actif(&self) -> bool {
        self.onglet_actif == Onglet::Doublons
            && self.scan.is_none()
            && self.fenetre.is_none()
            && self.explorateur.est_charge()
    }

    /// Lance la recherche de doublons en arrière-plan (lecture seule).
    pub fn chercher_doublons(&mut self) {
        if self.doublons.cherche() || self.scan.is_some() {
            return;
        }
        let Some(config) = &self.config else { return };
        let Some(env) = Environnement::actuel() else {
            self.message = Some("Dossier personnel inconnu : recherche impossible.".into());
            return;
        };
        self.doublons.erreur = None;
        self.doublons.recherche = Some(Recherche::demarrer(
            config.destination.fichier_index(),
            self.regles.clone(),
            Preferences::pour(&env),
        ));
    }

    /// `i` dans l'onglet Doublons : lance la recherche d'images similaires
    /// en arrière-plan (E7-5, lecture seule). La mémoire des empreintes va
    /// dans le dossier de données privé, à côté du journal.
    pub fn chercher_images(&mut self) {
        if self.doublons.cherche() || self.scan.is_some() {
            return;
        }
        let Some(config) = &self.config else { return };
        let Some(env) = Environnement::actuel() else {
            self.message = Some("Dossier personnel inconnu : recherche impossible.".into());
            return;
        };
        let dossier = &config.destination.dossier;
        // Sans dossier de données utilisable, la recherche se fait quand même,
        // sans rien garder pour la suivante.
        let dossier_donnees = (emplacement::creer_dossier(dossier, None).is_ok()
            && emplacement::ouvrir_dossier_prive(dossier, None).is_ok())
        .then(|| dossier.clone());
        self.doublons.erreur = None;
        self.doublons.recherche_images = Some(RechercheImages::demarrer(
            config.destination.fichier_index(),
            dossier_donnees,
            self.regles.clone(),
            Preferences::pour(&env),
        ));
    }

    /// `f` dans l'onglet Doublons : d'abord la fenêtre qui prévient de la
    /// durée (AUDIT D-2).
    pub fn demander_petits(&mut self) {
        if self.doublons.cherche() || self.scan.is_some() {
            return;
        }
        self.fenetre = Some(Fenetre::LancerPetits {
            lancer_choisi: true,
        });
    }

    /// Confirmé : relit le dossier personnel (ou la racine de scan choisie
    /// par `JDD_RACINE_SCAN`) en arrière-plan, en lecture seule.
    pub fn chercher_petits(&mut self) {
        self.fenetre = None;
        if self.doublons.cherche() || self.scan.is_some() {
            return;
        }
        let Some(env) = Environnement::actuel() else {
            self.message = Some("Dossier personnel inconnu : recherche impossible.".into());
            return;
        };
        let racine = self
            .config
            .as_ref()
            .and_then(|c| c.racine_scan.clone())
            .unwrap_or_else(|| env.home.clone());
        self.doublons.erreur = None;
        self.doublons.recherche_petits = Some(RecherchePetits::demarrer(
            racine,
            self.regles.clone(),
            self.exclusions_resolues.clone(),
            Preferences::pour(&env),
        ));
    }

    /// Si la recherche de petits fichiers est finie, récupère ses groupes.
    /// À appeler à chaque tour de boucle.
    pub fn verifier_petits(&mut self) {
        if !self
            .doublons
            .recherche_petits
            .as_ref()
            .is_some_and(RecherchePetits::est_finie)
        {
            return;
        }
        let Some(recherche) = self.doublons.recherche_petits.take() else {
            return;
        };
        let duree = format::duree(recherche.debut.elapsed());
        match recherche.terminer() {
            Ok(resultats) => {
                let groupes = resultats.groupes.len();
                let gain: u64 = resultats
                    .groupes
                    .iter()
                    .map(crate::doublons::Groupe::gain)
                    .sum();
                let fichiers = resultats.bilan.fichiers;
                self.message = Some(if resultats.bilan.interrompue {
                    "Recherche des petits fichiers annulée : résultats partiels.".to_string()
                } else {
                    format!(
                        "Petits fichiers : {} groupe{} ({} récupérables) parmi {} fichier{} de 16 Ko à 1 Mo, en {duree}.",
                        format::nombre(groupes as u64),
                        format::pluriel(groupes),
                        format::taille(gain),
                        format::nombre(fichiers),
                        format::pluriel(fichiers),
                    )
                });
                self.doublons.recevoir_petits(resultats);
            }
            Err(erreur) => {
                self.doublons.erreur = Some(format!(
                    "Recherche des petits fichiers impossible : {}",
                    crate::erreur::chaine(&erreur)
                ))
            }
        }
    }

    /// Si la recherche d'images est finie, récupère ses groupes. À appeler
    /// à chaque tour de boucle.
    pub fn verifier_images(&mut self) {
        if !self
            .doublons
            .recherche_images
            .as_ref()
            .is_some_and(RechercheImages::est_finie)
        {
            return;
        }
        let Some(recherche) = self.doublons.recherche_images.take() else {
            return;
        };
        let interrompue = recherche.avancement.est_annule();
        match recherche.terminer() {
            Ok(resultats) => {
                let groupes = resultats.groupes.len();
                let mut texte = if interrompue {
                    "Recherche d'images annulée : résultats partiels.".to_string()
                } else {
                    format!(
                        "Images similaires : {} groupe{} parmi {} image{} examinée{}",
                        format::nombre(groupes as u64),
                        format::pluriel(groupes),
                        format::nombre(resultats.examinees),
                        format::pluriel(resultats.examinees as usize),
                        format::pluriel(resultats.examinees as usize),
                    )
                };
                let non: u64 = resultats.non_examinees.values().sum();
                if !interrompue && non > 0 {
                    let sortes: Vec<&str> = resultats.non_examinees.keys().copied().collect();
                    texte.push_str(&format!(
                        " ; {} non examinée{} ({})",
                        format::nombre(non),
                        format::pluriel(non as usize),
                        sortes.join(", ")
                    ));
                }
                if !interrompue {
                    texte.push_str(". À vérifier avant de supprimer : o pour les regarder.");
                }
                self.message = Some(texte);
                self.doublons.recevoir_images(resultats, interrompue);
            }
            Err(erreur) => {
                self.doublons.erreur = Some(format!(
                    "Recherche d'images impossible : {}",
                    crate::erreur::chaine(&erreur)
                ))
            }
        }
    }

    /// Si la recherche de doublons est finie, récupère ses groupes. À
    /// appeler régulièrement (à chaque tour de boucle).
    pub fn verifier_doublons(&mut self) {
        if !self
            .doublons
            .recherche
            .as_ref()
            .is_some_and(Recherche::est_finie)
        {
            return;
        }
        let Some(recherche) = self.doublons.recherche.take() else {
            return;
        };
        let interrompue = recherche.avancement.est_annule();
        match recherche.terminer() {
            Ok(resultats) => {
                self.message = Some(if interrompue {
                    "Recherche de doublons annulée : résultats partiels.".into()
                } else {
                    format!(
                        "Recherche terminée : {} groupe{} de doublons, {} paire{} de dossiers presque identiques.",
                        resultats.groupes.len(),
                        format::pluriel(resultats.groupes.len()),
                        resultats.presque.len(),
                        format::pluriel(resultats.presque.len())
                    )
                });
                self.doublons.recevoir(resultats, interrompue);
            }
            Err(erreur) => {
                self.doublons.erreur = Some(format!(
                    "Recherche impossible : {}",
                    crate::erreur::chaine(&erreur)
                ))
            }
        }
    }

    /// Les copies d'un groupe qui sont dans le panier.
    fn copies_au_panier(&self, g: usize) -> Vec<usize> {
        self.doublons.groupes[g]
            .copies
            .iter()
            .enumerate()
            .filter(|(_, c)| self.panier.etat(&c.chemin) == Etat::Coche)
            .map(|(i, _)| i)
            .collect()
    }

    /// Ajoute une copie au panier, avec son exemplaire gardé (S-14).
    fn ajouter_copie(&mut self, g: usize, c: usize) -> Result<Ajout, Refus> {
        let groupe = &self.doublons.groupes[g];
        let copie = &groupe.copies[c];
        let candidat = Candidat {
            chemin: copie.chemin.clone(),
            identite: Some(copie.identite),
            taille: copie.taille_disque,
            // Un dossier identique entre au panier en entier.
            est_dossier: copie.dossier.is_some(),
            id_dossier: copie.dossier.map(|d| d.id),
            est_partition: false,
            est_petits_fichiers: false,
        };
        let garde = groupe.pour_le_panier();
        self.ajouter_avec(candidat, Some(garde))
    }

    /// Ajoute une image similaire au panier, avec son exemplaire gardé :
    /// revérifiée par ressemblance avant la corbeille (E7-5).
    fn ajouter_image(&mut self, g: usize, i: usize) -> Result<Ajout, Refus> {
        let groupe = &self.doublons.images[g];
        let copie = &groupe.images[i].copie;
        let candidat = Candidat {
            chemin: copie.chemin.clone(),
            identite: Some(copie.identite),
            taille: copie.taille_disque,
            est_dossier: false,
            id_dossier: None,
            est_partition: false,
            est_petits_fichiers: false,
        };
        let garde = groupe.pour_le_panier();
        self.ajouter_avec(candidat, Some(garde))
    }

    /// Les images d'un groupe qui sont dans le panier.
    fn images_au_panier(&self, g: usize) -> Vec<usize> {
        self.doublons.images[g]
            .images
            .iter()
            .enumerate()
            .filter(|(_, im)| self.panier.etat(&im.copie.chemin) == Etat::Coche)
            .map(|(i, _)| i)
            .collect()
    }

    /// `Espace` sur une image similaire, ou sur son groupe (toutes ses
    /// images supprimables) : au panier, ou retirée.
    fn basculer_image(&mut self, g: usize, rang: Option<usize>) {
        let groupe = &self.doublons.images[g];
        if let Some(i) = rang {
            let copie = &groupe.images[i].copie;
            let nom = format::nom_affichable(&copie.chemin.to_string_lossy());
            self.message = Some(if i == groupe.garde {
                "C'est l'exemplaire gardé (★) : Entrée sur une autre image pour garder celle-là."
                    .into()
            } else if copie.protegee {
                "Cette image est dans un emplacement protégé : elle est gardée.".into()
            } else if self.panier.etat(&copie.chemin) == Etat::Coche {
                let chemin = copie.chemin.clone();
                self.panier.retirer(&chemin);
                format!("« {nom} » retirée du panier.")
            } else {
                match self.ajouter_image(g, i) {
                    Ok(Ajout::Ajoute { .. }) => format!(
                        "« {nom} » ajoutée au panier (à vérifier : elle ressemble à l'exemplaire ★, sans être identique)."
                    ),
                    Ok(Ajout::GardeMenace(_)) => {
                        "L'exemplaire gardé est dans le panier : retirez-le d'abord.".into()
                    }
                    Ok(_) => format!("« {nom} » est déjà dans le panier."),
                    Err(refus) => format!(
                        "« {nom} » ne peut pas aller au panier : {}.",
                        refus.explication()
                    ),
                }
            });
            return;
        }
        let supprimables: Vec<usize> = (0..groupe.images.len())
            .filter(|&i| i != groupe.garde && groupe.images[i].copie.supprimable())
            .collect();
        let au_panier = self.images_au_panier(g);
        if supprimables.iter().all(|i| au_panier.contains(i)) {
            for i in supprimables {
                let chemin = self.doublons.images[g].images[i].copie.chemin.clone();
                self.panier.retirer(&chemin);
            }
            self.message = Some("Images retirées du panier.".into());
            return;
        }
        let mut ajoutees = 0;
        let mut refus = None;
        for i in supprimables {
            if au_panier.contains(&i) {
                continue;
            }
            match self.ajouter_image(g, i) {
                Ok(Ajout::Ajoute { .. }) => ajoutees += 1,
                Ok(Ajout::GardeMenace(_)) => {
                    refus = Some("l'exemplaire gardé est dans le panier".to_string());
                }
                Ok(_) => {}
                Err(r) => refus = Some(r.explication()),
            }
        }
        let s = format::pluriel(ajoutees);
        self.message = Some(match refus {
            None => format!(
                "{ajoutees} image{s} ajoutée{s} au panier (à vérifier) ; l'exemplaire ★ reste."
            ),
            Some(r) => format!("{ajoutees} image{s} ajoutée{s} ; les autres : {r}."),
        });
    }

    /// `Entrée` sur une image similaire : la garder à la place de
    /// l'exemplaire actuel. Les images du groupe déjà au panier y restent,
    /// rattachées au nouvel exemplaire gardé (et revérifiées par rapport à
    /// lui avant la corbeille) ; la nouvelle gardée sort du panier.
    fn garder_image(&mut self, g: usize, i: usize) {
        if i == self.doublons.images[g].garde {
            return;
        }
        let au_panier = self.images_au_panier(g);
        for &j in &au_panier {
            let chemin = self.doublons.images[g].images[j].copie.chemin.clone();
            self.panier.retirer(&chemin);
        }
        self.doublons.images[g].garder(i);
        for j in au_panier.into_iter().filter(|&j| j != i) {
            let _ = self.ajouter_image(g, j);
        }
        if let Some(position) = self
            .doublons
            .lignes()
            .iter()
            .position(|l| *l == LigneDoublons::Image(g, i))
        {
            self.doublons.aller(position);
        }
        self.message = Some("Exemplaire gardé changé (★).".into());
    }

    /// `Espace` dans l'onglet Doublons : une copie, ou toutes les copies
    /// supprimables du groupe, entrent dans le panier ou en sortent.
    pub fn basculer_doublon(&mut self) {
        let Some(ligne) = self.doublons.selection() else {
            return;
        };
        match ligne {
            LigneDoublons::Copie(g, c) => {
                let groupe = &self.doublons.groupes[g];
                let copie = &groupe.copies[c];
                let nom = format::nom_affichable(&copie.chemin.to_string_lossy());
                if c == groupe.garde {
                    self.message = Some(
                        "C'est l'exemplaire gardé (★) : Entrée sur une autre copie pour garder celle-là."
                            .into(),
                    );
                } else if copie.protegee {
                    self.message = Some(
                        "Cette copie est dans un emplacement protégé : elle est gardée.".into(),
                    );
                } else if self.panier.etat(&copie.chemin) == Etat::Coche {
                    let chemin = copie.chemin.clone();
                    self.panier.retirer(&chemin);
                    self.message = Some(format!("« {nom} » retiré du panier."));
                } else {
                    self.message = Some(match self.ajouter_copie(g, c) {
                        Ok(Ajout::Ajoute { .. }) => format!("« {nom} » ajouté au panier."),
                        Ok(Ajout::GardeMenace(_)) => {
                            "L'exemplaire gardé est dans le panier : retirez-le d'abord.".into()
                        }
                        Ok(_) => format!("« {nom} » est déjà dans le panier."),
                        Err(refus) => format!(
                            "« {nom} » ne peut pas aller au panier : {}.",
                            refus.explication()
                        ),
                    });
                }
            }
            LigneDoublons::Section
            | LigneDoublons::SectionImages
            | LigneDoublons::SectionPetits => {}
            LigneDoublons::GroupeImages(g) => self.basculer_image(g, None),
            LigneDoublons::Image(g, i) => self.basculer_image(g, Some(i)),
            LigneDoublons::Paire(_) => {
                self.message = Some(
                    "Presque identiques : dépliez la paire (→), puis Espace sur le dossier à retirer."
                        .into(),
                );
            }
            LigneDoublons::Version(p, part_a) => self.basculer_version(p, part_a),
            LigneDoublons::Groupe(g) => {
                let groupe = &self.doublons.groupes[g];
                let supprimables: Vec<usize> = (0..groupe.copies.len())
                    .filter(|&c| c != groupe.garde && groupe.copies[c].supprimable())
                    .collect();
                let au_panier = self.copies_au_panier(g);
                if supprimables.iter().all(|c| au_panier.contains(c)) {
                    for c in supprimables {
                        let chemin = self.doublons.groupes[g].copies[c].chemin.clone();
                        self.panier.retirer(&chemin);
                    }
                    self.message = Some("Copies retirées du panier.".into());
                    return;
                }
                let mut refus = None;
                let mut ajoutees = 0;
                for c in supprimables {
                    if au_panier.contains(&c) {
                        continue;
                    }
                    match self.ajouter_copie(g, c) {
                        Ok(Ajout::Ajoute { .. }) => ajoutees += 1,
                        Ok(Ajout::GardeMenace(_)) => {
                            refus = Some("l'exemplaire gardé est dans le panier".to_string());
                        }
                        Ok(_) => {}
                        Err(r) => refus = Some(r.explication()),
                    }
                }
                let s = format::pluriel(ajoutees);
                self.message = Some(match refus {
                    None => {
                        format!("{ajoutees} copie{s} ajoutée{s} au panier ; l'exemplaire ★ reste.")
                    }
                    Some(r) => format!("{ajoutees} copie{s} ajoutée{s} ; les autres : {r}."),
                });
            }
        }
    }

    /// `Espace` sur un dossier presque identique (E7-9) : il entre au panier
    /// ou en sort. L'autre dossier de la paire y est rattaché comme
    /// « exemplaire gardé » : le panier refuse donc de prendre les deux.
    fn basculer_version(&mut self, p: usize, part_a: bool) {
        let rapprochement = &self.doublons.presque[p];
        let (part, reste) = rapprochement.cotes(part_a);
        let nom = format::nom_affichable(&part.chemin.to_string_lossy());
        if self.panier.etat(&part.chemin) == Etat::Coche {
            let chemin = part.chemin.clone();
            self.panier.retirer(&chemin);
            self.message = Some(format!("« {nom} » retiré du panier."));
            return;
        }
        let (perdus, octets) = (
            part.a_perdre().count(),
            part.a_perdre().map(|f| f.taille).sum(),
        );
        let candidat = Candidat {
            chemin: part.chemin.clone(),
            identite: Some(part.identite),
            taille: part.total(),
            est_dossier: true,
            id_dossier: None,
            est_partition: false,
            est_petits_fichiers: false,
        };
        let garde = rapprochement.pour_le_panier(part_a);
        let autre = format::nom_affichable(&reste.chemin.to_string_lossy());
        self.message = Some(match self.ajouter_avec(candidat, Some(garde)) {
            Ok(Ajout::Ajoute { .. }) if perdus > 1 => format!(
                "« {nom} » ajouté au panier : {} fichiers ({}) n'existent pas dans « {autre} » ou y sont dans une autre version.",
                format::nombre(perdus as u64),
                format::taille(octets)
            ),
            Ok(Ajout::Ajoute { .. }) => format!(
                "« {nom} » ajouté au panier : {} fichier ({}) n'existe pas dans « {autre} » ou y est dans une autre version.",
                format::nombre(perdus as u64),
                format::taille(octets)
            ),
            Ok(Ajout::GardeMenace(_)) => {
                format!("« {autre} » est dans le panier : on ne retire pas les deux versions.")
            }
            Ok(_) => format!("« {nom} » est déjà dans le panier."),
            Err(refus) => format!(
                "« {nom} » ne peut pas aller au panier : {}.",
                refus.explication()
            ),
        });
    }

    /// `d` sur un dossier presque identique : la liste complète de ce qu'il
    /// perdrait. Sur la ligne de la paire : celle du premier dossier.
    /// La répartition du dossier choisi dans l'Explorateur ou la Treemap
    /// (celui qu'on regarde, si c'est un fichier qui est choisi) : son
    /// chemin et ses parts. `None` sous 1 Mo, ou sans totaux par type.
    pub fn repartition_selection(&self) -> Option<(PathBuf, crate::repartition::Repartition)> {
        let ex = &self.explorateur;
        let (chemin, dossier) = match ex.ligne_selectionnee() {
            Some(l @ (Ligne::Dossier(d) | Ligne::Partition { dossier: d, .. })) => {
                (ex.chemin_de(l)?, d)
            }
            _ => {
                let (chemin, d) = ex.dossier_courant()?;
                (chemin.clone(), d)
            }
        };
        let r = self
            .repartitions
            .pour(&chemin, dossier.id, dossier.totaux.taille_disque)?;
        Some((chemin, r))
    }

    /// `g` : la répartition complète dans une fenêtre (E2-7).
    fn ouvrir_repartition(&mut self) {
        match self.repartition_selection() {
            Some((chemin, repartition)) => {
                self.fenetre = Some(Fenetre::Repartition {
                    chemin,
                    repartition,
                });
            }
            None if self.repartitions.a_des_types() => {
                self.message =
                    Some("Pas de répartition pour un dossier de moins de 1 Mo.".to_string());
            }
            None => {
                self.message = Some(
                    "Répartition inconnue : relancez un scan complet (r) pour la calculer."
                        .to_string(),
                );
            }
        }
    }

    /// Ouvre le dernier message en entier, par-dessus la fenêtre ouverte s'il
    /// y en a une. `false` s'il n'y a pas de message, ou s'il est déjà ouvert.
    fn lire_message(&mut self) -> bool {
        let Some(texte) = self.message.clone() else {
            return false;
        };
        if matches!(self.fenetre, Some(Fenetre::Message { .. })) {
            return false;
        }
        // `take` : la fenêtre ouverte passe dans `retour`, `None` à sa place.
        let retour = self.fenetre.take().map(Box::new);
        self.fenetre = Some(Fenetre::Message { texte, retour });
        true
    }

    /// Ferme le message et rouvre la fenêtre qu'il recouvrait.
    fn fermer_message(&mut self) {
        if let Some(Fenetre::Message { retour, .. }) = self.fenetre.take() {
            // `*b` : sort la fenêtre de sa `Box`.
            self.fenetre = retour.map(|b| *b);
        }
    }

    fn montrer_perdus(&mut self) {
        let (paire, part_a) = match self.doublons.selection() {
            Some(LigneDoublons::Version(p, part_a)) => (p, part_a),
            Some(LigneDoublons::Paire(p)) => (p, true),
            _ => return,
        };
        self.fenetre = Some(Fenetre::Perdus { paire, part_a });
    }

    /// `A` ou [Tout au panier] : les copies supprimables de **tous** les
    /// groupes entrent au panier (jamais l'exemplaire ★ ni une copie
    /// protégée). Si elles y sont déjà toutes, elles en sortent. Rien n'est
    /// supprimé ici : la corbeille se fait depuis le panier (« Libérer »),
    /// après confirmation et comparaison octet par octet (S-14).
    pub fn tout_au_panier(&mut self) {
        let copies: Vec<(usize, usize)> = self
            .doublons
            .groupes
            .iter()
            .enumerate()
            .flat_map(|(g, groupe)| {
                (0..groupe.copies.len())
                    .filter(move |&c| c != groupe.garde && groupe.copies[c].supprimable())
                    .map(move |c| (g, c))
            })
            .collect();
        if copies.is_empty() {
            return;
        }
        let au_panier = |app: &Self, (g, c): (usize, usize)| {
            app.panier.etat(&app.doublons.groupes[g].copies[c].chemin) == Etat::Coche
        };
        if copies.iter().all(|&gc| au_panier(self, gc)) {
            for (g, c) in copies {
                let chemin = self.doublons.groupes[g].copies[c].chemin.clone();
                self.panier.retirer(&chemin);
            }
            self.message = Some("Toutes les copies sont retirées du panier.".into());
            return;
        }
        let mut ajoutees = 0;
        let mut octets = 0;
        let mut refusees = 0;
        for (g, c) in copies {
            if au_panier(self, (g, c)) {
                continue;
            }
            match self.ajouter_copie(g, c) {
                Ok(Ajout::Ajoute { .. }) => {
                    ajoutees += 1;
                    octets += self.doublons.groupes[g].copies[c].taille_disque;
                }
                Ok(Ajout::GardeMenace(_)) | Err(_) => refusees += 1,
                Ok(_) => {}
            }
        }
        let s = format::pluriel(ajoutees);
        let mut texte = format!(
            "{ajoutees} copie{s} ajoutée{s} au panier ({}) ; les exemplaires ★ restent.",
            format::taille(octets)
        );
        if refusees > 0 {
            texte.push_str(&format!(
                " {refusees} refusée{} (Espace sur une copie pour savoir pourquoi).",
                format::pluriel(refusees)
            ));
        }
        texte.push_str(" p : ouvrir le panier, puis Libérer.");
        self.message = Some(texte);
    }

    /// `Entrée` sur une copie : la garder à la place de l'exemplaire actuel.
    /// Les copies du groupe déjà au panier y restent, rattachées au nouvel
    /// exemplaire gardé ; la nouvelle gardée sort du panier.
    pub fn garder_copie(&mut self) {
        if let Some(LigneDoublons::Image(g, i)) = self.doublons.selection() {
            self.garder_image(g, i);
            return;
        }
        let Some(LigneDoublons::Copie(g, c)) = self.doublons.selection() else {
            return;
        };
        if c == self.doublons.groupes[g].garde {
            return;
        }
        let au_panier = self.copies_au_panier(g);
        for &i in &au_panier {
            let chemin = self.doublons.groupes[g].copies[i].chemin.clone();
            self.panier.retirer(&chemin);
        }
        self.doublons.groupes[g].garder(c);
        for i in au_panier.into_iter().filter(|&i| i != c) {
            let _ = self.ajouter_copie(g, i);
        }
        // La sélection suit la copie, désormais en tête du groupe.
        if let Some(position) = self
            .doublons
            .lignes()
            .iter()
            .position(|l| *l == LigneDoublons::Copie(g, c))
        {
            self.doublons.aller(position);
        }
        self.message = Some("Exemplaire gardé changé (★).".into());
    }

    /// La Treemap est-elle à l'écran et utilisable ?
    pub fn treemap_actif(&self) -> bool {
        self.onglet_actif == Onglet::Treemap
            && self.scan.is_none()
            && self.fenetre.is_none()
            && self.explorateur.est_charge()
    }

    /// Dans la treemap, choisit le bloc suivant (`delta` = 1) ou précédent
    /// (-1), du plus gros au plus petit.
    fn deplacer_dans_treemap(&mut self, delta: isize) {
        let ordre = treemap::ordre(&self.explorateur.lignes);
        if ordre.is_empty() {
            return;
        }
        let position = ordre
            .iter()
            .position(|&i| i == self.explorateur.selection)
            .unwrap_or(0);
        let cible = position.saturating_add_signed(delta).min(ordre.len() - 1);
        self.explorateur.selectionner(ordre[cible]);
    }

    /// L'Explorateur est-il à l'écran et utilisable ?
    pub fn explorateur_actif(&self) -> bool {
        self.onglet_actif == Onglet::Explorer
            && self.scan.is_none()
            && self.fenetre.is_none()
            && self.explorateur.est_charge()
    }

    /// Lance un scan en arrière-plan, s'il n'y en a pas déjà un.
    pub fn lancer_scan(&mut self) {
        if self.scan.is_some() {
            return;
        }
        if self.rescan.is_some() {
            self.message = Some("Rescan d'un dossier en cours : réessayez dans un instant.".into());
            return;
        }
        let Some(config) = &self.config else {
            self.message = Some("Scan indisponible.".into());
            return;
        };
        let env = self.environnement.clone().or_else(Environnement::actuel);
        let exclusions = env
            .map(|env| crate::scan::exclusions::Exclusions::depuis(&self.exclusions, &env))
            .unwrap_or_default();
        let refus = exclusions.refusees.clone();
        match crate::scan::planifier(config.racine_scan.as_deref()) {
            Ok(plan) => {
                let plan = plan.avec_exclusions(exclusions);
                let exclues = plan.racines_exclues.len();
                self.scan = Some(TacheScan::demarrer(plan, Some(config.destination.clone())));
                self.message = match (refus.first(), exclues) {
                    (Some(premier), _) => Some(format!(
                        "Préférences : {premier}{}",
                        if refus.len() > 1 {
                            format!(" (+{} autres)", refus.len() - 1)
                        } else {
                            String::new()
                        }
                    )),
                    (None, 0) => None,
                    (None, n) => {
                        let s = format::pluriel(n);
                        Some(format!("{n} partition{s} exclue{s} par les Réglages."))
                    }
                };
            }
            Err(erreur) => {
                self.message = Some(format!(
                    "Scan impossible : {}",
                    crate::erreur::chaine(&erreur)
                ))
            }
        }
    }

    /// `R` : rescanne le dossier sélectionné dans l'Explorateur ou la
    /// Treemap (E1-7). Pour un fichier, c'est son dossier qui est relu.
    pub fn rescanner_selection(&mut self) {
        let Some(chemin) = self.explorateur.chemin_selection() else {
            return;
        };
        if self.scan.is_some() {
            self.message = Some("Un scan complet est en cours.".into());
            return;
        }
        let Some(cible) = self
            .explorateur
            .index()
            .and_then(|index| index.cible_de_rescan(&chemin).ok().flatten())
        else {
            return;
        };
        if self.exclusions_resolues.couvre(&cible) {
            self.message = Some(format!(
                "« {} » est exclu des scans (Réglages) : rien à relire.",
                nom_court(&cible)
            ));
            return;
        }
        let annonce = if self.rescan.is_some() {
            format!(
                "{} sera rescanné après le rescan en cours.",
                cible.display()
            )
        } else {
            format!("Rescan de {}…", cible.display())
        };
        self.demander_rescan(vec![cible]);
        self.message = Some(annonce);
    }

    /// Après la corbeille (mise, restauration, suppression) : rescanne ce
    /// qui a changé, pour que l'index dise tout de suite la vérité. Chaque
    /// chemin est ramené au plus proche dossier connu de l'index ; un chemin
    /// hors des zones scannées est ignoré. Renvoie `true` si un rescan a été
    /// demandé.
    fn rescanner_apres(&mut self, chemins: Vec<PathBuf>) -> bool {
        let Some(index) = self.explorateur.index() else {
            return false;
        };
        let cibles: Vec<PathBuf> = chemins
            .iter()
            .filter_map(|c| index.cible_de_rescan(c).ok().flatten())
            .collect();
        if cibles.is_empty() {
            return false;
        }
        self.demander_rescan(cibles);
        true
    }

    /// Met des dossiers dans la file des rescans, et lance le premier si
    /// rien ne tourne.
    pub fn demander_rescan(&mut self, chemins: Vec<PathBuf>) {
        for chemin in chemins {
            if !self.rescans_en_attente.contains(&chemin) {
                self.rescans_en_attente.push(chemin);
            }
        }
        self.lancer_rescan_suivant();
    }

    /// Lance, en un seul parcours, tous les rescans en attente.
    fn lancer_rescan_suivant(&mut self) {
        if self.scan.is_some() || self.rescan.is_some() || self.rescans_en_attente.is_empty() {
            return;
        }
        let Some(config) = &self.config else {
            self.rescans_en_attente.clear();
            return;
        };
        let destination = config.destination.clone();
        let exclusions = self.exclusions_resolues.clone();
        let chemins: Vec<PathBuf> = std::mem::take(&mut self.rescans_en_attente)
            .into_iter()
            .filter(|c| !exclusions.couvre(c))
            .collect();
        let plan = crate::scan::planifier_rescan(&chemins).avec_exclusions(exclusions);
        if plan.racines.is_empty() {
            return;
        }
        self.rescan = Some(TacheScan::demarrer_rescan(plan, destination));
    }

    /// Si le rescan ciblé est terminé : message, index rechargé à la même
    /// place, puis rescan suivant.
    fn verifier_rescan(&mut self) {
        if !self.rescan.as_ref().is_some_and(TacheScan::est_fini) {
            return;
        }
        let Some(rescan) = self.rescan.take() else {
            return;
        };
        let mut a_recharger = false;
        self.message = Some(match rescan.terminer() {
            Ok(bilan) if bilan.interrompu => "Rescan annulé : l'index est inchangé.".to_string(),
            Ok(bilan) => {
                a_recharger = true;
                message_rescan(bilan.greffe.as_ref(), bilan.duree)
            }
            Err(erreur) => format!("Échec du rescan : {}", crate::erreur::chaine(&erreur)),
        });
        if a_recharger {
            self.recharger_index();
        }
        self.lancer_rescan_suivant();
    }

    /// Recharge l'index en gardant la place de l'utilisateur dans
    /// l'Explorateur, et ce qu'il a déjà mis à la corbeille masqué.
    fn recharger_index(&mut self) {
        let place = self.explorateur.place();
        let masques = self.explorateur.masques().to_vec();
        self.charger_index();
        self.explorateur.retrouver_place(&place);
        if !masques.is_empty() {
            self.gros.masquer(&masques);
            self.caches.masquer(&masques);
            self.dev.masquer(&masques);
            self.explorateur.masquer(masques);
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
        self.verifier_rescan();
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
                "Scan terminé en {} : {} fichier{}, {} sur disque.{}",
                format::duree(bilan.duree),
                format::nombre(bilan.total.fichiers),
                format::pluriel(bilan.total.fichiers),
                format::taille(bilan.total.taille_disque),
                match bilan.exclus {
                    0 => String::new(),
                    1 => " 1 dossier exclu (Réglages).".to_string(),
                    n => format!(" {n} dossiers exclus (Réglages)."),
                }
            ),
            Err(erreur) => format!("Échec du scan : {}", crate::erreur::chaine(&erreur)),
        });
        self.charger_index();
        // Les rescans demandés pendant le scan (après la corbeille, par
        // exemple) : le scan a pu passer avant le changement.
        self.lancer_rescan_suivant();
    }

    /// À la fermeture : arrête proprement un scan en cours.
    pub fn arreter(&mut self) {
        if let Some(rescan) = self.rescan.take() {
            rescan.annuler();
            let _ = rescan.terminer();
        }
        if let Some(scan) = self.scan.take() {
            scan.annuler();
            let _ = scan.terminer();
        }
    }

    /// Met à jour l'état selon la touche pressée.
    ///
    /// `&mut self` : la méthode a le droit de modifier l'`App`. Rust garantit
    /// qu'à ce moment personne d'autre ne la lit ou ne la modifie.
    /// Une touche, puis l'enregistrement des préférences si elle en a changé.
    pub fn gerer_touche(&mut self, touche: KeyEvent) {
        self.traiter_touche(touche);
        self.suivre_preferences();
    }

    fn traiter_touche(&mut self, touche: KeyEvent) {
        let ctrl = touche.modifiers.contains(KeyModifiers::CONTROL);

        // Défilement horizontal (E9-4), partout, fenêtres comprises.
        if touche.modifiers.contains(KeyModifiers::SHIFT) && !ctrl {
            match touche.code {
                KeyCode::Right => return self.defiler_horizontalement(true),
                KeyCode::Left => return self.defiler_horizontalement(false),
                KeyCode::Home => {
                    self.decalage = 0;
                    return;
                }
                _ => {}
            }
        }

        // Le dernier message en entier, partout, fenêtres comprises.
        if touche.code == KeyCode::Char('M') && !ctrl && self.lire_message() {
            return;
        }
        if self.fenetre.is_some() && !ctrl {
            self.gerer_touche_fenetre(touche.code);
            return;
        }
        if self.explorateur_actif() && !ctrl && self.gerer_touche_explorateur(touche.code) {
            return;
        }
        if self.treemap_actif() && !ctrl && self.gerer_touche_treemap(touche.code) {
            return;
        }
        if self.doublons_actif() && !ctrl && self.gerer_touche_doublons(touche.code) {
            return;
        }
        if self.gros_actif() && !ctrl && self.gerer_touche_gros(touche.code) {
            return;
        }
        if self.caches_actif() && !ctrl && self.gerer_touche_caches(touche.code) {
            return;
        }
        if self.dev_actif() && !ctrl && self.gerer_touche_dev(touche.code) {
            return;
        }
        if self.docker_actif() && !ctrl && self.gerer_touche_docker(touche.code) {
            return;
        }
        if self.applis_actif() && !ctrl && self.gerer_touche_applis(touche.code) {
            return;
        }
        if self.evolution_actif() && !ctrl && self.gerer_touche_evolution(touche.code) {
            return;
        }
        // Tab et Maj+Tab passent d'abord d'un sous-onglet du Journal à l'autre.
        if self.onglet_actif == Onglet::Journal
            && self.config.is_some()
            && self.fenetre.is_none()
            && !ctrl
        {
            let avancer = match touche.code {
                KeyCode::Tab => Some(true),
                KeyCode::BackTab => Some(false),
                _ => None,
            };
            if let Some(avancer) = avancer
                && self.sous_onglet_journal_suivant(avancer)
            {
                return;
            }
        }

        match touche.code {
            KeyCode::Char('q') => self.doit_quitter = true,
            KeyCode::Char('c') if ctrl => self.doit_quitter = true,
            KeyCode::Char('z') if ctrl => self.suspendre = true,
            KeyCode::Char('r') => self.lancer_scan(),
            KeyCode::Char('C') => self.copier_commande(),
            KeyCode::Char('p') => self.ouvrir_panier(),
            KeyCode::Char(',') => self.ouvrir_reglages(),
            // La corbeille s'ouvre depuis tous les onglets (AUDIT D-4).
            KeyCode::Char('c') => self.ouvrir_corbeille(),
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

    /// Les touches propres à l'Explorateur. Renvoie `true` si la touche a servi.
    fn gerer_touche_explorateur(&mut self, code: KeyCode) -> bool {
        let ex = &mut self.explorateur;
        let page = isize::try_from(ex.hauteur.max(1)).unwrap_or(10);
        match code {
            KeyCode::Down => ex.deplacer(1),
            KeyCode::Up => ex.deplacer(-1),
            KeyCode::PageDown => ex.deplacer(page),
            KeyCode::PageUp => ex.deplacer(-page),
            KeyCode::Home => ex.aller_au_debut(),
            KeyCode::End => ex.aller_a_la_fin(),
            KeyCode::Enter | KeyCode::Right => ex.ouvrir_selection(),
            KeyCode::Backspace | KeyCode::Left => ex.remonter(),
            KeyCode::Char('s') => ex.trier_par(ex.tri.suivant()),
            KeyCode::Char('d') => ex.basculer_details(),
            KeyCode::Char(' ') => self.basculer_panier(),
            KeyCode::Char('x') => self.demander_commande(),
            KeyCode::Char('t') => self.bande_treemap = !self.bande_treemap,
            KeyCode::Char('e') => self.basculer_exclusion(),
            KeyCode::Char('R') => self.rescanner_selection(),
            KeyCode::Char('g') => self.ouvrir_repartition(),
            KeyCode::Char('o') => self.ouvrir_element(crate::ouvrir::Mode::Ouvrir),
            KeyCode::Char('O') => self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier),
            _ => return false,
        }
        true
    }

    /// Les touches de la Treemap. Renvoie `true` si la touche a servi.
    fn gerer_touche_treemap(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Down | KeyCode::Right => self.deplacer_dans_treemap(1),
            KeyCode::Up | KeyCode::Left => self.deplacer_dans_treemap(-1),
            KeyCode::Home => self.deplacer_dans_treemap(isize::MIN),
            KeyCode::End => self.deplacer_dans_treemap(isize::MAX),
            KeyCode::Enter => self.explorateur.ouvrir_selection(),
            KeyCode::Backspace => self.explorateur.remonter(),
            KeyCode::Char('m') => self.couleur_treemap = self.couleur_treemap.suivante(),
            KeyCode::Char('e') => self.basculer_exclusion(),
            KeyCode::Char('R') => self.rescanner_selection(),
            KeyCode::Char('g') => self.ouvrir_repartition(),
            KeyCode::Char('d') => self.explorateur.basculer_details(),
            KeyCode::Char(' ') => self.basculer_panier(),
            KeyCode::Char('x') => self.demander_commande(),
            KeyCode::Char('o') => self.ouvrir_element(crate::ouvrir::Mode::Ouvrir),
            KeyCode::Char('O') => self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier),
            _ => return false,
        }
        true
    }

    /// Les touches de l'onglet Doublons. Renvoie `true` si la touche a servi.
    fn gerer_touche_doublons(&mut self, code: KeyCode) -> bool {
        if self.doublons.cherche() {
            // Pendant une recherche : seule Échap (l'annuler) est propre à l'onglet.
            if code == KeyCode::Esc {
                self.doublons.annuler_recherche();
                return true;
            }
            return false;
        }
        if code == KeyCode::Char('i') {
            self.chercher_images();
            return true;
        }
        if code == KeyCode::Char('f') {
            self.demander_petits();
            return true;
        }
        if !self.doublons.resultats() {
            if code == KeyCode::Enter {
                self.chercher_doublons();
                return true;
            }
            return false;
        }
        let page = isize::try_from(self.doublons.curseur.hauteur.max(1)).unwrap_or(1);
        match code {
            KeyCode::Down => self.doublons.deplacer(1),
            KeyCode::Up => self.doublons.deplacer(-1),
            KeyCode::PageDown => self.doublons.deplacer(page),
            KeyCode::PageUp => self.doublons.deplacer(-page),
            KeyCode::Home => self.doublons.aller(0),
            KeyCode::End => self.doublons.aller(usize::MAX),
            KeyCode::Right | KeyCode::Left => self.doublons.basculer_depli(),
            KeyCode::Enter => match self.doublons.selection() {
                Some(LigneDoublons::Copie(..) | LigneDoublons::Image(..)) => self.garder_copie(),
                _ => self.doublons.basculer_depli(),
            },
            KeyCode::Char(' ') => self.basculer_doublon(),
            KeyCode::Char('A') => self.tout_au_panier(),
            KeyCode::Char('o') => self.ouvrir_element(crate::ouvrir::Mode::Ouvrir),
            KeyCode::Char('O') => self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier),
            KeyCode::Char('d') if self.doublons.paire_choisie().is_some() => self.montrer_perdus(),
            KeyCode::Char('d') => self.explorateur.basculer_details(),
            _ => return false,
        }
        true
    }

    /// Les touches de l'onglet Docker. Renvoie `true` si la touche a servi.
    fn gerer_touche_docker(&mut self, code: KeyCode) -> bool {
        let page =
            isize::try_from(self.docker.curseur().map_or(1, |c| c.hauteur.max(1))).unwrap_or(1);
        match code {
            KeyCode::Down => self.docker.deplacer(1),
            KeyCode::Up => self.docker.deplacer(-1),
            KeyCode::PageDown => self.docker.deplacer(page),
            KeyCode::PageUp => self.docker.deplacer(-page),
            KeyCode::Home => self.docker.aller(0),
            KeyCode::End => self.docker.aller(usize::MAX),
            KeyCode::Tab => return self.docker.sous_onglet_suivant(),
            KeyCode::BackTab => return self.docker.sous_onglet_precedent(),
            KeyCode::Char('a') => self.charger_docker(),
            KeyCode::Char(' ') => self.message = Some(self.docker.basculer()),
            KeyCode::Char('x') => self.demander_nettoyage_docker(),
            KeyCode::Char('j') if self.docker.sous_onglet == SousOngletDocker::Cache => {
                self.docker.retention_suivante()
            }
            KeyCode::Char('g') if self.docker.sous_onglet == SousOngletDocker::Images => {
                self.docker.tags_suivants()
            }
            _ => return false,
        }
        true
    }

    /// Les touches de l'onglet Applications. Renvoie `true` si la touche a servi.
    fn gerer_touche_applis(&mut self, code: KeyCode) -> bool {
        let page = isize::try_from(self.applis.curseur().hauteur.max(1)).unwrap_or(1);
        match code {
            KeyCode::Down => self.applis.deplacer(1),
            KeyCode::Up => self.applis.deplacer(-1),
            KeyCode::PageDown => self.applis.deplacer(page),
            KeyCode::PageUp => self.applis.deplacer(-page),
            KeyCode::Home => self.applis.aller(0),
            KeyCode::End => self.applis.aller(usize::MAX),
            KeyCode::Tab => return self.applis.sous_onglet_suivant(),
            KeyCode::BackTab => return self.applis.sous_onglet_precedent(),
            KeyCode::Char('a') => self.charger_applis(),
            KeyCode::Char('t') if self.applis.sous_onglet == SousOngletApplis::Paquets => {
                self.applis.basculer_tous()
            }
            KeyCode::Right | KeyCode::Left | KeyCode::Enter => self.applis.basculer_depli(),
            KeyCode::Char(' ') => self.basculer_applis(),
            KeyCode::Char('x') => self.demander_desinstallation_appli(),
            KeyCode::Char('O') => self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier),
            _ => return false,
        }
        true
    }

    /// Espace dans l'onglet Applications (D-35). Sur une trace : elle entre
    /// au panier ou en sort. Sur une appli qui s'enlève par la corbeille :
    /// son dossier, son lanceur et ses caches ● entrent au panier (ou en sortent tous),
    /// et elle se déplie pour montrer ses traces ▲, à cocher une à une.
    /// Sur une appli qui a son gestionnaire : le message dit quoi faire.
    pub fn basculer_applis(&mut self) {
        let (Some(ligne), Some(appli)) = (
            self.applis.ligne_choisie(),
            self.applis.selection().cloned(),
        ) else {
            return;
        };
        let nom = format::nom_affichable(&appli.nom);
        let i = match ligne {
            LigneApplis::Trace(_, t) => {
                let trace = &appli.traces[t];
                let affiche = format::nom_affichable(
                    &trace
                        .chemin
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                );
                match candidat_appli(&trace.chemin, trace.taille) {
                    Some(candidat) => {
                        self.basculer_candidat(candidat, &affiche);
                        self.panier.completer(
                            &trace.chemin,
                            trace.risque,
                            &format!("{} de {}", trace.nature, appli.nom),
                        );
                    }
                    None => self.message = Some(format!("« {affiche} » n'existe plus.")),
                }
                return;
            }
            LigneApplis::Appli(i) => i,
        };
        if appli.taille_a_venir {
            self.message = Some(self.taille_a_venir(&nom));
            return;
        }
        let pieces = crate::applis::d_office(&appli);
        if pieces.is_empty() {
            self.message = Some(if appli.origine == crate::applis::Origine::Reste {
                format!(
                    "« {nom} » : ses dossiers se cochent un à un, après vérification (→, puis Espace)."
                )
            } else if self.applis.desinstalle(self.applis.sous_onglet, i) || appli.traces.is_empty()
            {
                if appli.traces.is_empty() {
                    format!("« {nom} » : aucune trace à mettre au panier.")
                } else {
                    format!("« {nom} » : ses traces se cochent une à une (→, puis Espace).")
                }
            } else {
                format!(
                    "« {nom} » se désinstalle par x. Ses traces se cochent une à une \
                         (→, puis Espace)."
                )
            });
            return;
        }
        if pieces
            .iter()
            .all(|p| self.panier.etat(&p.chemin) != Etat::Absent)
        {
            for p in &pieces {
                self.panier.retirer(&p.chemin);
            }
            self.message = Some(format!("« {nom} » retiré du panier."));
            return;
        }
        let mut ajoutes = 0;
        let mut octets = 0;
        let mut refus: Option<String> = None;
        for p in &pieces {
            if self.panier.etat(&p.chemin) != Etat::Absent {
                continue;
            }
            let Some(candidat) = candidat_appli(&p.chemin, p.taille) else {
                continue;
            };
            match self.ajouter_candidat(candidat) {
                Ok(Ajout::Ajoute { .. }) => {
                    ajoutes += 1;
                    octets += p.taille;
                    self.panier.completer(
                        &p.chemin,
                        p.risque,
                        &format!("{} de {}", p.nature, appli.nom),
                    );
                }
                Ok(_) => {}
                Err(r) => refus = refus.or(Some(r.explication())),
            }
        }
        self.applis.deplies[self.applis.sous_onglet.rang()].insert(i);
        let a_cocher = appli
            .traces
            .iter()
            .filter(|t| !crate::applis::part_d_office(t))
            .count();
        let mut texte = format!(
            "« {nom} » : {ajoutes} élément{} au panier ({}).",
            format::pluriel(ajoutes),
            format::taille(octets)
        );
        if a_cocher > 0 {
            texte.push_str(&if a_cocher > 1 {
                format!(" {a_cocher} traces de configuration ou de données : à cocher une à une.")
            } else {
                " 1 trace de configuration ou de données : à cocher à part.".to_string()
            });
        }
        if let Some(r) = refus {
            texte.push_str(&format!(" Refusé : {r}."));
        }
        self.message = Some(texte);
    }

    /// Le refus d'Espace et de `x` sur une installation manuelle pas encore
    /// mesurée (AUDIT L6-7) : le panier et le compte rendu ont besoin de sa
    /// taille.
    fn taille_a_venir(&self, nom: &str) -> String {
        match self.applis.mesure_en_cours() {
            Some((faites, total)) => format!(
                "« {nom} » : taille en cours de mesure ({faites} sur {total}), \
                 à mettre au panier une fois mesurée. Ses traces se cochent déjà (→, puis Espace)."
            ),
            None => format!(
                "« {nom} » : taille inconnue, mesure interrompue. a : relire les applications."
            ),
        }
    }

    /// `x` dans l'onglet Applications (D-35) : la commande officielle
    /// (confirmée, puis lancée dans le terminal), la page de
    /// désinstallation de Steam, ou ce qu'il faut faire.
    pub fn demander_desinstallation_appli(&mut self) {
        let (Some(appli), Some(rang)) =
            (self.applis.selection().cloned(), self.applis.rang_choisi())
        else {
            return;
        };
        let nom = format::nom_affichable(&appli.nom);
        if appli.taille_a_venir {
            self.message = Some(self.taille_a_venir(&nom));
            return;
        }
        if self.applis.desinstalle(self.applis.sous_onglet, rang) {
            self.message = Some(format!(
                "« {nom} » est déjà désinstallé : ses traces se cochent une à une (Espace)."
            ));
            return;
        }
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        let donnees = self
            .environnement
            .as_ref()
            .map(|e| e.donnees.clone())
            .unwrap_or_default();
        self.message = Some(
            match crate::applis::desinstallation(&appli, &path, &donnees, self.session_graphique) {
                Ok(crate::applis::Desinstallation::Commande(demande)) => {
                    self.appli_en_desinstallation =
                        Some((appli.id.clone(), demande.arguments.clone()));
                    self.fenetre = Some(Fenetre::ConfirmerCommande {
                        demande,
                        confirmer_choisi: false,
                    });
                    return;
                }
                Ok(crate::applis::Desinstallation::Steam(ouverture)) => {
                    crate::ouvrir::lancer(ouverture);
                    format!(
                        "Steam s'ouvre et demande confirmation pour « {nom} ». Ensuite, a relit \
                         la liste : son préfixe Proton et son cache de shaders y apparaîtront."
                    )
                }
                Ok(crate::applis::Desinstallation::Indication(texte)) => {
                    format!("« {nom} » : rien à lancer d'ici ; {texte}.")
                }
                Ok(crate::applis::Desinstallation::Panier) => format!(
                    "« {nom} » s'enlève par le panier : Espace (dossier, lanceur et caches) ; → pour \
                     choisir ses autres traces."
                ),
                Err(raison) => format!("« {nom} » : {raison}."),
            },
        );
    }

    /// Les touches de l'onglet Dev. Renvoie `true` si la touche a servi.
    fn gerer_touche_dev(&mut self, code: KeyCode) -> bool {
        let page = isize::try_from(self.dev.curseur.hauteur.max(1)).unwrap_or(1);
        match code {
            KeyCode::Down => self.dev.deplacer(1),
            KeyCode::Up => self.dev.deplacer(-1),
            KeyCode::PageDown => self.dev.deplacer(page),
            KeyCode::PageUp => self.dev.deplacer(-page),
            KeyCode::Home => self.dev.aller(0),
            KeyCode::End => self.dev.aller(usize::MAX),
            KeyCode::Right | KeyCode::Left | KeyCode::Enter => self.dev.basculer_depli(),
            KeyCode::Tab => return self.dev.sous_onglet_suivant(),
            KeyCode::BackTab => return self.dev.sous_onglet_precedent(),
            KeyCode::Char(' ') => self.basculer_dev(),
            KeyCode::Char('x') if self.dev.sous_onglet == SousOnglet::Inutilises => {
                self.demander_desinstallation()
            }
            KeyCode::Char('s') if self.dev.sous_onglet == SousOnglet::Projets => self.dev.trier(),
            KeyCode::Char('o') => self.ouvrir_element(crate::ouvrir::Mode::Ouvrir),
            KeyCode::Char('O') => self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier),
            _ => return false,
        }
        true
    }

    /// `Espace` dans l'onglet Dev : un dossier régénérable, ou tous ceux du
    /// projet, entrent au panier ou en sortent (E5-11). Jamais tant que le
    /// projet a du travail git en danger (principe 5), ni un dossier suivi
    /// par git (le retirer modifierait le dépôt).
    pub fn basculer_dev(&mut self) {
        match self.dev.sous_onglet {
            SousOnglet::Outils => {
                self.message = Some(
                    "Outils installés : lecture seule. Les versions qu'aucun projet n'utilise \
                     sont dans le sous-onglet Inutilisés."
                        .into(),
                );
                return;
            }
            SousOnglet::Inutilises => {
                self.basculer_inutilise();
                return;
            }
            SousOnglet::Projets => {}
        }
        let Some(ligne) = self.dev.selection() else {
            return;
        };
        let (p, rangs): (usize, Vec<usize>) = match ligne {
            LigneDev::Projet(p) => (p, (0..self.dev.projets[p].regenerables.len()).collect()),
            LigneDev::Regenerable(p, r) => (p, vec![r]),
        };
        let projet = &self.dev.projets[p];
        let nom = format::nom_affichable(&projet.nom());
        if rangs.is_empty() {
            self.message = Some(format!("« {nom} » n'a aucun dossier régénérable."));
            return;
        }
        let chemins: Vec<PathBuf> = rangs
            .iter()
            .map(|&r| projet.regenerables[r].chemin.clone())
            .collect();
        if chemins.iter().all(|c| self.panier.etat(c) != Etat::Absent) {
            for c in &chemins {
                self.panier.retirer(c);
            }
            self.message = Some(format!("Dossiers de « {nom} » retirés du panier."));
            return;
        }
        let depot = projet.git.then(|| projet.chemin.clone());
        let mut ajoutes = 0;
        let mut octets = 0;
        let mut refus: Option<String> = None;
        // Le même pour tous les dossiers d'un projet : affiché une fois.
        let mut avertissement = String::new();
        for r in rangs {
            let reg = self.dev.projets[p].regenerables[r].clone();
            if self.panier.etat(&reg.chemin) != Etat::Absent {
                continue;
            }
            if let Some(depot) = &depot
                && crate::dev::projets::suivi_par_git(depot, &reg.chemin)
            {
                refus = Some(format!(
                    "« {} » est suivi par git",
                    reg.chemin.file_name().unwrap_or_default().to_string_lossy()
                ));
                continue;
            }
            let candidat = Candidat {
                chemin: reg.chemin.clone(),
                identite: Some(reg.identite),
                taille: reg.taille_disque,
                est_dossier: true,
                id_dossier: Some(reg.id),
                est_partition: false,
                est_petits_fichiers: false,
            };
            match self.ajouter_candidat(candidat) {
                Ok(Ajout::Ajoute { .. }) => {
                    ajoutes += 1;
                    octets += reg.taille_disque;
                    if avertissement.is_empty() {
                        avertissement = self.avertissement_ajout(&reg.chemin);
                    }
                }
                Ok(_) => {}
                Err(r) => refus = Some(r.explication()),
            }
        }
        let s = format::pluriel(ajoutes);
        let mut texte = format!(
            "{ajoutes} dossier{s} de « {nom} » ajouté{s} au panier ({}).",
            format::taille(octets)
        );
        if let Some(r) = refus {
            texte.push_str(&format!(" Refusé : {r}."));
        }
        texte.push_str(&avertissement);
        self.message = Some(texte);
    }

    /// La commande officielle qui désinstalle la version `v` du groupe `g`,
    /// prête à lancer (E5-10, règle 7), ou pourquoi elle ne l'est pas.
    /// Mêmes garde-fous que pour les règles (S-10) : pas de shell, un
    /// programme trouvé dans le `PATH` ; et un nom de version qui pourrait
    /// passer pour une option (`-…`) ou contient un caractère de contrôle
    /// n'est pas lancé.
    pub fn preparer_desinstallation(
        &self,
        g: usize,
        v: usize,
    ) -> Result<commande::Demande, String> {
        let groupe = &self.dev.outils[g];
        let version = &groupe.versions[v];
        let Some(programme) = version.desinstaller.first() else {
            return Err("Pas de commande officielle.".into());
        };
        if version.version.starts_with('-')
            || version
                .desinstaller
                .iter()
                .any(|a| commande::caractere_interdit(a).is_some())
        {
            return Err("Nom de version inhabituel : la commande n'est pas lancée.".into());
        }
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"));
        let Some(lance) = commande::trouver(programme, path.as_deref().unwrap_or_default()) else {
            return Err(format!(
                "« {programme} » n'est pas un programme du PATH (fonction du shell, ou outil \
                 absent) : sa commande n'est pas lancée."
            ));
        };
        Ok(commande::Demande {
            nom: format!("{} {}", groupe.outil, version.libelle),
            programme: lance,
            arguments: version.desinstaller.clone(),
            on_perd: format!(
                "Cette version de {} ; réinstallable avec {}.",
                groupe.outil, groupe.gestionnaire
            ),
            chemin: version.chemin.clone(),
            taille_estimee: version.taille_disque,
            reinstaller: (!version.reinstaller.is_empty())
                .then(|| commande::texte_shell(&version.reinstaller)),
        })
    }

    /// `x` dans Inutilisés : confirmer puis lancer la commande officielle.
    pub fn demander_desinstallation(&mut self) {
        let Some((g, v)) = self.dev.selection_inutilise() else {
            return;
        };
        match self.preparer_desinstallation(g, v) {
            Ok(demande) => {
                self.fenetre = Some(Fenetre::ConfirmerCommande {
                    demande,
                    confirmer_choisi: false,
                });
            }
            Err(raison) => {
                self.message = Some(format!("{raison} Espace : le dossier au panier."));
            }
        }
    }

    /// `Espace` dans Inutilisés : la version au panier (ou retirée). Si sa
    /// commande officielle peut être lancée, c'est elle qui est proposée.
    pub fn basculer_inutilise(&mut self) {
        let Some((g, v)) = self.dev.selection_inutilise() else {
            return;
        };
        let version = self.dev.outils[g].versions[v].clone();
        let nom = format::nom_affichable(&version.libelle);
        if self.panier.etat(&version.chemin) != Etat::Absent {
            self.panier.retirer(&version.chemin);
            self.message = Some(format!("« {nom} » retiré du panier."));
            return;
        }
        if let Ok(demande) = self.preparer_desinstallation(g, v) {
            self.message = Some(format!(
                "« {nom} » se désinstalle avec sa commande officielle : x pour lancer « {} ».",
                demande.texte()
            ));
            return;
        }
        let candidat = Candidat {
            chemin: version.chemin.clone(),
            identite: Some(version.identite),
            taille: version.taille_disque,
            est_dossier: true,
            id_dossier: Some(version.id),
            est_partition: false,
            est_petits_fichiers: false,
        };
        self.message = Some(match self.ajouter_candidat(candidat) {
            Ok(Ajout::Ajoute { .. }) => format!(
                "« {nom} » ajouté au panier ({}).",
                format::taille(version.taille_disque)
            ),
            Ok(_) => format!("« {nom} » est déjà couvert par le panier."),
            Err(r) => format!(
                "« {nom} » ne peut pas aller au panier : {}.",
                r.explication()
            ),
        });
    }

    /// Les touches de l'onglet Gros fichiers. Renvoie `true` si la touche a servi.
    fn gerer_touche_gros(&mut self, code: KeyCode) -> bool {
        let page = isize::try_from(self.gros.curseur.hauteur.max(1)).unwrap_or(1);
        let g = &mut self.gros;
        match code {
            KeyCode::Down => g.deplacer(1),
            KeyCode::Up => g.deplacer(-1),
            KeyCode::PageDown => g.deplacer(page),
            KeyCode::PageUp => g.deplacer(-page),
            KeyCode::Home => g.aller(0),
            KeyCode::End => g.aller(usize::MAX),
            KeyCode::Char('t') => g.type_suivant(),
            KeyCode::Char('f') => g.taille_suivante(),
            KeyCode::Char('a') => g.age_suivant(),
            KeyCode::Char('s') => g.tri_suivant(),
            KeyCode::Char(' ') => self.basculer_gros(),
            KeyCode::Char('o') => self.ouvrir_element(crate::ouvrir::Mode::Ouvrir),
            KeyCode::Char('O') => self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier),
            _ => return false,
        }
        true
    }

    /// Les touches de l'onglet Caches. Renvoie `true` si la touche a servi.
    fn gerer_touche_caches(&mut self, code: KeyCode) -> bool {
        let page = isize::try_from(self.caches.curseur.hauteur.max(1)).unwrap_or(1);
        let c = &mut self.caches;
        match code {
            KeyCode::Down => c.deplacer(1),
            KeyCode::Up => c.deplacer(-1),
            KeyCode::PageDown => c.deplacer(page),
            KeyCode::PageUp => c.deplacer(-page),
            KeyCode::Home => c.aller(0),
            KeyCode::End => c.aller(usize::MAX),
            KeyCode::Char(' ') => self.basculer_cache(),
            KeyCode::Char('x') => self.demander_commande(),
            _ => return false,
        }
        true
    }

    /// Les touches d'une fenêtre ouverte (elle capte tout le clavier).
    fn gerer_touche_fenetre(&mut self, code: KeyCode) {
        if self.fenetre.as_ref().is_some_and(Fenetre::a_texte_defilant)
            && self.defiler_fenetre(code)
        {
            return;
        }
        match &mut self.fenetre {
            Some(Fenetre::Message { .. }) => {
                if matches!(
                    code,
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'M')
                ) {
                    self.fermer_message();
                }
            }
            Some(Fenetre::Panier) => self.gerer_touche_panier(code),
            Some(Fenetre::Confirmation { confirmer_choisi }) => match code {
                // Le bouton choisi au départ est « Annuler » : Entrée seule ne
                // met rien à la corbeille.
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    *confirmer_choisi = !*confirmer_choisi;
                }
                KeyCode::Enter if *confirmer_choisi => self.confirmer(),
                KeyCode::Enter | KeyCode::Esc => self.fenetre = Some(Fenetre::Panier),
                _ => {}
            },
            Some(Fenetre::Simulation(_)) => match code {
                KeyCode::Enter => self.executer(),
                KeyCode::Char('C') => self.copier_commande(),
                KeyCode::Esc | KeyCode::Char('q' | 's') => self.fenetre = Some(Fenetre::Panier),
                _ => {}
            },
            Some(Fenetre::CompteRendu(_)) => match code {
                KeyCode::Char('l') => self.demander_liberation(),
                KeyCode::Char('C') => self.copier_commande(),
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.fenetre = None,
                _ => {}
            },
            Some(Fenetre::ConfirmerLiberation {
                confirmer_choisi, ..
            }) => match code {
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    *confirmer_choisi = !*confirmer_choisi;
                }
                KeyCode::Enter if *confirmer_choisi => self.liberer(),
                KeyCode::Enter | KeyCode::Esc => self.annuler_liberation(),
                _ => {}
            },
            Some(Fenetre::Liberation(_)) => match code {
                KeyCode::Char('C') => self.copier_commande(),
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.fenetre = None,
                _ => {}
            },
            Some(Fenetre::Corbeille(vue)) => {
                let dernier = vue.entrees.len().saturating_sub(1);
                match code {
                    KeyCode::Down => vue.selection = (vue.selection + 1).min(dernier),
                    KeyCode::Up => vue.selection = vue.selection.saturating_sub(1),
                    KeyCode::Home => vue.selection = 0,
                    KeyCode::End => vue.selection = dernier,
                    KeyCode::Char('r') => self.restaurer_selection(),
                    KeyCode::Delete => self.demander_suppression(false),
                    KeyCode::Char('v') => self.demander_suppression(true),
                    KeyCode::Esc | KeyCode::Char('c' | 'q') => self.fenetre = None,
                    _ => {}
                }
            }
            Some(Fenetre::ConfirmerCorbeille {
                confirmer_choisi, ..
            }) => match code {
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    *confirmer_choisi = !*confirmer_choisi;
                }
                KeyCode::Enter if *confirmer_choisi => self.supprimer_de_la_corbeille(),
                KeyCode::Enter | KeyCode::Esc => self.annuler_suppression(),
                _ => {}
            },
            Some(Fenetre::LancerPetits { lancer_choisi }) => match code {
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    *lancer_choisi = !*lancer_choisi;
                }
                KeyCode::Enter if *lancer_choisi => self.chercher_petits(),
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') => self.fenetre = None,
                _ => {}
            },
            Some(Fenetre::ConfirmerCommande {
                confirmer_choisi, ..
            }) => match code {
                // Comme partout : « Annuler » est choisi au départ.
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    *confirmer_choisi = !*confirmer_choisi;
                }
                KeyCode::Enter if *confirmer_choisi => self.confirmer_commande(),
                KeyCode::Enter | KeyCode::Esc => self.fenetre = None,
                KeyCode::Char('C') => self.copier_commande(),
                _ => {}
            },
            Some(Fenetre::Reglages { selection }) => match code {
                KeyCode::Down => {
                    *selection =
                        (*selection + 1).min((Reglage::TOUS.len() + self.exclusions.len()) - 1);
                }
                KeyCode::Up => *selection = selection.saturating_sub(1),
                KeyCode::Home => *selection = 0,
                KeyCode::End => *selection = (Reglage::TOUS.len() + self.exclusions.len()) - 1,
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right => {
                    match Reglage::TOUS.get(*selection).copied() {
                        Some(reglage) => self.changer_reglage(reglage),
                        None => {
                            self.message =
                                Some("Suppr (ou clic sur ✕) pour retirer cette exclusion.".into());
                        }
                    }
                }
                KeyCode::Delete | KeyCode::Backspace => {
                    if let Some(j) = selection.checked_sub(Reglage::TOUS.len()) {
                        let derniere =
                            *selection + 1 >= (Reglage::TOUS.len() + self.exclusions.len());
                        if derniere {
                            *selection = selection.saturating_sub(1);
                        }
                        self.retirer_exclusion(j);
                    }
                }
                KeyCode::Esc | KeyCode::Char(',' | 'q') => self.fenetre = None,
                _ => {}
            },
            Some(Fenetre::Perdus { .. }) => match code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('d' | 'q') => self.fenetre = None,
                _ => {}
            },
            Some(Fenetre::Repartition { .. }) => match code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('g' | 'q') => self.fenetre = None,
                _ => {}
            },
            Some(Fenetre::ConfirmerDocker {
                confirmer_choisi, ..
            }) => match code {
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    *confirmer_choisi = !*confirmer_choisi;
                }
                KeyCode::Enter if *confirmer_choisi => self.confirmer_commande(),
                KeyCode::Enter | KeyCode::Esc => self.fenetre = None,
                KeyCode::Char('C') => self.copier_commande(),
                _ => {}
            },
            Some(Fenetre::BilanDocker(_)) => {
                if matches!(code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                    self.fenetre = None;
                }
            }
            Some(Fenetre::BilanCommande(_)) => match code {
                KeyCode::Char('C') => self.copier_commande(),
                KeyCode::Char('r') => {
                    self.fenetre = None;
                    self.lancer_scan();
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.fenetre = None,
                _ => {}
            },
            None => {}
        }
    }

    /// ↑↓, Page↑↓, Début, Fin dans une fenêtre de texte : la font défiler,
    /// sans dépasser la fin mesurée au dernier dessin. Renvoie `true` si la
    /// touche a servi.
    fn defiler_fenetre(&mut self, code: KeyCode) -> bool {
        let super::defilement::Mesure { maximum, page } = self.mesure_fenetre;
        let d = self.defilement_fenetre;
        self.defilement_fenetre = match code {
            KeyCode::Down => d + 1,
            KeyCode::Up => d.saturating_sub(1),
            KeyCode::PageDown => d + page,
            KeyCode::PageUp => d.saturating_sub(page),
            KeyCode::Home => 0,
            KeyCode::End => maximum,
            _ => return false,
        }
        .min(maximum);
        true
    }

    /// Un cran de molette dans une fenêtre : comme ↓ ou ↑, trois fois ;
    /// la ligne choisie se déplace, ou le texte défile.
    fn molette_fenetre(&mut self, vers_le_bas: bool) {
        let code = if vers_le_bas {
            KeyCode::Down
        } else {
            KeyCode::Up
        };
        for _ in 0..LIGNES_PAR_CRAN {
            self.gerer_touche_fenetre(code);
        }
    }

    /// Les touches de la fenêtre du panier.
    fn gerer_touche_panier(&mut self, code: KeyCode) {
        let dernier = self.panier.len().saturating_sub(1);
        match code {
            KeyCode::Esc | KeyCode::Char('p') => self.fenetre = None,
            KeyCode::Char('q') => self.doit_quitter = true,
            KeyCode::Down => self.selection_panier = (self.selection_panier + 1).min(dernier),
            KeyCode::Up => self.selection_panier = self.selection_panier.saturating_sub(1),
            KeyCode::Home => self.selection_panier = 0,
            KeyCode::End => self.selection_panier = dernier,
            KeyCode::Char(' ') | KeyCode::Delete | KeyCode::Backspace => self.retirer_du_panier(),
            KeyCode::Enter => self.executer(),
            KeyCode::Char('s') => self.simuler(),
            _ => {}
        }
    }

    // --- Panier -----------------------------------------------------------------

    /// Ajoute la ligne sélectionnée de l'Explorateur au panier, ou l'en
    /// retire. Si elle ne peut pas y aller, le message dit pourquoi.
    pub fn basculer_panier(&mut self) {
        let ex = &self.explorateur;
        let Some(ligne) = ex.ligne_selectionnee() else {
            return;
        };
        if ligne.est_exclu() {
            self.message = Some(
                "Dossier exclu des scans : son contenu est inconnu, il ne peut pas aller au panier."
                    .into(),
            );
            return;
        }
        let Some(candidat) = ex.candidat(ligne) else {
            return;
        };
        let nom = format::nom_affichable(&ligne.nom());
        self.basculer_candidat(candidat, &nom);
    }

    /// Onglet Gros fichiers : le fichier choisi entre au panier ou en sort.
    pub fn basculer_gros(&mut self) {
        let Some(gros) = self.gros.selection() else {
            return;
        };
        let nom = format::nom_affichable(&gros.fichier.nom.to_string_lossy());
        let candidat = gros.candidat();
        self.basculer_candidat(candidat, &nom);
    }

    /// Onglet Caches : tous les dossiers du cache choisi entrent au panier,
    /// ou en sortent s'ils y sont déjà tous.
    pub fn basculer_cache(&mut self) {
        let Some(cache) = self.caches.selection() else {
            return;
        };
        let nom = format::nom_affichable(&cache.regle.nom);
        let candidats: Vec<Candidat> = cache
            .emplacements
            .iter()
            .map(onglet_caches::candidat)
            .collect();
        let tous_dedans = candidats
            .iter()
            .all(|c| self.panier.etat(&c.chemin) != Etat::Absent);
        if tous_dedans {
            for c in &candidats {
                self.panier.retirer(&c.chemin);
            }
            self.message = Some(format!("« {nom} » retiré du panier."));
            return;
        }
        let nombre = candidats.len();
        let mut ajoutes = 0;
        let mut refus = None;
        for c in candidats {
            if self.panier.etat(&c.chemin) != Etat::Absent {
                ajoutes += 1;
                continue;
            }
            match self.ajouter_candidat(c) {
                Ok(Ajout::GardeMenace(_)) => {}
                Ok(_) => ajoutes += 1,
                Err(r) => refus = refus.or(Some(r)),
            }
        }
        self.message = Some(match refus {
            None if nombre > 1 => format!("« {nom} » ajouté au panier ({nombre} dossiers)."),
            None => format!("« {nom} » ajouté au panier."),
            Some(r) if ajoutes == 0 => {
                format!(
                    "« {nom} » ne peut pas aller au panier : {}.",
                    r.explication()
                )
            }
            Some(r) => format!(
                "« {nom} » : {ajoutes} dossier{} sur {nombre} ajouté{} ; les autres : {}.",
                format::pluriel(ajoutes),
                format::pluriel(ajoutes),
                r.explication()
            ),
        });
    }

    /// Ajoute un élément au panier, ou l'en retire s'il y est déjà. Le
    /// message dit ce qui s'est passé (ou pourquoi il ne peut pas y aller).
    pub fn basculer_candidat(&mut self, candidat: Candidat, nom: &str) {
        match self.panier.etat(&candidat.chemin) {
            Etat::Coche => {
                self.panier.retirer(&candidat.chemin);
                self.message = Some(format!("« {nom} » retiré du panier."));
            }
            Etat::Couvert(parent) => {
                self.message = Some(format!(
                    "« {nom} » partira déjà avec {} (dans le panier).",
                    format::nom_affichable(&parent.display().to_string())
                ));
            }
            Etat::Absent => {
                let chemin = candidat.chemin.clone();
                self.message = Some(match self.ajouter_candidat(candidat) {
                    Ok(Ajout::Ajoute { remplaces: 0 }) => format!(
                        "« {nom} » ajouté au panier.{}",
                        self.avertissement_ajout(&chemin)
                    ),
                    Ok(Ajout::Ajoute { remplaces }) => format!(
                        "« {nom} » ajouté au panier ; il remplace {remplaces} élément{} qu'il contient.{}",
                        format::pluriel(remplaces),
                        self.avertissement_ajout(&chemin)
                    ),
                    Ok(Ajout::DejaPresent | Ajout::DejaCouvert(_)) => {
                        format!("« {nom} » est déjà dans le panier.")
                    }
                    Ok(Ajout::GardeMenace(garde)) => format!(
                        "« {nom} » ne peut pas aller au panier : l'exemplaire gardé d'un groupe de \
                         doublons ({}) partirait aussi, et il doit en rester un.",
                        format::nom_affichable(&garde.display().to_string())
                    ),
                    Err(refus) => format!(
                        "« {nom} » ne peut pas aller au panier : {}.",
                        refus.explication()
                    ),
                });
            }
        }
    }

    /// « ⚠ … » à ajouter au message si l'élément mis au panier porte un
    /// avertissement (dépôt git au travail non poussé, AUDIT D-1).
    fn avertissement_ajout(&self, chemin: &Path) -> String {
        self.panier
            .elements()
            .iter()
            .find(|e| e.chemin == chemin)
            .and_then(|e| e.avertissement.as_deref())
            .map(|a| format!(" ⚠ {a}."))
            .unwrap_or_default()
    }

    /// Vérifie puis ajoute au panier (sans retirer s'il y est déjà).
    pub fn ajouter_candidat(&mut self, candidat: Candidat) -> Result<Ajout, Refus> {
        self.ajouter_avec(candidat, None)
    }

    /// Vérifie puis ajoute ; `doublon` : l'exemplaire gardé, si c'est la
    /// copie d'un doublon.
    fn ajouter_avec(
        &mut self,
        candidat: Candidat,
        doublon: Option<ExemplaireGarde>,
    ) -> Result<Ajout, Refus> {
        // Les règles d'abord (leur message est le plus précis), puis les
        // paquets (S-13), puis les droits et les dépôts git.
        if let Some(refus) = candidat.refus_immediat(&self.regles) {
            return Err(refus);
        }
        if let Some(refus) = self.refus_paquet(&candidat.chemin, candidat.est_dossier) {
            return Err(refus);
        }
        let git = self.verifier_ajout(&candidat)?;
        let identite = candidat.identite.ok_or(Refus::PetitsFichiers)?;
        let correspondance = self.regles.pour(&candidat.chemin);
        // Sans règle : ce que sait l'onglet Dev (dossier régénérable,
        // historique git), d'où que vienne l'ajout (AUDIT A-3).
        let reconnu = correspondance
            .is_none()
            .then(|| crate::dev::projets::reconnaitre(&self.dev.projets, &candidat.chemin))
            .flatten();
        let element = Element {
            identite,
            taille: candidat.taille,
            est_dossier: candidat.est_dossier,
            // Une image similaire n'est pas une copie exacte : toujours « à
            // vérifier » (E7-5), sauf règle plus précise.
            risque: correspondance
                .map(|c| c.regle.risque)
                .or_else(|| reconnu.as_ref().map(|r| r.risque()))
                .or_else(|| {
                    doublon
                        .as_ref()
                        .filter(|d| d.image)
                        .map(|_| crate::risque::Risque::AVerifier)
                }),
            regle: correspondance
                .map(|c| c.regle.nom.clone())
                .or_else(|| reconnu.as_ref().map(|r| r.libelle().to_string())),
            fermer_avant: correspondance
                .map(|c| c.regle.fermer_avant.clone())
                .unwrap_or_default(),
            depots: git.depots,
            ignore_dans: git.ignore_dans,
            avertissement: git.avertissement,
            doublon,
            reinstaller: if candidat.est_dossier {
                crate::dev::recettes::pour_dossier(&candidat.chemin).and_then(|r| r.commande())
            } else {
                None
            },
            chemin: candidat.chemin,
        };
        Ok(self.panier.ajouter(element))
    }

    // --- Défilement horizontal (E9-4) --------------------------------------------

    /// Une empreinte de ce qui est affiché : onglet, sous-onglets, dossier
    /// de l'Explorateur, fenêtre ouverte.
    fn empreinte_vue(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        format!(
            "{:?} {:?} {:?} {:?}",
            self.onglet_actif,
            self.dev.sous_onglet,
            self.docker.sous_onglet,
            self.applis.sous_onglet
        )
        .hash(&mut h);
        self.explorateur
            .dossier_courant()
            .map(|(c, _)| c)
            .hash(&mut h);
        // `discriminant` : quelle sorte de fenêtre, sans son contenu.
        self.fenetre
            .as_ref()
            .map(std::mem::discriminant)
            .hash(&mut h);
        h.finish()
    }

    /// Avant de dessiner : le décalage revient à zéro si la vue a changé.
    pub fn preparer_defilement(&mut self) {
        // Une autre fenêtre (ou plus de fenêtre) : son texte repart du haut.
        let fenetre = self.fenetre.as_ref().map(std::mem::discriminant);
        if fenetre != self.fenetre_vue {
            self.fenetre_vue = fenetre;
            self.defilement_fenetre = 0;
        }
        super::defilement::nouvel_ecran();
        let vue = self.empreinte_vue();
        if vue != self.decalage_vue || !self.defilement_horizontal {
            self.decalage_vue = vue;
            self.decalage = 0;
        }
        super::colonne::nouvel_ecran();
    }

    /// Après le dessin : on retient de combien les textes dépassent, et le
    /// décalage ne va pas au-delà (une liste raccourcie, une fenêtre élargie).
    pub fn terminer_defilement(&mut self) {
        self.depassement = super::colonne::depassement();
        self.decalage = self.decalage.min(self.decalage_maximum());
        self.mesure_fenetre = super::defilement::mesure();
        self.defilement_fenetre = self.defilement_fenetre.min(self.mesure_fenetre.maximum);
    }

    /// Assez pour lire la fin du plus long texte : son dépassement, plus la
    /// colonne de `…` placée devant.
    fn decalage_maximum(&self) -> usize {
        if self.depassement == 0 {
            0
        } else {
            self.depassement + 1
        }
    }

    /// `Maj+→` (vers la fin des noms) ou `Maj+←` : d'un pas.
    pub fn defiler_horizontalement(&mut self, vers_la_fin: bool) {
        if !self.defilement_horizontal {
            self.message = Some(
                "Défilement horizontal désactivé : il se réactive dans les Réglages (touche « , »)."
                    .into(),
            );
            return;
        }
        self.decalage = if vers_la_fin {
            (self.decalage + super::colonne::PAS).min(self.decalage_maximum())
        } else {
            self.decalage.saturating_sub(super::colonne::PAS)
        };
    }

    // --- Préférences (E9-9) -------------------------------------------------------

    /// Ouvre la fenêtre Réglages, sur le premier réglage.
    pub fn ouvrir_reglages(&mut self) {
        self.fenetre = Some(Fenetre::Reglages { selection: 0 });
    }

    /// Lit le fichier de préférences et applique ce qu'il contient ; un
    /// fichier abîmé ou une valeur refusée sont signalés par un message.
    pub fn charger_preferences(&mut self, chemin: PathBuf) {
        let chargement = prefs::charger(&chemin);
        self.appliquer_preferences(&chargement.preferences);
        self.preferences_vues = chargement.preferences;
        let message = if let Some(raison) = &chargement.fichier.abime {
            Some(format!(
                "Préférences illisibles ({raison}) : valeurs par défaut ; le fichier n'est pas \
                 modifié tant qu'il n'est pas corrigé."
            ))
        } else {
            chargement.avertissements.first().map(|premier| {
                let autres = chargement.avertissements.len() - 1;
                if autres > 0 {
                    format!("Préférences : {premier} (+{autres} autres)")
                } else {
                    format!("Préférences : {premier}")
                }
            })
        };
        if let Some(message) = message {
            // Un message des règles, déjà là, n'est pas perdu.
            self.message = Some(match self.message.take() {
                Some(avant) => format!("{avant} · {message}"),
                None => message,
            });
        }
        self.erreur_preferences = None;
        self.preferences = Some(chargement.fichier);
    }

    /// Met la palette au thème choisi (E9-1) : celui des Réglages, ou en
    /// automatique celui du fond du terminal, sauf si `NO_COLOR` est posée.
    pub fn appliquer_theme(&mut self) {
        let theme =
            super::theme::Theme::resoudre(self.choix_theme, self.theme_terminal, self.no_color);
        self.palette = self.palette.avec_theme(theme);
    }

    /// La langue qui découle du réglage (E9-7).
    pub fn langue(&self) -> crate::textes::Langue {
        self.choix_langue.resoudre(self.langue_environnement)
    }

    /// Met l'interface dans la langue du réglage : tout le programme, ou
    /// seulement ce fil dans les tests (voir `langue_globale`).
    pub fn appliquer_langue(&mut self) {
        if self.langue_globale {
            crate::textes::choisir(self.langue());
        } else {
            crate::textes::pour_ce_fil(Some(self.langue()));
        }
    }

    /// Faut-il demander au terminal la couleur de son fond ? Seulement en
    /// automatique, et sans `NO_COLOR`.
    pub fn doit_interroger_le_terminal(&self) -> bool {
        self.choix_theme == prefs::ChoixTheme::Automatique && !self.no_color
    }

    /// Les réglages tels qu'ils sont en ce moment dans l'interface.
    pub fn preferences_actuelles(&self) -> prefs::Preferences {
        prefs::Preferences {
            defilement_horizontal: self.defilement_horizontal,
            theme: self.choix_theme,
            langue: self.choix_langue,
            explorateur_detaille: self.explorateur.detaille,
            explorateur_tri: self.explorateur.tri,
            gros_type: self.gros.type_choisi,
            gros_seuil_taille: self.gros.seuil_taille,
            gros_seuil_age: self.gros.seuil_age,
            gros_tri: self.gros.tri,
            docker_tags_gardes: self.docker.garder,
            docker_retention_jours: self.docker.jours_cache,
            exclusions: self.exclusions.clone(),
        }
    }

    fn appliquer_preferences(&mut self, p: &prefs::Preferences) {
        self.defilement_horizontal = p.defilement_horizontal;
        self.choix_theme = p.theme;
        self.appliquer_theme();
        // La langue elle-même est déjà en place (`main` la choisit avant
        // même de lire la ligne de commande) : on retient seulement le
        // réglage, sans toucher à la langue des autres tests.
        self.choix_langue = p.langue;
        self.explorateur.detaille = p.explorateur_detaille;
        self.explorateur.trier_par(p.explorateur_tri);
        self.gros.type_choisi = p.gros_type;
        self.gros.seuil_taille = p.gros_seuil_taille;
        self.gros.seuil_age = p.gros_seuil_age;
        self.gros.tri = p.gros_tri;
        self.gros.filtrer();
        self.docker.garder = p.docker_tags_gardes;
        self.docker.jours_cache = p.docker_retention_jours;
        self.regler_exclusions(p.exclusions.clone());
    }

    /// Remplace la liste des exclusions, et sa version résolue.
    pub fn regler_exclusions(&mut self, liste: Vec<String>) {
        let env = self.environnement.clone().or_else(Environnement::actuel);
        self.exclusions_resolues = env
            .map(|env| crate::scan::exclusions::Exclusions::depuis(&liste, &env))
            .unwrap_or_default();
        self.exclusions = liste;
    }

    /// `e` dans l'Explorateur ou la Treemap : le dossier choisi est exclu des
    /// prochains scans, ou ne l'est plus. L'index actuel ne change pas : le
    /// contenu disparaît (ou revient) au prochain scan.
    pub fn basculer_exclusion(&mut self) {
        let Some(ligne) = self.explorateur.ligne_selectionnee() else {
            return;
        };
        if !matches!(ligne, Ligne::Dossier(_) | Ligne::Partition { .. }) {
            self.message = Some("Seul un dossier peut être exclu des scans.".into());
            return;
        }
        let Some(chemin) = self.explorateur.chemin_de(ligne) else {
            return;
        };
        let Some(env) = self.environnement.clone().or_else(Environnement::actuel) else {
            return;
        };
        // Une exclusion déjà écrite qui désigne ce dossier (sans `*`).
        let seule = |texte: &String| {
            crate::scan::exclusions::Exclusions::depuis(std::slice::from_ref(texte), &env)
                .exclut(&chemin)
        };
        if let Some(i) = self
            .exclusions
            .iter()
            .position(|t| !t.contains('*') && seule(t))
        {
            let mut liste = self.exclusions.clone();
            let texte = liste.remove(i);
            self.regler_exclusions(liste);
            self.message = Some(format!(
                "{texte} n'est plus exclu : il sera parcouru au prochain scan (r), ou tout de suite avec R."
            ));
            return;
        }
        if let Some(motif) = self.exclusions.iter().find(|t| seule(t)) {
            self.message = Some(format!(
                "Exclu par le motif « {motif} » : à retirer dans les Réglages (touche « , »)."
            ));
            return;
        }
        if chemin == Path::new("/") || chemin == env.home {
            self.message = Some(
                "Ni la racine ni le dossier personnel entier ne peuvent être exclus : \
                 le scan serait vide."
                    .into(),
            );
            return;
        }
        let texte = match chemin.strip_prefix(&env.home) {
            Ok(reste) => reste.to_str().map(|r| format!("~/{r}")),
            Err(_) => chemin.to_str().map(str::to_string),
        };
        let Some(texte) = texte else {
            self.message = Some(
                "Ce nom contient des caractères non représentables : à écrire à la main \
                 dans le fichier de préférences."
                    .into(),
            );
            return;
        };
        let mut liste = self.exclusions.clone();
        liste.push(texte.clone());
        self.regler_exclusions(liste);
        self.message = Some(format!(
            "{texte} sera exclu des prochains scans (r : scanner maintenant, e : annuler)."
        ));
    }

    /// Enregistre les préférences si un réglage a changé depuis la dernière
    /// fois. Un échec est signalé une fois ; les réglages restent valables
    /// jusqu'à la fermeture.
    pub fn suivre_preferences(&mut self) {
        let actuelles = self.preferences_actuelles();
        if actuelles == self.preferences_vues {
            return;
        }
        self.preferences_vues = actuelles.clone();
        let Some(fichier) = &mut self.preferences else {
            return;
        };
        match fichier.enregistrer(&actuelles) {
            Ok(()) => self.erreur_preferences = None,
            Err(erreur) => {
                if self.erreur_preferences.is_none() {
                    self.message = Some(format!(
                        "Réglage non enregistré : {erreur}. Il reste valable jusqu'à la fermeture."
                    ));
                }
                self.erreur_preferences = Some(erreur);
            }
        }
    }

    // --- Fichiers des paquets (S-13) ---------------------------------------------

    /// Le chemin tel que le connaissent les bases de paquets, ou `None` s'il
    /// n'y a pas lieu de demander : dans le dossier personnel (aucun paquet
    /// n'y installe rien), ou hors de la racine du système (tests).
    fn chemin_systeme(&self, chemin: &Path) -> Option<PathBuf> {
        if let Some(env) = &self.environnement
            && chemin.starts_with(&env.home)
        {
            return None;
        }
        if self.racine_systeme == Path::new("/") {
            return Some(chemin.to_path_buf());
        }
        chemin
            .strip_prefix(&self.racine_systeme)
            .ok()
            .map(|reste| Path::new("/").join(reste))
    }

    fn sources_systeme(&self) -> crate::applis::Sources {
        crate::applis::Sources {
            racine: self.racine_systeme.clone(),
            env: self
                .environnement
                .clone()
                .unwrap_or_else(|| Environnement::depuis(Path::new("/"), |_| None)),
            path: self
                .chemins_programmes
                .clone()
                .or_else(|| std::env::var_os("PATH"))
                .unwrap_or_default(),
        }
    }

    /// Lance la lecture des fichiers des paquets en arrière-plan, si elle
    /// n'est pas faite.
    pub fn lancer_lecture_paquets(&mut self) {
        if matches!(self.paquets, LecturePaquets::AFaire) {
            let sources = self.sources_systeme();
            let (envoi, reception) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = envoi.send(Arc::new(Proprietaires::lire(&sources)));
            });
            self.paquets = LecturePaquets::EnCours(reception);
        }
    }

    /// Relève la lecture des paquets si elle est finie (sans attendre).
    pub fn relever_paquets(&mut self) {
        if let LecturePaquets::EnCours(reception) = &self.paquets {
            match reception.try_recv() {
                Ok(liste) => self.paquets = LecturePaquets::Prete(liste),
                Err(TryRecvError::Empty) => {}
                // Le fil s'est arrêté sans répondre : une liste vide, pour
                // ne pas relancer la lecture en boucle.
                Err(TryRecvError::Disconnected) => {
                    self.paquets = LecturePaquets::Prete(Arc::default())
                }
            }
        }
    }

    /// La liste des fichiers des paquets, en l'attendant s'il le faut (au
    /// plus quelques secondes, une seule fois par session).
    fn paquets_attendus(&mut self) -> Arc<Proprietaires> {
        self.lancer_lecture_paquets();
        if let LecturePaquets::EnCours(reception) = &self.paquets {
            let liste = reception.recv().unwrap_or_default();
            self.paquets = LecturePaquets::Prete(liste);
        }
        match &self.paquets {
            LecturePaquets::Prete(liste) => Arc::clone(liste),
            _ => Arc::default(),
        }
    }

    /// S-13 : un fichier d'un paquet, ou un dossier qui en contient (même
    /// un seul, par prudence), ne va pas au panier.
    fn refus_paquet(&mut self, chemin: &Path, est_dossier: bool) -> Option<Refus> {
        let reel = self.chemin_systeme(chemin)?;
        let liste = self.paquets_attendus();
        let possession = liste.possession(&reel)?;
        Some(Refus::Paquet {
            paquets: possession.texte(),
            dossier: est_dossier,
        })
    }

    /// La ligne « paquet » de la fiche de l'Explorateur, sans jamais faire
    /// attendre l'affichage : la liste se lit en arrière-plan la première
    /// fois.
    pub fn ligne_paquet(&mut self, chemin: &Path, est_dossier: bool) -> Option<String> {
        let reel = self.chemin_systeme(chemin)?;
        self.lancer_lecture_paquets();
        let LecturePaquets::Prete(liste) = &self.paquets else {
            return Some("Paquets : lecture des bases…".into());
        };
        let possession = liste.possession(&reel)?;
        Some(if est_dossier {
            format!("Contient des fichiers de : {}", possession.texte())
        } else {
            format!("Paquet : {}", possession.texte())
        })
    }

    /// Toutes les vérifications avant l'ajout : règles, droits, dépôts git
    /// (dedans, et celui qui le contient : AUDIT D-1).
    fn verifier_ajout(&self, candidat: &Candidat) -> Result<VerifGit, Refus> {
        if let Some(refus) = candidat.refus_immediat(&self.regles) {
            return Err(refus);
        }
        if let Some(refus) = admissibilite::verifier_droits(&candidat.chemin, candidat.est_dossier)
        {
            return Err(refus);
        }
        let mut verif = VerifGit::default();
        if candidat.chemin.file_name().is_some_and(|n| n == ".git") {
            // Le dossier `.git` lui-même : c'est le dépôt qui le contient,
            // et il doit être propre et poussé, ignoré ou pas.
            verif
                .depots
                .extend(candidat.chemin.parent().map(PathBuf::from));
        } else {
            verif.depots = match (candidat.id_dossier, self.explorateur.index()) {
                (Some(id), Some(index)) => index
                    .depots_git(id)
                    .map_err(|erreur| Refus::Index(crate::erreur::chaine(&erreur)))?,
                // Un dossier sans identifiant d'index (dossier presque
                // identique, E7-9) : les dépôts connus de l'index qui sont dedans.
                (None, Some(index)) if candidat.est_dossier => index
                    .tous_les_depots_git()
                    .map_err(|erreur| Refus::Index(crate::erreur::chaine(&erreur)))?
                    .into_iter()
                    .filter(|d| d.starts_with(&candidat.chemin))
                    .collect(),
                _ => Vec::new(),
            };
            match admissibilite::verifier_depot_contenant(&candidat.chemin)? {
                DepotContenant::Aucun => {}
                DepotContenant::Ignore {
                    depot,
                    avertissement,
                } => {
                    verif.ignore_dans = Some(depot);
                    verif.avertissement = avertissement;
                }
                DepotContenant::Propre(depot) => verif.depots.push(depot),
            }
        }
        // `?` sur un `Option` dans un `Result` ne marche pas : on passe par
        // `map_or` pour transformer le premier problème trouvé en erreur.
        verif
            .depots
            .iter()
            .find_map(|d| admissibilite::probleme_depot(d))
            .map_or(Ok(()), Err)?;
        Ok(verif)
    }

    pub fn ouvrir_panier(&mut self) {
        self.fenetre = Some(Fenetre::Panier);
        self.selection_panier = self
            .selection_panier
            .min(self.panier.len().saturating_sub(1));
    }

    /// Retire l'élément sélectionné dans la fenêtre du panier.
    fn retirer_du_panier(&mut self) {
        let Some(element) = self.panier.elements().get(self.selection_panier).cloned() else {
            return;
        };
        self.panier.retirer(&element.chemin);
        self.selection_panier = self
            .selection_panier
            .min(self.panier.len().saturating_sub(1));
    }

    /// Demander confirmation avant d'exécuter le panier.
    /// `s` dans le panier (E4-8) : les vérifications de l'exécution, sans
    /// rien déplacer, créer ni noter ; le résultat dans une fenêtre.
    pub fn simuler(&mut self) {
        if self.panier.is_empty() {
            return;
        }
        let ctx = match self.contexte() {
            Ok(ctx) => ctx,
            Err(erreur) => {
                self.message = Some(format!(
                    "Corbeille introuvable : {}",
                    crate::erreur::chaine(&erreur)
                ));
                return;
            }
        };
        let simulation = execution::simuler(self.panier.elements(), &ctx);
        let partiraient = simulation.partiraient().count();
        let bloques = simulation.nombre_bloques();
        self.message = Some(format!(
            "Simulation : {partiraient} partirai{}, {bloques} resterai{} en place. Rien n'a été touché.",
            if partiraient > 1 { "ent" } else { "t" },
            if bloques > 1 { "ent" } else { "t" },
        ));
        self.fenetre = Some(Fenetre::Simulation(simulation));
    }

    fn executer(&mut self) {
        if !self.panier.is_empty() {
            self.fenetre = Some(Fenetre::Confirmation {
                confirmer_choisi: false,
            });
        }
    }

    /// Confirmé : met le panier à la corbeille, élément par élément.
    ///
    /// Sans journal, rien n'est fait (principe 4 : tout est tracé).
    pub fn confirmer(&mut self) {
        let journal = match self.ouvrir_journal() {
            Ok(journal) => journal,
            Err(erreur) => {
                self.fenetre = Some(Fenetre::Panier);
                self.message = Some(format!(
                    "Journal inaccessible, rien n'a été fait : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ));
                return;
            }
        };
        let ctx = match self.contexte() {
            Ok(ctx) => ctx,
            Err(erreur) => {
                self.fenetre = Some(Fenetre::Panier);
                self.message = Some(format!(
                    "Corbeille introuvable, rien n'a été fait : {}",
                    crate::erreur::chaine(&erreur)
                ));
                return;
            }
        };

        let compte_rendu = execution::executer(self.panier.elements(), &ctx, &journal);
        let partis: Vec<PathBuf> = compte_rendu
            .reussis()
            .map(|i| i.element.chemin.clone())
            .collect();
        for chemin in &partis {
            self.panier.retirer(chemin);
        }
        self.gros.masquer(&partis);
        self.caches.masquer(&partis);
        self.doublons.masquer(&partis);
        self.dev.masquer(&partis);
        self.explorateur.masquer(partis);
        self.selection_panier = 0;
        // Ce qui a changé : les dossiers d'où les éléments sont partis, et les
        // corbeilles où ils sont arrivés (`…/Trash/files/nom` → `…/Trash`).
        let changes: Vec<PathBuf> = compte_rendu
            .reussis()
            .flat_map(|i| {
                let parent = i.element.chemin.parent().map(Path::to_path_buf);
                let corbeille = i
                    .resultat
                    .as_ref()
                    .ok()
                    .and_then(|d| d.parent()?.parent().map(Path::to_path_buf));
                parent.into_iter().chain(corbeille)
            })
            .collect();
        let suite = if self.rescanner_apres(changes) {
            "Tailles en cours de mise à jour."
        } else {
            "Tailles à jour au prochain scan."
        };
        let reussis = compte_rendu.reussis().count();
        self.message = Some(if reussis == 0 {
            "Rien n'a été mis à la corbeille : les raisons sont dans le compte rendu.".to_string()
        } else {
            format!(
                "{reussis} élément{} mis à la corbeille ({}). {suite}",
                format::pluriel(reussis),
                format::taille(compte_rendu.taille_deplacee())
            )
        });
        self.fenetre = Some(Fenetre::CompteRendu(compte_rendu));
        self.relire_journal();
    }

    /// Depuis le compte rendu : demander confirmation avant de supprimer
    /// définitivement ce qui vient d'aller à la corbeille.
    fn demander_liberation(&mut self) {
        // `take()` sort la valeur de l'`Option` et y laisse `None` : on peut
        // ainsi déplacer le compte rendu dans la nouvelle fenêtre sans copie.
        match self.fenetre.take() {
            Some(Fenetre::CompteRendu(compte_rendu)) if compte_rendu.reussis().count() > 0 => {
                self.fenetre = Some(Fenetre::ConfirmerLiberation {
                    compte_rendu,
                    confirmer_choisi: false,
                });
            }
            autre => self.fenetre = autre,
        }
    }

    fn annuler_liberation(&mut self) {
        if let Some(Fenetre::ConfirmerLiberation { compte_rendu, .. }) = self.fenetre.take() {
            self.fenetre = Some(Fenetre::CompteRendu(compte_rendu));
        }
    }

    /// Confirmé : supprime de la corbeille les seuls éléments de cette exécution.
    pub fn liberer(&mut self) {
        let Some(Fenetre::ConfirmerLiberation { compte_rendu, .. }) = self.fenetre.take() else {
            return;
        };
        let journal = match self.ouvrir_journal() {
            Ok(journal) => journal,
            Err(erreur) => {
                self.fenetre = Some(Fenetre::CompteRendu(compte_rendu));
                self.message = Some(format!(
                    "Journal inaccessible, rien n'a été fait : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ));
                return;
            }
        };
        let liberation = execution::liberer(&compte_rendu, &journal);
        let corbeilles: Vec<PathBuf> = compte_rendu
            .reussis()
            .filter_map(|i| {
                i.resultat
                    .as_ref()
                    .ok()?
                    .parent()?
                    .parent()
                    .map(Path::to_path_buf)
            })
            .collect();
        self.rescanner_apres(corbeilles);
        self.message = Some(format!(
            "Espace libéré : {}.",
            format::taille(liberation.total().liberes)
        ));
        self.fenetre = Some(Fenetre::Liberation(liberation));
        self.relire_journal();
    }

    // --- Corbeille (E4-7) ------------------------------------------------------------

    /// La corbeille personnelle et la table des montages à utiliser.
    fn contexte(&self) -> anyhow::Result<Contexte> {
        let mut ctx = self
            .contexte_corbeille
            .clone()
            .map_or_else(Contexte::actuel, Ok)?;
        // Les règles chargées (intégrées et de l'utilisateur), pour la
        // vérification de dernière minute des éléments protégés.
        ctx.regles = self.regles.clone();
        Ok(ctx)
    }

    /// Ouvre la vue corbeille, en relisant son contenu.
    pub fn ouvrir_corbeille(&mut self) {
        let ctx = match self.contexte() {
            Ok(ctx) => ctx,
            Err(erreur) => {
                self.message = Some(format!(
                    "Corbeille introuvable : {}",
                    crate::erreur::chaine(&erreur)
                ));
                return;
            }
        };
        let selection = match &self.fenetre {
            Some(Fenetre::Corbeille(vue)) => vue.selection,
            _ => 0,
        };
        let entrees = contenu::lister(&contenu::corbeilles_connues(&ctx));
        let selection = selection.min(entrees.len().saturating_sub(1));
        self.fenetre = Some(Fenetre::Corbeille(VueCorbeille {
            entrees,
            selection,
            message: None,
        }));
    }

    /// Remet l'élément choisi à sa place d'origine.
    fn restaurer_selection(&mut self) {
        let Some(Fenetre::Corbeille(vue)) = &self.fenetre else {
            return;
        };
        let Some(entree) = vue.entrees.get(vue.selection).cloned() else {
            return;
        };
        let journal = match self.ouvrir_journal() {
            Ok(journal) => journal,
            Err(erreur) => {
                self.message = Some(format!(
                    "Journal inaccessible, rien n'a été fait : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ));
                return;
            }
        };
        let resultat = contenu::restaurer(&entree);
        let nom = format::nom_affichable(&entree.nom.to_string_lossy());
        self.message = Some(match &resultat {
            Ok(origine) => format!(
                "« {nom} » restauré dans {}.",
                format::nom_affichable(&super::vue_panier::abreger(
                    origine,
                    self.environnement.as_ref().map(|e| e.home.as_path())
                ))
            ),
            Err(raison) => format!("« {nom} » n'a pas été restauré : {raison}."),
        });
        if let Ok(origine) = &resultat {
            self.explorateur.demasquer(origine);
            let parent = origine.parent().map(Path::to_path_buf);
            self.rescanner_apres(
                parent
                    .into_iter()
                    .chain([entree.corbeille.clone()])
                    .collect(),
            );
        }
        self.noter(
            &journal,
            journal::Entree::maintenant(
                "restauration",
                entree
                    .origine
                    .clone()
                    .unwrap_or_else(|| entree.nom.clone().into()),
                entree.taille,
                resultat.map(Some),
            ),
        );
        self.ouvrir_corbeille();
        self.message_dans_la_corbeille();
        self.relire_journal();
    }

    /// Recopie le message de la barre d'état dans la vue corbeille ouverte.
    fn message_dans_la_corbeille(&mut self) {
        if let Some(Fenetre::Corbeille(vue)) = &mut self.fenetre {
            vue.message.clone_from(&self.message);
        }
    }

    /// Demande confirmation avant de supprimer l'élément choisi, ou tout.
    fn demander_suppression(&mut self, tout: bool) {
        match self.fenetre.take() {
            Some(Fenetre::Corbeille(vue)) if !vue.entrees.is_empty() => {
                self.fenetre = Some(Fenetre::ConfirmerCorbeille {
                    vue,
                    tout,
                    confirmer_choisi: false,
                });
            }
            autre => self.fenetre = autre,
        }
    }

    fn annuler_suppression(&mut self) {
        if let Some(Fenetre::ConfirmerCorbeille { vue, .. }) = self.fenetre.take() {
            self.fenetre = Some(Fenetre::Corbeille(vue));
        }
    }

    /// Confirmé : supprime définitivement l'élément choisi, ou tout.
    pub fn supprimer_de_la_corbeille(&mut self) {
        let Some(Fenetre::ConfirmerCorbeille { vue, tout, .. }) = self.fenetre.take() else {
            return;
        };
        let journal = match self.ouvrir_journal() {
            Ok(journal) => journal,
            Err(erreur) => {
                self.fenetre = Some(Fenetre::Corbeille(vue));
                self.message = Some(format!(
                    "Journal inaccessible, rien n'a été fait : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ));
                return;
            }
        };
        let choisies: Vec<EntreeCorbeille> = if tout {
            vue.entrees.clone()
        } else {
            vue.entrees
                .get(vue.selection)
                .cloned()
                .into_iter()
                .collect()
        };
        let mut total = Bilan::default();
        let mut echecs = 0;
        for entree in &choisies {
            let resultat = crate::corbeille::emplacement::ouvrir_existante(&entree.corbeille, None)
                .map_err(|e| crate::erreur::chaine(&e))
                .and_then(|corbeille| {
                    vidage::supprimer(&corbeille, &entree.nom, Some(entree.identite))
                });
            match &resultat {
                Ok(bilan) => total += *bilan,
                Err(_) => echecs += 1,
            }
            self.noter(
                &journal,
                journal::Entree::maintenant(
                    "suppression",
                    entree
                        .origine
                        .clone()
                        .unwrap_or_else(|| entree.nom.clone().into()),
                    entree.taille,
                    resultat.map(|_| None),
                ),
            );
        }
        self.rescanner_apres(choisies.iter().map(|e| e.corbeille.clone()).collect());
        let mut message = format!(
            "Espace rendu au disque : {}.",
            format::taille(total.liberes)
        );
        if total.partages > 0 {
            message.push_str(&format!(
                " {} non libérés (fichiers à plusieurs noms).",
                format::taille(total.partages)
            ));
        }
        if total.instantanes_possibles {
            message.push_str(" btrfs/ZFS : un instantané peut encore garder ces données.");
        }
        if echecs > 0 {
            message.push_str(&if echecs > 1 {
                format!(" {echecs} éléments n'ont pas pu être supprimés.")
            } else {
                " 1 élément n'a pas pu être supprimé.".to_string()
            });
        }
        self.message = Some(message);
        self.fenetre = Some(Fenetre::Corbeille(vue));
        self.ouvrir_corbeille();
        self.message_dans_la_corbeille();
        self.relire_journal();
    }

    /// La règle de l'élément choisi, avec le dossier concerné et sa taille au
    /// dernier scan : le cache choisi (onglet Caches) ou la ligne choisie
    /// (Explorateur).
    pub fn regle_choisie(&self) -> Option<(&regles::Regle, PathBuf, u64)> {
        match self.onglet_actif {
            Onglet::Caches => {
                let cache = self.caches.selection()?;
                let premier = cache.emplacements.first()?;
                Some((&cache.regle, premier.chemin.clone(), cache.taille()))
            }
            Onglet::Explorer | Onglet::Treemap => {
                let ligne = self.explorateur.ligne_selectionnee()?;
                let candidat = self.explorateur.candidat(ligne)?;
                let correspondance = self.regles.pour(&candidat.chemin)?;
                // La taille n'a de sens que si la ligne est le dossier de la règle.
                let taille = if correspondance.exacte {
                    candidat.taille
                } else {
                    0
                };
                Some((correspondance.regle, candidat.chemin, taille))
            }
            _ => None,
        }
    }

    /// Les commandes que `C` copierait (E3-10), échappées pour le shell
    /// (S-11) : celle de la fenêtre de confirmation ouverte, sinon celle de
    /// l'élément choisi (règle à commande, désinstallation d'un outil de
    /// développement ou d'une appli, nettoyage Docker de la sélection).
    pub fn commande_a_copier(&self) -> Option<Vec<String>> {
        match &self.fenetre {
            Some(Fenetre::ConfirmerCommande { demande, .. }) => return Some(vec![demande.texte()]),
            Some(Fenetre::ConfirmerDocker { lot, .. }) => {
                return Some(lot.iter().map(Demande::texte).collect());
            }
            // Avant ou après une suppression : les commandes qui recréent (E5-12).
            Some(Fenetre::Simulation(simulation)) => {
                let recettes: Vec<String> = simulation
                    .partiraient()
                    .filter_map(|e| e.reinstaller.clone())
                    .collect();
                return (!recettes.is_empty()).then_some(recettes);
            }
            Some(Fenetre::CompteRendu(compte_rendu)) => {
                let recettes: Vec<String> = compte_rendu
                    .reussis()
                    .filter_map(|i| i.element.reinstaller.clone())
                    .collect();
                return (!recettes.is_empty()).then_some(recettes);
            }
            Some(Fenetre::Liberation(liberation)) => {
                let recettes: Vec<String> = liberation
                    .issues
                    .iter()
                    .filter(|(_, r)| r.is_ok())
                    .filter_map(|(e, _)| e.reinstaller.clone())
                    .collect();
                return (!recettes.is_empty()).then_some(recettes);
            }
            Some(Fenetre::BilanCommande(bilan)) => {
                return (bilan.issue == commande::Issue::Reussie)
                    .then(|| bilan.demande.reinstaller.clone().map(|c| vec![c]))
                    .flatten();
            }
            Some(_) => return None,
            None => {}
        }
        let arguments = match self.onglet_actif {
            Onglet::Explorer | Onglet::Treemap | Onglet::Caches => {
                let (regle, _, _) = self.regle_choisie()?;
                if regle.methode != regles::Methode::Commande {
                    return None;
                }
                regle.commande.clone()
            }
            Onglet::Dev => {
                use super::onglet_dev::LigneOutil;
                let (g, v) = match self.dev.sous_onglet {
                    SousOnglet::Outils => match self.dev.selection_outil()? {
                        LigneOutil::Version(g, v) => (g, v),
                        LigneOutil::Groupe(_) => return None,
                    },
                    SousOnglet::Inutilises => self.dev.selection_inutilise()?,
                    // Un dossier régénérable : la commande qui le recrée (E5-12).
                    SousOnglet::Projets => {
                        let LigneDev::Regenerable(p, r) = self.dev.selection()? else {
                            return None;
                        };
                        let reg = self.dev.projets.get(p)?.regenerables.get(r)?;
                        return reg.recette().commande().map(|c| vec![c]);
                    }
                };
                let groupe = self.dev.outils.get(g)?;
                if groupe.systeme {
                    return None;
                }
                groupe.versions.get(v)?.desinstaller.clone()
            }
            Onglet::Applis => {
                let path = self
                    .chemins_programmes
                    .clone()
                    .or_else(|| std::env::var_os("PATH"))
                    .unwrap_or_default();
                match crate::applis::methode(self.applis.selection()?, &path) {
                    crate::applis::Methode::Commande(arguments) => arguments,
                    _ => return None,
                }
            }
            Onglet::Docker => {
                let moteur = self.docker.moteur.as_ref()?;
                let lot = crate::docker::commandes(&moteur.nom, &self.docker.choisis);
                return (!lot.is_empty())
                    .then(|| lot.iter().map(|a| commande::texte_shell(a)).collect());
            }
            _ => return None,
        };
        (!arguments.is_empty()).then(|| vec![commande::texte_shell(&arguments)])
    }

    /// `C` : prépare la copie (faite par la boucle principale), ou dit
    /// qu'il n'y a rien à copier ici.
    pub fn copier_commande(&mut self) {
        match self.commande_a_copier() {
            Some(lignes) => self.a_copier = Some(lignes),
            None => {
                self.message = Some(
                    "Rien à copier ici : C copie la commande officielle de l'élément choisi."
                        .into(),
                );
            }
        }
    }

    /// L'élément choisi a-t-il une commande officielle (lançable ou non) ?
    pub fn a_une_commande(&self) -> bool {
        self.regle_choisie()
            .is_some_and(|(regle, _, _)| regle.methode == regles::Methode::Commande)
    }

    /// Le chemin de l'élément choisi dans l'onglet actif, pour l'ouvrir.
    /// Doublons : la copie choisie (l'exemplaire gardé sur une ligne de groupe).
    fn chemin_a_ouvrir(&self) -> Option<PathBuf> {
        match self.onglet_actif {
            Onglet::Doublons => match self.doublons.selection()? {
                LigneDoublons::Copie(g, c) => {
                    Some(self.doublons.groupes[g].copies[c].chemin.clone())
                }
                LigneDoublons::Groupe(g) => {
                    Some(self.doublons.groupes[g].exemplaire_garde().chemin.clone())
                }
                LigneDoublons::Paire(p) => Some(self.doublons.presque[p].a.chemin.clone()),
                LigneDoublons::Version(p, part_a) => {
                    Some(self.doublons.presque[p].cotes(part_a).0.chemin.clone())
                }
                LigneDoublons::GroupeImages(g) => Some(
                    self.doublons.images[g]
                        .exemplaire_garde()
                        .copie
                        .chemin
                        .clone(),
                ),
                LigneDoublons::Image(g, i) => {
                    Some(self.doublons.images[g].images[i].copie.chemin.clone())
                }
                LigneDoublons::Section
                | LigneDoublons::SectionImages
                | LigneDoublons::SectionPetits => None,
            },
            Onglet::GrosFichiers => self.gros.selection().map(|g| g.chemin.clone()),
            Onglet::Dev => self.dev.chemin_choisi(),
            Onglet::Applis => match self.applis.trace_choisie() {
                Some(trace) => Some(trace.chemin.clone()),
                None => self.applis.selection().and_then(|a| a.chemin.clone()),
            },
            Onglet::Explorer | Onglet::Treemap => self.explorateur.chemin_selection(),
            _ => None,
        }
    }

    /// `o` / `O` : ouvre l'élément choisi avec l'application par défaut, ou
    /// le montre dans son dossier (E7-8, E2-6). Rien n'est modifié.
    pub fn ouvrir_element(&mut self, mode: crate::ouvrir::Mode) {
        if mode == crate::ouvrir::Mode::Ouvrir
            && self.onglet_actif == Onglet::Doublons
            && let Some(LigneDoublons::Groupe(g)) = self.doublons.selection()
        {
            self.ouvrir_copies(g);
            return;
        }
        if mode == crate::ouvrir::Mode::Ouvrir
            && self.onglet_actif == Onglet::Doublons
            && let Some(LigneDoublons::GroupeImages(g)) = self.doublons.selection()
        {
            // Toutes les images du groupe, l'exemplaire gardé en premier :
            // les regarder avant de rien supprimer.
            let groupe = &self.doublons.images[g];
            let chemins: Vec<PathBuf> = std::iter::once(groupe.garde)
                .chain((0..groupe.images.len()).filter(|&i| i != groupe.garde))
                .map(|i| groupe.images[i].copie.chemin.clone())
                .collect();
            self.ouvrir_plusieurs(&chemins, "images ouvertes pour les comparer (★ en premier)");
            return;
        }
        if mode == crate::ouvrir::Mode::Ouvrir
            && self.onglet_actif == Onglet::Doublons
            && let Some(LigneDoublons::Paire(p)) = self.doublons.selection()
        {
            let r = &self.doublons.presque[p];
            let chemins = vec![r.a.chemin.clone(), r.b.chemin.clone()];
            self.ouvrir_plusieurs(&chemins, "dossiers ouverts pour les comparer");
            return;
        }
        let Some(chemin) = self.chemin_a_ouvrir() else {
            return;
        };
        let nom = format::nom_affichable(
            &chemin
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| chemin.display().to_string()),
        );
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        self.message = Some(
            match crate::ouvrir::preparer(&chemin, mode, &path, self.session_graphique) {
                Ok(ouverture) => {
                    crate::ouvrir::lancer(ouverture);
                    match mode {
                        crate::ouvrir::Mode::Ouvrir => format!("Ouverture de « {nom} »…"),
                        crate::ouvrir::Mode::MontrerDansLeDossier => {
                            format!("« {nom} » montré dans son dossier…")
                        }
                    }
                }
                Err(raison) => format!("« {nom} » : {raison}."),
            },
        );
    }

    /// `o` sur un groupe de doublons : ouvre **toutes** ses copies, l'exemplaire
    /// gardé en premier, pour les comparer côte à côte avant de supprimer.
    /// Au plus [`OUVERTES_MAX`] fenêtres d'un coup.
    fn ouvrir_copies(&mut self, g: usize) {
        let groupe = &self.doublons.groupes[g];
        // L'exemplaire gardé d'abord, puis les autres dans l'ordre affiché.
        let chemins: Vec<PathBuf> = std::iter::once(groupe.garde)
            .chain((0..groupe.copies.len()).filter(|&c| c != groupe.garde))
            .map(|c| groupe.copies[c].chemin.clone())
            .collect();
        self.ouvrir_plusieurs(&chemins, "copies ouvertes pour les comparer (★ en premier)");
    }

    /// Ouvre plusieurs éléments d'un coup (au plus [`OUVERTES_MAX`]), avec
    /// l'application par défaut ; `quoi` complète le message (« 3 … »).
    fn ouvrir_plusieurs(&mut self, chemins: &[PathBuf], quoi: &str) {
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        let mut ouvertes = 0;
        let mut refus = None;
        for chemin in chemins.iter().take(OUVERTES_MAX) {
            match crate::ouvrir::preparer(
                chemin,
                crate::ouvrir::Mode::Ouvrir,
                &path,
                self.session_graphique,
            ) {
                Ok(ouverture) => {
                    crate::ouvrir::lancer(ouverture);
                    ouvertes += 1;
                }
                Err(raison) => refus = Some(raison),
            }
        }
        let reste = chemins.len().saturating_sub(OUVERTES_MAX);
        self.message = Some(match (ouvertes, refus) {
            (0, Some(raison)) => format!("Rien n'a pu être ouvert : {raison}."),
            (n, refus) => {
                let mut texte = format!("{n} {quoi}.");
                if reste > 0 {
                    texte.push_str(&format!(
                        " {reste} autres : dépliez le groupe (→) et ouvrez-les une à une."
                    ));
                }
                if let Some(raison) = refus {
                    texte.push_str(&format!(" Certaines non : {raison}."));
                }
                texte
            }
        });
    }

    /// `x` : propose de lancer la commande officielle de l'élément choisi.
    pub fn demander_commande(&mut self) {
        let Some((regle, chemin, taille)) = self.regle_choisie() else {
            return;
        };
        let path = self
            .chemins_programmes
            .clone()
            .or_else(|| std::env::var_os("PATH"));
        match commande::preparer(regle, &chemin, taille, path.as_deref()) {
            Ok(demande) => {
                self.fenetre = Some(Fenetre::ConfirmerCommande {
                    demande,
                    confirmer_choisi: false,
                });
            }
            Err(raison) => self.message = Some(raison),
        }
    }

    /// Confirmée : la boucle principale lancera la commande au prochain tour.
    /// Nettoyage Docker avec des volumes : la première confirmation mène à
    /// la seconde, qui les nomme ; Annuler y est de nouveau choisi.
    pub fn confirmer_commande(&mut self) {
        match self.fenetre.take() {
            Some(Fenetre::ConfirmerCommande { demande, .. }) => {
                self.commande_a_lancer = Some(demande);
            }
            Some(Fenetre::ConfirmerDocker {
                lot,
                volumes,
                etape_volumes: false,
                ..
            }) if !volumes.is_empty() => {
                self.fenetre = Some(Fenetre::ConfirmerDocker {
                    lot,
                    volumes,
                    etape_volumes: true,
                    confirmer_choisi: false,
                });
                // Même sorte de fenêtre, autre texte : on le lit depuis le haut.
                self.defilement_fenetre = 0;
            }
            Some(Fenetre::ConfirmerDocker { lot, .. }) => self.lot_a_lancer = Some(lot),
            autre => self.fenetre = autre,
        }
    }

    /// `x` dans l'onglet Docker : prépare les commandes de la sélection et
    /// demande confirmation.
    pub fn demander_nettoyage_docker(&mut self) {
        let Some(moteur) = self.docker.moteur.clone() else {
            return;
        };
        if self.docker.inventaire().is_none() {
            return;
        }
        let lot = crate::docker::commandes(&moteur.nom, &self.docker.choisis);
        if lot.is_empty() {
            self.message = Some(
                "Rien de sélectionné : Espace sur une ligne proposée (ou sur le build cache)."
                    .into(),
            );
            return;
        }
        let donnees = self
            .environnement
            .as_ref()
            .map(|e| e.donnees.clone())
            .unwrap_or_default();
        let racine = crate::docker::racine(&moteur, &donnees);
        let lot = lot
            .into_iter()
            .map(|arguments| {
                let (nom, on_perd) = match arguments.get(1).map(String::as_str) {
                    Some("container") => (
                        "Conteneurs arrêtés",
                        "les fichiers écrits dans ces conteneurs (pas leurs volumes)",
                    ),
                    Some("image") => (
                        "Images",
                        "rien, elles se retéléchargent ou se reconstruisent",
                    ),
                    Some("volume") => ("Volumes", "leurs données, définitivement"),
                    _ => (
                        "Cache de construction",
                        "rien, les prochaines constructions seront plus lentes",
                    ),
                };
                Demande {
                    nom: nom.into(),
                    programme: moteur.programme.clone(),
                    arguments,
                    on_perd: on_perd.into(),
                    chemin: racine.clone(),
                    taille_estimee: 0,
                    reinstaller: None,
                }
            })
            .collect();
        let volumes = self
            .docker
            .choisis
            .iter()
            .filter_map(|c| match c {
                crate::docker::Choix::Volume(n) => Some(n.clone()),
                _ => None,
            })
            .map(|n| {
                // Chaque volume nommé avec sa taille, pour la seconde étape.
                let taille = self
                    .docker
                    .inventaire()
                    .and_then(|inv| inv.volumes.iter().find(|v| v.nom == n))
                    .map(|v| v.taille)
                    .unwrap_or(0);
                format!("{n} · {}", crate::format::taille(taille))
            })
            .collect();
        self.fenetre = Some(Fenetre::ConfirmerDocker {
            lot,
            volumes,
            etape_volumes: false,
            confirmer_choisi: false,
        });
    }

    /// Le nettoyage Docker est fini : chaque commande au journal, la
    /// sélection vidée, le moteur réinterrogé, le bilan montré.
    pub fn lot_docker_termine(&mut self, bilans: Vec<commande::Bilan>) {
        match self.ouvrir_journal() {
            Ok(journal) => {
                for b in &bilans {
                    let resultat = match b.raison_echec() {
                        None => Ok(None),
                        Some(raison) => Err(raison),
                    };
                    // `..` : les autres champs comme dans l'entrée construite.
                    let entree = journal::Entree {
                        commande: Some(b.demande.texte()),
                        ..journal::Entree::maintenant(
                            "docker",
                            PathBuf::from(b.demande.texte()),
                            b.gagne().unwrap_or(0),
                            resultat,
                        )
                    };
                    self.noter(&journal, entree);
                }
                self.relire_journal();
            }
            Err(erreur) => {
                self.message = Some(format!(
                    "Journal inaccessible : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ))
            }
        }
        self.docker.choisis.clear();
        self.charger_docker();
        self.fenetre = Some(Fenetre::BilanDocker(bilans));
    }

    /// La commande est finie : on la note au journal et on montre le bilan.
    pub fn commande_terminee(&mut self, bilan: commande::Bilan) {
        // La désinstallation d'un paquet, s'il s'agit d'elle.
        let appli = self
            .appli_en_desinstallation
            .take()
            .filter(|(_, arguments)| *arguments == bilan.demande.arguments)
            .map(|(id, _)| id);
        match self.ouvrir_journal() {
            Ok(journal) => {
                let resultat = match bilan.raison_echec() {
                    None => Ok(None),
                    Some(raison) => Err(raison),
                };
                // Un paquet n'a pas de dossier à noter : la commande le dit.
                let chemin = match appli {
                    Some(_) => PathBuf::from(bilan.demande.texte()),
                    None => bilan.demande.chemin.clone(),
                };
                let entree = journal::Entree {
                    reinstaller: bilan.demande.reinstaller.clone(),
                    commande: Some(bilan.demande.texte()),
                    ..journal::Entree::maintenant(
                        "commande",
                        chemin,
                        bilan.gagne().unwrap_or(0),
                        resultat,
                    )
                };
                self.noter(&journal, entree);
                self.relire_journal();
            }
            Err(erreur) => {
                self.message = Some(format!(
                    "Journal inaccessible : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ));
            }
        }
        // Une version désinstallée par sa commande quitte l'onglet Dev.
        if !bilan.demande.chemin.exists() {
            self.dev
                .masquer(std::slice::from_ref(&bilan.demande.chemin));
        }
        // Un paquet désinstallé reste affiché, déplié sur ses traces (D-35).
        if let Some(id) = appli
            && bilan.raison_echec().is_none()
            && let Some((nom, traces)) = self.applis.marquer_desinstalle(&id)
        {
            let nom = format::nom_affichable(&nom);
            self.message = Some(if traces == 0 {
                format!("« {nom} » désinstallé ; aucune trace personnelle trouvée.")
            } else {
                if traces > 1 {
                    format!(
                        "« {nom} » désinstallé. Ses {traces} traces restent, proposées sans être \
                         cochées : Espace pour en mettre au panier."
                    )
                } else {
                    format!(
                        "« {nom} » désinstallé. Sa trace reste, proposée sans être cochée : \
                         Espace pour la mettre au panier."
                    )
                }
            });
        }
        self.fenetre = Some(Fenetre::BilanCommande(bilan));
    }

    /// Ajoute une ligne au journal ; une erreur d'écriture est signalée.
    fn noter(&mut self, journal: &Journal, entree: journal::Entree) {
        if let Err(erreur) = journal.noter(&entree) {
            self.message = Some(format!(
                "Écriture du journal impossible : {}",
                self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
            ));
        }
    }

    /// Relit les dernières lignes du journal (onglet Journal).
    pub fn relire_journal(&mut self) {
        match self.ouvrir_journal().and_then(|j| j.dernieres(500)) {
            Ok(entrees) => self.journal = entrees,
            Err(erreur) => {
                self.message = Some(format!(
                    "Journal illisible : {}",
                    self.decrire_base(&erreur, crate::journal::NOM_JOURNAL)
                ))
            }
        }
    }

    /// Relit l'historique des scans (sous-onglet Évolution). La partition
    /// affichée et la sélection sont gardées si elles existent encore.
    pub fn relire_evolution(&mut self) {
        let Some(config) = &self.config else { return };
        match crate::historique::Historique::ouvrir(&config.destination.dossier)
            .and_then(|h| h.scans())
        {
            Ok(scans) => {
                self.evolution.scans = scans;
                self.evolution.erreur = None;
            }
            Err(erreur) => {
                let texte = self.decrire_base(&erreur, crate::historique::NOM_HISTORIQUE);
                self.evolution.erreur = Some(texte);
            }
        }
        let n = self.evolution.points().len();
        if self.evolution.partition >= n {
            self.evolution.partition = 0;
        }
        let selection = self.evolution.curseur.selection;
        self.evolution.aller(selection);
        self.comparer_scan_choisi();
    }

    /// Compare le scan choisi au précédent : ce qui a grossi ou diminué, et
    /// l'espace libéré avec jdd entre les deux.
    fn comparer_scan_choisi(&mut self) {
        let (choisi, precedent) = self.evolution.choisi_et_precedent();
        let paire = choisi
            .zip(precedent)
            .map(|(c, p)| (p.id, c.id, p.date, c.date));
        self.evolution.comparaison = None;
        self.evolution.libere = None;
        let (Some((ancien, recent, debut, fin)), Some(config)) = (paire, &self.config) else {
            return;
        };
        self.evolution.comparaison =
            crate::historique::Historique::ouvrir(&config.destination.dossier)
                .and_then(|h| h.comparer(ancien, recent, 5))
                .ok();
        self.evolution.libere = self
            .ouvrir_journal()
            .and_then(|j| j.libere_entre(debut, fin))
            .ok();
    }

    /// Le sous-onglet Évolution est-il à l'écran et utilisable ?
    pub fn evolution_actif(&self) -> bool {
        self.onglet_actif == Onglet::Journal
            && self.sous_onglet_journal == super::onglet_journal::SousOngletJournal::Evolution
            && self.config.is_some()
            && self.scan.is_none()
            && self.fenetre.is_none()
    }

    /// Change de sous-onglet du Journal. Renvoie `false` au bout (Tab sur
    /// Évolution, Maj+Tab sur Actions) : on passe alors à l'onglet voisin.
    fn sous_onglet_journal_suivant(&mut self, avancer: bool) -> bool {
        use super::onglet_journal::SousOngletJournal::{Actions, Evolution};
        match (self.sous_onglet_journal, avancer) {
            (Actions, true) => self.choisir_sous_onglet_journal(Evolution),
            (Evolution, false) => self.choisir_sous_onglet_journal(Actions),
            _ => return false,
        }
        true
    }

    fn choisir_sous_onglet_journal(
        &mut self,
        sous_onglet: super::onglet_journal::SousOngletJournal,
    ) {
        self.sous_onglet_journal = sous_onglet;
        self.defilement = 0;
        if sous_onglet == super::onglet_journal::SousOngletJournal::Evolution {
            self.relire_evolution();
        }
    }

    /// Les touches du sous-onglet Évolution. Renvoie `true` si la touche a servi.
    fn gerer_touche_evolution(&mut self, code: KeyCode) -> bool {
        let page = isize::try_from(self.evolution.curseur.hauteur.max(1)).unwrap_or(1);
        match code {
            KeyCode::Down => self.evolution.deplacer(1),
            KeyCode::Up => self.evolution.deplacer(-1),
            KeyCode::PageDown => self.evolution.deplacer(page),
            KeyCode::PageUp => self.evolution.deplacer(-page),
            KeyCode::Home => self.evolution.aller(0),
            KeyCode::End => self.evolution.aller(usize::MAX),
            KeyCode::Right => {
                if !self.evolution.changer_partition(1) {
                    return true;
                }
            }
            KeyCode::Left => {
                if !self.evolution.changer_partition(-1) {
                    return true;
                }
            }
            _ => return false,
        }
        self.comparer_scan_choisi();
        true
    }

    /// La cause d'un échec sur l'index, le journal ou l'historique, en
    /// français ; si le fichier est abîmé, quoi faire et où il est
    /// (AUDIT L3-4). `nom` : `index.sqlite`, `journal.sqlite`…
    fn decrire_base(&self, erreur: &anyhow::Error, nom: &str) -> String {
        let cause = crate::erreur::chaine(erreur);
        if !crate::erreur::base_abimee(erreur) {
            return cause;
        }
        let fichier = self.config.as_ref().map_or_else(
            || nom.to_string(),
            |c| {
                let home = self.environnement.as_ref().map(|e| e.home.as_path());
                format::abreger(&c.destination.dossier.join(nom), home)
            },
        );
        let conseil = if nom == crate::index::emplacement::NOM_INDEX {
            "un nouveau scan (r) le remplace".to_string()
        } else {
            "jdd n'y touche pas ; pour en commencer un nouveau, mettez-le de côté \
             (renommez-le)"
                .to_string()
        };
        format!("{cause} ; {conseil}. Fichier : {fichier}")
    }

    fn ouvrir_journal(&self) -> anyhow::Result<Journal> {
        let config = self
            .config
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("dossier de données inconnu"))?;
        let dossier = &config.destination.dossier;
        emplacement::creer_dossier(dossier, None)?;
        // Vérifie le propriétaire et referme le dossier en `0700` si besoin.
        emplacement::ouvrir_dossier_prive(dossier, None)?;
        Journal::ouvrir(dossier)
    }

    /// Met à jour l'état selon l'action de la souris.
    /// Un événement de souris, puis l'enregistrement des préférences si
    /// elles ont changé.
    pub fn gerer_souris(&mut self, souris: MouseEvent) {
        self.traiter_souris(souris);
        self.suivre_preferences();
    }

    fn traiter_souris(&mut self, souris: MouseEvent) {
        let cible = self.zones.cible_en(souris.column, souris.row);
        // La colonne des cases à cocher fait partie de la liste : la
        // molette y agit aussi.
        let sur_contenu = matches!(
            cible,
            Some(
                Cible::Contenu
                    | Cible::Ligne(_)
                    | Cible::Bloc(_)
                    | Cible::SousBloc(..)
                    | Cible::Case(_)
            )
        );

        let maj = souris.modifiers.contains(KeyModifiers::SHIFT);
        match souris.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(cible) = cible {
                    self.cliquer(cible);
                }
            }
            // Défilement horizontal (E9-4) : molette horizontale (pavé
            // tactile, souris à molette inclinable), ou molette avec Maj.
            MouseEventKind::ScrollRight => self.defiler_horizontalement(true),
            MouseEventKind::ScrollLeft => self.defiler_horizontalement(false),
            MouseEventKind::ScrollDown if maj => self.defiler_horizontalement(true),
            MouseEventKind::ScrollUp if maj => self.defiler_horizontalement(false),
            // Une fenêtre ouverte : la molette agit sur elle, où que soit la
            // souris (rien ne bouge derrière).
            MouseEventKind::ScrollDown if self.fenetre.is_some() => self.molette_fenetre(true),
            MouseEventKind::ScrollUp if self.fenetre.is_some() => self.molette_fenetre(false),
            // Clic droit dans l'Explorateur : remonter d'un niveau.
            MouseEventKind::Down(MouseButton::Right)
                if sur_contenu && (self.explorateur_actif() || self.treemap_actif()) =>
            {
                self.explorateur.remonter();
            }
            // Dans l'Explorateur, la molette déplace la sélection.
            MouseEventKind::ScrollDown if sur_contenu && self.explorateur_actif() => {
                self.explorateur.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.explorateur_actif() => {
                self.explorateur.deplacer(-(LIGNES_PAR_CRAN as isize));
            }
            MouseEventKind::ScrollDown if sur_contenu && self.gros_actif() => {
                self.gros.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.gros_actif() => {
                self.gros.deplacer(-(LIGNES_PAR_CRAN as isize));
            }
            MouseEventKind::ScrollDown if sur_contenu && self.doublons_actif() => {
                self.doublons.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.doublons_actif() => {
                self.doublons.deplacer(-(LIGNES_PAR_CRAN as isize));
            }
            MouseEventKind::ScrollDown if sur_contenu && self.caches_actif() => {
                self.caches.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.caches_actif() => {
                self.caches.deplacer(-(LIGNES_PAR_CRAN as isize));
            }
            // Dans la Treemap, la molette passe au bloc suivant ou précédent.
            MouseEventKind::ScrollDown if sur_contenu && self.treemap_actif() => {
                self.deplacer_dans_treemap(1);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.treemap_actif() => {
                self.deplacer_dans_treemap(-1);
            }
            MouseEventKind::ScrollDown if sur_contenu && self.evolution_actif() => {
                self.evolution.deplacer(LIGNES_PAR_CRAN as isize);
                self.comparer_scan_choisi();
            }
            MouseEventKind::ScrollUp if sur_contenu && self.evolution_actif() => {
                self.evolution.deplacer(-(LIGNES_PAR_CRAN as isize));
                self.comparer_scan_choisi();
            }
            MouseEventKind::ScrollDown if sur_contenu && self.dev_actif() => {
                self.dev.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.dev_actif() => {
                self.dev.deplacer(-(LIGNES_PAR_CRAN as isize));
            }
            MouseEventKind::ScrollDown if sur_contenu && self.docker_actif() => {
                self.docker.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.docker_actif() => {
                self.docker.deplacer(-(LIGNES_PAR_CRAN as isize));
            }
            MouseEventKind::ScrollDown if sur_contenu && self.applis_actif() => {
                self.applis.deplacer(LIGNES_PAR_CRAN as isize);
            }
            MouseEventKind::ScrollUp if sur_contenu && self.applis_actif() => {
                self.applis.deplacer(-(LIGNES_PAR_CRAN as isize));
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

    /// Un clic gauche : un second clic rapide sur la même ligne l'ouvre (double-clic).
    fn cliquer(&mut self, cible: Cible) {
        // Le message coupé de la barre du bas : cliquable partout.
        if cible == Cible::Action(Action::LireMessage) {
            self.lire_message();
            return;
        }
        // Une fenêtre ouverte : seules ses propres cibles réagissent.
        let autorisee = match self.fenetre {
            None => true,
            Some(Fenetre::Message { .. }) => {
                matches!(cible, Cible::Action(Action::FermerMessage))
            }
            Some(Fenetre::Panier) => matches!(
                cible,
                Cible::LignePanier(_)
                    | Cible::Action(
                        Action::FermerPanier
                            | Action::RetirerDuPanier
                            | Action::ViderPanier
                            | Action::Executer
                            | Action::Simuler
                    )
            ),
            Some(Fenetre::Simulation(_)) => matches!(
                cible,
                Cible::Action(Action::Executer | Action::AnnulerConfirmation)
            ),
            Some(Fenetre::Confirmation { .. }) => matches!(
                cible,
                Cible::Action(Action::Confirmer | Action::AnnulerConfirmation)
            ),
            Some(Fenetre::CompteRendu(_)) => matches!(
                cible,
                Cible::Action(Action::FermerCompteRendu | Action::Liberer)
            ),
            Some(Fenetre::ConfirmerLiberation { .. }) => matches!(
                cible,
                Cible::Action(Action::ConfirmerLiberation | Action::AnnulerLiberation)
            ),
            Some(Fenetre::Liberation(_)) => {
                matches!(cible, Cible::Action(Action::FermerCompteRendu))
            }
            Some(Fenetre::Corbeille(_)) => matches!(
                cible,
                Cible::LigneCorbeille(_)
                    | Cible::Action(
                        Action::RestaurerCorbeille
                            | Action::SupprimerCorbeille
                            | Action::ViderCorbeille
                            | Action::FermerCorbeille
                    )
            ),
            Some(Fenetre::ConfirmerCorbeille { .. }) => matches!(
                cible,
                Cible::Action(Action::ConfirmerCorbeille | Action::AnnulerCorbeille)
            ),
            Some(Fenetre::ConfirmerCommande { .. }) => matches!(
                cible,
                Cible::Action(
                    Action::ConfirmerCommande | Action::AnnulerCommande | Action::CopierCommande
                )
            ),
            Some(Fenetre::LancerPetits { .. }) => matches!(
                cible,
                Cible::Action(Action::LancerPetits | Action::AnnulerPetits)
            ),
            Some(Fenetre::BilanCommande(_)) => matches!(
                cible,
                Cible::Action(Action::FermerCompteRendu | Action::LancerScan)
            ),
            Some(Fenetre::ConfirmerDocker { .. }) => matches!(
                cible,
                Cible::Action(
                    Action::ConfirmerCommande | Action::AnnulerCommande | Action::CopierCommande
                )
            ),
            Some(Fenetre::BilanDocker(_)) => {
                matches!(cible, Cible::Action(Action::FermerCompteRendu))
            }
            Some(Fenetre::Perdus { .. }) => matches!(cible, Cible::Action(Action::FermerPerdus)),
            Some(Fenetre::Repartition { .. }) => {
                matches!(cible, Cible::Action(Action::FermerRepartition))
            }
            Some(Fenetre::Reglages { .. }) => matches!(
                cible,
                Cible::LigneReglage(_)
                    | Cible::RetirerExclusion(_)
                    | Cible::Action(Action::FermerReglages)
            ),
        };
        if !autorisee {
            return;
        }
        let double = matches!(
            self.dernier_clic,
            Some((precedente, quand)) if precedente == cible && quand.elapsed() < DELAI_DOUBLE_CLIC
        );
        if double && matches!(cible, Cible::Ligne(_)) && self.onglet_actif == Onglet::Explorer {
            self.dernier_clic = None;
            self.explorateur.ouvrir_selection();
        } else if double
            && matches!(cible, Cible::Ligne(_))
            && self.onglet_actif == Onglet::Doublons
        {
            // Double-clic sur une copie : la garder ; sur un groupe : le déplier.
            self.dernier_clic = None;
            match self.doublons.selection() {
                Some(LigneDoublons::Copie(..) | LigneDoublons::Image(..)) => self.garder_copie(),
                _ => self.doublons.basculer_depli(),
            }
        } else {
            self.dernier_clic = Some((cible, Instant::now()));
            self.activer(cible);
        }
    }

    /// Déclenche ce que fait un clic sur une cible.
    fn activer(&mut self, cible: Cible) {
        match cible {
            Cible::Onglet(onglet) => self.ouvrir(onglet),
            // Dans l'onglet Dev, comme la touche : le sous-onglet suivant d'abord.
            Cible::Action(Action::OngletSuivant)
                if self.dev_actif() && self.dev.sous_onglet_suivant() => {}
            Cible::Action(Action::OngletSuivant)
                if self.docker_actif() && self.docker.sous_onglet_suivant() => {}
            Cible::Action(Action::OngletSuivant)
                if self.applis_actif() && self.applis.sous_onglet_suivant() => {}
            Cible::Action(Action::OngletSuivant)
                if self.onglet_actif == Onglet::Journal
                    && self.config.is_some()
                    && self.sous_onglet_journal_suivant(true) => {}
            Cible::Action(Action::OngletSuivant) => self.ouvrir(self.onglet_actif.suivant()),
            Cible::Action(Action::Aide) => self.ouvrir(Onglet::Aide),
            Cible::Action(Action::OuvrirReglages) => self.ouvrir_reglages(),
            Cible::Action(Action::FermerReglages) => self.fenetre = None,
            // Un clic sur un réglage le choisit et passe à la valeur suivante.
            Cible::LigneReglage(i) => {
                self.fenetre = Some(Fenetre::Reglages { selection: i });
                if let Some(reglage) = Reglage::TOUS.get(i).copied() {
                    self.changer_reglage(reglage);
                }
            }
            Cible::RetirerExclusion(j) => {
                // La sélection reste dans la liste raccourcie.
                let dernier = (Reglage::TOUS.len() + self.exclusions.len()).saturating_sub(2);
                if let Some(Fenetre::Reglages { selection }) = &mut self.fenetre {
                    *selection = (*selection).min(dernier);
                }
                self.retirer_exclusion(j);
            }
            Cible::Action(Action::Quitter) => self.doit_quitter = true,
            Cible::Action(Action::DefilerGauche) => self.defiler_horizontalement(false),
            Cible::Action(Action::DefilerDroite) => self.defiler_horizontalement(true),
            Cible::Action(Action::LancerScan) => {
                // Depuis le bilan d'une commande : on le ferme d'abord.
                self.fenetre = None;
                self.lancer_scan();
            }
            Cible::Action(Action::LancerCommande)
                if self.dev_actif() && self.dev.sous_onglet == SousOnglet::Inutilises =>
            {
                self.demander_desinstallation()
            }
            Cible::Action(Action::LancerCommande) if self.docker_actif() => {
                self.demander_nettoyage_docker()
            }
            Cible::Action(Action::LancerCommande) if self.applis_actif() => {
                self.demander_desinstallation_appli()
            }
            Cible::Action(Action::LancerCommande) => self.demander_commande(),
            Cible::Action(Action::CopierCommande) => self.copier_commande(),
            Cible::Action(Action::ConfirmerCommande) => self.confirmer_commande(),
            Cible::Action(Action::AnnulerCommande) => self.fenetre = None,
            Cible::Action(Action::AnnulerScan) => self.annuler_scan(),
            Cible::Action(Action::Ouvrir) if self.onglet_actif == Onglet::Dev => {
                self.dev.basculer_depli()
            }
            Cible::Action(Action::Ouvrir) if self.onglet_actif == Onglet::Applis => {
                self.applis.basculer_depli()
            }
            Cible::Action(Action::Ouvrir) => self.explorateur.ouvrir_selection(),
            Cible::Action(Action::Remonter) => self.explorateur.remonter(),
            Cible::Action(Action::TriSuivant) => {
                self.explorateur.trier_par(self.explorateur.tri.suivant());
            }
            Cible::Action(Action::Details)
                if self.onglet_actif == Onglet::Doublons
                    && self.doublons.paire_choisie().is_some() =>
            {
                self.montrer_perdus()
            }
            Cible::Action(Action::Details) => self.explorateur.basculer_details(),
            // Une ligne ou sa case : selon l'onglet affiché.
            Cible::Ligne(ligne) => match self.onglet_actif {
                Onglet::GrosFichiers => self.gros.aller(ligne),
                Onglet::Doublons => self.doublons.aller(ligne),
                Onglet::Caches => self.caches.aller(ligne),
                Onglet::Dev => self.dev.aller(ligne),
                Onglet::Docker => self.docker.aller(ligne),
                Onglet::Applis => self.applis.aller(ligne),
                Onglet::Journal => {
                    self.evolution.aller(ligne);
                    self.comparer_scan_choisi();
                }
                _ => self.explorateur.selectionner(ligne),
            },
            Cible::Fil(profondeur) => self.explorateur.aller_a(profondeur),
            Cible::SousOngletDev(sous_onglet) => self.dev.sous_onglet = sous_onglet,
            Cible::SousOngletDocker(sous_onglet) => self.docker.sous_onglet = sous_onglet,
            Cible::SousOngletApplis(sous_onglet) => self.applis.sous_onglet = sous_onglet,
            Cible::SousOngletJournal(sous_onglet) => self.choisir_sous_onglet_journal(sous_onglet),
            Cible::Action(Action::ActualiserApplis) => self.charger_applis(),
            Cible::Action(Action::TousPaquets) => self.applis.basculer_tous(),
            // Un clic sur un bloc entre dans le dossier (maquette 3) ; un
            // fichier est seulement choisi.
            Cible::Bloc(ligne) => {
                self.explorateur.selectionner(ligne);
                self.explorateur.ouvrir_selection();
            }
            // Un sous-bloc (Treemap détaillée, E2-2) : on entre dans son
            // dossier, où il est déjà choisi ; Entrée l'ouvre ensuite.
            Cible::SousBloc(ligne, element) => {
                let Some(parent) = self.explorateur.lignes.get(ligne) else {
                    return;
                };
                let cible = self
                    .explorateur
                    .avec_contenu(parent, |enfants| enfants.get(element).cloned())
                    .flatten();
                self.explorateur.selectionner(ligne);
                self.explorateur.ouvrir_selection();
                if let Some(cible) = cible {
                    self.explorateur.choisir_comme(&cible);
                }
            }
            Cible::Action(Action::CouleurTreemap) => {
                self.couleur_treemap = self.couleur_treemap.suivante();
            }
            Cible::Action(Action::Rescanner) => self.rescanner_selection(),
            Cible::Action(Action::PartitionSuivante) => {
                if self.evolution.changer_partition(1) {
                    self.comparer_scan_choisi();
                }
            }
            Cible::Colonne(tri) => self.explorateur.trier_par(tri),
            Cible::Case(ligne) => match self.onglet_actif {
                Onglet::Doublons => {
                    self.doublons.aller(ligne);
                    self.basculer_doublon();
                }
                Onglet::GrosFichiers => {
                    self.gros.aller(ligne);
                    self.basculer_gros();
                }
                Onglet::Caches => {
                    self.caches.aller(ligne);
                    self.basculer_cache();
                }
                Onglet::Dev => {
                    self.dev.aller(ligne);
                    self.basculer_dev();
                }
                Onglet::Docker => {
                    self.docker.aller(ligne);
                    self.message = Some(self.docker.basculer());
                }
                Onglet::Applis => {
                    self.applis.aller(ligne);
                    self.basculer_applis();
                }
                _ => {
                    self.explorateur.selectionner(ligne);
                    self.basculer_panier();
                }
            },
            Cible::Action(Action::FiltreType) => self.gros.type_suivant(),
            Cible::Action(Action::FiltreTaille) => self.gros.taille_suivante(),
            Cible::Action(Action::FiltreAge) => self.gros.age_suivant(),
            Cible::Action(Action::TriGros) => self.gros.tri_suivant(),
            Cible::Action(Action::TriDev) => self.dev.trier(),
            Cible::Action(Action::ActualiserDocker) => self.charger_docker(),
            Cible::Action(Action::RetentionCache) => self.docker.retention_suivante(),
            Cible::Action(Action::TagsGardes) => self.docker.tags_suivants(),
            Cible::Action(Action::OuvrirPanier) => self.ouvrir_panier(),
            Cible::Action(Action::ChercherDoublons) => self.chercher_doublons(),
            Cible::Action(Action::AnnulerDoublons) => self.doublons.annuler_recherche(),
            Cible::Action(Action::ChercherImages) => self.chercher_images(),
            Cible::Action(Action::DemanderPetits) => self.demander_petits(),
            Cible::Action(Action::LancerPetits) => self.chercher_petits(),
            Cible::Action(Action::AnnulerPetits) => self.fenetre = None,
            Cible::Action(Action::GarderCopie) => self.garder_copie(),
            Cible::Action(Action::ToutAuPanier) => self.tout_au_panier(),
            Cible::Action(Action::OuvrirAppli) => self.ouvrir_element(crate::ouvrir::Mode::Ouvrir),
            Cible::Action(Action::OuvrirDossier) => {
                self.ouvrir_element(crate::ouvrir::Mode::MontrerDansLeDossier)
            }
            Cible::Action(Action::BasculerPanier) => match self.onglet_actif {
                Onglet::Doublons => self.basculer_doublon(),
                Onglet::GrosFichiers => self.basculer_gros(),
                Onglet::Caches => self.basculer_cache(),
                Onglet::Dev => self.basculer_dev(),
                Onglet::Docker => self.message = Some(self.docker.basculer()),
                Onglet::Applis => self.basculer_applis(),
                _ => self.basculer_panier(),
            },
            Cible::Action(
                Action::FermerPanier
                | Action::FermerCompteRendu
                | Action::FermerPerdus
                | Action::FermerRepartition,
            ) => self.fenetre = None,
            Cible::Action(Action::FermerMessage) => self.fermer_message(),
            Cible::Action(Action::LireMessage) => {
                self.lire_message();
            }
            Cible::Action(Action::Repartition) => self.ouvrir_repartition(),
            Cible::Action(Action::Confirmer) => self.confirmer(),
            Cible::Action(Action::Liberer) => self.demander_liberation(),
            Cible::Action(Action::ConfirmerLiberation) => self.liberer(),
            Cible::Action(Action::AnnulerLiberation) => self.annuler_liberation(),
            Cible::Action(Action::OuvrirCorbeille) => self.ouvrir_corbeille(),
            Cible::Action(Action::ViderLaCorbeille) => {
                self.ouvrir_corbeille();
                self.demander_suppression(true);
            }
            Cible::Action(Action::RestaurerCorbeille) => self.restaurer_selection(),
            Cible::Action(Action::SupprimerCorbeille) => self.demander_suppression(false),
            Cible::Action(Action::ViderCorbeille) => self.demander_suppression(true),
            Cible::Action(Action::FermerCorbeille) => self.fenetre = None,
            Cible::Action(Action::ConfirmerCorbeille) => self.supprimer_de_la_corbeille(),
            Cible::Action(Action::AnnulerCorbeille) => self.annuler_suppression(),
            Cible::LigneCorbeille(ligne) => {
                if let Some(Fenetre::Corbeille(vue)) = &mut self.fenetre {
                    vue.selection = ligne.min(vue.entrees.len().saturating_sub(1));
                }
            }
            Cible::Action(Action::AnnulerConfirmation) => self.fenetre = Some(Fenetre::Panier),
            Cible::Action(Action::RetirerDuPanier) => self.retirer_du_panier(),
            Cible::Action(Action::ViderPanier) => {
                self.panier.vider();
                self.selection_panier = 0;
            }
            Cible::Action(Action::Executer) => self.executer(),
            Cible::Action(Action::Simuler) => self.simuler(),
            Cible::LignePanier(ligne) => {
                self.selection_panier = ligne.min(self.panier.len().saturating_sub(1));
            }
            Cible::Contenu | Cible::Fond => {}
        }
    }

    /// Change d'onglet ; le défilement repart du haut.
    fn ouvrir(&mut self, onglet: Onglet) {
        if onglet != self.onglet_actif {
            self.onglet_actif = onglet;
            // Docker est interrogé à la première ouverture de son onglet.
            if onglet == Onglet::Docker && matches!(self.docker.lecture, Lecture::AFaire) {
                self.charger_docker();
            }
            // Les applications aussi, à la première ouverture.
            if onglet == Onglet::Applis && matches!(self.applis.lecture, LectureApplis::AFaire) {
                self.charger_applis();
            }
            self.defilement = 0;
            self.defilement_max = 0;
            if onglet == Onglet::Journal && self.config.is_some() {
                self.relire_journal();
                self.relire_evolution();
            }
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

/// Un fichier ou dossier d'une appli (son dossier, une trace) prêt à
/// passer les vérifications du panier. L'identité est lue maintenant, sans
/// suivre de lien (un lien part seul, jamais ce qu'il vise) ; elle sera
/// revérifiée avant d'agir (S-4). `None` : il n'existe plus.
fn candidat_appli(chemin: &std::path::Path, taille: u64) -> Option<Candidat> {
    use std::os::unix::fs::MetadataExt;
    let infos = std::fs::symlink_metadata(chemin).ok()?;
    Some(Candidat {
        chemin: chemin.to_path_buf(),
        identite: Some(crate::panier::Identite {
            peripherique: infos.dev(),
            inode: infos.ino(),
        }),
        taille,
        est_dossier: infos.is_dir(),
        id_dossier: None,
        est_partition: false,
        est_petits_fichiers: false,
    })
}

/// Le nom d'un dossier pour un message court (le chemin entier pour `/`).
fn nom_court(chemin: &Path) -> String {
    let nom = chemin.file_name().map_or_else(
        || chemin.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    format::nom_affichable(&nom)
}

/// Le message de fin d'un rescan ciblé : ce qui a changé.
fn message_rescan(greffe: Option<&crate::index::Greffe>, duree: std::time::Duration) -> String {
    let Some(greffe) = greffe else {
        return "Rescan terminé.".to_string();
    };
    let difference = greffe.difference();
    let ecart = format::taille(u64::try_from(difference.unsigned_abs()).unwrap_or(u64::MAX));
    let variation = match difference {
        0 => "taille inchangée".to_string(),
        d if d < 0 => format!("{ecart} de moins"),
        _ => format!("{ecart} de plus"),
    };
    let quoi = match greffe.dossiers.as_slice() {
        [seul] => format!("« {} » rescanné", nom_court(&seul.chemin)),
        [] => {
            return "Rescan terminé : ces dossiers ne sont plus dans l'index (r pour un scan complet)."
                .to_string();
        }
        // AUDIT C-2 : l'accord suit le nombre de dossiers.
        plusieurs => format!("{} dossiers rescannés", plusieurs.len()),
    };
    format!("{quoi} en {} : {variation}.", format::duree(duree))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn le_message_de_rescan_accorde_rescanne_avec_le_nombre_de_dossiers() {
        // AUDIT C-2
        let variation = |nom: &str| crate::index::greffe::Variation {
            chemin: format!("/home/ana/{nom}").into(),
            avant: 2048,
            apres: 1024,
        };
        let duree = std::time::Duration::from_millis(4);
        let un = crate::index::Greffe {
            dossiers: vec![variation("musique")],
            ..Default::default()
        };
        let cinq = crate::index::Greffe {
            dossiers: ["a", "b", "c", "d", "e"].map(variation).to_vec(),
            ..Default::default()
        };

        assert!(
            message_rescan(Some(&un), duree).starts_with("« musique » rescanné en "),
            "{}",
            message_rescan(Some(&un), duree)
        );
        assert!(
            message_rescan(Some(&cinq), duree).starts_with("5 dossiers rescannés en "),
            "{}",
            message_rescan(Some(&cinq), duree)
        );
    }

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
    fn ctrl_z_demande_de_suspendre_meme_fenetre_ouverte() {
        let mut app = App::default();
        app.ouvrir_reglages();
        assert!(app.fenetre.is_some());

        app.gerer_touche(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));

        assert!(app.suspendre);
        assert!(!app.doit_quitter);
        assert!(app.fenetre.is_some(), "la fenêtre reste ouverte au retour");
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

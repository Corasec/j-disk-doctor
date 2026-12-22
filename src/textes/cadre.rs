//! Les textes du cadre de l'interface (E9-7) : barres du haut et du bas,
//! onglets, accueil, avancement du scan, fenêtres communes. Le français et
//! l'anglais côte à côte, pour relire une traduction à côté de l'original.

use super::{Anglais, Francais};
use crate::ui::Onglet;
use crate::ui::reglages::Reglage;
use crate::ui::theme::Theme;

/// Les noms de touches qui changent avec la langue (les autres, `s`, `↑↓`,
/// `Tab`, s'écrivent pareil).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touche {
    Entree,
    Echap,
    Espace,
    Retour,
    Suppr,
    /// `↑↓ Page↑↓`
    Pages,
}

/// Les mots courts des barres de touches et des boutons. Un `match` par
/// langue : un mot ajouté ici sans sa traduction ne compile pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mot {
    Actualiser,
    Age,
    Aide,
    Annuler,
    AnnulerLeScan,
    ChangerDeBouton,
    Choisir,
    CommandeOfficielle,
    Copier,
    CopierLaCommande,
    CopierLesCommandes,
    Corbeille,
    CeuxDuMenu,
    Couleur,
    Defiler,
    Deplier,
    DeplierGarder,
    Desinstaller,
    Details,
    Dossier,
    Dossiers,
    Epure,
    Executer,
    ExecuterSuite,
    Fermer,
    ImagesSimilaires,
    LancerLaCommande,
    LibererMaintenant,
    LireEnEntier,
    ListeDesPertes,
    Message,
    NomsCoupes,
    OngletSuivant,
    Ouvrir,
    Panier,
    Partition,
    PetitsFichiers,
    Quitter,
    Reglages,
    Remonter,
    Repartition,
    Rescanner,
    Restaurer,
    RevenirALaCorbeille,
    RevenirAuCompteRendu,
    RevenirAuPanier,
    Retirer,
    Scan,
    Scanner,
    Selection,
    Simuler,
    SousOnglet,
    SupprimerSuite,
    Taille,
    ToutOuvrir,
    Tous,
    Traces,
    Tri,
    Type,
    Valider,
    ValeurSuivante,
    ViderSuite,
    VoirLePanier,
}

/// Le libellé d'un bouton de fenêtre, avec sa majuscule : « [Annuler] »
/// (les mots de `Mot` sont ceux de la barre du bas, en minuscules).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bouton {
    Annuler,
    Copier,
    Fermer,
    LancerLaCommande,
    Rescanner,
}

/// Le titre d'une fenêtre superposée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Titre {
    Message,
    Panier,
    Confirmer,
    Simulation,
    CompteRendu,
    LibererEspace,
    Corbeille,
    EspaceLibere,
    PetitsDoublons,
    ScanPrivilegie,
    CommandeOfficielle,
    Reglages,
    Repartition,
    Perdus,
    NettoyageDocker,
    CompteRenduDocker,
}

/// Les textes du cadre.
pub trait Cadre {
    fn touche(&self, touche: Touche) -> &'static str;
    fn mot(&self, mot: Mot) -> &'static str;
    fn bouton(&self, bouton: Bouton) -> &'static str;
    /// Entre une étiquette et sa valeur : « Méthode : … », « Method: … ».
    fn deux_points(&self) -> &'static str;
    /// Un pourcentage : « 66 % » (espace insécable fine en typographie
    /// soignée, simple espace ici), « 66% » en anglais.
    fn pour_cent(&self, valeur: &str) -> String;
    fn titre_fenetre(&self, titre: Titre) -> &'static str;
    /// Le nom d'un onglet, en entier, raccourci (D-26), puis en 5 lettres
    /// au plus (80 colonnes : la barre entière tient en 77).
    fn onglet(&self, onglet: Onglet) -> &'static str;
    fn onglet_court(&self, onglet: Onglet) -> &'static str;
    fn onglet_mini(&self, onglet: Onglet) -> &'static str;
    /// `Maj+←`, `Maj+→` : défilement des noms coupés.
    fn maj_gauche(&self) -> &'static str;
    fn maj_droite(&self) -> &'static str;

    // --- Barre du haut -----------------------------------------------------------
    fn scan_en_cours_pourcent(&self, pourcent: f64) -> String;
    fn scan_en_cours(&self) -> &'static str;
    fn dernier_scan(&self, depuis: &str, taille: &str) -> String;
    fn aucun_scan_titre(&self) -> &'static str;
    fn panier_vide(&self) -> &'static str;
    fn panier_resume(&self, taille: &str, nombre: usize) -> String;

    // --- Scan en cours, accueil --------------------------------------------------
    fn arret_du_scan(&self) -> &'static str;
    fn scan_en_cours_dans(&self, racines: &str) -> String;
    fn avancement_scan(&self, fichiers: u64, dossiers: u64, taille: &str, duree: &str) -> String;
    fn annuler_le_scan_bouton(&self) -> &'static str;
    fn titre_scan(&self) -> &'static str;
    fn aucun_scan(&self) -> &'static str;
    fn apres_scan_treemap(&self) -> &'static str;
    fn apres_scan_gros(&self) -> &'static str;
    fn apres_scan_caches(&self) -> &'static str;
    fn apres_scan_dev(&self) -> &'static str;
    fn apres_scan_doublons(&self) -> &'static str;
    fn le_scan_parcourt(&self) -> &'static str;
    fn lancer_un_scan(&self) -> &'static str;
    fn aucun_scan_r(&self) -> &'static str;
    fn lignes_sur(&self, premiere: u16, derniere: u16, total: u16) -> String;

    // --- Barre du bas ------------------------------------------------------------
    fn nettoyer_n(&self, n: usize) -> String;
    fn garder_tags(&self, n: usize) -> String;
    fn garder_jours(&self, n: i64) -> String;
    /// Docker et Podman ensemble (AUDIT P-19) : passer à `moteur`.
    fn voir_moteur(&self, moteur: &str) -> String;
    fn tri_valeur(&self, valeur: &str) -> String;
    fn suffixe_onglets(&self) -> &'static str;

    // --- Réglages ----------------------------------------------------------------
    /// Le groupe (onglet) et le nom d'un réglage.
    fn reglage(&self, reglage: Reglage) -> (&'static str, &'static str);
    fn theme(&self, theme: Theme) -> &'static str;
    fn theme_no_color(&self) -> &'static str;
    /// « automatique (sombre) » : la valeur trouvée entre parenthèses.
    fn automatique(&self, trouve: &str) -> String;
    fn active(&self, active: bool) -> &'static str;
    fn detaille(&self) -> &'static str;
    fn jours(&self, n: i64) -> String;
    fn plus_exclu(&self, dossier: &str) -> String;
    fn et_autres(&self, n: usize) -> String;
    /// « … et 3 autres », sous une liste coupée.
    fn et_n_de_plus(&self, n: usize) -> String;
    fn non_enregistres(&self) -> &'static str;
    fn fichier_preferences(&self) -> &'static str;
    fn preferences_illisibles(&self, raison: &str) -> String;
    fn preferences_non_enregistrees(&self, erreur: &str) -> String;
    fn preferences_enregistrees(&self) -> &'static str;
    fn fermer(&self) -> &'static str;
    fn aide_reglages(&self) -> &'static str;
    fn aucune_exclusion(&self) -> &'static str;
    fn titre_exclusions(&self) -> &'static str;
    fn detail_exclusions(&self) -> &'static str;
    /// Défilement d'un texte de fenêtre : « ▴ 3 lignes au-dessus ».
    fn lignes_au_dessus(&self, n: usize) -> String;
    /// « ▾ 12 lignes de plus ».
    fn lignes_de_plus(&self, n: usize) -> String;
    fn fleches_ou_molette(&self) -> &'static str;
}

impl Cadre for Francais {
    fn deux_points(&self) -> &'static str {
        " : "
    }
    fn pour_cent(&self, valeur: &str) -> String {
        format!("{valeur} %")
    }
    fn titre_fenetre(&self, titre: Titre) -> &'static str {
        match titre {
            Titre::Message => "Message",
            Titre::Panier => "Panier",
            Titre::Confirmer => "Confirmer",
            Titre::Simulation => "Simulation · rien n'a été touché",
            Titre::CompteRendu => "Compte rendu",
            Titre::LibererEspace => "Libérer l'espace",
            Titre::Corbeille => "Corbeille",
            Titre::EspaceLibere => "Espace libéré",
            Titre::PetitsDoublons => "Petits fichiers en double",
            Titre::ScanPrivilegie => "Scan privilégié",
            Titre::CommandeOfficielle => "Commande officielle",
            Titre::Reglages => "Réglages",
            Titre::Repartition => "Répartition de l'espace",
            Titre::Perdus => "Ce que perdrait ce dossier",
            Titre::NettoyageDocker => "Nettoyage Docker",
            Titre::CompteRenduDocker => "Compte rendu Docker",
        }
    }
    fn onglet(&self, onglet: Onglet) -> &'static str {
        match onglet {
            Onglet::Explorer => "Explorer",
            Onglet::Treemap => "Treemap",
            Onglet::GrosFichiers => "Gros fichiers",
            Onglet::Caches => "Caches",
            Onglet::Dev => "Dev",
            Onglet::Docker => "Docker",
            Onglet::Doublons => "Doublons",
            Onglet::Journal => "Journal",
            Onglet::Applis => "Applis",
            Onglet::Aide => "Aide",
        }
    }
    fn onglet_court(&self, onglet: Onglet) -> &'static str {
        match onglet {
            Onglet::GrosFichiers => "Gros",
            autre => self.onglet(autre),
        }
    }
    fn onglet_mini(&self, onglet: Onglet) -> &'static str {
        match onglet {
            Onglet::Explorer => "Explo",
            Onglet::Treemap => "Tree",
            Onglet::Caches => "Cache",
            Onglet::Docker => "Dock",
            Onglet::Doublons => "Doubl",
            Onglet::Journal => "Journ",
            Onglet::Applis => "Appli",
            autre => self.onglet_court(autre),
        }
    }
    fn maj_gauche(&self) -> &'static str {
        "Maj+←"
    }
    fn maj_droite(&self) -> &'static str {
        "Maj+→"
    }
    fn touche(&self, touche: Touche) -> &'static str {
        match touche {
            Touche::Entree => "Entrée",
            Touche::Echap => "Échap",
            Touche::Espace => "Espace",
            Touche::Retour => "Retour",
            Touche::Suppr => "Suppr",
            Touche::Pages => "↑↓ Page↑↓",
        }
    }

    fn bouton(&self, bouton: Bouton) -> &'static str {
        match bouton {
            Bouton::Annuler => "Annuler",
            Bouton::Copier => "Copier",
            Bouton::Fermer => "Fermer",
            Bouton::LancerLaCommande => "Lancer la commande",
            Bouton::Rescanner => "Rescanner",
        }
    }
    fn mot(&self, mot: Mot) -> &'static str {
        match mot {
            Mot::Actualiser => "actualiser",
            Mot::Age => "âge",
            Mot::Aide => "aide",
            Mot::Annuler => "annuler",
            Mot::AnnulerLeScan => "annuler le scan",
            Mot::ChangerDeBouton => "changer de bouton",
            Mot::Choisir => "choisir",
            Mot::CommandeOfficielle => "commande officielle…",
            Mot::Copier => "copier",
            Mot::CopierLaCommande => "copier la commande",
            Mot::CopierLesCommandes => "copier les commandes",
            Mot::Corbeille => "corbeille",
            Mot::CeuxDuMenu => "ceux du menu",
            Mot::Couleur => "couleur",
            Mot::Defiler => "défiler",
            Mot::Deplier => "déplier",
            Mot::DeplierGarder => "déplier / garder",
            Mot::Desinstaller => "désinstaller",
            Mot::Details => "détails",
            Mot::Dossier => "dossier",
            Mot::Dossiers => "dossiers",
            Mot::Epure => "épuré",
            Mot::Executer => "exécuter",
            Mot::ExecuterSuite => "exécuter…",
            Mot::Fermer => "fermer",
            Mot::ImagesSimilaires => "images similaires",
            Mot::LancerLaCommande => "lancer la commande…",
            Mot::LibererMaintenant => "libérer l'espace maintenant",
            Mot::LireEnEntier => "lire en entier",
            Mot::ListeDesPertes => "liste des pertes",
            Mot::Message => "message",
            Mot::NomsCoupes => "noms coupés",
            Mot::OngletSuivant => "onglet suivant",
            Mot::Ouvrir => "ouvrir",
            Mot::Panier => "panier",
            Mot::Partition => "partition",
            Mot::PetitsFichiers => "petits fichiers",
            Mot::Quitter => "quitter",
            Mot::Reglages => "réglages",
            Mot::Remonter => "remonter",
            Mot::Repartition => "répartition",
            Mot::Rescanner => "rescanner",
            Mot::Restaurer => "restaurer",
            Mot::RevenirALaCorbeille => "revenir à la corbeille",
            Mot::RevenirAuCompteRendu => "revenir au compte rendu",
            Mot::RevenirAuPanier => "revenir au panier",
            Mot::Retirer => "retirer",
            Mot::Scan => "scan",
            Mot::Scanner => "scanner",
            Mot::Selection => "sélection",
            Mot::Simuler => "simuler",
            Mot::SousOnglet => "sous-onglet",
            Mot::SupprimerSuite => "supprimer…",
            Mot::Taille => "taille",
            Mot::ToutOuvrir => "tout ouvrir",
            Mot::Tous => "tous",
            Mot::Traces => "traces",
            Mot::Tri => "tri",
            Mot::Type => "type",
            Mot::Valider => "valider",
            Mot::ValeurSuivante => "valeur suivante",
            Mot::ViderSuite => "vider…",
            Mot::VoirLePanier => "voir le panier",
        }
    }

    fn scan_en_cours_pourcent(&self, pourcent: f64) -> String {
        format!("· scan en cours ≈ {pourcent:.0} %")
    }
    fn scan_en_cours(&self) -> &'static str {
        "· scan en cours"
    }
    fn dernier_scan(&self, depuis: &str, taille: &str) -> String {
        format!("· dernier scan {depuis} · {taille} indexés")
    }
    fn aucun_scan_titre(&self) -> &'static str {
        "· aucun scan pour l'instant"
    }
    fn panier_vide(&self) -> &'static str {
        " Panier vide "
    }
    fn panier_resume(&self, taille: &str, nombre: usize) -> String {
        format!(" Panier : {taille} ({nombre}) ")
    }

    fn arret_du_scan(&self) -> &'static str {
        "Arrêt du scan en cours…"
    }
    fn scan_en_cours_dans(&self, racines: &str) -> String {
        format!("Scan en cours, en lecture seule : {racines}")
    }
    fn avancement_scan(&self, fichiers: u64, dossiers: u64, taille: &str, duree: &str) -> String {
        format!(
            "{} fichier{} · {} dossier{} · {taille} · {duree}",
            crate::format::nombre(fichiers),
            if fichiers > 1 { "s" } else { "" },
            crate::format::nombre(dossiers),
            if dossiers > 1 { "s" } else { "" },
        )
    }
    fn annuler_le_scan_bouton(&self) -> &'static str {
        "Annuler le scan"
    }
    fn titre_scan(&self) -> &'static str {
        "Scan"
    }
    fn aucun_scan(&self) -> &'static str {
        "Aucun scan pour l'instant."
    }
    fn apres_scan_treemap(&self) -> &'static str {
        "La carte de l'espace occupé s'affichera après le scan."
    }
    fn apres_scan_gros(&self) -> &'static str {
        "Les plus gros fichiers s'afficheront après le scan."
    }
    fn apres_scan_caches(&self) -> &'static str {
        "Les caches reconnus s'afficheront après le scan."
    }
    fn apres_scan_dev(&self) -> &'static str {
        "Les projets et outils de développement s'afficheront après le scan."
    }
    fn apres_scan_doublons(&self) -> &'static str {
        "La recherche de doublons se fait sur l'index du scan."
    }
    fn le_scan_parcourt(&self) -> &'static str {
        "Le scan parcourt toutes les partitions locales, en lecture seule."
    }
    fn lancer_un_scan(&self) -> &'static str {
        "Lancer un scan"
    }
    fn aucun_scan_r(&self) -> &'static str {
        "Aucun scan pour l'instant : r pour scanner."
    }
    fn lignes_sur(&self, premiere: u16, derniere: u16, total: u16) -> String {
        format!(" lignes {premiere}–{derniere} sur {total} · ↑↓ molette ")
    }

    fn nettoyer_n(&self, n: usize) -> String {
        format!("nettoyer ({n})")
    }
    fn garder_tags(&self, n: usize) -> String {
        format!("garder {n} tag{}/dépôt", if n > 1 { "s" } else { "" })
    }
    fn garder_jours(&self, n: i64) -> String {
        format!("garder {n} j")
    }
    fn voir_moteur(&self, moteur: &str) -> String {
        format!("voir {moteur}")
    }
    fn tri_valeur(&self, valeur: &str) -> String {
        format!("tri : {valeur}")
    }
    fn suffixe_onglets(&self) -> &'static str {
        " · 1…9 onglets"
    }

    fn reglage(&self, reglage: Reglage) -> (&'static str, &'static str) {
        match reglage {
            Reglage::Theme => ("Affichage", "thème"),
            Reglage::Langue => ("Affichage", "langue"),
            Reglage::Defilement => ("Affichage", "défilement des noms coupés"),
            Reglage::ExplorateurMode => ("Explorateur", "mode"),
            Reglage::ExplorateurTri => ("Explorateur", "tri"),
            Reglage::GrosType => ("Gros fichiers", "type"),
            Reglage::GrosTaille => ("Gros fichiers", "taille minimum"),
            Reglage::GrosAge => ("Gros fichiers", "non modifiés depuis"),
            Reglage::GrosTri => ("Gros fichiers", "tri"),
            Reglage::DockerTags => ("Docker", "tags gardés par dépôt"),
            Reglage::DockerRetention => ("Docker", "cache de construction gardé"),
            Reglage::AlertePourcent => ("Alerte disque plein", "espace libre sous"),
            Reglage::AlerteGo => ("Alerte disque plein", "et sous"),
        }
    }
    fn theme(&self, theme: Theme) -> &'static str {
        match theme {
            Theme::Sombre => "sombre",
            Theme::Clair => "clair",
            Theme::SansCouleur => "sans couleur",
        }
    }
    fn theme_no_color(&self) -> &'static str {
        "automatique (NO_COLOR : sans couleur)"
    }
    fn automatique(&self, trouve: &str) -> String {
        format!("automatique ({trouve})")
    }
    fn active(&self, active: bool) -> &'static str {
        if active { "activé" } else { "désactivé" }
    }
    fn detaille(&self) -> &'static str {
        "détaillé"
    }
    fn jours(&self, n: i64) -> String {
        if n == 1 {
            "1 jour".to_string()
        } else {
            format!("{n} jours")
        }
    }
    fn plus_exclu(&self, dossier: &str) -> String {
        format!(
            "{dossier} n'est plus exclu : il sera parcouru au prochain scan (r), ou tout de suite avec R."
        )
    }
    fn et_autres(&self, n: usize) -> String {
        format!(" (+{n} autre{})", if n > 1 { "s" } else { "" })
    }
    fn et_n_de_plus(&self, n: usize) -> String {
        format!("… et {n} autre{}", if n > 1 { "s" } else { "" })
    }
    fn non_enregistres(&self) -> &'static str {
        "(non enregistrés pendant cette session)"
    }
    fn fichier_preferences(&self) -> &'static str {
        "Fichier :"
    }
    fn preferences_illisibles(&self, raison: &str) -> String {
        format!(
            "Fichier illisible ({raison}) : les changements ne sont pas enregistrés tant qu'il \
             n'est pas corrigé ; ils restent valables jusqu'à la fermeture."
        )
    }
    fn preferences_non_enregistrees(&self, erreur: &str) -> String {
        format!("Non enregistré : {erreur}. Valable jusqu'à la fermeture.")
    }
    fn preferences_enregistrees(&self) -> &'static str {
        "Enregistré dès qu'un réglage change. Le fichier s'édite aussi à la main (lu au lancement)."
    }
    fn fermer(&self) -> &'static str {
        "Fermer"
    }
    fn aide_reglages(&self) -> &'static str {
        "Entrée ou clic : valeur suivante · Suppr : retirer une exclusion"
    }
    fn aucune_exclusion(&self) -> &'static str {
        "aucune"
    }
    fn titre_exclusions(&self) -> &'static str {
        "Exclusions des scans"
    }
    fn detail_exclusions(&self) -> &'static str {
        "dossiers jamais parcourus (e dans l'Explorateur)"
    }
    fn lignes_au_dessus(&self, n: usize) -> String {
        format!("▴ {n} ligne{} au-dessus", if n > 1 { "s" } else { "" })
    }
    fn lignes_de_plus(&self, n: usize) -> String {
        format!("▾ {n} ligne{} de plus", if n > 1 { "s" } else { "" })
    }
    fn fleches_ou_molette(&self) -> &'static str {
        "↑↓ ou molette"
    }
}

impl Cadre for Anglais {
    fn deux_points(&self) -> &'static str {
        ": "
    }
    fn pour_cent(&self, valeur: &str) -> String {
        format!("{valeur}%")
    }
    fn titre_fenetre(&self, titre: Titre) -> &'static str {
        match titre {
            Titre::Message => "Message",
            Titre::Panier => "Basket",
            Titre::Confirmer => "Confirm",
            Titre::Simulation => "Simulation · nothing was touched",
            Titre::CompteRendu => "Report",
            Titre::LibererEspace => "Free the space",
            Titre::Corbeille => "Trash",
            Titre::EspaceLibere => "Space freed",
            Titre::PetitsDoublons => "Small duplicate files",
            Titre::ScanPrivilegie => "Privileged scan",
            Titre::CommandeOfficielle => "Official command",
            Titre::Reglages => "Settings",
            Titre::Repartition => "Space breakdown",
            Titre::Perdus => "What this folder would lose",
            Titre::NettoyageDocker => "Docker cleanup",
            Titre::CompteRenduDocker => "Docker report",
        }
    }
    fn onglet(&self, onglet: Onglet) -> &'static str {
        match onglet {
            Onglet::Explorer => "Explorer",
            Onglet::Treemap => "Treemap",
            Onglet::GrosFichiers => "Large files",
            Onglet::Caches => "Caches",
            Onglet::Dev => "Dev",
            Onglet::Docker => "Docker",
            Onglet::Doublons => "Duplicates",
            Onglet::Journal => "Log",
            Onglet::Applis => "Apps",
            Onglet::Aide => "Help",
        }
    }
    fn onglet_court(&self, onglet: Onglet) -> &'static str {
        match onglet {
            Onglet::GrosFichiers => "Large",
            Onglet::Doublons => "Dupes",
            autre => self.onglet(autre),
        }
    }
    fn onglet_mini(&self, onglet: Onglet) -> &'static str {
        match onglet {
            Onglet::Explorer => "Explo",
            Onglet::Treemap => "Tree",
            Onglet::Caches => "Cache",
            Onglet::Docker => "Dock",
            autre => self.onglet_court(autre),
        }
    }
    fn maj_gauche(&self) -> &'static str {
        "Shift+←"
    }
    fn maj_droite(&self) -> &'static str {
        "Shift+→"
    }
    fn touche(&self, touche: Touche) -> &'static str {
        match touche {
            Touche::Entree => "Enter",
            Touche::Echap => "Esc",
            Touche::Espace => "Space",
            Touche::Retour => "Backspace",
            Touche::Suppr => "Del",
            Touche::Pages => "↑↓ PgUp/Dn",
        }
    }

    fn bouton(&self, bouton: Bouton) -> &'static str {
        match bouton {
            Bouton::Annuler => "Cancel",
            Bouton::Copier => "Copy",
            Bouton::Fermer => "Close",
            Bouton::LancerLaCommande => "Run the command",
            Bouton::Rescanner => "Rescan",
        }
    }
    fn mot(&self, mot: Mot) -> &'static str {
        match mot {
            Mot::Actualiser => "refresh",
            Mot::Age => "age",
            Mot::Aide => "help",
            Mot::Annuler => "cancel",
            Mot::AnnulerLeScan => "cancel scan",
            Mot::ChangerDeBouton => "switch button",
            Mot::Choisir => "select",
            Mot::CommandeOfficielle => "official command…",
            Mot::Copier => "copy",
            Mot::CopierLaCommande => "copy command",
            Mot::CopierLesCommandes => "copy commands",
            Mot::Corbeille => "trash",
            Mot::CeuxDuMenu => "menu only",
            Mot::Couleur => "colour",
            Mot::Defiler => "scroll",
            Mot::Deplier => "expand",
            Mot::DeplierGarder => "expand / keep",
            Mot::Desinstaller => "uninstall",
            Mot::Details => "details",
            Mot::Dossier => "folder",
            Mot::Dossiers => "folders",
            Mot::Epure => "simple",
            Mot::Executer => "run",
            Mot::ExecuterSuite => "run…",
            Mot::Fermer => "close",
            Mot::ImagesSimilaires => "similar images",
            Mot::LancerLaCommande => "run command…",
            Mot::LibererMaintenant => "free the space now",
            Mot::LireEnEntier => "read in full",
            Mot::ListeDesPertes => "list of losses",
            Mot::Message => "message",
            Mot::NomsCoupes => "cut names",
            Mot::OngletSuivant => "next tab",
            Mot::Ouvrir => "open",
            Mot::Panier => "basket",
            Mot::Partition => "partition",
            Mot::PetitsFichiers => "small files",
            Mot::Quitter => "quit",
            Mot::Reglages => "settings",
            Mot::Remonter => "up",
            Mot::Repartition => "breakdown",
            Mot::Rescanner => "rescan",
            Mot::Restaurer => "restore",
            Mot::RevenirALaCorbeille => "back to trash",
            Mot::RevenirAuCompteRendu => "back to report",
            Mot::RevenirAuPanier => "back to basket",
            Mot::Retirer => "remove",
            Mot::Scan => "scan",
            Mot::Scanner => "scan",
            Mot::Selection => "select",
            Mot::Simuler => "simulate",
            Mot::SousOnglet => "sub-tab",
            Mot::SupprimerSuite => "delete…",
            Mot::Taille => "size",
            Mot::ToutOuvrir => "open all",
            Mot::Tous => "all",
            Mot::Traces => "traces",
            Mot::Tri => "sort",
            Mot::Type => "type",
            Mot::Valider => "confirm",
            Mot::ValeurSuivante => "next value",
            Mot::ViderSuite => "empty…",
            Mot::VoirLePanier => "view basket",
        }
    }

    fn scan_en_cours_pourcent(&self, pourcent: f64) -> String {
        format!("· scanning ≈ {pourcent:.0}%")
    }
    fn scan_en_cours(&self) -> &'static str {
        "· scanning"
    }
    fn dernier_scan(&self, depuis: &str, taille: &str) -> String {
        format!("· last scan {depuis} · {taille} indexed")
    }
    fn aucun_scan_titre(&self) -> &'static str {
        "· no scan yet"
    }
    fn panier_vide(&self) -> &'static str {
        " Basket empty "
    }
    fn panier_resume(&self, taille: &str, nombre: usize) -> String {
        format!(" Basket: {taille} ({nombre}) ")
    }

    fn arret_du_scan(&self) -> &'static str {
        "Stopping the scan…"
    }
    fn scan_en_cours_dans(&self, racines: &str) -> String {
        format!("Scanning, read-only: {racines}")
    }
    fn avancement_scan(&self, fichiers: u64, dossiers: u64, taille: &str, duree: &str) -> String {
        format!(
            "{} file{} · {} folder{} · {taille} · {duree}",
            crate::format::nombre(fichiers),
            if fichiers == 1 { "" } else { "s" },
            crate::format::nombre(dossiers),
            if dossiers == 1 { "" } else { "s" },
        )
    }
    fn annuler_le_scan_bouton(&self) -> &'static str {
        "Cancel scan"
    }
    fn titre_scan(&self) -> &'static str {
        "Scan"
    }
    fn aucun_scan(&self) -> &'static str {
        "No scan yet."
    }
    fn apres_scan_treemap(&self) -> &'static str {
        "The map of used space will appear after the scan."
    }
    fn apres_scan_gros(&self) -> &'static str {
        "The largest files will appear after the scan."
    }
    fn apres_scan_caches(&self) -> &'static str {
        "Recognised caches will appear after the scan."
    }
    fn apres_scan_dev(&self) -> &'static str {
        "Development projects and tools will appear after the scan."
    }
    fn apres_scan_doublons(&self) -> &'static str {
        "The duplicate search works on the scan index."
    }
    fn le_scan_parcourt(&self) -> &'static str {
        "The scan reads every local partition, read-only."
    }
    fn lancer_un_scan(&self) -> &'static str {
        "Start a scan"
    }
    fn aucun_scan_r(&self) -> &'static str {
        "No scan yet: press r to scan."
    }
    fn lignes_sur(&self, premiere: u16, derniere: u16, total: u16) -> String {
        format!(" lines {premiere}–{derniere} of {total} · ↑↓ wheel ")
    }

    fn nettoyer_n(&self, n: usize) -> String {
        format!("clean up ({n})")
    }
    fn garder_tags(&self, n: usize) -> String {
        format!("keep {n} tag{}/repo", if n == 1 { "" } else { "s" })
    }
    fn garder_jours(&self, n: i64) -> String {
        format!("keep {n} d")
    }
    fn voir_moteur(&self, moteur: &str) -> String {
        format!("show {moteur}")
    }
    fn tri_valeur(&self, valeur: &str) -> String {
        format!("sort: {valeur}")
    }
    fn suffixe_onglets(&self) -> &'static str {
        " · 1…9 tabs"
    }

    fn reglage(&self, reglage: Reglage) -> (&'static str, &'static str) {
        match reglage {
            Reglage::Theme => ("Display", "theme"),
            Reglage::Langue => ("Display", "language"),
            Reglage::Defilement => ("Display", "scrolling of cut names"),
            Reglage::ExplorateurMode => ("Explorer", "mode"),
            Reglage::ExplorateurTri => ("Explorer", "sort"),
            Reglage::GrosType => ("Large files", "type"),
            Reglage::GrosTaille => ("Large files", "minimum size"),
            Reglage::GrosAge => ("Large files", "not modified for"),
            Reglage::GrosTri => ("Large files", "sort"),
            Reglage::DockerTags => ("Docker", "tags kept per repository"),
            Reglage::DockerRetention => ("Docker", "build cache kept"),
            Reglage::AlertePourcent => ("Disk full alert", "free space below"),
            Reglage::AlerteGo => ("Disk full alert", "and below"),
        }
    }
    fn theme(&self, theme: Theme) -> &'static str {
        match theme {
            Theme::Sombre => "dark",
            Theme::Clair => "light",
            Theme::SansCouleur => "no colour",
        }
    }
    fn theme_no_color(&self) -> &'static str {
        "automatic (NO_COLOR: no colour)"
    }
    fn automatique(&self, trouve: &str) -> String {
        format!("automatic ({trouve})")
    }
    fn active(&self, active: bool) -> &'static str {
        if active { "on" } else { "off" }
    }
    fn detaille(&self) -> &'static str {
        "detailed"
    }
    fn jours(&self, n: i64) -> String {
        if n == 1 {
            "1 day".to_string()
        } else {
            format!("{n} days")
        }
    }
    fn plus_exclu(&self, dossier: &str) -> String {
        format!("{dossier} is no longer excluded: the next scan (r) will read it, or R right now.")
    }
    fn et_autres(&self, n: usize) -> String {
        format!(" (+{n} other{})", if n == 1 { "" } else { "s" })
    }
    fn et_n_de_plus(&self, n: usize) -> String {
        format!("… and {n} more")
    }
    fn non_enregistres(&self) -> &'static str {
        "(not saved during this session)"
    }
    fn fichier_preferences(&self) -> &'static str {
        "File:"
    }
    fn preferences_illisibles(&self, raison: &str) -> String {
        format!(
            "Unreadable file ({raison}): changes are not saved until it is fixed; \
             they stay in effect until you quit."
        )
    }
    fn preferences_non_enregistrees(&self, erreur: &str) -> String {
        format!("Not saved: {erreur}. In effect until you quit.")
    }
    fn preferences_enregistrees(&self) -> &'static str {
        "Saved as soon as a setting changes. The file can also be edited by hand (read at start-up)."
    }
    fn fermer(&self) -> &'static str {
        "Close"
    }
    fn aide_reglages(&self) -> &'static str {
        "Enter or click: next value · Del: remove an exclusion"
    }
    fn aucune_exclusion(&self) -> &'static str {
        "none"
    }
    fn titre_exclusions(&self) -> &'static str {
        "Scan exclusions"
    }
    fn detail_exclusions(&self) -> &'static str {
        "folders never read (e in the Explorer)"
    }
    fn lignes_au_dessus(&self, n: usize) -> String {
        format!("▴ {n} line{} above", if n == 1 { "" } else { "s" })
    }
    fn lignes_de_plus(&self, n: usize) -> String {
        format!("▾ {n} more line{}", if n == 1 { "" } else { "s" })
    }
    fn fleches_ou_molette(&self) -> &'static str {
        "↑↓ or wheel"
    }
}

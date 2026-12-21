//! Les textes de l'onglet Applications (E9-7) : sous-onglets, fiches,
//! messages ; comment chaque appli a été reconnue, ses traces, la méthode
//! pour l'enlever. Les chemins de menus des lanceurs de jeux sont écrits
//! avec les menus de chaque logiciel dans la langue choisie.
//!
//! Ce qui décrit une appli (« paquet de la base dpkg… ») s'écrit à la
//! lecture du système, dans la langue du moment : après un changement de
//! langue, `a` relit les applications.

use super::{Anglais, Francais};
use crate::applis::{Nature, Origine};
use crate::ui::onglet_applis::SousOngletApplis;

/// Le gestionnaire qui dit comment un paquet a été installé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasePaquets {
    Dpkg,
    Pacman,
    Apk,
    /// Gentoo : `/var/db/pkg`, demandés dans `/var/lib/portage/world`.
    Portage,
    /// Void : `/var/db/xbps/pkgdb-0.38.plist`.
    Xbps,
}

/// Les lanceurs de jeux qui s'occupent eux-mêmes de la désinstallation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanceurJeux {
    Lutris,
    Heroic,
    Bottles,
    Itch,
}

/// Les textes de l'onglet Applications.
pub trait TextesApplis {
    // --- Ce que c'est ------------------------------------------------------------------
    /// Le nom d'une origine qui est un mot (« à la main »), `None` pour un
    /// nom propre (apt, Steam).
    fn origine(&self, origine: Origine) -> Option<&'static str>;
    fn nature(&self, nature: Nature) -> &'static str;
    /// « configuration de GIMP », le libellé d'une trace au panier.
    fn trace_de(&self, nature: &str, appli: &str) -> String;
    fn et_d_autres(&self) -> &'static str;

    // --- Comment elle a été reconnue (à la lecture) -----------------------------------
    fn paquet_de_la_base(&self, base: BasePaquets, demande: bool) -> String;
    fn paquet_rpm(&self) -> &'static str;
    fn rpm_muet(&self) -> &'static str;
    fn rpm_muet_fichiers(&self) -> &'static str;
    /// Un paquet rpm d'un système atomique (rpm-ostree) : ajouté à l'image
    /// par l'utilisateur, ou fourni par l'image.
    fn paquet_rpm_ostree(&self, ajoute: bool) -> &'static str;
    fn rpm_ostree_muet(&self) -> &'static str;
    fn dpkg_illisible(&self, liste: &str) -> String;
    fn fournit_le_lanceur(&self, lanceur: &str) -> String;
    fn snap_installe(&self, revision: Option<&str>, type_snap: &str) -> String;
    fn snap_anciennes_revisions(&self, n: usize, taille: &str) -> String;
    fn flatpak_installation(&self, systeme: bool, chemin: &str) -> String;
    fn runtimes_non_comptes(&self) -> &'static str;
    /// Doit garder « nix profile » ou « nix-env » : la méthode pour
    /// l'enlever se choisit d'après lui.
    fn paquet_nix(&self, nix_env: bool) -> &'static str;
    fn magasin_nix_non_compte(&self) -> &'static str;
    fn manifeste_steam(&self, fichier: &str, bibliotheque: &str) -> String;
    fn outil_steam(&self) -> &'static str;
    fn restes_jeu_steam(&self, id: &str) -> String;
    fn restes_steam_raison(&self, prefixe: bool, bibliotheque: &str, id: &str) -> String;
    fn prefixe_proton(&self) -> &'static str;
    fn base_lutris(&self, base: &str, moteur: &str) -> String;
    fn base_lutris_illisible(&self, base: &str, erreur: &str) -> String;
    fn jeu_heroic(&self, gog: bool) -> &'static str;
    fn bouteille_bottles(&self) -> &'static str;
    fn prefixe_wine_nom(&self, nom: &str) -> String;
    fn prefixe_wine(&self) -> &'static str;
    fn jeu_itch(&self) -> &'static str;
    fn minecraft_officiel(&self) -> &'static str;
    fn mondes_minecraft(&self) -> &'static str;
    fn instance_de(&self, lanceur: &str) -> String;
    fn range_dans(&self, dossier: &str) -> String;
    fn fichier_appimage(&self) -> &'static str;
    fn lanceur_pointe_dessus(&self, lanceur: &str) -> String;
    fn aucun_paquet(&self) -> &'static str;
    fn appimage_seule(&self) -> &'static str;
    /// Homebrew (D-112) : une formule, demandée ou dépendance.
    fn formule_homebrew(&self, demande: bool) -> &'static str;
    /// Un cask sans appli `.app` retrouvée.
    fn cask_homebrew(&self, cask: &str) -> String;
    /// Une appli `.app` installée par un cask.
    fn appli_du_cask(&self, cask: &str) -> String;
    fn appli_app_store(&self) -> &'static str;
    /// Une appli `.app` sans gestionnaire, dans `dossier`.
    fn appli_macos(&self, dossier: &str) -> String;
    fn reste_sans_appli(&self) -> &'static str;
    fn lecture_applis_arretee(&self) -> &'static str;
    fn home_inconnu_applis(&self) -> &'static str;

    // --- Méthode ----------------------------------------------------------------------
    fn par_le_panier(&self) -> &'static str;
    fn par_le_finder(&self) -> &'static str;
    fn dans_steam(&self, id: &str) -> String;
    fn dans_le_lanceur(&self, lanceur: LanceurJeux) -> &'static str;
    fn identifiant_inhabituel(&self) -> &'static str;
    fn desinstaller_appli(&self, nom: &str) -> String;
    fn on_perd_appli(&self, nom: &str, id: &str, origine: &str) -> String;

    // --- Liste ------------------------------------------------------------------------
    fn titre_applis(&self) -> &'static str;
    fn mesure_applis(&self, faites: usize, total: usize) -> String;
    fn lecture_applis(&self) -> &'static str;
    /// Nom, Origine (11 colonnes), Taille.
    fn colonnes_applis(&self) -> [&'static str; 3];
    /// La dernière colonne (16 au plus) : Traces, Dernière partie, Modifié.
    fn derniere_colonne_applis(&self, o: SousOngletApplis) -> &'static str;
    fn desinstalle_marque(&self, nom: &str) -> String;
    fn mesure_court(&self) -> &'static str;
    fn applis_vide(&self, o: SousOngletApplis, tous_les_paquets: bool) -> &'static str;
    fn sous_onglet_applis(&self, o: SousOngletApplis, n: usize) -> String;
    fn sous_onglet_applis_court(&self, o: SousOngletApplis) -> &'static str;
    fn filtre_paquets(&self, tous: bool) -> &'static str;

    // --- Fiche --------------------------------------------------------------------------
    fn modifie_il_y_a(&self, quand: &str) -> String;
    fn suppose(&self, raison: &str) -> String;
    fn reste_prudence(&self) -> &'static str;
    fn dossiers_taille(&self, taille: &str) -> String;
    fn reste_consigne(&self) -> &'static str;
    fn gestionnaires_trouves(&self, liste: Option<&str>) -> String;
    fn taille_en_mesure(&self) -> &'static str;
    fn identifiant(&self, id: &str) -> String;
    fn derniere_partie(&self, quand: &str) -> String;
    fn reconnue(&self, raison: &str) -> String;
    fn aucune_trace(&self) -> &'static str;
    fn traces_taille(&self, taille: &str) -> String;
    fn desinstalle_session(&self) -> &'static str;
    fn traces_restent(&self) -> &'static str;
    fn pour_l_enlever(&self) -> &'static str;
    fn consigne_sudo(&self) -> &'static str;
    fn consigne_commande(&self) -> &'static str;
    fn consigne_steam(&self) -> &'static str;
    fn consigne_finder(&self) -> &'static str;
    fn consigne_corbeille(&self) -> &'static str;

    // --- Messages -------------------------------------------------------------------
    fn n_existe_plus_nom(&self, nom: &str) -> String;
    fn reste_un_a_un(&self, nom: &str) -> String;
    fn aucune_trace_panier(&self, nom: &str) -> String;
    fn traces_une_a_une(&self, nom: &str) -> String;
    fn se_desinstalle_par_x(&self, nom: &str) -> String;
    fn n_elements_au_panier(&self, nom: &str, n: usize, taille: &str) -> String;
    fn traces_a_cocher(&self, n: usize) -> String;
    fn taille_en_cours_de_mesure(&self, nom: &str, faites: usize, total: usize) -> String;
    fn taille_inconnue_mesure(&self, nom: &str) -> String;
    fn deja_desinstalle(&self, nom: &str) -> String;
    fn steam_s_ouvre(&self, nom: &str) -> String;
    fn finder_s_ouvre(&self, nom: &str) -> String;
    fn rien_a_lancer(&self, nom: &str, texte: &str) -> String;
    fn s_enleve_par_le_panier(&self, nom: &str) -> String;
    fn nom_raison_appli(&self, nom: &str, raison: &str) -> String;
    fn desinstalle_traces(&self, nom: &str, traces: usize) -> String;
}

impl TextesApplis for Francais {
    fn origine(&self, origine: Origine) -> Option<&'static str> {
        match origine {
            Origine::Manuelle | Origine::AppMac => Some("à la main"),
            Origine::RestesSteam => Some("reste Steam"),
            Origine::Reste => Some("reste"),
            _ => None,
        }
    }
    fn nature(&self, nature: Nature) -> &'static str {
        match nature {
            Nature::Configuration => "configuration",
            Nature::Cache => "cache",
            Nature::Donnees => "données",
            Nature::DossierCache => "dossier caché",
            Nature::DonneesSnap => "données du snap",
            Nature::DonneesFlatpak => "données du flatpak",
            Nature::Lanceur => "lanceur du menu",
            Nature::CacheShaders => "cache de shaders",
            Nature::DossierAppli => "dossier de l'appli",
            Nature::EtatFenetres => "état des fenêtres",
            Nature::Journaux => "journaux",
            Nature::DonneesWeb => "données web (cookies)",
            Nature::TacheDeFond => "tâche de fond",
            Nature::ConteneurMac => "conteneur de l'appli",
        }
    }
    fn trace_de(&self, nature: &str, appli: &str) -> String {
        format!("{nature} de {appli}")
    }
    fn et_d_autres(&self) -> &'static str {
        " et d'autres"
    }

    fn paquet_de_la_base(&self, base: BasePaquets, demande: bool) -> String {
        match (base, demande) {
            (BasePaquets::Dpkg, true) => "paquet de la base dpkg, installé à la demande".into(),
            (BasePaquets::Dpkg, false) => {
                "paquet de la base dpkg, installé comme dépendance".into()
            }
            (BasePaquets::Pacman, true) => {
                "paquet de la base pacman, installé explicitement".into()
            }
            (BasePaquets::Pacman, false) => {
                "paquet de la base pacman, installé comme dépendance".into()
            }
            (BasePaquets::Apk, true) => "paquet de la base apk, demandé (/etc/apk/world)".into(),
            (BasePaquets::Apk, false) => "paquet de la base apk, installé comme dépendance".into(),
            (BasePaquets::Portage, true) => {
                "paquet de la base portage, demandé (/var/lib/portage/world)".into()
            }
            (BasePaquets::Portage, false) => {
                "paquet de la base portage, installé comme dépendance".into()
            }
            (BasePaquets::Xbps, true) => "paquet de la base xbps, installé à la demande".into(),
            (BasePaquets::Xbps, false) => {
                "paquet de la base xbps, installé comme dépendance".into()
            }
        }
    }
    fn paquet_rpm(&self) -> &'static str {
        "paquet de la base rpm"
    }
    fn rpm_muet(&self) -> &'static str {
        "rpm n'a pas répondu."
    }
    fn rpm_muet_fichiers(&self) -> &'static str {
        "rpm n'a pas répondu : fichiers des paquets rpm inconnus."
    }
    fn paquet_rpm_ostree(&self, ajoute: bool) -> &'static str {
        if ajoute {
            "paquet ajouté à l'image du système (rpm-ostree install)"
        } else {
            "paquet de l'image du système (rpm-ostree)"
        }
    }
    fn rpm_ostree_muet(&self) -> &'static str {
        "rpm-ostree n'a pas répondu : paquets ajoutés à l'image inconnus."
    }
    fn dpkg_illisible(&self, liste: &str) -> String {
        format!("dpkg : {liste} illisible")
    }
    fn fournit_le_lanceur(&self, lanceur: &str) -> String {
        format!(" ; fournit le lanceur « {lanceur} »")
    }
    fn snap_installe(&self, revision: Option<&str>, type_snap: &str) -> String {
        match revision {
            Some(r) => format!("snap installé par snapd, révision {r} ; type {type_snap}"),
            None => format!("snap installé par snapd ; type {type_snap}"),
        }
    }
    fn snap_anciennes_revisions(&self, n: usize, taille: &str) -> String {
        let s = if n > 1 { "s" } else { "" };
        format!("dont {n} ancienne{s} révision{s} gardée{s} par snapd : {taille}")
    }
    fn flatpak_installation(&self, systeme: bool, chemin: &str) -> String {
        format!(
            "flatpak de l'installation {} ({chemin})",
            if systeme {
                "du système"
            } else {
                "de l'utilisateur"
            }
        )
    }
    fn runtimes_non_comptes(&self) -> &'static str {
        "les environnements partagés (runtimes) ne sont pas comptés"
    }
    fn paquet_nix(&self, nix_env: bool) -> &'static str {
        if nix_env {
            "paquet du profil Nix (nix-env)"
        } else {
            "paquet du profil Nix (nix profile)"
        }
    }
    fn magasin_nix_non_compte(&self) -> &'static str {
        "les dépendances partagées du magasin ne sont pas comptées"
    }
    fn manifeste_steam(&self, fichier: &str, bibliotheque: &str) -> String {
        format!("manifeste Steam {fichier} (bibliothèque {bibliotheque})")
    }
    fn outil_steam(&self) -> &'static str {
        "outil de Steam, utilisé pour lancer des jeux"
    }
    fn restes_jeu_steam(&self, id: &str) -> String {
        format!("Restes du jeu Steam {id}")
    }
    fn restes_steam_raison(&self, prefixe: bool, bibliotheque: &str, id: &str) -> String {
        format!(
            "dossier {} de la bibliothèque {bibliotheque} sans manifeste appmanifest_{id}.acf : \
             le jeu n'est plus installé",
            if prefixe { "compatdata" } else { "shadercache" }
        )
    }
    fn prefixe_proton(&self) -> &'static str {
        "préfixe Proton : peut contenir des sauvegardes (jeux sans sauvegarde dans le cloud)"
    }
    fn base_lutris(&self, base: &str, moteur: &str) -> String {
        format!("base de Lutris ({base}), moteur {moteur}")
    }
    fn base_lutris_illisible(&self, base: &str, erreur: &str) -> String {
        format!("Base de Lutris illisible ({base}) : {erreur}")
    }
    fn jeu_heroic(&self, gog: bool) -> &'static str {
        if gog {
            "jeu GOG installé par Heroic"
        } else {
            "jeu Epic installé par Heroic (legendary)"
        }
    }
    fn bouteille_bottles(&self) -> &'static str {
        "bouteille de Bottles (bottle.yml)"
    }
    fn prefixe_wine_nom(&self, nom: &str) -> String {
        format!("Préfixe Wine {nom}")
    }
    fn prefixe_wine(&self) -> &'static str {
        "préfixe Wine (system.reg et drive_c) : logiciels Windows et leurs données"
    }
    fn jeu_itch(&self) -> &'static str {
        "jeu installé par l'application itch"
    }
    fn minecraft_officiel(&self) -> &'static str {
        "dossier du lanceur officiel de Minecraft"
    }
    fn mondes_minecraft(&self) -> &'static str {
        "contient vos mondes (saves)"
    }
    fn instance_de(&self, lanceur: &str) -> String {
        format!("instance de {lanceur} (instance.cfg)")
    }
    fn range_dans(&self, dossier: &str) -> String {
        format!("rangé dans {dossier}")
    }
    fn fichier_appimage(&self) -> &'static str {
        "fichier AppImage"
    }
    fn lanceur_pointe_dessus(&self, lanceur: &str) -> String {
        format!("le lanceur « {lanceur} » pointe dessus")
    }
    fn aucun_paquet(&self) -> &'static str {
        "n'appartient à aucun paquet"
    }
    fn appimage_seule(&self) -> &'static str {
        "AppImage : un seul fichier, rien d'installé ailleurs"
    }
    fn formule_homebrew(&self, demande: bool) -> &'static str {
        if demande {
            "formule Homebrew (Cellar), installée à la demande"
        } else {
            "formule Homebrew (Cellar), installée comme dépendance"
        }
    }
    fn cask_homebrew(&self, cask: &str) -> String {
        format!("cask Homebrew « {cask} » (Caskroom)")
    }
    fn appli_du_cask(&self, cask: &str) -> String {
        format!("installée par Homebrew, cask « {cask} »")
    }
    fn appli_app_store(&self) -> &'static str {
        "installée par l'App Store : son reçu est dans l'appli (Contents/_MASReceipt)"
    }
    fn appli_macos(&self, dossier: &str) -> String {
        format!(
            "appli dans {dossier}, sans gestionnaire : glissée à la main ou installée par un \
             paquet .pkg"
        )
    }
    fn reste_sans_appli(&self) -> &'static str {
        "aucune appli installée ne porte ce nom (paquets, lanceurs, programmes)"
    }
    fn lecture_applis_arretee(&self) -> &'static str {
        "La lecture des applications s'est arrêtée."
    }
    fn home_inconnu_applis(&self) -> &'static str {
        "Dossier personnel inconnu ($HOME) : applications non lues."
    }

    fn par_le_panier(&self) -> &'static str {
        "à la corbeille par le panier, avec les traces choisies"
    }
    fn par_le_finder(&self) -> &'static str {
        "la glisser dans la Corbeille depuis le Finder"
    }
    fn dans_steam(&self, id: &str) -> String {
        format!("dans Steam : Gérer › Désinstaller (ou steam://uninstall/{id})")
    }
    fn dans_le_lanceur(&self, lanceur: LanceurJeux) -> &'static str {
        match lanceur {
            LanceurJeux::Lutris => "dans Lutris : clic droit › Désinstaller",
            LanceurJeux::Heroic => "dans Heroic : page du jeu › Désinstaller",
            LanceurJeux::Bottles => "dans Bottles : la bouteille › Supprimer",
            LanceurJeux::Itch => "dans itch : le jeu › Gérer › Désinstaller",
        }
    }
    fn identifiant_inhabituel(&self) -> &'static str {
        "identifiant inhabituel : la commande n'est pas lancée"
    }
    fn desinstaller_appli(&self, nom: &str) -> String {
        format!("Désinstaller {nom}")
    }
    fn on_perd_appli(&self, nom: &str, id: &str, origine: &str) -> String {
        format!(
            "L'application {nom} ({id}), réinstallable par {origine}. Ses traces personnelles \
             restent : elles seront proposées au panier, non cochées."
        )
    }

    fn titre_applis(&self) -> &'static str {
        "Applications"
    }
    fn mesure_applis(&self, faites: usize, total: usize) -> String {
        format!("Applications · mesure : {faites} sur {total}")
    }
    fn lecture_applis(&self) -> &'static str {
        "Lecture des paquets, des jeux et des applications installées…"
    }
    fn colonnes_applis(&self) -> [&'static str; 3] {
        ["Nom", "Origine", "Taille"]
    }
    fn derniere_colonne_applis(&self, o: SousOngletApplis) -> &'static str {
        match o {
            SousOngletApplis::Jeux => "Dernière partie",
            SousOngletApplis::Restes => "Modifié",
            _ => "Traces",
        }
    }
    fn desinstalle_marque(&self, nom: &str) -> String {
        format!("{nom} (désinstallé)")
    }
    fn mesure_court(&self) -> &'static str {
        "mesure…"
    }
    fn applis_vide(&self, o: SousOngletApplis, tous_les_paquets: bool) -> &'static str {
        match o {
            SousOngletApplis::Paquets if !tous_les_paquets => {
                "Aucun paquet n'apporte de lanceur au menu. t : voir tous les paquets installés \
                 à la demande."
            }
            SousOngletApplis::Paquets => "Aucun gestionnaire de paquets reconnu.",
            SousOngletApplis::Jeux => {
                "Aucun jeu trouvé (Steam, Lutris, Heroic, Bottles, Wine, itch, Minecraft)."
            }
            SousOngletApplis::Manuelles => {
                "Rien d'installé à la main (/opt, ~/Applications, AppImage, lanceurs sans paquet)."
            }
            SousOngletApplis::Restes => {
                "Aucun reste d'appli désinstallée de plus de 1 Mo dans ~/.config, ~/.cache et \
                 ~/.local/share."
            }
        }
    }
    fn sous_onglet_applis(&self, o: SousOngletApplis, n: usize) -> String {
        format!("{} ({n})", self.sous_onglet_applis_court(o))
    }
    fn sous_onglet_applis_court(&self, o: SousOngletApplis) -> &'static str {
        match o {
            SousOngletApplis::Paquets => "Paquets",
            SousOngletApplis::Jeux => "Jeux",
            SousOngletApplis::Manuelles => "À la main",
            SousOngletApplis::Restes => "Restes",
        }
    }
    fn filtre_paquets(&self, tous: bool) -> &'static str {
        if tous {
            " · tous ceux installés à la demande (t)"
        } else {
            " · ceux du menu (t : tous)"
        }
    }

    fn modifie_il_y_a(&self, quand: &str) -> String {
        format!("modifié {quand}")
    }
    fn suppose(&self, raison: &str) -> String {
        format!("Supposé : {raison}.")
    }
    fn reste_prudence(&self) -> &'static str {
        "Un logiciel que l'inventaire ne voit pas (compilé, lancé par un script…) peut encore \
         s'en servir. Une modification récente le laisse penser."
    }
    fn dossiers_taille(&self, taille: &str) -> String {
        format!("Dossiers ({taille}) :")
    }
    fn reste_consigne(&self) -> &'static str {
        "→ puis Espace sur un dossier : au panier (rien n'est coché d'avance) ; o : l'ouvrir \
         pour regarder."
    }
    fn gestionnaires_trouves(&self, liste: Option<&str>) -> String {
        format!("Gestionnaires trouvés : {}", liste.unwrap_or("aucun"))
    }
    fn taille_en_mesure(&self) -> &'static str {
        "taille en cours de mesure"
    }
    fn identifiant(&self, id: &str) -> String {
        format!("identifiant : {id}")
    }
    fn derniere_partie(&self, quand: &str) -> String {
        format!("dernière partie {quand}")
    }
    fn reconnue(&self, raison: &str) -> String {
        format!("Reconnue : {raison}.")
    }
    fn aucune_trace(&self) -> &'static str {
        "Aucune trace trouvée hors de son dossier."
    }
    fn traces_taille(&self, taille: &str) -> String {
        format!("Traces ({taille}) :")
    }
    fn desinstalle_session(&self) -> &'static str {
        "Désinstallé pendant cette session."
    }
    fn traces_restent(&self) -> &'static str {
        "Ses traces restent : Espace sur une trace pour la mettre au panier."
    }
    fn pour_l_enlever(&self) -> &'static str {
        "Pour l'enlever :"
    }
    fn consigne_sudo(&self) -> &'static str {
        "x : lancer, après confirmation ; sudo demande le mot de passe dans le terminal. Ses \
         traces sont proposées ensuite."
    }
    fn consigne_commande(&self) -> &'static str {
        "x : lancer, après confirmation. Ses traces sont proposées ensuite."
    }
    fn consigne_steam(&self) -> &'static str {
        "x : ouvrir sa désinstallation dans Steam, qui demande confirmation."
    }
    fn consigne_finder(&self) -> &'static str {
        "x : la montrer dans le Finder, puis la glisser dans la Corbeille (le Finder demande \
         le mot de passe si besoin). Ses traces restent : a relit la liste."
    }
    fn consigne_corbeille(&self) -> &'static str {
        "Espace : le dossier, son lanceur et ses caches ● au panier ; les autres traces se \
         cochent une à une (→)."
    }

    fn n_existe_plus_nom(&self, nom: &str) -> String {
        format!("« {nom} » n'existe plus.")
    }
    fn reste_un_a_un(&self, nom: &str) -> String {
        format!("« {nom} » : ses dossiers se cochent un à un, après vérification (→, puis Espace).")
    }
    fn aucune_trace_panier(&self, nom: &str) -> String {
        format!("« {nom} » : aucune trace à mettre au panier.")
    }
    fn traces_une_a_une(&self, nom: &str) -> String {
        format!("« {nom} » : ses traces se cochent une à une (→, puis Espace).")
    }
    fn se_desinstalle_par_x(&self, nom: &str) -> String {
        format!("« {nom} » se désinstalle par x. Ses traces se cochent une à une (→, puis Espace).")
    }
    fn n_elements_au_panier(&self, nom: &str, n: usize, taille: &str) -> String {
        format!(
            "« {nom} » : {n} élément{} au panier ({taille}).",
            if n > 1 { "s" } else { "" }
        )
    }
    fn traces_a_cocher(&self, n: usize) -> String {
        if n > 1 {
            format!(" {n} traces de configuration ou de données : à cocher une à une.")
        } else {
            " 1 trace de configuration ou de données : à cocher à part.".into()
        }
    }
    fn taille_en_cours_de_mesure(&self, nom: &str, faites: usize, total: usize) -> String {
        format!(
            "« {nom} » : taille en cours de mesure ({faites} sur {total}), à mettre au panier \
             une fois mesurée. Ses traces se cochent déjà (→, puis Espace)."
        )
    }
    fn taille_inconnue_mesure(&self, nom: &str) -> String {
        format!("« {nom} » : taille inconnue, mesure interrompue. a : relire les applications.")
    }
    fn deja_desinstalle(&self, nom: &str) -> String {
        format!("« {nom} » est déjà désinstallé : ses traces se cochent une à une (Espace).")
    }
    fn steam_s_ouvre(&self, nom: &str) -> String {
        format!(
            "Steam s'ouvre et demande confirmation pour « {nom} ». Ensuite, a relit la liste : \
             son préfixe Proton et son cache de shaders y apparaîtront."
        )
    }
    fn rien_a_lancer(&self, nom: &str, texte: &str) -> String {
        format!("« {nom} » : rien à lancer d'ici ; {texte}.")
    }
    fn finder_s_ouvre(&self, nom: &str) -> String {
        format!(
            "Le Finder s'ouvre sur « {nom} » : la glisser dans la Corbeille. Ensuite, a relit \
             la liste."
        )
    }
    fn s_enleve_par_le_panier(&self, nom: &str) -> String {
        format!(
            "« {nom} » s'enlève par le panier : Espace (dossier, lanceur et caches) ; → pour \
             choisir ses autres traces."
        )
    }
    fn nom_raison_appli(&self, nom: &str, raison: &str) -> String {
        format!("« {nom} » : {raison}.")
    }
    fn desinstalle_traces(&self, nom: &str, traces: usize) -> String {
        match traces {
            0 => format!("« {nom} » désinstallé ; aucune trace personnelle trouvée."),
            1 => format!(
                "« {nom} » désinstallé. Sa trace reste, proposée sans être cochée : Espace pour \
                 la mettre au panier."
            ),
            n => format!(
                "« {nom} » désinstallé. Ses {n} traces restent, proposées sans être cochées : \
                 Espace pour en mettre au panier."
            ),
        }
    }
}

impl TextesApplis for Anglais {
    fn origine(&self, origine: Origine) -> Option<&'static str> {
        match origine {
            Origine::Manuelle | Origine::AppMac => Some("by hand"),
            Origine::RestesSteam => Some("Steam rest"),
            Origine::Reste => Some("leftover"),
            _ => None,
        }
    }
    fn nature(&self, nature: Nature) -> &'static str {
        match nature {
            Nature::Configuration => "configuration",
            Nature::Cache => "cache",
            Nature::Donnees => "data",
            Nature::DossierCache => "hidden folder",
            Nature::DonneesSnap => "snap data",
            Nature::DonneesFlatpak => "flatpak data",
            Nature::Lanceur => "menu launcher",
            Nature::CacheShaders => "shader cache",
            Nature::DossierAppli => "app folder",
            Nature::EtatFenetres => "window state",
            Nature::Journaux => "logs",
            Nature::DonneesWeb => "web data (cookies)",
            Nature::TacheDeFond => "background task",
            Nature::ConteneurMac => "app container",
        }
    }
    fn trace_de(&self, nature: &str, appli: &str) -> String {
        format!("{nature} of {appli}")
    }
    fn et_d_autres(&self) -> &'static str {
        " and others"
    }

    fn paquet_de_la_base(&self, base: BasePaquets, demande: bool) -> String {
        let (base, comment) = match (base, demande) {
            (BasePaquets::Dpkg, true) => ("dpkg", "installed on request"),
            (BasePaquets::Pacman, true) => ("pacman", "installed explicitly"),
            (BasePaquets::Apk, true) => ("apk", "requested (/etc/apk/world)"),
            (BasePaquets::Dpkg, false) => ("dpkg", "installed as a dependency"),
            (BasePaquets::Pacman, false) => ("pacman", "installed as a dependency"),
            (BasePaquets::Apk, false) => ("apk", "installed as a dependency"),
            (BasePaquets::Portage, true) => ("portage", "requested (/var/lib/portage/world)"),
            (BasePaquets::Portage, false) => ("portage", "installed as a dependency"),
            (BasePaquets::Xbps, true) => ("xbps", "installed on request"),
            (BasePaquets::Xbps, false) => ("xbps", "installed as a dependency"),
        };
        format!("package of the {base} database, {comment}")
    }
    fn paquet_rpm(&self) -> &'static str {
        "package of the rpm database"
    }
    fn rpm_muet(&self) -> &'static str {
        "rpm did not answer."
    }
    fn rpm_muet_fichiers(&self) -> &'static str {
        "rpm did not answer: files of the rpm packages unknown."
    }
    fn paquet_rpm_ostree(&self, ajoute: bool) -> &'static str {
        if ajoute {
            "package added to the system image (rpm-ostree install)"
        } else {
            "package of the system image (rpm-ostree)"
        }
    }
    fn rpm_ostree_muet(&self) -> &'static str {
        "rpm-ostree did not answer: packages added to the image unknown."
    }
    fn dpkg_illisible(&self, liste: &str) -> String {
        format!("dpkg: {liste} unreadable")
    }
    fn fournit_le_lanceur(&self, lanceur: &str) -> String {
        format!("; provides the launcher \"{lanceur}\"")
    }
    fn snap_installe(&self, revision: Option<&str>, type_snap: &str) -> String {
        match revision {
            Some(r) => format!("snap installed by snapd, revision {r}; type {type_snap}"),
            None => format!("snap installed by snapd; type {type_snap}"),
        }
    }
    fn snap_anciennes_revisions(&self, n: usize, taille: &str) -> String {
        let s = if n == 1 { "" } else { "s" };
        format!("including {n} old revision{s} kept by snapd: {taille}")
    }
    fn flatpak_installation(&self, systeme: bool, chemin: &str) -> String {
        format!(
            "flatpak of the {} installation ({chemin})",
            if systeme { "system" } else { "user" }
        )
    }
    fn runtimes_non_comptes(&self) -> &'static str {
        "shared environments (runtimes) are not counted"
    }
    fn paquet_nix(&self, nix_env: bool) -> &'static str {
        if nix_env {
            "package of the Nix profile (nix-env)"
        } else {
            "package of the Nix profile (nix profile)"
        }
    }
    fn magasin_nix_non_compte(&self) -> &'static str {
        "shared dependencies of the store are not counted"
    }
    fn manifeste_steam(&self, fichier: &str, bibliotheque: &str) -> String {
        format!("Steam manifest {fichier} (library {bibliotheque})")
    }
    fn outil_steam(&self) -> &'static str {
        "Steam tool, used to run games"
    }
    fn restes_jeu_steam(&self, id: &str) -> String {
        format!("Leftovers of the Steam game {id}")
    }
    fn restes_steam_raison(&self, prefixe: bool, bibliotheque: &str, id: &str) -> String {
        format!(
            "{} folder of the library {bibliotheque} without the manifest appmanifest_{id}.acf: \
             the game is no longer installed",
            if prefixe { "compatdata" } else { "shadercache" }
        )
    }
    fn prefixe_proton(&self) -> &'static str {
        "Proton prefix: may hold saves (games without cloud saves)"
    }
    fn base_lutris(&self, base: &str, moteur: &str) -> String {
        format!("Lutris database ({base}), runner {moteur}")
    }
    fn base_lutris_illisible(&self, base: &str, erreur: &str) -> String {
        format!("Unreadable Lutris database ({base}): {erreur}")
    }
    fn jeu_heroic(&self, gog: bool) -> &'static str {
        if gog {
            "GOG game installed by Heroic"
        } else {
            "Epic game installed by Heroic (legendary)"
        }
    }
    fn bouteille_bottles(&self) -> &'static str {
        "Bottles bottle (bottle.yml)"
    }
    fn prefixe_wine_nom(&self, nom: &str) -> String {
        format!("Wine prefix {nom}")
    }
    fn prefixe_wine(&self) -> &'static str {
        "Wine prefix (system.reg and drive_c): Windows software and its data"
    }
    fn jeu_itch(&self) -> &'static str {
        "game installed by the itch app"
    }
    fn minecraft_officiel(&self) -> &'static str {
        "folder of the official Minecraft launcher"
    }
    fn mondes_minecraft(&self) -> &'static str {
        "holds your worlds (saves)"
    }
    fn instance_de(&self, lanceur: &str) -> String {
        format!("{lanceur} instance (instance.cfg)")
    }
    fn range_dans(&self, dossier: &str) -> String {
        format!("stored in {dossier}")
    }
    fn fichier_appimage(&self) -> &'static str {
        "AppImage file"
    }
    fn lanceur_pointe_dessus(&self, lanceur: &str) -> String {
        format!("the launcher \"{lanceur}\" points to it")
    }
    fn aucun_paquet(&self) -> &'static str {
        "belongs to no package"
    }
    fn appimage_seule(&self) -> &'static str {
        "AppImage: a single file, nothing installed elsewhere"
    }
    fn formule_homebrew(&self, demande: bool) -> &'static str {
        if demande {
            "Homebrew formula (Cellar), installed on request"
        } else {
            "Homebrew formula (Cellar), installed as a dependency"
        }
    }
    fn cask_homebrew(&self, cask: &str) -> String {
        format!("Homebrew cask \"{cask}\" (Caskroom)")
    }
    fn appli_du_cask(&self, cask: &str) -> String {
        format!("installed by Homebrew, cask \"{cask}\"")
    }
    fn appli_app_store(&self) -> &'static str {
        "installed by the App Store: its receipt is inside the app (Contents/_MASReceipt)"
    }
    fn appli_macos(&self, dossier: &str) -> String {
        format!("app in {dossier}, with no manager: dragged by hand or installed by a .pkg package")
    }
    fn reste_sans_appli(&self) -> &'static str {
        "no installed app has this name (packages, launchers, programs)"
    }
    fn lecture_applis_arretee(&self) -> &'static str {
        "Reading the applications stopped."
    }
    fn home_inconnu_applis(&self) -> &'static str {
        "Unknown home folder ($HOME): applications not read."
    }

    fn par_le_panier(&self) -> &'static str {
        "to the trash through the basket, with the chosen traces"
    }
    fn par_le_finder(&self) -> &'static str {
        "drag it to the Trash from the Finder"
    }
    fn dans_steam(&self, id: &str) -> String {
        format!("in Steam: Manage › Uninstall (or steam://uninstall/{id})")
    }
    fn dans_le_lanceur(&self, lanceur: LanceurJeux) -> &'static str {
        match lanceur {
            LanceurJeux::Lutris => "in Lutris: right click › Uninstall",
            LanceurJeux::Heroic => "in Heroic: game page › Uninstall",
            LanceurJeux::Bottles => "in Bottles: the bottle › Delete",
            LanceurJeux::Itch => "in itch: the game › Manage › Uninstall",
        }
    }
    fn identifiant_inhabituel(&self) -> &'static str {
        "unusual identifier: the command is not run"
    }
    fn desinstaller_appli(&self, nom: &str) -> String {
        format!("Uninstall {nom}")
    }
    fn on_perd_appli(&self, nom: &str, id: &str, origine: &str) -> String {
        format!(
            "The application {nom} ({id}), can be reinstalled with {origine}. Its personal traces \
             stay: they will be offered for the basket, unchecked."
        )
    }

    fn titre_applis(&self) -> &'static str {
        "Applications"
    }
    fn mesure_applis(&self, faites: usize, total: usize) -> String {
        format!("Applications · measuring: {faites} of {total}")
    }
    fn lecture_applis(&self) -> &'static str {
        "Reading the packages, games and installed applications…"
    }
    fn colonnes_applis(&self) -> [&'static str; 3] {
        ["Name", "Origin", "Size"]
    }
    fn derniere_colonne_applis(&self, o: SousOngletApplis) -> &'static str {
        match o {
            SousOngletApplis::Jeux => "Last played",
            SousOngletApplis::Restes => "Modified",
            _ => "Traces",
        }
    }
    fn desinstalle_marque(&self, nom: &str) -> String {
        format!("{nom} (uninstalled)")
    }
    fn mesure_court(&self) -> &'static str {
        "measuring…"
    }
    fn applis_vide(&self, o: SousOngletApplis, tous_les_paquets: bool) -> &'static str {
        match o {
            SousOngletApplis::Paquets if !tous_les_paquets => {
                "No package brings a launcher to the menu. t: see all packages installed on \
                 request."
            }
            SousOngletApplis::Paquets => "No package manager recognised.",
            SousOngletApplis::Jeux => {
                "No game found (Steam, Lutris, Heroic, Bottles, Wine, itch, Minecraft)."
            }
            SousOngletApplis::Manuelles => {
                "Nothing installed by hand (/opt, ~/Applications, AppImage, launchers without a \
                 package)."
            }
            SousOngletApplis::Restes => {
                "No leftover of an uninstalled app over 1 MB in ~/.config, ~/.cache and \
                 ~/.local/share."
            }
        }
    }
    fn sous_onglet_applis(&self, o: SousOngletApplis, n: usize) -> String {
        format!("{} ({n})", self.sous_onglet_applis_court(o))
    }
    fn sous_onglet_applis_court(&self, o: SousOngletApplis) -> &'static str {
        match o {
            SousOngletApplis::Paquets => "Packages",
            SousOngletApplis::Jeux => "Games",
            SousOngletApplis::Manuelles => "By hand",
            SousOngletApplis::Restes => "Leftovers",
        }
    }
    fn filtre_paquets(&self, tous: bool) -> &'static str {
        if tous {
            " · all those installed on request (t)"
        } else {
            " · those of the menu (t: all)"
        }
    }

    fn modifie_il_y_a(&self, quand: &str) -> String {
        format!("modified {quand}")
    }
    fn suppose(&self, raison: &str) -> String {
        format!("Assumed: {raison}.")
    }
    fn reste_prudence(&self) -> &'static str {
        "Software the inventory does not see (compiled, run by a script…) may still use it. A \
         recent change suggests so."
    }
    fn dossiers_taille(&self, taille: &str) -> String {
        format!("Folders ({taille}):")
    }
    fn reste_consigne(&self) -> &'static str {
        "→ then Space on a folder: to the basket (nothing is checked beforehand); o: open it to \
         look."
    }
    fn gestionnaires_trouves(&self, liste: Option<&str>) -> String {
        format!("Managers found: {}", liste.unwrap_or("none"))
    }
    fn taille_en_mesure(&self) -> &'static str {
        "size being measured"
    }
    fn identifiant(&self, id: &str) -> String {
        format!("identifier: {id}")
    }
    fn derniere_partie(&self, quand: &str) -> String {
        format!("last played {quand}")
    }
    fn reconnue(&self, raison: &str) -> String {
        format!("Recognised: {raison}.")
    }
    fn aucune_trace(&self) -> &'static str {
        "No trace found outside its folder."
    }
    fn traces_taille(&self, taille: &str) -> String {
        format!("Traces ({taille}):")
    }
    fn desinstalle_session(&self) -> &'static str {
        "Uninstalled during this session."
    }
    fn traces_restent(&self) -> &'static str {
        "Its traces stay: Space on a trace to put it in the basket."
    }
    fn pour_l_enlever(&self) -> &'static str {
        "To remove it:"
    }
    fn consigne_sudo(&self) -> &'static str {
        "x: run, after confirmation; sudo asks for the password in the terminal. Its traces are \
         offered afterwards."
    }
    fn consigne_commande(&self) -> &'static str {
        "x: run, after confirmation. Its traces are offered afterwards."
    }
    fn consigne_steam(&self) -> &'static str {
        "x: open its uninstallation in Steam, which asks for confirmation."
    }
    fn consigne_finder(&self) -> &'static str {
        "x: show it in the Finder, then drag it to the Trash (the Finder asks for the password \
         if needed). Its traces stay: a reads the list again."
    }
    fn consigne_corbeille(&self) -> &'static str {
        "Space: the folder, its launcher and its ● caches to the basket; the other traces are \
         checked one by one (→)."
    }

    fn n_existe_plus_nom(&self, nom: &str) -> String {
        format!("\"{nom}\" no longer exists.")
    }
    fn reste_un_a_un(&self, nom: &str) -> String {
        format!(
            "\"{nom}\": its folders are checked one by one, after checking them (→, then Space)."
        )
    }
    fn aucune_trace_panier(&self, nom: &str) -> String {
        format!("\"{nom}\": no trace to put in the basket.")
    }
    fn traces_une_a_une(&self, nom: &str) -> String {
        format!("\"{nom}\": its traces are checked one by one (→, then Space).")
    }
    fn se_desinstalle_par_x(&self, nom: &str) -> String {
        format!(
            "\"{nom}\" is uninstalled with x. Its traces are checked one by one (→, then Space)."
        )
    }
    fn n_elements_au_panier(&self, nom: &str, n: usize, taille: &str) -> String {
        format!(
            "\"{nom}\": {n} item{} in the basket ({taille}).",
            if n == 1 { "" } else { "s" }
        )
    }
    fn traces_a_cocher(&self, n: usize) -> String {
        if n > 1 {
            format!(" {n} configuration or data traces: to check one by one.")
        } else {
            " 1 configuration or data trace: to check separately.".into()
        }
    }
    fn taille_en_cours_de_mesure(&self, nom: &str, faites: usize, total: usize) -> String {
        format!(
            "\"{nom}\": size being measured ({faites} of {total}), to put in the basket once \
             measured. Its traces can already be checked (→, then Space)."
        )
    }
    fn taille_inconnue_mesure(&self, nom: &str) -> String {
        format!("\"{nom}\": unknown size, measuring interrupted. a: read the applications again.")
    }
    fn deja_desinstalle(&self, nom: &str) -> String {
        format!("\"{nom}\" is already uninstalled: its traces are checked one by one (Space).")
    }
    fn steam_s_ouvre(&self, nom: &str) -> String {
        format!(
            "Steam opens and asks for confirmation for \"{nom}\". Then, a reads the list again: \
             its Proton prefix and its shader cache will show up."
        )
    }
    fn finder_s_ouvre(&self, nom: &str) -> String {
        format!(
            "The Finder opens on \"{nom}\": drag it to the Trash. Then, a reads the list again."
        )
    }
    fn rien_a_lancer(&self, nom: &str, texte: &str) -> String {
        format!("\"{nom}\": nothing to run from here; {texte}.")
    }
    fn s_enleve_par_le_panier(&self, nom: &str) -> String {
        format!(
            "\"{nom}\" is removed through the basket: Space (folder, launcher and caches); → to \
             choose its other traces."
        )
    }
    fn nom_raison_appli(&self, nom: &str, raison: &str) -> String {
        format!("\"{nom}\": {raison}.")
    }
    fn desinstalle_traces(&self, nom: &str, traces: usize) -> String {
        match traces {
            0 => format!("\"{nom}\" uninstalled; no personal trace found."),
            1 => format!(
                "\"{nom}\" uninstalled. Its trace stays, offered unchecked: Space to put it in \
                 the basket."
            ),
            n => format!(
                "\"{nom}\" uninstalled. Its {n} traces stay, offered unchecked: Space to put \
                 some in the basket."
            ),
        }
    }
}

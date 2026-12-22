//! Les textes de l'onglet Docker (E9-7) : sous-onglets, fiches, raisons
//! de garder, confirmation et compte rendu du nettoyage. Les messages du
//! moteur lui-même (`docker`, `podman`) restent tels qu'il les écrit.

use super::{Anglais, Francais};
use crate::docker::Garde;
use crate::ui::onglet_docker::SousOngletDocker;

/// Ce que dit la colonne Statut (15 colonnes au plus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatutDocker {
    /// Une des dernières versions du dépôt (★).
    Etoile,
    /// Une image gardée (accord au féminin en français).
    GardeeImage,
    /// Un conteneur ou un volume gardé.
    Garde,
    /// Proposé, mais à regarder de près (conteneur, volume).
    AVerifier,
    /// Une image proposée.
    Proposee,
}

/// Pourquoi une image est proposée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proposee {
    SansNom,
    AncienneVersion,
}

/// Les textes de l'onglet Docker.
pub trait TextesDocker {
    // --- Le moteur ----------------------------------------------------------------
    fn garde_docker(&self, garde: &Garde) -> String;
    fn moteur_non_lance(&self, moteur: &str, erreur: &str) -> String;
    fn moteur_muet(&self, moteur: &str, secondes: u64) -> String;
    fn demon_acces_refuse(&self, moteur: &str) -> String;
    fn demon_muet(&self, moteur: &str) -> String;
    /// Le moteur a échoué : sa première ligne, telle quelle.
    fn moteur_echec(&self, moteur: &str, ligne: &str) -> String;
    fn moteur_echec_inconnu(&self, moteur: &str) -> String;
    fn reponse_moteur_illisible(&self, erreur: &str) -> String;
    fn reponse_moteur_inattendue(&self) -> &'static str;
    fn lecture_moteur_arretee(&self) -> &'static str;

    // --- Liste --------------------------------------------------------------------
    fn interrogation(&self, moteur: &str) -> String;
    fn sans_moteur(&self) -> &'static str;
    fn echec_reessayer(&self, raison: &str) -> String;
    /// Le titre d'un sous-onglet, avec son chiffre (`chiffre` : une taille
    /// ou un nombre déjà écrits) ou sans (`None`).
    fn sous_onglet_docker(&self, o: SousOngletDocker, chiffre: Option<&str>) -> String;
    fn statut_docker(&self, statut: StatutDocker) -> &'static str;
    fn rappel_etoile(&self, garder: usize) -> String;
    /// Image, Taille, Créée (9), Statut.
    fn colonnes_images(&self) -> [&'static str; 4];
    /// Conteneur, Image.
    fn colonnes_conteneurs(&self) -> [&'static str; 2];
    fn colonne_volume(&self) -> &'static str;
    fn colonne_statut(&self) -> &'static str;
    fn volume_anonyme(&self, debut: &str) -> String;

    // --- Build cache ----------------------------------------------------------------
    fn cache_bilan(&self, n: u64, total: &str, en_usage: &str) -> String;
    /// « Garder ce qui a servi depuis moins de », avant la durée en gras.
    fn cache_garder_avant(&self) -> &'static str;
    /// « (j pour changer) : », après la durée.
    fn cache_garder_apres(&self) -> &'static str;
    fn cache_liberes(&self, taille: &str) -> String;
    fn cache_choisi(&self, choisi: bool) -> &'static str;
    fn cache_retention(&self, jours: i64, taille: &str) -> String;

    // --- Fiches -----------------------------------------------------------------------
    fn n_images(&self, n: usize) -> String;
    fn depot_garde(&self, garder: usize) -> String;
    fn image_du_conteneur(&self, image: &str) -> String;
    fn couche_inscriptible(&self, taille: &str) -> String;
    fn volumes_du_conteneur(&self, liste: &str) -> String;
    /// « Gardé : … » (conteneur, volume).
    fn garde_phrase(&self, raison: &str) -> String;
    /// « Gardée : … » (image).
    fn gardee_phrase(&self, raison: &str) -> String;
    fn conteneur_arrete(&self) -> &'static str;
    fn cree_par_compose(&self, projet: &str) -> String;
    fn volume_orphelin(&self) -> &'static str;
    fn cache_titre(&self) -> &'static str;
    fn cache_explication(&self) -> &'static str;
    fn cache_retention_explication(&self) -> &'static str;
    fn taille_dont_unique(&self, taille: &str, unique: &str) -> String;
    fn image_creee(&self, quand: &str) -> String;
    fn proposee(&self, pourquoi: Proposee) -> &'static str;
    fn meme_image(&self) -> &'static str;
    fn liberes_couches(&self, taille: &str) -> String;
    fn se_retelecharge(&self) -> &'static str;

    // --- Messages -------------------------------------------------------------------
    fn pas_encore_repondu(&self) -> &'static str;
    fn image_gardee(&self, nom: &str, raison: &str) -> String;
    fn conteneur_garde(&self, nom: &str, raison: &str) -> String;
    fn volume_garde(&self, raison: &str) -> String;
    fn le_volume(&self) -> &'static str;
    fn sans_buildkit(&self) -> &'static str;
    fn cache_retire(&self) -> &'static str;
    fn cache_selectionne(&self, jours: i64) -> String;
    fn tout_garde_dans(&self, nom: &str) -> String;
    fn retire_de_la_selection(&self, nom: &str) -> String;
    fn selectionne_x(&self, nom: &str) -> String;
    fn rien_de_selectionne(&self) -> &'static str;
    /// Le nom d'une commande du lot et ce qu'elle fait perdre, d'après
    /// ce qu'elle retire (`container`, `image`, `volume`, sinon le cache).
    fn lot_docker(&self, quoi: &str) -> (&'static str, &'static str);

    // --- Confirmation et compte rendu ---------------------------------------------
    fn supprimer_volumes(&self, n: usize) -> String;
    fn volume_irrecuperable(&self) -> &'static str;
    /// Le moteur est sur une autre machine (AUDIT P-20) : en tête de
    /// l'onglet. `hote` vide : inconnu.
    fn moteur_distant(&self, hote: &str) -> String;
    /// Dans la confirmation du nettoyage d'un moteur distant.
    fn nettoyage_distant(&self, hote: &str) -> String;
    fn lancer_ces_commandes(&self) -> &'static str;
    fn nom_on_perd(&self, nom: &str, on_perd: &str) -> String;
    fn liberes_estimation(&self, taille: &str) -> String;
    fn definitif_sans_corbeille(&self) -> &'static str;
    fn moteur_refuse(&self) -> &'static str;
    fn volumes_un_par_un(&self) -> &'static str;
    fn bouton_continuer(&self) -> &'static str;
    fn bouton_lancer_nettoyage(&self) -> &'static str;
    fn nettoyage_termine(&self, reussies: usize, total: usize) -> String;
    fn espace_gagne_partition(&self, taille: &str) -> String;
    fn espace_non_mesurable(&self) -> &'static str;
}

impl TextesDocker for Francais {
    fn garde_docker(&self, garde: &Garde) -> String {
        match garde {
            Garde::ParConteneur => "utilisée par un conteneur".into(),
            Garde::CiteeParProjet { projet, source } => {
                format!("citée par le projet {projet} ({source})")
            }
            Garde::PlusRecentes(1) => "la plus récente du dépôt".into(),
            Garde::PlusRecentes(n) => format!("parmi les {n} plus récentes du dépôt"),
            Garde::EnMarche(statut) => format!("en marche ({statut})"),
            Garde::MontePar(n) => {
                format!("monté par {n} conteneur{}", if *n > 1 { "s" } else { "" })
            }
        }
    }
    fn moteur_non_lance(&self, moteur: &str, erreur: &str) -> String {
        format!("« {moteur} » n'a pas pu être lancé : {erreur}")
    }
    fn moteur_muet(&self, moteur: &str, secondes: u64) -> String {
        format!("« {moteur} » ne répond pas (plus de {secondes} s).")
    }
    fn demon_acces_refuse(&self, moteur: &str) -> String {
        format!(
            "Accès refusé au démon {moteur} : votre compte n'est pas dans le groupe « {moteur} » \
             (sudo usermod -aG {moteur} $USER, puis se reconnecter). L'outil ne passe jamais root."
        )
    }
    fn demon_muet(&self, moteur: &str) -> String {
        format!("Le démon {moteur} ne répond pas : est-il démarré ?")
    }
    fn moteur_echec(&self, moteur: &str, ligne: &str) -> String {
        format!("{moteur} a échoué : {ligne}")
    }
    fn moteur_echec_inconnu(&self, moteur: &str) -> String {
        format!("{moteur} a échoué : erreur inconnue")
    }
    fn reponse_moteur_illisible(&self, erreur: &str) -> String {
        format!("réponse du moteur illisible ({erreur})")
    }
    fn reponse_moteur_inattendue(&self) -> &'static str {
        "réponse du moteur inattendue (pas de liste d'images)"
    }
    fn lecture_moteur_arretee(&self) -> &'static str {
        "la lecture du moteur s'est arrêtée"
    }

    fn interrogation(&self, moteur: &str) -> String {
        format!("Interrogation de {moteur}…")
    }
    fn sans_moteur(&self) -> &'static str {
        "Ni docker ni podman n'est installé (ou trouvé dans le PATH) : rien à montrer."
    }
    fn echec_reessayer(&self, raison: &str) -> String {
        format!("{raison}  (a : réessayer)")
    }
    fn sous_onglet_docker(&self, o: SousOngletDocker, chiffre: Option<&str>) -> String {
        match (o, chiffre) {
            (SousOngletDocker::Images, Some(c)) => format!("Images {c}"),
            (SousOngletDocker::Images, None) => "Images".into(),
            (SousOngletDocker::Conteneurs, Some(c)) => format!("Conteneurs ({c})"),
            (SousOngletDocker::Conteneurs, None) => "Conteneurs".into(),
            (SousOngletDocker::Volumes, Some(c)) => format!("Volumes {c}"),
            (SousOngletDocker::Volumes, None) => "Volumes".into(),
            (SousOngletDocker::Cache, Some(c)) => format!("Build cache {c}"),
            (SousOngletDocker::Cache, None) => "Cache".into(),
        }
    }
    fn statut_docker(&self, statut: StatutDocker) -> &'static str {
        match statut {
            StatutDocker::Etoile => "★ gardée",
            StatutDocker::GardeeImage => "gardée",
            StatutDocker::Garde => "gardé",
            StatutDocker::AVerifier => "▲ à vérifier",
            StatutDocker::Proposee => "proposée",
        }
    }
    fn rappel_etoile(&self, garder: usize) -> String {
        let s = if garder > 1 { "s" } else { "" };
        format!("Image · ★ : {garder} plus récente{s} par dépôt (g)")
    }
    fn colonnes_images(&self) -> [&'static str; 4] {
        ["Image", "Taille", "Créée", "Statut"]
    }
    fn colonnes_conteneurs(&self) -> [&'static str; 2] {
        ["Conteneur", "Image"]
    }
    fn colonne_volume(&self) -> &'static str {
        "Volume"
    }
    fn colonne_statut(&self) -> &'static str {
        "Statut"
    }
    fn volume_anonyme(&self, debut: &str) -> String {
        format!("{debut}… (anonyme)")
    }

    fn cache_bilan(&self, n: u64, total: &str, en_usage: &str) -> String {
        format!(
            "{} élément{} · {total} au total · {en_usage} en cours d'usage",
            crate::format::nombre(n),
            if n > 1 { "s" } else { "" }
        )
    }
    fn cache_garder_avant(&self) -> &'static str {
        "Garder ce qui a servi depuis moins de "
    }
    fn cache_garder_apres(&self) -> &'static str {
        " (j pour changer) :"
    }
    fn cache_liberes(&self, taille: &str) -> String {
        format!("≈ {taille} libérés")
    }
    fn cache_choisi(&self, choisi: bool) -> &'static str {
        if choisi {
            "[x] sélectionné : x pour nettoyer"
        } else {
            "[ ] Espace pour le sélectionner"
        }
    }
    fn cache_retention(&self, jours: i64, taille: &str) -> String {
        format!("  {jours:>2} j : ≈ {taille}")
    }

    fn n_images(&self, n: usize) -> String {
        format!("{n} image{}", if n > 1 { "s" } else { "" })
    }
    fn depot_garde(&self, garder: usize) -> String {
        if garder == 1 {
            "La plus récente de chaque dépôt est gardée (★).".into()
        } else {
            format!("Les {garder} plus récentes de chaque dépôt sont gardées (★).")
        }
    }
    fn image_du_conteneur(&self, image: &str) -> String {
        format!("image {image}")
    }
    fn couche_inscriptible(&self, taille: &str) -> String {
        format!("{taille} (sa couche inscriptible)")
    }
    fn volumes_du_conteneur(&self, liste: &str) -> String {
        format!("Volumes : {liste}")
    }
    fn garde_phrase(&self, raison: &str) -> String {
        format!("Gardé : {raison}.")
    }
    fn gardee_phrase(&self, raison: &str) -> String {
        format!("Gardée : {raison}.")
    }
    fn conteneur_arrete(&self) -> &'static str {
        "▲ Arrêté. Sa couche inscriptible peut contenir des fichiers écrits dans le conteneur ; \
         ses volumes ne sont pas touchés par sa suppression."
    }
    fn cree_par_compose(&self, projet: &str) -> String {
        format!("créé par le projet compose « {projet} »")
    }
    fn volume_orphelin(&self) -> &'static str {
        "▲ Orphelin : aucun conteneur ne le monte. Il peut contenir les données d'une base : \
         une fois supprimé, rien ne permet de le récupérer."
    }
    fn cache_titre(&self) -> &'static str {
        "Cache de construction"
    }
    fn cache_explication(&self) -> &'static str {
        "Les couches gardées par BuildKit pour accélérer les constructions."
    }
    fn cache_retention_explication(&self) -> &'static str {
        "Ce qui n'a pas servi depuis la durée choisie est retiré ; ce qui sert encore est gardé. \
         Tout se reconstruit au besoin, plus lentement."
    }
    fn taille_dont_unique(&self, taille: &str, unique: &str) -> String {
        format!("{taille} · dont {unique} à elle seule")
    }
    fn image_creee(&self, quand: &str) -> String {
        format!("créée {quand}")
    }
    fn proposee(&self, pourquoi: Proposee) -> &'static str {
        match pourquoi {
            Proposee::SansNom => {
                "Proposée : image sans nom, reste d'une construction ou d'une mise à jour."
            }
            Proposee::AncienneVersion => {
                "Proposée : ancienne version du dépôt, utilisée par aucun conteneur ni projet."
            }
        }
    }
    fn meme_image(&self) -> &'static str {
        "Même image gardée sous un autre nom : on ne retirerait que ce nom."
    }
    fn liberes_couches(&self, taille: &str) -> String {
        format!("≈ {taille} libérés (couches partagées gardées).")
    }
    fn se_retelecharge(&self) -> &'static str {
        "Se retélécharge ou se reconstruit au besoin."
    }

    fn pas_encore_repondu(&self) -> &'static str {
        "Docker n'a pas encore répondu."
    }
    fn image_gardee(&self, nom: &str, raison: &str) -> String {
        format!("« {nom} » est gardée : {raison}.")
    }
    fn conteneur_garde(&self, nom: &str, raison: &str) -> String {
        format!("« {nom} » est gardé : {raison}.")
    }
    fn volume_garde(&self, raison: &str) -> String {
        format!("Ce volume est gardé : {raison}.")
    }
    fn le_volume(&self) -> &'static str {
        "le volume"
    }
    fn sans_buildkit(&self) -> &'static str {
        "Ce moteur n'a pas de cache de construction BuildKit."
    }
    fn cache_retire(&self) -> &'static str {
        "Cache de construction retiré de la sélection."
    }
    fn cache_selectionne(&self, jours: i64) -> String {
        format!(
            "Cache de construction sélectionné (garder {jours} jour{}). x pour nettoyer.",
            if jours > 1 { "s" } else { "" }
        )
    }
    fn tout_garde_dans(&self, nom: &str) -> String {
        format!("Rien à proposer dans « {nom} » : tout y est gardé.")
    }
    fn retire_de_la_selection(&self, nom: &str) -> String {
        format!("« {nom} » retiré de la sélection.")
    }
    fn selectionne_x(&self, nom: &str) -> String {
        format!("« {nom} » sélectionné. x pour nettoyer.")
    }
    fn rien_de_selectionne(&self) -> &'static str {
        "Rien de sélectionné : Espace sur une ligne proposée (ou sur le build cache)."
    }
    fn lot_docker(&self, quoi: &str) -> (&'static str, &'static str) {
        match quoi {
            "container" => (
                "Conteneurs arrêtés",
                "les fichiers écrits dans ces conteneurs (pas leurs volumes)",
            ),
            "image" => (
                "Images",
                "rien, elles se retéléchargent ou se reconstruisent",
            ),
            "volume" => ("Volumes", "leurs données, définitivement"),
            _ => (
                "Cache de construction",
                "rien, les prochaines constructions seront plus lentes",
            ),
        }
    }

    fn supprimer_volumes(&self, n: usize) -> String {
        format!(
            "Supprimer définitivement {n} volume{} ?",
            if n > 1 { "s" } else { "" }
        )
    }
    fn volume_irrecuperable(&self) -> &'static str {
        "Un volume peut contenir les données d'une base. Rien ne permet de le récupérer."
    }
    fn moteur_distant(&self, hote: &str) -> String {
        if hote.is_empty() {
            "▲ Moteur distant : rien de ceci n'est sur ce disque.".into()
        } else {
            format!("▲ Moteur distant « {hote} » : rien de ceci n'est sur ce disque.")
        }
    }
    fn nettoyage_distant(&self, hote: &str) -> String {
        let machine = if hote.is_empty() {
            "une autre machine".to_string()
        } else {
            format!("la machine « {hote} »")
        };
        format!(
            "▲ Ces commandes agissent sur {machine} : la place se libère là-bas, pas sur ce disque."
        )
    }
    fn lancer_ces_commandes(&self) -> &'static str {
        "Lancer ces commandes de nettoyage ?"
    }
    fn nom_on_perd(&self, nom: &str, on_perd: &str) -> String {
        format!("{nom} · on perd : {on_perd}")
    }
    fn liberes_estimation(&self, taille: &str) -> String {
        format!("≈ {taille} libérés (estimation).")
    }
    fn definitif_sans_corbeille(&self) -> &'static str {
        "C'est définitif : rien ne passe par la corbeille."
    }
    fn moteur_refuse(&self) -> &'static str {
        "Le moteur refuse de lui-même de retirer ce qui sert encore."
    }
    fn volumes_un_par_un(&self) -> &'static str {
        "Les volumes seront confirmés un par un à l'étape suivante."
    }
    fn bouton_continuer(&self) -> &'static str {
        "Continuer"
    }
    fn bouton_lancer_nettoyage(&self) -> &'static str {
        "Lancer le nettoyage"
    }
    fn nettoyage_termine(&self, reussies: usize, total: usize) -> String {
        let s = if reussies > 1 { "s" } else { "" };
        format!("Nettoyage terminé : {reussies} commande{s} réussie{s} sur {total}.")
    }
    fn espace_gagne_partition(&self, taille: &str) -> String {
        format!("Espace gagné sur la partition : {taille}")
    }
    fn espace_non_mesurable(&self) -> &'static str {
        "Espace gagné : non mesurable sur cette partition."
    }
}

impl TextesDocker for Anglais {
    fn garde_docker(&self, garde: &Garde) -> String {
        match garde {
            Garde::ParConteneur => "used by a container".into(),
            Garde::CiteeParProjet { projet, source } => {
                format!("named by the project {projet} ({source})")
            }
            Garde::PlusRecentes(1) => "the most recent of the repository".into(),
            Garde::PlusRecentes(n) => format!("among the {n} most recent of the repository"),
            Garde::EnMarche(statut) => format!("running ({statut})"),
            Garde::MontePar(n) => {
                format!("mounted by {n} container{}", if *n == 1 { "" } else { "s" })
            }
        }
    }
    fn moteur_non_lance(&self, moteur: &str, erreur: &str) -> String {
        format!("\"{moteur}\" could not be started: {erreur}")
    }
    fn moteur_muet(&self, moteur: &str, secondes: u64) -> String {
        format!("\"{moteur}\" does not answer (more than {secondes} s).")
    }
    fn demon_acces_refuse(&self, moteur: &str) -> String {
        format!(
            "Access to the {moteur} daemon denied: your account is not in the \"{moteur}\" group \
             (sudo usermod -aG {moteur} $USER, then log in again). The tool never becomes root."
        )
    }
    fn demon_muet(&self, moteur: &str) -> String {
        format!("The {moteur} daemon does not answer: is it running?")
    }
    fn moteur_echec(&self, moteur: &str, ligne: &str) -> String {
        format!("{moteur} failed: {ligne}")
    }
    fn moteur_echec_inconnu(&self, moteur: &str) -> String {
        format!("{moteur} failed: unknown error")
    }
    fn reponse_moteur_illisible(&self, erreur: &str) -> String {
        format!("unreadable answer from the engine ({erreur})")
    }
    fn reponse_moteur_inattendue(&self) -> &'static str {
        "unexpected answer from the engine (no list of images)"
    }
    fn lecture_moteur_arretee(&self) -> &'static str {
        "reading the engine stopped"
    }

    fn interrogation(&self, moteur: &str) -> String {
        format!("Asking {moteur}…")
    }
    fn sans_moteur(&self) -> &'static str {
        "Neither docker nor podman is installed (or found in the PATH): nothing to show."
    }
    fn echec_reessayer(&self, raison: &str) -> String {
        format!("{raison}  (a: try again)")
    }
    fn sous_onglet_docker(&self, o: SousOngletDocker, chiffre: Option<&str>) -> String {
        match (o, chiffre) {
            (SousOngletDocker::Images, Some(c)) => format!("Images {c}"),
            (SousOngletDocker::Images, None) => "Images".into(),
            (SousOngletDocker::Conteneurs, Some(c)) => format!("Containers ({c})"),
            (SousOngletDocker::Conteneurs, None) => "Containers".into(),
            (SousOngletDocker::Volumes, Some(c)) => format!("Volumes {c}"),
            (SousOngletDocker::Volumes, None) => "Volumes".into(),
            (SousOngletDocker::Cache, Some(c)) => format!("Build cache {c}"),
            (SousOngletDocker::Cache, None) => "Cache".into(),
        }
    }
    fn statut_docker(&self, statut: StatutDocker) -> &'static str {
        match statut {
            StatutDocker::Etoile => "★ kept",
            StatutDocker::GardeeImage | StatutDocker::Garde => "kept",
            StatutDocker::AVerifier => "▲ check",
            StatutDocker::Proposee => "suggested",
        }
    }
    fn rappel_etoile(&self, garder: usize) -> String {
        format!("Image · ★: {garder} most recent per repository (g)")
    }
    fn colonnes_images(&self) -> [&'static str; 4] {
        ["Image", "Size", "Created", "Status"]
    }
    fn colonnes_conteneurs(&self) -> [&'static str; 2] {
        ["Container", "Image"]
    }
    fn colonne_volume(&self) -> &'static str {
        "Volume"
    }
    fn colonne_statut(&self) -> &'static str {
        "Status"
    }
    fn volume_anonyme(&self, debut: &str) -> String {
        format!("{debut}… (anonymous)")
    }

    fn cache_bilan(&self, n: u64, total: &str, en_usage: &str) -> String {
        format!(
            "{} item{} · {total} in total · {en_usage} in use",
            crate::format::nombre(n),
            if n == 1 { "" } else { "s" }
        )
    }
    fn cache_garder_avant(&self) -> &'static str {
        "Keep what was used less than "
    }
    fn cache_garder_apres(&self) -> &'static str {
        " ago (j to change):"
    }
    fn cache_liberes(&self, taille: &str) -> String {
        format!("≈ {taille} freed")
    }
    fn cache_choisi(&self, choisi: bool) -> &'static str {
        if choisi {
            "[x] selected: x to clean"
        } else {
            "[ ] Space to select it"
        }
    }
    fn cache_retention(&self, jours: i64, taille: &str) -> String {
        format!("  {jours:>2} d: ≈ {taille}")
    }

    fn n_images(&self, n: usize) -> String {
        format!("{n} image{}", if n == 1 { "" } else { "s" })
    }
    fn depot_garde(&self, garder: usize) -> String {
        if garder == 1 {
            "The most recent of each repository is kept (★).".into()
        } else {
            format!("The {garder} most recent of each repository are kept (★).")
        }
    }
    fn image_du_conteneur(&self, image: &str) -> String {
        format!("image {image}")
    }
    fn couche_inscriptible(&self, taille: &str) -> String {
        format!("{taille} (its writable layer)")
    }
    fn volumes_du_conteneur(&self, liste: &str) -> String {
        format!("Volumes: {liste}")
    }
    fn garde_phrase(&self, raison: &str) -> String {
        format!("Kept: {raison}.")
    }
    fn gardee_phrase(&self, raison: &str) -> String {
        format!("Kept: {raison}.")
    }
    fn conteneur_arrete(&self) -> &'static str {
        "▲ Stopped. Its writable layer may hold files written in the container; removing it \
         does not touch its volumes."
    }
    fn cree_par_compose(&self, projet: &str) -> String {
        format!("created by the compose project \"{projet}\"")
    }
    fn volume_orphelin(&self) -> &'static str {
        "▲ Orphan: no container mounts it. It may hold the data of a database: once removed, \
         nothing can bring it back."
    }
    fn cache_titre(&self) -> &'static str {
        "Build cache"
    }
    fn cache_explication(&self) -> &'static str {
        "The layers BuildKit keeps to speed up builds."
    }
    fn cache_retention_explication(&self) -> &'static str {
        "What was not used for the chosen time is removed; what is still used is kept. \
         Everything is rebuilt when needed, more slowly."
    }
    fn taille_dont_unique(&self, taille: &str, unique: &str) -> String {
        format!("{taille} · {unique} of it its own")
    }
    fn image_creee(&self, quand: &str) -> String {
        format!("created {quand}")
    }
    fn proposee(&self, pourquoi: Proposee) -> &'static str {
        match pourquoi {
            Proposee::SansNom => {
                "Suggested: image without a name, left over by a build or an update."
            }
            Proposee::AncienneVersion => {
                "Suggested: old version of the repository, used by no container and no project."
            }
        }
    }
    fn meme_image(&self) -> &'static str {
        "Same image kept under another name: only this name would be removed."
    }
    fn liberes_couches(&self, taille: &str) -> String {
        format!("≈ {taille} freed (shared layers kept).")
    }
    fn se_retelecharge(&self) -> &'static str {
        "Downloaded or rebuilt again when needed."
    }

    fn pas_encore_repondu(&self) -> &'static str {
        "Docker has not answered yet."
    }
    fn image_gardee(&self, nom: &str, raison: &str) -> String {
        format!("\"{nom}\" is kept: {raison}.")
    }
    fn conteneur_garde(&self, nom: &str, raison: &str) -> String {
        format!("\"{nom}\" is kept: {raison}.")
    }
    fn volume_garde(&self, raison: &str) -> String {
        format!("This volume is kept: {raison}.")
    }
    fn le_volume(&self) -> &'static str {
        "the volume"
    }
    fn sans_buildkit(&self) -> &'static str {
        "This engine has no BuildKit build cache."
    }
    fn cache_retire(&self) -> &'static str {
        "Build cache removed from the selection."
    }
    fn cache_selectionne(&self, jours: i64) -> String {
        format!(
            "Build cache selected (keep {jours} day{}). x to clean.",
            if jours == 1 { "" } else { "s" }
        )
    }
    fn tout_garde_dans(&self, nom: &str) -> String {
        format!("Nothing to suggest in \"{nom}\": everything there is kept.")
    }
    fn retire_de_la_selection(&self, nom: &str) -> String {
        format!("\"{nom}\" removed from the selection.")
    }
    fn selectionne_x(&self, nom: &str) -> String {
        format!("\"{nom}\" selected. x to clean.")
    }
    fn rien_de_selectionne(&self) -> &'static str {
        "Nothing selected: Space on a suggested line (or on the build cache)."
    }
    fn lot_docker(&self, quoi: &str) -> (&'static str, &'static str) {
        match quoi {
            "container" => (
                "Stopped containers",
                "the files written in these containers (not their volumes)",
            ),
            "image" => ("Images", "nothing, they are downloaded or rebuilt again"),
            "volume" => ("Volumes", "their data, for good"),
            _ => ("Build cache", "nothing, the next builds will be slower"),
        }
    }

    fn supprimer_volumes(&self, n: usize) -> String {
        format!(
            "Delete {n} volume{} for good?",
            if n == 1 { "" } else { "s" }
        )
    }
    fn volume_irrecuperable(&self) -> &'static str {
        "A volume may hold the data of a database. Nothing can bring it back."
    }
    fn moteur_distant(&self, hote: &str) -> String {
        if hote.is_empty() {
            "▲ Remote engine: none of this is on this disk.".into()
        } else {
            format!("▲ Remote engine \"{hote}\": none of this is on this disk.")
        }
    }
    fn nettoyage_distant(&self, hote: &str) -> String {
        let machine = if hote.is_empty() {
            "another machine".to_string()
        } else {
            format!("the machine \"{hote}\"")
        };
        format!("▲ These commands act on {machine}: space is freed there, not on this disk.")
    }
    fn lancer_ces_commandes(&self) -> &'static str {
        "Run these cleaning commands?"
    }
    fn nom_on_perd(&self, nom: &str, on_perd: &str) -> String {
        format!("{nom} · you lose: {on_perd}")
    }
    fn liberes_estimation(&self, taille: &str) -> String {
        format!("≈ {taille} freed (estimate).")
    }
    fn definitif_sans_corbeille(&self) -> &'static str {
        "This is final: nothing goes through the trash."
    }
    fn moteur_refuse(&self) -> &'static str {
        "The engine itself refuses to remove what is still in use."
    }
    fn volumes_un_par_un(&self) -> &'static str {
        "The volumes will be confirmed one by one at the next step."
    }
    fn bouton_continuer(&self) -> &'static str {
        "Continue"
    }
    fn bouton_lancer_nettoyage(&self) -> &'static str {
        "Run the cleaning"
    }
    fn nettoyage_termine(&self, reussies: usize, total: usize) -> String {
        format!(
            "Cleaning finished: {reussies} command{} out of {total} succeeded.",
            if total == 1 { "" } else { "s" }
        )
    }
    fn espace_gagne_partition(&self, taille: &str) -> String {
        format!("Space gained on the partition: {taille}")
    }
    fn espace_non_mesurable(&self) -> &'static str {
        "Space gained: cannot be measured on this partition."
    }
}

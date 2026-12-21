//! Les textes des onglets qui montrent l'index (E9-7) : Explorateur et sa
//! fiche, Gros fichiers, Treemap, fenêtre Répartition, types de fichiers,
//! date d'ouverture, et l'ouverture d'un élément (`o`, `O`).

use super::{Anglais, Francais};
use crate::atime::Fiabilite;
use crate::repartition::Usage;
use crate::types::TypeFichier;
use crate::ui::explorateur::Tri;
use crate::ui::gros_fichiers::TriGros;
use crate::ui::treemap::{Coloration, Contenu};

/// Les étiquettes du champ d'une fiche (13 colonnes en tout, deux points
/// d'espace compris : 12 lettres au plus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Champ {
    Chemin,
    Taille,
    Part,
    Systeme,
    Apparente,
    Fichiers,
    Dossiers,
    PlusRecent,
    Modifie,
    Ouvert,
    Liens,
}

/// Les étiquettes de la fiche d'une règle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChampRegle {
    Famille,
    CEstQuoi,
    OnPerd,
    Recuperer,
    Methode,
    FermerAvant,
}

/// L'état d'exclusion d'un dossier, dans l'Explorateur (E1-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusion {
    Exclu,
    AExclure,
    AScanner,
    /// Instantané non monté (btrfs, ZFS, AUDIT P-3).
    Instantane,
}

/// Les textes de l'Explorateur, de Gros fichiers, de la Treemap et de la
/// Répartition.
pub trait TextesExplorateur {
    // --- Explorateur ----------------------------------------------------------------
    fn tri(&self, tri: Tri) -> &'static str;
    fn partitions(&self) -> &'static str;
    fn petits_fichiers(&self, n: u64) -> String;
    fn lecture_index_impossible(&self, erreur: &str) -> String;
    /// Pour la colonne Risque (11 colonnes au plus).
    fn exclusion_etiquette(&self, e: Exclusion) -> &'static str;
    fn exclusion_phrase(&self, e: Exclusion) -> &'static str;
    fn dossier_exclu_non_lu(&self) -> &'static str;
    fn instantane_non_lu(&self) -> &'static str;
    fn dossier_vide(&self) -> &'static str;
    fn illisible(&self) -> &'static str;
    fn bouton_epure(&self) -> &'static str;
    fn bouton_details(&self) -> &'static str;
    fn colonne_nom(&self) -> &'static str;
    fn colonne_taille(&self) -> &'static str;
    fn colonne_fichiers(&self) -> &'static str;
    fn colonne_recent(&self) -> &'static str;
    fn colonne_risque(&self) -> &'static str;
    fn tri_cache(&self, tri: &str) -> String;
    fn titre_fiche(&self) -> &'static str;
    fn rescanne_le(&self, quand: &str) -> String;
    fn paquet_applis(&self) -> &'static str;
    fn part_de(&self, dossier: &str) -> String;
    fn part_des_partitions(&self) -> &'static str;
    fn taille_inconnue_exclu(&self) -> &'static str;
    fn champ(&self, champ: Champ) -> &'static str;
    fn noms_pour_ce_fichier(&self, n: u64) -> String;
    fn contient_protege(&self, nom: &str) -> String;
    fn partie_illisible(&self) -> &'static str;
    fn dans_le_panier(&self) -> &'static str;
    fn partira_avec(&self, parent: &str) -> String;
    fn pas_de_panier(&self, raison: &str) -> String;
    fn espace_ajouter(&self) -> &'static str;
    fn fait_partie_de(&self, nom: &str) -> String;
    fn champ_regle(&self, champ: ChampRegle) -> &'static str;
    fn date_inconnue(&self) -> &'static str;
    fn phrase_partition(&self, type_fs: &str, fichiers: u64) -> String;
    fn phrase_dossier(&self, fichiers: u64, modifie: &str) -> String;
    fn phrase_fichier(&self, modifie: &str) -> String;
    fn phrase_petits_fichiers(&self) -> &'static str;
    fn dev_du_projet(&self, quoi: &str, projet: &str) -> String;
    fn se_recree(&self, etapes: &str) -> String;
    fn dev_fait_partie(&self, parent: &str, quoi: &str, projet: &str) -> String;
    fn historique_git(&self, projet: &str) -> String;
    fn historique_git_explication(&self) -> &'static str;
    fn fait_partie_historique_git(&self, projet: &str) -> String;
    fn atime(&self, fiabilite: Fiabilite, date: &str) -> String;

    // --- Ouvrir (o, O) ---------------------------------------------------------------
    fn ouverture_de(&self, nom: &str) -> String;
    fn montre_dans_son_dossier(&self, nom: &str) -> String;
    fn nom_raison(&self, nom: &str, raison: &str) -> String;
    fn rien_n_a_pu_etre_ouvert(&self, raison: &str) -> String;
    fn n_ouverts(&self, n: usize, quoi: &str) -> String;
    /// La ligne « paquet » de la fiche : lecture en cours, dossier, fichier.
    fn paquets_lecture(&self) -> &'static str;
    fn contient_fichiers_de(&self, paquets: &str) -> String;
    fn paquet_de(&self, paquets: &str) -> String;
    fn autres_a_ouvrir(&self, reste: usize) -> String;
    fn certains_non(&self, raison: &str) -> String;
    fn pas_de_session_graphique(&self) -> &'static str;
    fn n_existe_plus(&self) -> &'static str;
    fn lien_symbolique(&self) -> &'static str;
    fn programme_non_ouvert(&self) -> &'static str;
    fn ni_fichier_ni_dossier(&self) -> &'static str;
    fn pas_de_parent(&self) -> &'static str;
    fn pas_un_jeu_steam(&self, id: &str) -> String;
    fn steam_sans_session(&self) -> &'static str;
    fn aucun_programme_d_ouverture(&self) -> &'static str;

    // --- Gros fichiers -----------------------------------------------------------------
    fn tri_gros(&self, tri: TriGros) -> &'static str;
    fn seuil_taille(&self, i: usize) -> &'static str;
    fn seuil_age(&self, i: usize) -> &'static str;
    fn titre_gros_limite(&self, visibles: &str, limite: &str, taille: &str) -> String;
    fn titre_gros(&self, visibles: &str, taille: &str) -> String;
    /// Fichier, Taille, Âge, Type, Dossier.
    fn colonnes_gros(&self) -> [&'static str; 5];
    fn aucun_fichier_filtre(&self) -> &'static str;
    fn type_tous(&self) -> &'static str;
    /// Les noms des filtres, du plus clair au plus court.
    fn filtres_gros(&self) -> [[&'static str; 4]; 2];
    fn dans(&self, dossier: &str) -> String;
    fn modifie(&self, quand: &str) -> String;
    fn ouvert(&self, quand: &str) -> String;
    fn plusieurs_noms(&self, n: u64) -> String;
    fn type_fichier(&self, t: TypeFichier) -> &'static str;
    fn types_fichier(&self, t: TypeFichier) -> &'static str;
    fn type_explication(&self, t: TypeFichier) -> &'static str;

    // --- Treemap ------------------------------------------------------------------
    fn coloration(&self, c: Coloration) -> &'static str;
    fn contenu(&self, c: Contenu) -> &'static str;
    fn contenu_court(&self, c: Contenu) -> &'static str;
    fn n_autres(&self, n: usize) -> String;
    fn couleur(&self) -> &'static str;
    fn melange_en_tete(&self, nom: &str, part: u64) -> String;
    fn contenu_non_detaille(&self) -> &'static str;

    // --- Répartition -----------------------------------------------------------
    fn usage(&self, u: Usage) -> &'static str;
    /// 10 colonnes au plus.
    fn usage_court(&self, u: Usage) -> &'static str;
    fn usage_onglet(&self, u: Usage) -> &'static str;
    fn img_disque_court(&self) -> &'static str;
    fn bases_court(&self) -> &'static str;
    fn repartition(&self) -> &'static str;
    fn touche_g(&self) -> &'static str;
    fn par_type(&self, usage: &str) -> String;
    fn autres_parts(&self, n: usize, taille: &str) -> String;
    fn n_dossiers(&self, n: u64) -> String;
    fn repartition_reconnu(&self) -> &'static str;
    fn repartition_explication(&self) -> &'static str;
    fn aide_fenetre_defilante(&self) -> &'static str;
    fn pas_de_repartition_petit(&self) -> &'static str;
    fn repartition_inconnue(&self) -> &'static str;
}

impl TextesExplorateur for Francais {
    fn tri(&self, tri: Tri) -> &'static str {
        match tri {
            Tri::Taille => "taille",
            Tri::Nom => "nom",
            Tri::Fichiers => "fichiers",
            Tri::Recent => "récent",
        }
    }
    fn partitions(&self) -> &'static str {
        "Partitions"
    }
    fn petits_fichiers(&self, n: u64) -> String {
        let s = if n > 1 { "s" } else { "" };
        format!("({n} petit{s} fichier{s})")
    }
    fn lecture_index_impossible(&self, erreur: &str) -> String {
        format!("Lecture de l'index impossible : {erreur}")
    }
    fn exclusion_etiquette(&self, e: Exclusion) -> &'static str {
        match e {
            Exclusion::Exclu => "⊘ exclu",
            Exclusion::AExclure => "⊘ à exclure",
            Exclusion::AScanner => "⊘ à scanner",
            Exclusion::Instantane => "⊘ snapshot",
        }
    }
    fn exclusion_phrase(&self, e: Exclusion) -> &'static str {
        match e {
            Exclusion::Exclu => {
                "⊘ Exclu des scans (Réglages) : son contenu n'est ni lu ni compté. \
                 Pour le scanner de nouveau : e, ou la fenêtre Réglages (,), puis r."
            }
            Exclusion::AExclure => {
                "⊘ Sera exclu au prochain scan : son contenu disparaîtra de l'index (r, ou R \
                 sur le dossier parent, pour le faire maintenant ; e pour annuler)."
            }
            Exclusion::AScanner => {
                "⊘ N'est plus exclu : son contenu sera lu au prochain scan (r), ou tout de \
                 suite avec R."
            }
            Exclusion::Instantane => {
                "⊘ Instantané (snapshot) btrfs ou ZFS : non parcouru, ses données sont déjà \
                 comptées dans les fichiers d'origine. À gérer avec l'outil qui l'a créé \
                 (snapper, Timeshift, btrfs subvolume delete) ; jdd n'y touche pas."
            }
        }
    }
    fn dossier_exclu_non_lu(&self) -> &'static str {
        "Dossier exclu des scans (Réglages) : son contenu n'a pas été lu."
    }
    fn instantane_non_lu(&self) -> &'static str {
        "Instantané (snapshot) btrfs ou ZFS : non parcouru, ses données sont déjà comptées \
         dans les fichiers d'origine."
    }
    fn dossier_vide(&self) -> &'static str {
        "Dossier vide."
    }
    fn illisible(&self) -> &'static str {
        "⚠ illisible"
    }
    fn bouton_epure(&self) -> &'static str {
        "[Épuré]"
    }
    fn bouton_details(&self) -> &'static str {
        "[Détails]"
    }
    fn colonne_nom(&self) -> &'static str {
        "Nom"
    }
    fn colonne_taille(&self) -> &'static str {
        "Taille"
    }
    fn colonne_fichiers(&self) -> &'static str {
        "Fich."
    }
    fn colonne_recent(&self) -> &'static str {
        "Récent"
    }
    fn colonne_risque(&self) -> &'static str {
        "Risque"
    }
    fn tri_cache(&self, tri: &str) -> String {
        format!("tri : {tri} ▾")
    }
    fn titre_fiche(&self) -> &'static str {
        "Fiche"
    }
    fn rescanne_le(&self, quand: &str) -> String {
        format!("↻ Rescanné {quand}")
    }
    fn paquet_applis(&self) -> &'static str {
        "Se désinstalle par l'onglet 9 Applis, jamais à la main (S-13)."
    }
    fn part_de(&self, dossier: &str) -> String {
        format!("de « {dossier} »")
    }
    fn part_des_partitions(&self) -> &'static str {
        "des partitions scannées"
    }
    fn taille_inconnue_exclu(&self) -> &'static str {
        "Taille inconnue : contenu non parcouru."
    }
    fn champ(&self, champ: Champ) -> &'static str {
        match champ {
            Champ::Chemin => "Chemin",
            Champ::Taille => "Taille",
            Champ::Part => "Part",
            Champ::Systeme => "Système",
            Champ::Apparente => "Apparente",
            Champ::Fichiers => "Fichiers",
            Champ::Dossiers => "Dossiers",
            Champ::PlusRecent => "Plus récent",
            Champ::Modifie => "Modifié",
            Champ::Ouvert => "Ouvert",
            Champ::Liens => "Liens",
        }
    }
    fn noms_pour_ce_fichier(&self, n: u64) -> String {
        format!("{n} noms pour ce fichier")
    }
    fn contient_protege(&self, nom: &str) -> String {
        format!("■ Contient un élément protégé ({nom}) : ne pourra pas aller au panier en entier.")
    }
    fn partie_illisible(&self) -> &'static str {
        "⚠ Une partie du contenu n'a pas pu être lue (droits). Pour l'inclure : \
         sudo jdd scan --privileged"
    }
    fn dans_le_panier(&self) -> &'static str {
        "[x] Dans le panier. Espace pour le retirer."
    }
    fn partira_avec(&self, parent: &str) -> String {
        format!("[x] Partira avec {parent}, dans le panier.")
    }
    fn pas_de_panier(&self, raison: &str) -> String {
        format!("Pas de panier : {raison}.")
    }
    fn espace_ajouter(&self) -> &'static str {
        "Espace : ajouter au panier."
    }
    fn fait_partie_de(&self, nom: &str) -> String {
        format!("fait partie de « {nom} »")
    }
    fn champ_regle(&self, champ: ChampRegle) -> &'static str {
        match champ {
            ChampRegle::Famille => "Famille",
            ChampRegle::CEstQuoi => "C'est quoi",
            ChampRegle::OnPerd => "On perd",
            ChampRegle::Recuperer => "Récupérer",
            ChampRegle::Methode => "Méthode",
            ChampRegle::FermerAvant => "Fermer avant",
        }
    }
    fn date_inconnue(&self) -> &'static str {
        "à une date inconnue"
    }
    fn phrase_partition(&self, type_fs: &str, fichiers: u64) -> String {
        format!(
            "Partition {type_fs} : {} fichier{}. Entrée pour l'ouvrir.",
            crate::format::nombre(fichiers),
            if fichiers > 1 { "s" } else { "" }
        )
    }
    fn phrase_dossier(&self, fichiers: u64, modifie: &str) -> String {
        format!(
            "Dossier de {} fichier{}, modifié {modifie}.",
            crate::format::nombre(fichiers),
            if fichiers > 1 { "s" } else { "" }
        )
    }
    fn phrase_fichier(&self, modifie: &str) -> String {
        format!("Fichier modifié {modifie}.")
    }
    fn phrase_petits_fichiers(&self) -> &'static str {
        "Les fichiers de moins de 1 Mo, comptés ensemble : l'index ne les garde pas un par un."
    }
    fn dev_du_projet(&self, quoi: &str, projet: &str) -> String {
        format!("{quoi} du projet « {projet} »")
    }
    fn se_recree(&self, etapes: &str) -> String {
        format!("Se recrée : ↻ {etapes}")
    }
    fn dev_fait_partie(&self, parent: &str, quoi: &str, projet: &str) -> String {
        format!("fait partie de « {parent} » ({quoi} du projet « {projet} »)")
    }
    fn historique_git(&self, projet: &str) -> String {
        format!("historique git du projet « {projet} »")
    }
    fn historique_git_explication(&self) -> &'static str {
        "Sans lui, le dossier n'est plus un dépôt git : commits, branches et réglages locaux \
         disparaissent. Au panier seulement si tout est commité et poussé : récupérable \
         alors par git clone."
    }
    fn fait_partie_historique_git(&self, projet: &str) -> String {
        format!("fait partie de l'historique git du projet « {projet} »")
    }
    fn atime(&self, fiabilite: Fiabilite, date: &str) -> String {
        match fiabilite {
            Fiabilite::Exacte => date.to_string(),
            Fiabilite::AUnJourPres => format!("{date} (à un jour près)"),
            Fiabilite::Jamais => "inconnu (partition en noatime)".to_string(),
            Fiabilite::Inconnue => format!("{date} (peu fiable)"),
        }
    }

    fn ouverture_de(&self, nom: &str) -> String {
        format!("Ouverture de « {nom} »…")
    }
    fn montre_dans_son_dossier(&self, nom: &str) -> String {
        format!("« {nom} » montré dans son dossier…")
    }
    fn nom_raison(&self, nom: &str, raison: &str) -> String {
        format!("« {nom} » : {raison}.")
    }
    fn rien_n_a_pu_etre_ouvert(&self, raison: &str) -> String {
        format!("Rien n'a pu être ouvert : {raison}.")
    }
    fn n_ouverts(&self, n: usize, quoi: &str) -> String {
        format!("{n} {quoi}.")
    }
    fn paquets_lecture(&self) -> &'static str {
        "Paquets : lecture des bases…"
    }
    fn contient_fichiers_de(&self, paquets: &str) -> String {
        format!("Contient des fichiers de : {paquets}")
    }
    fn paquet_de(&self, paquets: &str) -> String {
        format!("Paquet : {paquets}")
    }
    fn autres_a_ouvrir(&self, reste: usize) -> String {
        format!(" {reste} autres : dépliez le groupe (→) et ouvrez-les une à une.")
    }
    fn certains_non(&self, raison: &str) -> String {
        format!(" Certaines non : {raison}.")
    }
    fn pas_de_session_graphique(&self) -> &'static str {
        "pas de session graphique (connexion SSH ou console ?) : rien ne peut s'ouvrir"
    }
    fn n_existe_plus(&self) -> &'static str {
        "il n'existe plus"
    }
    fn lien_symbolique(&self) -> &'static str {
        "c'est un lien symbolique : il n'est pas ouvert"
    }
    fn programme_non_ouvert(&self) -> &'static str {
        "c'est un programme ou un script : par sécurité il n'est pas ouvert, seulement \
         montré dans son dossier (O)"
    }
    fn ni_fichier_ni_dossier(&self) -> &'static str {
        "ce n'est ni un fichier ni un dossier ordinaire"
    }
    fn pas_de_parent(&self) -> &'static str {
        "il n'a pas de dossier parent"
    }
    fn pas_un_jeu_steam(&self, id: &str) -> String {
        format!("« {id} » n'est pas un numéro de jeu Steam")
    }
    fn steam_sans_session(&self) -> &'static str {
        "pas de session graphique (connexion SSH ou console ?) : Steam ne peut pas s'ouvrir"
    }
    fn aucun_programme_d_ouverture(&self) -> &'static str {
        "aucun programme pour ouvrir les fichiers (xdg-open, gio ou kde-open)"
    }

    fn tri_gros(&self, tri: TriGros) -> &'static str {
        match tri {
            TriGros::Taille => "taille",
            TriGros::Age => "âge",
            TriGros::Nom => "nom",
        }
    }
    fn seuil_taille(&self, i: usize) -> &'static str {
        ["tous", "100 Mo", "500 Mo", "1 Go", "5 Go"]
            .get(i)
            .copied()
            .unwrap_or("?")
    }
    fn seuil_age(&self, i: usize) -> &'static str {
        ["tous", "1 mois", "6 mois", "1 an", "2 ans"]
            .get(i)
            .copied()
            .unwrap_or("?")
    }
    fn titre_gros_limite(&self, visibles: &str, limite: &str, taille: &str) -> String {
        format!(" Gros fichiers · {visibles} parmi les {limite} plus gros · {taille} ")
    }
    fn titre_gros(&self, visibles: &str, taille: &str) -> String {
        format!(" Gros fichiers · {visibles} · {taille} ")
    }
    fn colonnes_gros(&self) -> [&'static str; 5] {
        ["Fichier", "Taille", "Âge", "Type", "Dossier"]
    }
    fn aucun_fichier_filtre(&self) -> &'static str {
        "Aucun fichier ne passe ces filtres."
    }
    fn type_tous(&self) -> &'static str {
        "Tous"
    }
    fn filtres_gros(&self) -> [[&'static str; 4]; 2] {
        [
            ["Type", "Taille ≥", "Âge ≥", "Tri"],
            ["Type", "≥", "Âge", "Tri"],
        ]
    }
    fn dans(&self, dossier: &str) -> String {
        format!("Dans {dossier}")
    }
    fn modifie(&self, quand: &str) -> String {
        format!("Modifié {quand}")
    }
    fn ouvert(&self, quand: &str) -> String {
        format!("Ouvert {quand}")
    }
    fn plusieurs_noms(&self, n: u64) -> String {
        format!(
            "⚠ Ce fichier a {n} noms sur le disque : le supprimer ici ne libère rien tant que \
             les autres existent."
        )
    }
    fn type_fichier(&self, t: TypeFichier) -> &'static str {
        match t {
            TypeFichier::Video => "Vidéo",
            TypeFichier::Audio => "Audio",
            TypeFichier::Image => "Image",
            TypeFichier::Archive => "Archive",
            TypeFichier::ImageDisque => "Image disque",
            TypeFichier::Paquet => "Paquet",
            TypeFichier::BaseDeDonnees => "Base de données",
            TypeFichier::Document => "Document",
            TypeFichier::Autre => "Autre",
        }
    }
    fn types_fichier(&self, t: TypeFichier) -> &'static str {
        match t {
            TypeFichier::Video => "Vidéos",
            TypeFichier::Audio => "Audio",
            TypeFichier::Image => "Images",
            TypeFichier::Archive => "Archives",
            TypeFichier::ImageDisque => "Images disque",
            TypeFichier::Paquet => "Paquets",
            TypeFichier::BaseDeDonnees => "Bases de données",
            TypeFichier::Document => "Documents",
            TypeFichier::Autre => "Autres",
        }
    }
    fn type_explication(&self, t: TypeFichier) -> &'static str {
        match t {
            TypeFichier::Video => "Vidéo : souvent personnelle, parfois retéléchargeable.",
            TypeFichier::Audio => "Fichier audio.",
            TypeFichier::Image => "Image ou photo : souvent personnelle.",
            TypeFichier::Archive => {
                "Archive : vérifiez si son contenu a déjà été extrait ailleurs."
            }
            TypeFichier::ImageDisque => {
                "Image disque : installateur souvent retéléchargeable, ou disque de machine \
                 virtuelle encore utilisé."
            }
            TypeFichier::Paquet => "Paquet ou installateur : souvent retéléchargeable.",
            TypeFichier::BaseDeDonnees => {
                "Base de données ou sauvegarde : vérifiez qu'elle n'est plus utile."
            }
            TypeFichier::Document => "Document : souvent personnel.",
            TypeFichier::Autre => "Type non reconnu.",
        }
    }

    fn coloration(&self, c: Coloration) -> &'static str {
        match c {
            Coloration::Risque => "par risque",
            Coloration::Contenu => "par contenu",
            Coloration::Age => "par ancienneté",
        }
    }
    fn contenu(&self, c: Contenu) -> &'static str {
        match c {
            Contenu::Medias => "Vidéos, audio, images",
            Contenu::Archives => "Archives, ISO, paquets",
            Contenu::Documents => "Documents",
            Contenu::Bases => "Bases",
            Contenu::Regenerable => "Caches et dev régénérable",
            Contenu::OutilsApplis => "Outils et applis",
            Contenu::Corbeille => "Corbeille",
            Contenu::Melange => "Mélangé",
        }
    }
    fn contenu_court(&self, c: Contenu) -> &'static str {
        match c {
            Contenu::Medias => "Médias",
            Contenu::Archives => "Archives",
            Contenu::Documents => "Docs",
            Contenu::Bases => "Bases",
            Contenu::Regenerable => "Régénérable",
            Contenu::OutilsApplis => "Applis",
            Contenu::Corbeille => "Corbeille",
            Contenu::Melange => "Mélangé",
        }
    }
    fn n_autres(&self, n: usize) -> String {
        format!("{n} autres")
    }
    fn couleur(&self) -> &'static str {
        "Couleur :"
    }
    fn melange_en_tete(&self, nom: &str, part: u64) -> String {
        format!(" · mélangé (en tête : {nom}, {part} %)")
    }
    fn contenu_non_detaille(&self) -> &'static str {
        " · contenu non détaillé"
    }

    fn usage(&self, u: Usage) -> &'static str {
        match u {
            Usage::Caches => "Caches",
            Usage::DevRegenerable => "Dev régénérable",
            Usage::Corbeille => "Corbeille",
            Usage::OutilsDev => "Outils de dev",
            Usage::DonneesApplis => "Données d'applis",
        }
    }
    fn usage_court(&self, u: Usage) -> &'static str {
        match u {
            Usage::Caches => "Caches",
            Usage::DevRegenerable => "Dev régén.",
            Usage::Corbeille => "Corbeille",
            Usage::OutilsDev => "Outils dev",
            Usage::DonneesApplis => "Applis",
        }
    }
    fn usage_onglet(&self, u: Usage) -> &'static str {
        match u {
            Usage::Caches => "onglet 4 Caches",
            Usage::DevRegenerable | Usage::OutilsDev => "onglet 5 Dev",
            Usage::Corbeille => "touche c",
            Usage::DonneesApplis => "onglet 9 Applis",
        }
    }
    fn img_disque_court(&self) -> &'static str {
        "Img disque"
    }
    fn bases_court(&self) -> &'static str {
        "Bases"
    }
    fn repartition(&self) -> &'static str {
        "Répartition"
    }
    fn touche_g(&self) -> &'static str {
        " : touche g"
    }
    fn par_type(&self, usage: &str) -> String {
        format!("{usage} ; par type :")
    }
    fn autres_parts(&self, n: usize, taille: &str) -> String {
        format!("+ {n} autre{} : {taille}", if n > 1 { "s" } else { "" })
    }
    fn n_dossiers(&self, n: u64) -> String {
        format!(
            "{} dossier{}",
            crate::format::nombre(n),
            if n > 1 { "s" } else { "" }
        )
    }
    fn repartition_reconnu(&self) -> &'static str {
        "Ce dossier est reconnu en entier : son contenu est réparti par type de fichier \
         (d'après l'extension)."
    }
    fn repartition_explication(&self) -> &'static str {
        "Ce que jdd reconnaît par son usage (caches, Dev, corbeille, données d'applis) \
         d'abord ; le reste par type de fichier (d'après l'extension). La place des dossiers \
         eux-mêmes compte dans « Autres »."
    }
    fn aide_fenetre_defilante(&self) -> &'static str {
        "↑↓ molette · Échap fermer"
    }
    fn pas_de_repartition_petit(&self) -> &'static str {
        "Pas de répartition pour un dossier de moins de 1 Mo."
    }
    fn repartition_inconnue(&self) -> &'static str {
        "Répartition inconnue : relancez un scan complet (r) pour la calculer."
    }
}

impl TextesExplorateur for Anglais {
    fn tri(&self, tri: Tri) -> &'static str {
        match tri {
            Tri::Taille => "size",
            Tri::Nom => "name",
            Tri::Fichiers => "files",
            Tri::Recent => "recent",
        }
    }
    fn partitions(&self) -> &'static str {
        "Partitions"
    }
    fn petits_fichiers(&self, n: u64) -> String {
        format!("({n} small file{})", if n == 1 { "" } else { "s" })
    }
    fn lecture_index_impossible(&self, erreur: &str) -> String {
        format!("Cannot read the index: {erreur}")
    }
    fn exclusion_etiquette(&self, e: Exclusion) -> &'static str {
        match e {
            Exclusion::Exclu => "⊘ excluded",
            Exclusion::AExclure => "⊘ to skip",
            Exclusion::AScanner => "⊘ to scan",
            Exclusion::Instantane => "⊘ snapshot",
        }
    }
    fn exclusion_phrase(&self, e: Exclusion) -> &'static str {
        match e {
            Exclusion::Exclu => {
                "⊘ Excluded from scans (Settings): its content is neither read nor counted. \
                 To scan it again: e, or the Settings window (,), then r."
            }
            Exclusion::AExclure => {
                "⊘ Will be excluded at the next scan: its content will leave the index (r, or R \
                 on the parent folder, to do it now; e to undo)."
            }
            Exclusion::AScanner => {
                "⊘ No longer excluded: its content will be read at the next scan (r), or right \
                 now with R."
            }
            Exclusion::Instantane => {
                "⊘ btrfs or ZFS snapshot: not read, its data is already counted in the original \
                 files. Manage it with the tool that created it (snapper, Timeshift, btrfs \
                 subvolume delete); jdd does not touch it."
            }
        }
    }
    fn dossier_exclu_non_lu(&self) -> &'static str {
        "Folder excluded from scans (Settings): its content was not read."
    }
    fn instantane_non_lu(&self) -> &'static str {
        "btrfs or ZFS snapshot: not read, its data is already counted in the original files."
    }
    fn dossier_vide(&self) -> &'static str {
        "Empty folder."
    }
    fn illisible(&self) -> &'static str {
        "⚠ unreadable"
    }
    fn bouton_epure(&self) -> &'static str {
        "[Simple]"
    }
    fn bouton_details(&self) -> &'static str {
        "[Details]"
    }
    fn colonne_nom(&self) -> &'static str {
        "Name"
    }
    fn colonne_taille(&self) -> &'static str {
        "Size"
    }
    fn colonne_fichiers(&self) -> &'static str {
        "Files"
    }
    fn colonne_recent(&self) -> &'static str {
        "Recent"
    }
    fn colonne_risque(&self) -> &'static str {
        "Risk"
    }
    fn tri_cache(&self, tri: &str) -> String {
        format!("sort: {tri} ▾")
    }
    fn titre_fiche(&self) -> &'static str {
        "Card"
    }
    fn rescanne_le(&self, quand: &str) -> String {
        format!("↻ Rescanned {quand}")
    }
    fn paquet_applis(&self) -> &'static str {
        "Uninstalled through tab 9 Apps, never by hand (S-13)."
    }
    fn part_de(&self, dossier: &str) -> String {
        format!("of \"{dossier}\"")
    }
    fn part_des_partitions(&self) -> &'static str {
        "of the scanned partitions"
    }
    fn taille_inconnue_exclu(&self) -> &'static str {
        "Size unknown: content not read."
    }
    fn champ(&self, champ: Champ) -> &'static str {
        match champ {
            Champ::Chemin => "Path",
            Champ::Taille => "Size",
            Champ::Part => "Share",
            Champ::Systeme => "File system",
            Champ::Apparente => "Apparent",
            Champ::Fichiers => "Files",
            Champ::Dossiers => "Folders",
            Champ::PlusRecent => "Most recent",
            Champ::Modifie => "Modified",
            Champ::Ouvert => "Opened",
            Champ::Liens => "Links",
        }
    }
    fn noms_pour_ce_fichier(&self, n: u64) -> String {
        format!("{n} names for this file")
    }
    fn contient_protege(&self, nom: &str) -> String {
        format!("■ Holds a protected item ({nom}): cannot go to the basket as a whole.")
    }
    fn partie_illisible(&self) -> &'static str {
        "⚠ Part of the content could not be read (permissions). To include it: \
         sudo jdd scan --privileged"
    }
    fn dans_le_panier(&self) -> &'static str {
        "[x] In the basket. Space to remove it."
    }
    fn partira_avec(&self, parent: &str) -> String {
        format!("[x] Will go with {parent}, in the basket.")
    }
    fn pas_de_panier(&self, raison: &str) -> String {
        format!("No basket: {raison}.")
    }
    fn espace_ajouter(&self) -> &'static str {
        "Space: add to the basket."
    }
    fn fait_partie_de(&self, nom: &str) -> String {
        format!("part of \"{nom}\"")
    }
    fn champ_regle(&self, champ: ChampRegle) -> &'static str {
        match champ {
            ChampRegle::Famille => "Family",
            ChampRegle::CEstQuoi => "What it is",
            ChampRegle::OnPerd => "You lose",
            ChampRegle::Recuperer => "Getting it back",
            ChampRegle::Methode => "Method",
            ChampRegle::FermerAvant => "Close first",
        }
    }
    fn date_inconnue(&self) -> &'static str {
        "at an unknown date"
    }
    fn phrase_partition(&self, type_fs: &str, fichiers: u64) -> String {
        format!(
            "{type_fs} partition: {} file{}. Enter to open it.",
            crate::format::nombre(fichiers),
            if fichiers == 1 { "" } else { "s" }
        )
    }
    fn phrase_dossier(&self, fichiers: u64, modifie: &str) -> String {
        format!(
            "Folder of {} file{}, modified {modifie}.",
            crate::format::nombre(fichiers),
            if fichiers == 1 { "" } else { "s" }
        )
    }
    fn phrase_fichier(&self, modifie: &str) -> String {
        format!("File modified {modifie}.")
    }
    fn phrase_petits_fichiers(&self) -> &'static str {
        "Files under 1 MB, counted together: the index does not keep them one by one."
    }
    fn dev_du_projet(&self, quoi: &str, projet: &str) -> String {
        format!("{quoi} of the project \"{projet}\"")
    }
    fn se_recree(&self, etapes: &str) -> String {
        format!("Recreated by: ↻ {etapes}")
    }
    fn dev_fait_partie(&self, parent: &str, quoi: &str, projet: &str) -> String {
        format!("part of \"{parent}\" ({quoi} of the project \"{projet}\")")
    }
    fn historique_git(&self, projet: &str) -> String {
        format!("git history of the project \"{projet}\"")
    }
    fn historique_git_explication(&self) -> &'static str {
        "Without it, the folder is no longer a git repository: commits, branches and local \
         settings are gone. To the basket only if everything is committed and pushed: it \
         can then be recovered with git clone."
    }
    fn fait_partie_historique_git(&self, projet: &str) -> String {
        format!("part of the git history of the project \"{projet}\"")
    }
    fn atime(&self, fiabilite: Fiabilite, date: &str) -> String {
        match fiabilite {
            Fiabilite::Exacte => date.to_string(),
            Fiabilite::AUnJourPres => format!("{date} (within a day)"),
            Fiabilite::Jamais => "unknown (partition mounted noatime)".to_string(),
            Fiabilite::Inconnue => format!("{date} (unreliable)"),
        }
    }

    fn ouverture_de(&self, nom: &str) -> String {
        format!("Opening \"{nom}\"…")
    }
    fn montre_dans_son_dossier(&self, nom: &str) -> String {
        format!("\"{nom}\" shown in its folder…")
    }
    fn nom_raison(&self, nom: &str, raison: &str) -> String {
        format!("\"{nom}\": {raison}.")
    }
    fn rien_n_a_pu_etre_ouvert(&self, raison: &str) -> String {
        format!("Nothing could be opened: {raison}.")
    }
    fn n_ouverts(&self, n: usize, quoi: &str) -> String {
        format!("{n} {quoi}.")
    }
    fn paquets_lecture(&self) -> &'static str {
        "Packages: reading the databases…"
    }
    fn contient_fichiers_de(&self, paquets: &str) -> String {
        format!("Contains files of: {paquets}")
    }
    fn paquet_de(&self, paquets: &str) -> String {
        format!("Package: {paquets}")
    }
    fn autres_a_ouvrir(&self, reste: usize) -> String {
        format!(" {reste} others: expand the group (→) and open them one by one.")
    }
    fn certains_non(&self, raison: &str) -> String {
        format!(" Some not: {raison}.")
    }
    fn pas_de_session_graphique(&self) -> &'static str {
        "no graphical session (SSH connection or console?): nothing can be opened"
    }
    fn n_existe_plus(&self) -> &'static str {
        "it no longer exists"
    }
    fn lien_symbolique(&self) -> &'static str {
        "it is a symbolic link: it is not opened"
    }
    fn programme_non_ouvert(&self) -> &'static str {
        "it is a program or a script: for safety it is not opened, only shown in its \
         folder (O)"
    }
    fn ni_fichier_ni_dossier(&self) -> &'static str {
        "it is neither a regular file nor a folder"
    }
    fn pas_de_parent(&self) -> &'static str {
        "it has no parent folder"
    }
    fn pas_un_jeu_steam(&self, id: &str) -> String {
        format!("\"{id}\" is not a Steam game number")
    }
    fn steam_sans_session(&self) -> &'static str {
        "no graphical session (SSH connection or console?): Steam cannot open"
    }
    fn aucun_programme_d_ouverture(&self) -> &'static str {
        "no program to open files (xdg-open, gio or kde-open)"
    }

    fn tri_gros(&self, tri: TriGros) -> &'static str {
        match tri {
            TriGros::Taille => "size",
            TriGros::Age => "age",
            TriGros::Nom => "name",
        }
    }
    fn seuil_taille(&self, i: usize) -> &'static str {
        ["all", "100 MB", "500 MB", "1 GB", "5 GB"]
            .get(i)
            .copied()
            .unwrap_or("?")
    }
    fn seuil_age(&self, i: usize) -> &'static str {
        ["all", "1 month", "6 months", "1 year", "2 years"]
            .get(i)
            .copied()
            .unwrap_or("?")
    }
    fn titre_gros_limite(&self, visibles: &str, limite: &str, taille: &str) -> String {
        format!(" Large files · {visibles} among the {limite} largest · {taille} ")
    }
    fn titre_gros(&self, visibles: &str, taille: &str) -> String {
        format!(" Large files · {visibles} · {taille} ")
    }
    fn colonnes_gros(&self) -> [&'static str; 5] {
        ["File", "Size", "Age", "Type", "Folder"]
    }
    fn aucun_fichier_filtre(&self) -> &'static str {
        "No file passes these filters."
    }
    fn type_tous(&self) -> &'static str {
        "All"
    }
    fn filtres_gros(&self) -> [[&'static str; 4]; 2] {
        [
            ["Type", "Size ≥", "Age ≥", "Sort"],
            ["Type", "≥", "Age", "Sort"],
        ]
    }
    fn dans(&self, dossier: &str) -> String {
        format!("In {dossier}")
    }
    fn modifie(&self, quand: &str) -> String {
        format!("Modified {quand}")
    }
    fn ouvert(&self, quand: &str) -> String {
        format!("Opened {quand}")
    }
    fn plusieurs_noms(&self, n: u64) -> String {
        format!(
            "⚠ This file has {n} names on the disk: deleting it here frees nothing while the \
             others exist."
        )
    }
    fn type_fichier(&self, t: TypeFichier) -> &'static str {
        match t {
            TypeFichier::Video => "Video",
            TypeFichier::Audio => "Audio",
            TypeFichier::Image => "Image",
            TypeFichier::Archive => "Archive",
            TypeFichier::ImageDisque => "Disk image",
            TypeFichier::Paquet => "Package",
            TypeFichier::BaseDeDonnees => "Database",
            TypeFichier::Document => "Document",
            TypeFichier::Autre => "Other",
        }
    }
    fn types_fichier(&self, t: TypeFichier) -> &'static str {
        match t {
            TypeFichier::Video => "Videos",
            TypeFichier::Audio => "Audio",
            TypeFichier::Image => "Images",
            TypeFichier::Archive => "Archives",
            TypeFichier::ImageDisque => "Disk images",
            TypeFichier::Paquet => "Packages",
            TypeFichier::BaseDeDonnees => "Databases",
            TypeFichier::Document => "Documents",
            TypeFichier::Autre => "Others",
        }
    }
    fn type_explication(&self, t: TypeFichier) -> &'static str {
        match t {
            TypeFichier::Video => "Video: often personal, sometimes downloadable again.",
            TypeFichier::Audio => "Audio file.",
            TypeFichier::Image => "Image or photo: often personal.",
            TypeFichier::Archive => {
                "Archive: check whether its content was already extracted elsewhere."
            }
            TypeFichier::ImageDisque => {
                "Disk image: often an installer you can download again, or the disk of a \
                 virtual machine still in use."
            }
            TypeFichier::Paquet => "Package or installer: often downloadable again.",
            TypeFichier::BaseDeDonnees => "Database or backup: check that it is no longer needed.",
            TypeFichier::Document => "Document: often personal.",
            TypeFichier::Autre => "Unrecognised type.",
        }
    }

    fn coloration(&self, c: Coloration) -> &'static str {
        match c {
            Coloration::Risque => "by risk",
            Coloration::Contenu => "by content",
            Coloration::Age => "by age",
        }
    }
    fn contenu(&self, c: Contenu) -> &'static str {
        match c {
            Contenu::Medias => "Videos, audio, images",
            Contenu::Archives => "Archives, ISO, packages",
            Contenu::Documents => "Documents",
            Contenu::Bases => "Databases",
            Contenu::Regenerable => "Caches and regenerable dev",
            Contenu::OutilsApplis => "Tools and apps",
            Contenu::Corbeille => "Trash",
            Contenu::Melange => "Mixed",
        }
    }
    fn contenu_court(&self, c: Contenu) -> &'static str {
        match c {
            Contenu::Medias => "Media",
            Contenu::Archives => "Archives",
            Contenu::Documents => "Docs",
            Contenu::Bases => "Databases",
            Contenu::Regenerable => "Regenerable",
            Contenu::OutilsApplis => "Apps",
            Contenu::Corbeille => "Trash",
            Contenu::Melange => "Mixed",
        }
    }
    fn n_autres(&self, n: usize) -> String {
        format!("{n} others")
    }
    fn couleur(&self) -> &'static str {
        "Colour:"
    }
    fn melange_en_tete(&self, nom: &str, part: u64) -> String {
        format!(" · mixed (mostly: {nom}, {part}%)")
    }
    fn contenu_non_detaille(&self) -> &'static str {
        " · content not detailed"
    }

    fn usage(&self, u: Usage) -> &'static str {
        match u {
            Usage::Caches => "Caches",
            Usage::DevRegenerable => "Regenerable dev",
            Usage::Corbeille => "Trash",
            Usage::OutilsDev => "Dev tools",
            Usage::DonneesApplis => "App data",
        }
    }
    fn usage_court(&self, u: Usage) -> &'static str {
        match u {
            Usage::Caches => "Caches",
            Usage::DevRegenerable => "Dev regen.",
            Usage::Corbeille => "Trash",
            Usage::OutilsDev => "Dev tools",
            Usage::DonneesApplis => "Apps",
        }
    }
    fn usage_onglet(&self, u: Usage) -> &'static str {
        match u {
            Usage::Caches => "tab 4 Caches",
            Usage::DevRegenerable | Usage::OutilsDev => "tab 5 Dev",
            Usage::Corbeille => "key c",
            Usage::DonneesApplis => "tab 9 Apps",
        }
    }
    fn img_disque_court(&self) -> &'static str {
        "Disk img"
    }
    fn bases_court(&self) -> &'static str {
        "Databases"
    }
    fn repartition(&self) -> &'static str {
        "Breakdown"
    }
    fn touche_g(&self) -> &'static str {
        ": key g"
    }
    fn par_type(&self, usage: &str) -> String {
        format!("{usage}; by type:")
    }
    fn autres_parts(&self, n: usize, taille: &str) -> String {
        format!("+ {n} other{}: {taille}", if n == 1 { "" } else { "s" })
    }
    fn n_dossiers(&self, n: u64) -> String {
        format!(
            "{} folder{}",
            crate::format::nombre(n),
            if n == 1 { "" } else { "s" }
        )
    }
    fn repartition_reconnu(&self) -> &'static str {
        "This folder is recognised as a whole: its content is broken down by file type \
         (from the extension)."
    }
    fn repartition_explication(&self) -> &'static str {
        "What jdd recognises by its use (caches, Dev, trash, app data) first; the rest by \
         file type (from the extension). The space of the folders themselves counts in \
         \"Others\"."
    }
    fn aide_fenetre_defilante(&self) -> &'static str {
        "↑↓ wheel · Esc close"
    }
    fn pas_de_repartition_petit(&self) -> &'static str {
        "No breakdown for a folder under 1 MB."
    }
    fn repartition_inconnue(&self) -> &'static str {
        "Breakdown unknown: run a full scan (r) to compute it."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn les_etiquettes_de_fiche_tiennent_dans_leur_colonne() {
        let champs = [
            Champ::Chemin,
            Champ::Taille,
            Champ::Part,
            Champ::Systeme,
            Champ::Apparente,
            Champ::Fichiers,
            Champ::Dossiers,
            Champ::PlusRecent,
            Champ::Modifie,
            Champ::Ouvert,
            Champ::Liens,
        ];
        for champ in champs {
            for texte in [Francais.champ(champ), Anglais.champ(champ)] {
                assert!(texte.width() <= 12, "« {texte} » trop long");
            }
        }
    }

    #[test]
    fn les_libelles_courts_de_la_repartition_tiennent_en_dix_colonnes() {
        for u in Usage::TOUS {
            for texte in [Francais.usage_court(u), Anglais.usage_court(u)] {
                assert!(texte.width() <= 10, "« {texte} » trop long");
            }
        }
        for texte in [Anglais.img_disque_court(), Anglais.bases_court()] {
            assert!(texte.width() <= 10, "« {texte} » trop long");
        }
    }

    #[test]
    fn l_etiquette_d_exclusion_tient_en_onze_colonnes() {
        for e in [Exclusion::Exclu, Exclusion::AExclure, Exclusion::AScanner] {
            for texte in [
                Francais.exclusion_etiquette(e),
                Anglais.exclusion_etiquette(e),
            ] {
                assert!(texte.width() <= 11, "« {texte} » trop long");
            }
        }
    }
}

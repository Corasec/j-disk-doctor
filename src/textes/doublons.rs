//! Les textes de l'onglet Doublons (E9-7) : accueil, recherches et leur
//! avancement, liste des groupes, fiches, fenêtres « petits fichiers » et
//! « ce que perdrait ce dossier », messages ; pourquoi un exemplaire est
//! gardé, et pourquoi une copie reste en place avant la corbeille.

use super::{Anglais, Francais};
use crate::doublons::Raison;
use crate::doublons::images::Ecart;
use crate::doublons::petits::Saute;
use crate::doublons::presque::Etat;

fn s_fr(n: u64) -> &'static str {
    if n > 1 { "s" } else { "" }
}

fn s_en(n: u64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Les textes de l'onglet Doublons.
pub trait TextesDoublons {
    // --- Accueil et fenêtre des petits fichiers ---------------------------
    fn titre_doublons(&self) -> &'static str;
    /// Les paragraphes de l'accueil : (texte, discret ?).
    fn accueil_doublons(&self) -> [(&'static str, bool); 6];
    fn bouton_images_similaires(&self) -> &'static str;
    fn bouton_chercher_doublons(&self) -> &'static str;
    fn bouton_doublons_court(&self) -> &'static str;
    fn bouton_relancer(&self) -> &'static str;
    fn bouton_tout_au_panier(&self) -> (&'static str, &'static str);
    fn bouton_tout_retirer(&self) -> (&'static str, &'static str);
    fn bouton_lancer(&self) -> &'static str;
    fn petits_question(&self) -> &'static str;
    fn petits_explication(&self, racine: &str) -> String;
    fn petits_pas_relus(&self) -> &'static str;

    // --- Pendant les recherches ----------------------------------------
    fn recherche_petits_en_cours(&self) -> &'static str;
    fn relecture_petits(
        &self,
        dossiers: &str,
        n_d: u64,
        fichiers: &str,
        n_f: u64,
        duree: &str,
    ) -> String;
    fn comparaison_petits(
        &self,
        faits: &str,
        n: u64,
        total: &str,
        lus: &str,
        duree: &str,
    ) -> String;
    fn seulement_lus_echap(&self) -> &'static str;
    fn recherche_images_en_cours(&self) -> &'static str;
    fn images_analysees(&self, faites: &str, total: &str, duree: &str) -> String;
    fn images_decodees(&self, decodees: &str, n: u64) -> String;
    fn recherche_doublons_en_cours(&self) -> &'static str;
    fn fichiers_examines(&self, faits: &str, total: &str, d_faits: &str, d_total: &str) -> String;
    fn lus_groupes_trouves(&self, lus: &str, groupes: &str, n: u64, duree: &str) -> String;
    fn paires_comparees(&self, mesurees: &str, n_m: u64, trouvees: &str, n_t: u64) -> String;

    // --- Liste ---------------------------------------------------------------
    fn resultats_partiels(&self) -> &'static str;
    fn n_presque_identiques(&self, n: u64) -> String;
    fn n_images_similaires(&self, n: u64) -> String;
    fn n_groupes(&self, nombre: &str, n: u64) -> String;
    fn recuperables(&self, taille: &str) -> String;
    fn n_groupes_petits(&self, n: u64, taille: &str) -> String;
    fn n_groupes_images(&self, n: u64) -> String;
    fn aucun_doublon(&self) -> &'static str;
    fn gain(&self, taille: &str) -> String;
    // --- Blocs partagés (copies « reflink », D-105) ---------------------------
    /// Dans la liste, à la place du gain : rien à libérer.
    fn gain_partage(&self) -> &'static str;
    /// Fiche : part de la place commune avec ce qui reste (★ ou l'autre
    /// dossier).
    fn partage_commun(&self, taille: &str, avec_dossier: bool) -> String;
    fn partage_incertain(&self) -> &'static str;
    /// APFS (macOS) : on sait combien est partagé, pas avec quoi.
    fn partage_commun_apfs(&self, taille: &str) -> String;
    fn partage_incertain_apfs(&self) -> &'static str;
    fn partage_non_verifiable(&self) -> &'static str;
    fn copie_ajoutee_partagee(&self, nom: &str, apfs: bool) -> String;
    fn copies_toutes_partagees(&self, apfs: bool) -> &'static str;
    fn copies_partagees_laissees(&self, n: usize) -> String;
    fn section_presque(&self, n: usize) -> String;
    fn section_petits(&self, n: usize) -> String;
    fn section_images(&self, n: usize) -> String;
    fn pourcent_commun(&self, pourcentage: &str) -> String;
    fn perd(&self, taille: &str) -> String;

    // --- Fiches --------------------------------------------------------------
    fn fiche_avant_recherche(&self) -> &'static str;
    fn protegee_gardee(&self) -> &'static str;
    fn modifie_le(&self, date: &str) -> String;
    fn modifiee_le(&self, date: &str) -> String;
    fn dossiers_identiques(
        &self,
        n: usize,
        taille: &str,
        fichiers: u64,
        sous_dossiers: u64,
    ) -> String;
    fn copies_de(&self, n: usize, taille: &str) -> String;
    fn garde(&self) -> &'static str;
    fn gardee(&self) -> &'static str;
    fn raison_garde(&self, raison: Raison) -> &'static str;
    fn a_supprimer(&self, n: usize) -> String;
    fn verification_dossier(&self) -> &'static str;
    fn verification_copie(&self) -> &'static str;
    fn verifier_groupe(&self) -> &'static str;
    fn images_similaires_gain(&self, n: usize, taille: &str) -> String;
    fn a_verifier_ressemblent(&self) -> &'static str;
    fn proposees(&self, n: usize) -> String;
    fn ressemble_a(&self, mesures: &str, pourcentage: &str) -> String;
    fn regardez_les_avant(&self) -> &'static str;
    fn image_redecodee(&self) -> &'static str;
    fn images_similaires(&self) -> &'static str;
    fn images_examinees(&self, examinees: &str, n: u64, groupes: &str, n_g: u64) -> String;
    fn recherche_annulee(&self) -> &'static str;
    fn non_examinees(&self) -> &'static str;
    fn format_non_decode(&self, n: &str, sorte: &str) -> String;
    fn ecartees(&self) -> &'static str;
    fn ecart_image(&self, ecart: Ecart) -> &'static str;
    fn seuil_images(&self) -> &'static str;
    fn petits_fichiers_en_double(&self) -> &'static str;
    fn petits_relus(&self, racine: &str, n_d: u64, n_f: u64, n_g: u64) -> String;
    fn dossiers_non_relus(&self) -> &'static str;
    fn saute(&self, saute: Saute) -> &'static str;
    fn petits_session(&self) -> &'static str;
    fn modifie_marque(&self) -> &'static str;
    fn perdrait(&self, nombre: &str, n: u64, taille: &str) -> String;
    fn serait_perdu(&self, nombre: &str, n: u64, taille: &str) -> String;
    fn contenu_en_commun(&self, pourcentage: &str) -> String;
    fn presque_a_vous_de_choisir(&self) -> &'static str;
    fn depliez_pour_choisir(&self) -> &'static str;
    /// Le libellé d'une catégorie de fichiers, sur 10 colonnes.
    fn etat_fichier(&self, etat: Etat) -> &'static str;
    fn abreviation_fichiers(&self) -> &'static str;
    fn n_autres_liste(&self, n: &str) -> String;
    fn autres_fichiers_dans(&self, autre: &str) -> String;
    fn raccourcis_version(&self) -> &'static str;
    fn perdus_entete(&self, dossier: &str, nombre: &str, n: u64, taille: &str) -> String;
    fn perdus_absents_de(&self, autre: &str) -> String;
    fn perdus_lignes(&self, debut: usize, fin: usize, total: usize) -> String;

    // --- Messages ------------------------------------------------------------
    fn home_inconnu_recherche(&self) -> &'static str;
    fn petits_annulee(&self) -> &'static str;
    fn petits_termine(
        &self,
        groupes: &str,
        n: u64,
        gain: &str,
        fichiers: &str,
        n_f: u64,
        duree: &str,
    ) -> String;
    fn petits_impossible(&self, erreur: &str) -> String;
    fn images_annulee(&self) -> &'static str;
    fn images_termine(&self, groupes: &str, n: u64, examinees: &str, n_e: u64) -> String;
    fn images_non_examinees(&self, n: &str, nombre: u64, sortes: &str) -> String;
    fn images_a_verifier(&self) -> &'static str;
    fn images_impossible(&self, erreur: &str) -> String;
    fn doublons_annulee(&self) -> &'static str;
    fn doublons_termine(&self, groupes: usize, paires: usize) -> String;
    fn doublons_impossible(&self, erreur: &str) -> String;
    fn recherche_arretee(&self) -> &'static str;
    fn c_est_l_exemplaire_image(&self) -> &'static str;
    fn c_est_l_exemplaire_copie(&self) -> &'static str;
    fn image_protegee(&self) -> &'static str;
    fn copie_protegee(&self) -> &'static str;
    fn image_retiree(&self, nom: &str) -> String;
    fn image_ajoutee(&self, nom: &str) -> String;
    fn copie_ajoutee(&self, nom: &str) -> String;
    fn garde_dans_le_panier(&self) -> &'static str;
    fn garde_dans_le_panier_court(&self) -> &'static str;
    fn deja_dans_le_panier(&self, nom: &str) -> String;
    fn images_retirees(&self) -> &'static str;
    fn copies_retirees(&self) -> &'static str;
    fn toutes_copies_retirees(&self) -> &'static str;
    fn images_ajoutees(&self, n: usize, refus: Option<&str>) -> String;
    fn copies_ajoutees(&self, n: usize, refus: Option<&str>) -> String;
    fn copies_ajoutees_tout(&self, n: usize, taille: &str, refusees: usize) -> String;
    fn exemplaire_change(&self) -> &'static str;
    /// `o` : ce qui a été ouvert, après le nombre.
    fn images_ouvertes(&self) -> &'static str;
    fn dossiers_ouverts(&self) -> &'static str;
    fn copies_ouvertes(&self) -> &'static str;
    fn presque_depliez(&self) -> &'static str;
    fn version_ajoutee(
        &self,
        nom: &str,
        perdus: &str,
        n: usize,
        taille: &str,
        autre: &str,
    ) -> String;
    fn pas_les_deux_versions(&self, autre: &str) -> String;

    // --- Vérification avant la corbeille -------------------------------------
    fn copie_n_existe_plus(&self) -> &'static str;
    fn copie_relecture(&self, erreur: &str) -> String;
    fn garde_n_existe_plus(&self) -> &'static str;
    fn garde_autre_taille(&self) -> &'static str;
    fn garde_a_change(&self, erreur: &str) -> String;
    fn contenu_plus_identique(&self) -> &'static str;
    fn copie_plus_le_dossier(&self) -> &'static str;
    fn garde_remplace(&self) -> &'static str;
    fn arborescence_illisible(&self, erreur: &str) -> String;
    fn arborescence_differente(&self) -> &'static str;
    fn fichier_illisible(&self, fichier: &str, erreur: &str) -> String;
    fn plus_identique_dans_garde(&self, fichier: &str) -> String;
    fn image_n_existe_plus(&self) -> &'static str;
    fn image_plus_comparable(&self, raison: &str) -> String;
    fn garde_plus_comparable(&self, raison: &str) -> String;
    fn ne_ressemble_plus(&self) -> &'static str;
    fn plus_le_dossier_trouve(&self) -> &'static str;
    fn autre_version_remplacee(&self) -> &'static str;
    fn apparu_ou_change(&self, fichier: &str) -> String;
    fn plus_dans_l_autre_version(&self, fichier: &str) -> String;
    fn plus_identique_dans_l_autre(&self, fichier: &str) -> String;
    /// --- Pourquoi un fichier n'a pas pu être comparé ---
    fn fichier_special(&self) -> &'static str;
    fn plus_le_meme_fichier(&self) -> &'static str;
    fn change_depuis_le_scan(&self) -> &'static str;
    fn pas_un_dossier_doublon(&self) -> &'static str;
    fn fichier_a_change(&self) -> &'static str;
    /// Raison interne d'une lecture arrêtée par Échap.
    fn lecture_annulee(&self) -> &'static str;
}

impl TextesDoublons for Francais {
    fn titre_doublons(&self) -> &'static str {
        "Doublons"
    }
    fn accueil_doublons(&self) -> [(&'static str, bool); 6] {
        [
            (
                "Chercher les fichiers au contenu identique, parmi ceux de l'index (1 Mo et \
                 plus), puis les dossiers identiques ou presque identiques de 10 Mo et plus.",
                false,
            ),
            (
                "Les fichiers sont seulement lus : rien n'est modifié. Les outils installés, les \
                 dépôts git et les caches ne sont pas examinés : leurs copies sont voulues.",
                true,
            ),
            (
                "Images similaires (i) : la même photo redimensionnée, recompressée ou convertie.",
                false,
            ),
            (
                "Plus longue la première fois (chaque image est décodée), puis rapide.",
                true,
            ),
            (
                "Petits fichiers en double (f) : de 16 Ko à 1 Mo, hors de l'index.",
                false,
            ),
            (
                "Relit le dossier personnel : plusieurs minutes parfois. Jamais automatique.",
                true,
            ),
        ]
    }
    fn bouton_images_similaires(&self) -> &'static str {
        "Images similaires"
    }
    fn bouton_chercher_doublons(&self) -> &'static str {
        "Chercher les doublons"
    }
    fn bouton_doublons_court(&self) -> &'static str {
        "Doublons"
    }
    fn bouton_relancer(&self) -> &'static str {
        "Relancer"
    }
    fn bouton_tout_au_panier(&self) -> (&'static str, &'static str) {
        ("Tout au panier", "Tout au panier")
    }
    fn bouton_tout_retirer(&self) -> (&'static str, &'static str) {
        ("Tout retirer du panier", "Tout retirer")
    }
    fn bouton_lancer(&self) -> &'static str {
        "Lancer"
    }
    fn petits_question(&self) -> &'static str {
        "Chercher aussi les petits fichiers en double ?"
    }
    fn petits_explication(&self, racine: &str) -> String {
        format!(
            "L'index ne garde que les fichiers de 1 Mo et plus. Pour comparer ceux de 16 Ko à \
             1 Mo, il faut relire tout le dossier {racine} : cela peut prendre plusieurs \
             minutes. Échap arrête la recherche."
        )
    }
    fn petits_pas_relus(&self) -> &'static str {
        "Fichiers seulement lus, rien n'est modifié. Pas relus : dossiers cachés, projets et \
         dépôts git, outils (node_modules…), caches, vos exclusions, autres disques. Résultats \
         pour cette session seulement."
    }

    fn recherche_petits_en_cours(&self) -> &'static str {
        "Recherche des petits fichiers en double…"
    }
    fn relecture_petits(
        &self,
        dossiers: &str,
        n_d: u64,
        fichiers: &str,
        n_f: u64,
        duree: &str,
    ) -> String {
        format!(
            "Relecture : {dossiers} dossier{} · {fichiers} fichier{} de 16 Ko à 1 Mo · {duree}",
            s_fr(n_d),
            s_fr(n_f)
        )
    }
    fn comparaison_petits(
        &self,
        faits: &str,
        n: u64,
        total: &str,
        lus: &str,
        duree: &str,
    ) -> String {
        format!(
            "Comparaison : {faits} fichier{} sur {total} · {lus} lus · {duree}",
            s_fr(n)
        )
    }
    fn seulement_lus_echap(&self) -> &'static str {
        "Fichiers seulement lus. Échap arrête : les groupes déjà trouvés restent."
    }
    fn recherche_images_en_cours(&self) -> &'static str {
        "Recherche des images similaires…"
    }
    fn images_analysees(&self, faites: &str, total: &str, duree: &str) -> String {
        format!("Images : {faites} analysées sur {total} · {duree}")
    }
    fn images_decodees(&self, decodees: &str, n: u64) -> String {
        format!(
            "{decodees} décodée{} ; les autres viennent de la mémoire des empreintes.",
            s_fr(n)
        )
    }
    fn recherche_doublons_en_cours(&self) -> &'static str {
        "Recherche des doublons…"
    }
    fn fichiers_examines(&self, faits: &str, total: &str, d_faits: &str, d_total: &str) -> String {
        format!("Fichiers : {faits} examinés sur {total} · dossiers : {d_faits} sur {d_total}")
    }
    fn lus_groupes_trouves(&self, lus: &str, groupes: &str, n: u64, duree: &str) -> String {
        let s = s_fr(n);
        format!("{lus} lus · {groupes} groupe{s} trouvé{s} · {duree}")
    }
    fn paires_comparees(&self, mesurees: &str, n_m: u64, trouvees: &str, n_t: u64) -> String {
        let (s, t) = (s_fr(n_m), s_fr(n_t));
        format!(
            "Dossiers presque identiques : {mesurees} paire{s} comparée{s}, {trouvees} retenue{t}"
        )
    }

    fn resultats_partiels(&self) -> &'static str {
        " (recherche annulée : résultats partiels)"
    }
    fn n_presque_identiques(&self, n: u64) -> String {
        format!(" · {n} presque identique{}", s_fr(n))
    }
    fn n_images_similaires(&self, n: u64) -> String {
        let s = s_fr(n);
        format!(" · {n} image{s} similaire{s}")
    }
    fn n_groupes(&self, nombre: &str, n: u64) -> String {
        format!("{nombre} groupe{}", s_fr(n))
    }
    fn recuperables(&self, taille: &str) -> String {
        format!("{taille} récupérables")
    }
    fn n_groupes_petits(&self, n: u64, taille: &str) -> String {
        format!("{n} groupe{} de petits fichiers · {taille}", s_fr(n))
    }
    fn n_groupes_images(&self, n: u64) -> String {
        format!("{n} groupe{} d'images similaires", s_fr(n))
    }
    fn aucun_doublon(&self) -> &'static str {
        "Aucun doublon trouvé dans vos fichiers."
    }
    fn gain(&self, taille: &str) -> String {
        format!("gain {taille}")
    }
    fn gain_partage(&self) -> &'static str {
        "partagé, gain 0"
    }
    fn partage_commun(&self, taille: &str, avec_dossier: bool) -> String {
        let avec = if avec_dossier {
            "l'autre dossier"
        } else {
            "l'exemplaire gardé ★"
        };
        format!("▲ {taille} partagés avec {avec} (copie « reflink ») : ne seront pas libérés.")
    }
    fn partage_incertain(&self) -> &'static str {
        "▲ Une partie des blocs est partagée ailleurs (instantané, autre copie) : \
         le gain peut être moindre."
    }
    fn partage_commun_apfs(&self, taille: &str) -> String {
        format!(
            "▲ {taille} partagés avec un clone APFS (autre copie, instantané…) : ne seront pas libérés."
        )
    }
    fn partage_incertain_apfs(&self) -> &'static str {
        "▲ Plusieurs de ces copies partagent des blocs, peut-être entre elles : le gain peut \
         être plus grand."
    }
    fn partage_non_verifiable(&self) -> &'static str {
        "Partage des blocs non vérifiable sur ce système de fichiers (ZFS…) : \
         le gain peut être moindre."
    }
    fn copie_ajoutee_partagee(&self, nom: &str, apfs: bool) -> String {
        if apfs {
            format!(
                "« {nom} » ajouté au panier, mais tous ses blocs sont partagés (clone APFS) : \
                 sa suppression seule ne libère rien."
            )
        } else {
            format!(
                "« {nom} » ajouté au panier, mais il partage ses blocs avec l'exemplaire ★ : \
                 sa suppression ne libère rien."
            )
        }
    }
    fn copies_toutes_partagees(&self, apfs: bool) -> &'static str {
        if apfs {
            "Ces copies sont des clones APFS : les supprimer une à une ne libère rien. \
             Espace sur une copie pour l'ajouter quand même."
        } else {
            "Ces copies partagent leurs blocs avec l'exemplaire ★ : les supprimer ne libère \
             rien. Espace sur une copie pour l'ajouter quand même."
        }
    }
    fn copies_partagees_laissees(&self, n: usize) -> String {
        let s = s_fr(n as u64);
        format!(" {n} copie{s} partagée{s} laissée{s} (rien à libérer).")
    }
    fn section_presque(&self, n: usize) -> String {
        format!(" ── Dossiers presque identiques ({n}) · 10 Mo et plus ")
    }
    fn section_petits(&self, n: usize) -> String {
        format!(" ── Petits fichiers en double ({n}) · 16 Ko à 1 Mo ")
    }
    fn section_images(&self, n: usize) -> String {
        format!(" ── Images similaires ({n}) · à vérifier ")
    }
    fn pourcent_commun(&self, pourcentage: &str) -> String {
        format!("{pourcentage} commun")
    }
    fn perd(&self, taille: &str) -> String {
        format!("perd {taille}")
    }

    fn fiche_avant_recherche(&self) -> &'static str {
        "Après la recherche, la fiche montre chaque groupe : l'exemplaire gardé (★), les copies \
         à supprimer et le gain."
    }
    fn protegee_gardee(&self) -> &'static str {
        "(protégée : gardée aussi)"
    }
    fn modifie_le(&self, date: &str) -> String {
        format!("modifié {date}")
    }
    fn modifiee_le(&self, date: &str) -> String {
        format!("modifiée {date}")
    }
    fn dossiers_identiques(
        &self,
        n: usize,
        taille: &str,
        fichiers: u64,
        sous_dossiers: u64,
    ) -> String {
        format!(
            "{n} dossiers identiques de {taille} ({} fichier{}, {} sous-dossier{})",
            crate::format::nombre(fichiers),
            s_fr(fichiers),
            crate::format::nombre(sous_dossiers),
            s_fr(sous_dossiers)
        )
    }
    fn copies_de(&self, n: usize, taille: &str) -> String {
        format!("{n} copies de {taille}")
    }
    fn garde(&self) -> &'static str {
        "★ gardé : "
    }
    fn gardee(&self) -> &'static str {
        "★ gardée : "
    }
    fn raison_garde(&self, raison: Raison) -> &'static str {
        match raison {
            Raison::Protegee => "il est dans un emplacement protégé",
            Raison::Reference => "il est rangé dans un dossier de référence",
            Raison::AutresDePassage => {
                "les autres sont dans des dossiers de passage (Téléchargements, temporaires)"
            }
            Raison::CheminCourt => "son chemin est le plus court",
            Raison::PlusAncien => "c'est le plus ancien, sans doute l'original",
            Raison::Premier => "rien ne distingue les copies",
            Raison::Choisi => "vous l'avez choisi",
            Raison::MeilleureResolution => "c'est la meilleure résolution (le plus de pixels)",
            Raison::MoinsCompressee => {
                "à résolution égale, c'est le fichier le plus lourd, donc le moins compressé"
            }
        }
    }
    fn a_supprimer(&self, n: usize) -> String {
        format!("À supprimer ({n}) :")
    }
    fn verification_dossier(&self) -> &'static str {
        "Arborescence et contenu identiques, petits fichiers compris. Avant la corbeille, chaque \
         fichier est encore comparé octet par octet à l'exemplaire ★."
    }
    fn verification_copie(&self) -> &'static str {
        "Avant la corbeille, chaque copie est encore comparée octet par octet à l'exemplaire ★."
    }
    fn verifier_groupe(&self) -> &'static str {
        "Vérifier : o sur le groupe ouvre toutes les copies ; dépliez (→) pour en ouvrir une \
         seule (o) ou voir son dossier (O). Entrée sur une copie : la garder à la place. \
         Espace : panier. d : dates."
    }
    fn images_similaires_gain(&self, n: usize, taille: &str) -> String {
        format!("{n} images similaires · gain {taille}")
    }
    fn a_verifier_ressemblent(&self) -> &'static str {
        "▲ À vérifier : elles se ressemblent, sans être identiques."
    }
    fn proposees(&self, n: usize) -> String {
        format!("Proposées ({n}) :")
    }
    fn ressemble_a(&self, mesures: &str, pourcentage: &str) -> String {
        format!("{mesures} · ressemble à {pourcentage}")
    }
    fn regardez_les_avant(&self) -> &'static str {
        "Regardez-les avant : o sur le groupe ouvre toutes les images (★ en premier). Entrée sur \
         une image : la garder à la place. Espace : panier."
    }
    fn image_redecodee(&self) -> &'static str {
        "Avant la corbeille, chaque image est redécodée et doit encore ressembler à \
         l'exemplaire ★ ; sinon elle reste."
    }
    fn images_similaires(&self) -> &'static str {
        "Images similaires"
    }
    fn images_examinees(&self, examinees: &str, n: u64, groupes: &str, n_g: u64) -> String {
        let s = s_fr(n);
        format!(
            "{examinees} image{s} examinée{s} · {groupes} groupe{}",
            s_fr(n_g)
        )
    }
    fn recherche_annulee(&self) -> &'static str {
        "Recherche annulée : résultats partiels."
    }
    fn non_examinees(&self) -> &'static str {
        "Non examinées :"
    }
    fn format_non_decode(&self, n: &str, sorte: &str) -> String {
        format!("{n} {sorte} (format non décodé)")
    }
    fn ecartees(&self) -> &'static str {
        "Écartées :"
    }
    fn ecart_image(&self, ecart: Ecart) -> &'static str {
        match ecart {
            Ecart::Illisible => "illisible ou abîmée",
            Ecart::TropGrande => "trop grande pour être décodée sans risque",
            Ecart::Uniforme => "trop uniforme pour être comparée",
            Ecart::Change => "elle a changé depuis le scan",
        }
    }
    fn seuil_images(&self) -> &'static str {
        "Seulement la même photo redimensionnée, recompressée, convertie ou pivotée (seuil \
         strict) ; ni recadrage, ni photos d'une même rafale. Images de 1 Mo et plus, hors \
         applications et projets. Rien n'est coché d'office."
    }
    fn petits_fichiers_en_double(&self) -> &'static str {
        "Petits fichiers en double"
    }
    fn petits_relus(&self, racine: &str, n_d: u64, n_f: u64, n_g: u64) -> String {
        let n = crate::format::nombre;
        let (dossiers, fichiers, groupes) = (n(n_d), n(n_f), n(n_g));
        format!(
            "{racine} relu : {dossiers} dossier{}, {fichiers} fichier{} de 16 Ko à 1 Mo · \
             {groupes} groupe{}",
            s_fr(n_d),
            s_fr(n_f),
            s_fr(n_g)
        )
    }
    fn dossiers_non_relus(&self) -> &'static str {
        "Dossiers non relus :"
    }
    fn saute(&self, saute: Saute) -> &'static str {
        match saute {
            Saute::Illisibles => "illisibles",
            Saute::Projets => "projets et dépôts git",
            Saute::Caches => "dossiers cachés",
            Saute::Outils => "dossiers d'outils",
            Saute::Exclusions => "vos exclusions",
            Saute::AutresDisques => "autres disques",
            Saute::Regles => "caches et dossiers décrits par une règle",
        }
    }
    fn petits_session(&self) -> &'static str {
        "Résultats pour cette session seulement : ils ne sont pas gardés dans l'index. Avant la \
         corbeille, chaque copie est recomparée octet par octet à l'exemplaire ★."
    }
    fn modifie_marque(&self) -> &'static str {
        "  (modifié)"
    }
    fn perdrait(&self, nombre: &str, n: u64, taille: &str) -> String {
        format!("perdrait {nombre} fichier{}, {taille}", s_fr(n))
    }
    fn serait_perdu(&self, nombre: &str, n: u64, taille: &str) -> String {
        format!("Serait perdu ({nombre} fichier{}, {taille}) :", s_fr(n))
    }
    fn contenu_en_commun(&self, pourcentage: &str) -> String {
        format!("{pourcentage} du contenu en commun")
    }
    fn presque_a_vous_de_choisir(&self) -> &'static str {
        "Presque identiques : à vous de choisir lequel retirer, rien n'est garanti."
    }
    fn depliez_pour_choisir(&self) -> &'static str {
        "Dépliez (→) pour choisir le dossier à retirer. o : ouvrir les deux dossiers."
    }
    fn etat_fichier(&self, etat: Etat) -> &'static str {
        match etat {
            Etat::Identique => "identiques",
            Etat::Deplace => "déplacés  ",
            Etat::Modifie => "modifiés  ",
            Etat::Propre => "propres   ",
        }
    }
    fn abreviation_fichiers(&self) -> &'static str {
        "f."
    }
    fn n_autres_liste(&self, n: &str) -> String {
        format!("  … {n} autres · d : liste complète")
    }
    fn autres_fichiers_dans(&self, autre: &str) -> String {
        format!(
            "Les autres fichiers se retrouvent dans {autre}. Avant la corbeille, chacun y est \
             encore comparé octet par octet ; si l'un a changé, ou si un fichier est apparu ici, \
             rien ne part."
        )
    }
    fn raccourcis_version(&self) -> &'static str {
        "Espace : panier · o : ouvrir · O : montrer · d : liste complète."
    }
    fn perdus_entete(&self, dossier: &str, nombre: &str, n: u64, taille: &str) -> String {
        format!("{dossier} : {nombre} fichier{}, {taille}", s_fr(n))
    }
    fn perdus_absents_de(&self, autre: &str) -> String {
        format!("absents de {autre}, ou présents dans une autre version (modifié).")
    }
    fn perdus_lignes(&self, debut: usize, fin: usize, total: usize) -> String {
        format!("lignes {debut}–{fin} sur {total} · ↑↓ Page↑↓ molette · Échap fermer")
    }

    fn home_inconnu_recherche(&self) -> &'static str {
        "Dossier personnel inconnu : recherche impossible."
    }
    fn petits_annulee(&self) -> &'static str {
        "Recherche des petits fichiers annulée : résultats partiels."
    }
    fn petits_termine(
        &self,
        groupes: &str,
        n: u64,
        gain: &str,
        fichiers: &str,
        n_f: u64,
        duree: &str,
    ) -> String {
        format!(
            "Petits fichiers : {groupes} groupe{} ({gain} récupérables) parmi {fichiers} \
             fichier{} de 16 Ko à 1 Mo, en {duree}.",
            s_fr(n),
            s_fr(n_f)
        )
    }
    fn petits_impossible(&self, erreur: &str) -> String {
        format!("Recherche des petits fichiers impossible : {erreur}")
    }
    fn images_annulee(&self) -> &'static str {
        "Recherche d'images annulée : résultats partiels."
    }
    fn images_termine(&self, groupes: &str, n: u64, examinees: &str, n_e: u64) -> String {
        let s = s_fr(n_e);
        format!(
            "Images similaires : {groupes} groupe{} parmi {examinees} image{s} examinée{s}",
            s_fr(n)
        )
    }
    fn images_non_examinees(&self, n: &str, nombre: u64, sortes: &str) -> String {
        format!(" ; {n} non examinée{} ({sortes})", s_fr(nombre))
    }
    fn images_a_verifier(&self) -> &'static str {
        ". À vérifier avant de supprimer : o pour les regarder."
    }
    fn images_impossible(&self, erreur: &str) -> String {
        format!("Recherche d'images impossible : {erreur}")
    }
    fn doublons_annulee(&self) -> &'static str {
        "Recherche de doublons annulée : résultats partiels."
    }
    fn doublons_termine(&self, groupes: usize, paires: usize) -> String {
        format!(
            "Recherche terminée : {groupes} groupe{} de doublons, {paires} paire{} de dossiers \
             presque identiques.",
            s_fr(groupes as u64),
            s_fr(paires as u64)
        )
    }
    fn doublons_impossible(&self, erreur: &str) -> String {
        format!("Recherche impossible : {erreur}")
    }
    fn recherche_arretee(&self) -> &'static str {
        "la recherche s'est arrêtée brutalement"
    }
    fn c_est_l_exemplaire_image(&self) -> &'static str {
        "C'est l'exemplaire gardé (★) : Entrée sur une autre image pour garder celle-là."
    }
    fn c_est_l_exemplaire_copie(&self) -> &'static str {
        "C'est l'exemplaire gardé (★) : Entrée sur une autre copie pour garder celle-là."
    }
    fn image_protegee(&self) -> &'static str {
        "Cette image est dans un emplacement protégé : elle est gardée."
    }
    fn copie_protegee(&self) -> &'static str {
        "Cette copie est dans un emplacement protégé : elle est gardée."
    }
    fn image_retiree(&self, nom: &str) -> String {
        format!("« {nom} » retirée du panier.")
    }
    fn image_ajoutee(&self, nom: &str) -> String {
        format!(
            "« {nom} » ajoutée au panier (à vérifier : elle ressemble à l'exemplaire ★, sans être \
             identique)."
        )
    }
    fn copie_ajoutee(&self, nom: &str) -> String {
        format!("« {nom} » ajouté au panier.")
    }
    fn garde_dans_le_panier(&self) -> &'static str {
        "L'exemplaire gardé est dans le panier : retirez-le d'abord."
    }
    fn garde_dans_le_panier_court(&self) -> &'static str {
        "l'exemplaire gardé est dans le panier"
    }
    fn deja_dans_le_panier(&self, nom: &str) -> String {
        format!("« {nom} » est déjà dans le panier.")
    }
    fn images_retirees(&self) -> &'static str {
        "Images retirées du panier."
    }
    fn copies_retirees(&self) -> &'static str {
        "Copies retirées du panier."
    }
    fn toutes_copies_retirees(&self) -> &'static str {
        "Toutes les copies sont retirées du panier."
    }
    fn images_ajoutees(&self, n: usize, refus: Option<&str>) -> String {
        let s = s_fr(n as u64);
        match refus {
            None => {
                format!("{n} image{s} ajoutée{s} au panier (à vérifier) ; l'exemplaire ★ reste.")
            }
            Some(r) => format!("{n} image{s} ajoutée{s} ; les autres : {r}."),
        }
    }
    fn copies_ajoutees(&self, n: usize, refus: Option<&str>) -> String {
        let s = s_fr(n as u64);
        match refus {
            None => format!("{n} copie{s} ajoutée{s} au panier ; l'exemplaire ★ reste."),
            Some(r) => format!("{n} copie{s} ajoutée{s} ; les autres : {r}."),
        }
    }
    fn copies_ajoutees_tout(&self, n: usize, taille: &str, refusees: usize) -> String {
        let s = s_fr(n as u64);
        let mut texte =
            format!("{n} copie{s} ajoutée{s} au panier ({taille}) ; les exemplaires ★ restent.");
        if refusees > 0 {
            texte.push_str(&format!(
                " {refusees} refusée{} (Espace sur une copie pour savoir pourquoi).",
                s_fr(refusees as u64)
            ));
        }
        texte.push_str(" p : ouvrir le panier, puis Libérer.");
        texte
    }
    fn exemplaire_change(&self) -> &'static str {
        "Exemplaire gardé changé (★)."
    }
    fn images_ouvertes(&self) -> &'static str {
        "images ouvertes pour les comparer (★ en premier)"
    }
    fn dossiers_ouverts(&self) -> &'static str {
        "dossiers ouverts pour les comparer"
    }
    fn copies_ouvertes(&self) -> &'static str {
        "copies ouvertes pour les comparer (★ en premier)"
    }
    fn presque_depliez(&self) -> &'static str {
        "Presque identiques : dépliez la paire (→), puis Espace sur le dossier à retirer."
    }
    fn version_ajoutee(
        &self,
        nom: &str,
        perdus: &str,
        n: usize,
        taille: &str,
        autre: &str,
    ) -> String {
        if n > 1 {
            format!(
                "« {nom} » ajouté au panier : {perdus} fichiers ({taille}) n'existent pas dans \
                 « {autre} » ou y sont dans une autre version."
            )
        } else {
            format!(
                "« {nom} » ajouté au panier : {perdus} fichier ({taille}) n'existe pas dans \
                 « {autre} » ou y est dans une autre version."
            )
        }
    }
    fn pas_les_deux_versions(&self, autre: &str) -> String {
        format!("« {autre} » est dans le panier : on ne retire pas les deux versions.")
    }

    fn copie_n_existe_plus(&self) -> &'static str {
        "la copie n'existe plus"
    }
    fn copie_relecture(&self, erreur: &str) -> String {
        format!("la copie ne peut pas être relue ({erreur})")
    }
    fn garde_n_existe_plus(&self) -> &'static str {
        "l'exemplaire gardé n'existe plus"
    }
    fn garde_autre_taille(&self) -> &'static str {
        "l'exemplaire gardé n'a plus la même taille"
    }
    fn garde_a_change(&self, erreur: &str) -> String {
        format!("l'exemplaire gardé a changé ({erreur})")
    }
    fn contenu_plus_identique(&self) -> &'static str {
        "son contenu n'est plus identique à celui de l'exemplaire gardé"
    }
    fn copie_plus_le_dossier(&self) -> &'static str {
        "la copie n'est plus le dossier trouvé par la recherche"
    }
    fn garde_remplace(&self) -> &'static str {
        "l'exemplaire gardé n'existe plus ou a été remplacé"
    }
    fn arborescence_illisible(&self, erreur: &str) -> String {
        format!("arborescence illisible ({erreur})")
    }
    fn arborescence_differente(&self) -> &'static str {
        "son arborescence n'est plus identique à celle de l'exemplaire gardé"
    }
    fn fichier_illisible(&self, fichier: &str, erreur: &str) -> String {
        format!("« {fichier} » illisible ({erreur})")
    }
    fn plus_identique_dans_garde(&self, fichier: &str) -> String {
        format!("« {fichier} » n'est plus identique dans l'exemplaire gardé")
    }
    fn image_n_existe_plus(&self) -> &'static str {
        "l'image n'existe plus"
    }
    fn image_plus_comparable(&self, raison: &str) -> String {
        format!("l'image ne peut plus être comparée ({raison})")
    }
    fn garde_plus_comparable(&self, raison: &str) -> String {
        format!("l'exemplaire gardé ne peut plus être comparé ({raison})")
    }
    fn ne_ressemble_plus(&self) -> &'static str {
        "elle ne ressemble plus assez à l'exemplaire gardé"
    }
    fn plus_le_dossier_trouve(&self) -> &'static str {
        "ce n'est plus le dossier trouvé par la recherche"
    }
    fn autre_version_remplacee(&self) -> &'static str {
        "l'autre version n'existe plus ou a été remplacée"
    }
    fn apparu_ou_change(&self, fichier: &str) -> String {
        format!("« {fichier} » est apparu ou a changé depuis la recherche")
    }
    fn plus_dans_l_autre_version(&self, fichier: &str) -> String {
        format!("« {fichier} » n'est plus dans l'autre version")
    }
    fn plus_identique_dans_l_autre(&self, fichier: &str) -> String {
        format!("« {fichier} » n'est plus identique dans l'autre version")
    }
    fn fichier_special(&self) -> &'static str {
        "fichier spécial"
    }
    fn plus_le_meme_fichier(&self) -> &'static str {
        "ce n'est plus le même fichier qu'au scan"
    }
    fn change_depuis_le_scan(&self) -> &'static str {
        "le fichier a changé depuis le scan"
    }
    fn pas_un_dossier_doublon(&self) -> &'static str {
        "ce n'est pas un dossier"
    }
    fn fichier_a_change(&self) -> &'static str {
        "le fichier a changé"
    }
    fn lecture_annulee(&self) -> &'static str {
        "recherche annulée"
    }
}

impl TextesDoublons for Anglais {
    fn titre_doublons(&self) -> &'static str {
        "Duplicates"
    }
    fn accueil_doublons(&self) -> [(&'static str, bool); 6] {
        [
            (
                "Look for files with identical content among those of the index (1 MB and \
                 over), then for identical or near-identical folders of 10 MB and over.",
                false,
            ),
            (
                "Files are only read: nothing is changed. Installed tools, git repositories and \
                 caches are not examined: their copies are intended.",
                true,
            ),
            (
                "Similar images (i): the same photo resized, recompressed or converted.",
                false,
            ),
            (
                "Longer the first time (each image is decoded), then fast.",
                true,
            ),
            (
                "Small duplicate files (f): from 16 KB to 1 MB, outside the index.",
                false,
            ),
            (
                "Reads the home folder again: sometimes several minutes. Never automatic.",
                true,
            ),
        ]
    }
    fn bouton_images_similaires(&self) -> &'static str {
        "Similar images"
    }
    fn bouton_chercher_doublons(&self) -> &'static str {
        "Find duplicates"
    }
    fn bouton_doublons_court(&self) -> &'static str {
        "Duplicates"
    }
    fn bouton_relancer(&self) -> &'static str {
        "Search again"
    }
    fn bouton_tout_au_panier(&self) -> (&'static str, &'static str) {
        ("All to the basket", "All to basket")
    }
    fn bouton_tout_retirer(&self) -> (&'static str, &'static str) {
        ("Remove all from the basket", "Remove all")
    }
    fn bouton_lancer(&self) -> &'static str {
        "Start"
    }
    fn petits_question(&self) -> &'static str {
        "Also look for small duplicate files?"
    }
    fn petits_explication(&self, racine: &str) -> String {
        format!(
            "The index only keeps files of 1 MB and over. To compare those from 16 KB to 1 MB, \
             the whole folder {racine} must be read again: this may take several minutes. Esc \
             stops the search."
        )
    }
    fn petits_pas_relus(&self) -> &'static str {
        "Files are only read, nothing is changed. Not read: hidden folders, projects and git \
         repositories, tools (node_modules…), caches, your exclusions, other disks. Results for \
         this session only."
    }

    fn recherche_petits_en_cours(&self) -> &'static str {
        "Looking for small duplicate files…"
    }
    fn relecture_petits(
        &self,
        dossiers: &str,
        n_d: u64,
        fichiers: &str,
        n_f: u64,
        duree: &str,
    ) -> String {
        format!(
            "Reading: {dossiers} folder{} · {fichiers} file{} from 16 KB to 1 MB · {duree}",
            s_en(n_d),
            s_en(n_f)
        )
    }
    fn comparaison_petits(
        &self,
        faits: &str,
        n: u64,
        total: &str,
        lus: &str,
        duree: &str,
    ) -> String {
        format!(
            "Comparing: {faits} file{} of {total} · {lus} read · {duree}",
            s_en(n)
        )
    }
    fn seulement_lus_echap(&self) -> &'static str {
        "Files are only read. Esc stops: the groups already found stay."
    }
    fn recherche_images_en_cours(&self) -> &'static str {
        "Looking for similar images…"
    }
    fn images_analysees(&self, faites: &str, total: &str, duree: &str) -> String {
        format!("Images: {faites} analysed of {total} · {duree}")
    }
    fn images_decodees(&self, decodees: &str, _n: u64) -> String {
        format!("{decodees} decoded; the others come from the fingerprint memory.")
    }
    fn recherche_doublons_en_cours(&self) -> &'static str {
        "Looking for duplicates…"
    }
    fn fichiers_examines(&self, faits: &str, total: &str, d_faits: &str, d_total: &str) -> String {
        format!("Files: {faits} examined of {total} · folders: {d_faits} of {d_total}")
    }
    fn lus_groupes_trouves(&self, lus: &str, groupes: &str, n: u64, duree: &str) -> String {
        format!("{lus} read · {groupes} group{} found · {duree}", s_en(n))
    }
    fn paires_comparees(&self, mesurees: &str, n_m: u64, trouvees: &str, _n_t: u64) -> String {
        format!(
            "Near-identical folders: {mesurees} pair{} compared, {trouvees} kept",
            s_en(n_m)
        )
    }

    fn resultats_partiels(&self) -> &'static str {
        " (search cancelled: partial results)"
    }
    fn n_presque_identiques(&self, n: u64) -> String {
        format!(" · {n} near-identical")
    }
    fn n_images_similaires(&self, n: u64) -> String {
        format!(" · {n} similar image{}", s_en(n))
    }
    fn n_groupes(&self, nombre: &str, n: u64) -> String {
        format!("{nombre} group{}", s_en(n))
    }
    fn recuperables(&self, taille: &str) -> String {
        format!("{taille} reclaimable")
    }
    fn n_groupes_petits(&self, n: u64, taille: &str) -> String {
        format!("{n} group{} of small files · {taille}", s_en(n))
    }
    fn n_groupes_images(&self, n: u64) -> String {
        format!("{n} group{} of similar images", s_en(n))
    }
    fn aucun_doublon(&self) -> &'static str {
        "No duplicate found in your files."
    }
    fn gain(&self, taille: &str) -> String {
        format!("gain {taille}")
    }
    fn gain_partage(&self) -> &'static str {
        "shared, gain 0"
    }
    fn partage_commun(&self, taille: &str, avec_dossier: bool) -> String {
        let avec = if avec_dossier {
            "the other folder"
        } else {
            "the kept copy ★"
        };
        format!("▲ {taille} shared with {avec} (reflink copy): will not be freed.")
    }
    fn partage_incertain(&self) -> &'static str {
        "▲ Some blocks are shared elsewhere (snapshot, other copy): the gain may be smaller."
    }
    fn partage_commun_apfs(&self, taille: &str) -> String {
        format!(
            "▲ {taille} shared with an APFS clone (another copy, a snapshot…): will not be freed."
        )
    }
    fn partage_incertain_apfs(&self) -> &'static str {
        "▲ Several of these copies share blocks, maybe with each other: the gain may be larger."
    }
    fn partage_non_verifiable(&self) -> &'static str {
        "Shared blocks cannot be checked on this file system (ZFS…): the gain may be smaller."
    }
    fn copie_ajoutee_partagee(&self, nom: &str, apfs: bool) -> String {
        if apfs {
            format!(
                "\"{nom}\" added to the basket, but all its blocks are shared (APFS clone): \
                 deleting it alone frees nothing."
            )
        } else {
            format!(
                "\"{nom}\" added to the basket, but it shares its blocks with the kept copy ★: \
                 deleting it frees nothing."
            )
        }
    }
    fn copies_toutes_partagees(&self, apfs: bool) -> &'static str {
        if apfs {
            "These copies are APFS clones: deleting them one by one frees nothing. Space on a \
             copy to add it anyway."
        } else {
            "These copies share their blocks with the kept copy ★: deleting them frees nothing. \
             Space on a copy to add it anyway."
        }
    }
    fn copies_partagees_laissees(&self, n: usize) -> String {
        let s = s_en(n as u64);
        format!(
            " {n} shared cop{} left out (nothing to free).",
            if s.is_empty() { "y" } else { "ies" }
        )
    }
    fn section_presque(&self, n: usize) -> String {
        format!(" ── Near-identical folders ({n}) · 10 MB and over ")
    }
    fn section_petits(&self, n: usize) -> String {
        format!(" ── Small duplicate files ({n}) · 16 KB to 1 MB ")
    }
    fn section_images(&self, n: usize) -> String {
        format!(" ── Similar images ({n}) · to check ")
    }
    fn pourcent_commun(&self, pourcentage: &str) -> String {
        format!("{pourcentage} shared")
    }
    fn perd(&self, taille: &str) -> String {
        format!("loses {taille}")
    }

    fn fiche_avant_recherche(&self) -> &'static str {
        "After the search, the card shows each group: the kept copy (★), the copies to delete \
         and the gain."
    }
    fn protegee_gardee(&self) -> &'static str {
        "(protected: kept as well)"
    }
    fn modifie_le(&self, date: &str) -> String {
        format!("modified {date}")
    }
    fn modifiee_le(&self, date: &str) -> String {
        format!("modified {date}")
    }
    fn dossiers_identiques(
        &self,
        n: usize,
        taille: &str,
        fichiers: u64,
        sous_dossiers: u64,
    ) -> String {
        format!(
            "{n} identical folders of {taille} ({} file{}, {} subfolder{})",
            crate::format::nombre(fichiers),
            s_en(fichiers),
            crate::format::nombre(sous_dossiers),
            s_en(sous_dossiers)
        )
    }
    fn copies_de(&self, n: usize, taille: &str) -> String {
        format!("{n} copies of {taille}")
    }
    fn garde(&self) -> &'static str {
        "★ kept: "
    }
    fn gardee(&self) -> &'static str {
        "★ kept: "
    }
    fn raison_garde(&self, raison: Raison) -> &'static str {
        match raison {
            Raison::Protegee => "it is in a protected location",
            Raison::Reference => "it is stored in a reference folder",
            Raison::AutresDePassage => "the others are in transit folders (Downloads, temporary)",
            Raison::CheminCourt => "its path is the shortest",
            Raison::PlusAncien => "it is the oldest, probably the original",
            Raison::Premier => "nothing tells the copies apart",
            Raison::Choisi => "you chose it",
            Raison::MeilleureResolution => "it has the best resolution (the most pixels)",
            Raison::MoinsCompressee => {
                "same resolution, but the heaviest file, so the least compressed"
            }
        }
    }
    fn a_supprimer(&self, n: usize) -> String {
        format!("To delete ({n}):")
    }
    fn verification_dossier(&self) -> &'static str {
        "Same tree and content, small files included. Before the trash, each file is compared \
         again byte by byte with the ★ copy."
    }
    fn verification_copie(&self) -> &'static str {
        "Before the trash, each copy is compared again byte by byte with the ★ copy."
    }
    fn verifier_groupe(&self) -> &'static str {
        "Check: o on the group opens all copies; unfold (→) to open just one (o) or show its \
         folder (O). Enter on a copy: keep it instead. Space: basket. d: dates."
    }
    fn images_similaires_gain(&self, n: usize, taille: &str) -> String {
        format!("{n} similar images · gain {taille}")
    }
    fn a_verifier_ressemblent(&self) -> &'static str {
        "▲ To check: they look alike, without being identical."
    }
    fn proposees(&self, n: usize) -> String {
        format!("Suggested ({n}):")
    }
    fn ressemble_a(&self, mesures: &str, pourcentage: &str) -> String {
        format!("{mesures} · {pourcentage} alike")
    }
    fn regardez_les_avant(&self) -> &'static str {
        "Look at them first: o on the group opens all images (★ first). Enter on an image: keep \
         it instead. Space: basket."
    }
    fn image_redecodee(&self) -> &'static str {
        "Before the trash, each image is decoded again and must still look like the ★ copy; \
         otherwise it stays."
    }
    fn images_similaires(&self) -> &'static str {
        "Similar images"
    }
    fn images_examinees(&self, examinees: &str, n: u64, groupes: &str, n_g: u64) -> String {
        format!(
            "{examinees} image{} examined · {groupes} group{}",
            s_en(n),
            s_en(n_g)
        )
    }
    fn recherche_annulee(&self) -> &'static str {
        "Search cancelled: partial results."
    }
    fn non_examinees(&self) -> &'static str {
        "Not examined:"
    }
    fn format_non_decode(&self, n: &str, sorte: &str) -> String {
        format!("{n} {sorte} (format not decoded)")
    }
    fn ecartees(&self) -> &'static str {
        "Left out:"
    }
    fn ecart_image(&self, ecart: Ecart) -> &'static str {
        match ecart {
            Ecart::Illisible => "unreadable or damaged",
            Ecart::TropGrande => "too large to be decoded safely",
            Ecart::Uniforme => "too uniform to be compared",
            Ecart::Change => "it changed since the scan",
        }
    }
    fn seuil_images(&self) -> &'static str {
        "Only the same photo resized, recompressed, converted or rotated (strict threshold); no \
         cropping, no photos of the same burst. Images of 1 MB and over, outside applications \
         and projects. Nothing is checked beforehand."
    }
    fn petits_fichiers_en_double(&self) -> &'static str {
        "Small duplicate files"
    }
    fn petits_relus(&self, racine: &str, n_d: u64, n_f: u64, n_g: u64) -> String {
        let n = crate::format::nombre;
        let (dossiers, fichiers, groupes) = (n(n_d), n(n_f), n(n_g));
        format!(
            "{racine} read: {dossiers} folder{}, {fichiers} file{} from 16 KB to 1 MB · \
             {groupes} group{}",
            s_en(n_d),
            s_en(n_f),
            s_en(n_g)
        )
    }
    fn dossiers_non_relus(&self) -> &'static str {
        "Folders not read:"
    }
    fn saute(&self, saute: Saute) -> &'static str {
        match saute {
            Saute::Illisibles => "unreadable",
            Saute::Projets => "projects and git repositories",
            Saute::Caches => "hidden folders",
            Saute::Outils => "tool folders",
            Saute::Exclusions => "your exclusions",
            Saute::AutresDisques => "other disks",
            Saute::Regles => "caches and folders described by a rule",
        }
    }
    fn petits_session(&self) -> &'static str {
        "Results for this session only: they are not kept in the index. Before the trash, each \
         copy is compared again byte by byte with the ★ copy."
    }
    fn modifie_marque(&self) -> &'static str {
        "  (modified)"
    }
    fn perdrait(&self, nombre: &str, n: u64, taille: &str) -> String {
        format!("would lose {nombre} file{}, {taille}", s_en(n))
    }
    fn serait_perdu(&self, nombre: &str, n: u64, taille: &str) -> String {
        format!("Would be lost ({nombre} file{}, {taille}):", s_en(n))
    }
    fn contenu_en_commun(&self, pourcentage: &str) -> String {
        format!("{pourcentage} of the content shared")
    }
    fn presque_a_vous_de_choisir(&self) -> &'static str {
        "Near-identical: up to you to choose which one to remove, nothing is guaranteed."
    }
    fn depliez_pour_choisir(&self) -> &'static str {
        "Unfold (→) to choose the folder to remove. o: open both folders."
    }
    fn etat_fichier(&self, etat: Etat) -> &'static str {
        match etat {
            Etat::Identique => "identical ",
            Etat::Deplace => "moved     ",
            Etat::Modifie => "modified  ",
            Etat::Propre => "own       ",
        }
    }
    fn abreviation_fichiers(&self) -> &'static str {
        "f."
    }
    fn n_autres_liste(&self, n: &str) -> String {
        format!("  … {n} more · d: full list")
    }
    fn autres_fichiers_dans(&self, autre: &str) -> String {
        format!(
            "The other files are also in {autre}. Before the trash, each one is compared there \
             again byte by byte; if one has changed, or if a file appeared here, nothing goes."
        )
    }
    fn raccourcis_version(&self) -> &'static str {
        "Space: basket · o: open · O: show · d: full list."
    }
    fn perdus_entete(&self, dossier: &str, nombre: &str, n: u64, taille: &str) -> String {
        format!("{dossier}: {nombre} file{}, {taille}", s_en(n))
    }
    fn perdus_absents_de(&self, autre: &str) -> String {
        format!("missing from {autre}, or present there in another version (modified).")
    }
    fn perdus_lignes(&self, debut: usize, fin: usize, total: usize) -> String {
        format!("lines {debut}–{fin} of {total} · ↑↓ Page↑↓ wheel · Esc close")
    }

    fn home_inconnu_recherche(&self) -> &'static str {
        "Unknown home folder: search impossible."
    }
    fn petits_annulee(&self) -> &'static str {
        "Search for small files cancelled: partial results."
    }
    fn petits_termine(
        &self,
        groupes: &str,
        n: u64,
        gain: &str,
        fichiers: &str,
        n_f: u64,
        duree: &str,
    ) -> String {
        format!(
            "Small files: {groupes} group{} ({gain} reclaimable) among {fichiers} file{} from \
             16 KB to 1 MB, in {duree}.",
            s_en(n),
            s_en(n_f)
        )
    }
    fn petits_impossible(&self, erreur: &str) -> String {
        format!("Search for small files impossible: {erreur}")
    }
    fn images_annulee(&self) -> &'static str {
        "Image search cancelled: partial results."
    }
    fn images_termine(&self, groupes: &str, n: u64, examinees: &str, n_e: u64) -> String {
        format!(
            "Similar images: {groupes} group{} among {examinees} image{} examined",
            s_en(n),
            s_en(n_e)
        )
    }
    fn images_non_examinees(&self, n: &str, _nombre: u64, sortes: &str) -> String {
        format!("; {n} not examined ({sortes})")
    }
    fn images_a_verifier(&self) -> &'static str {
        ". To check before deleting: o to look at them."
    }
    fn images_impossible(&self, erreur: &str) -> String {
        format!("Image search impossible: {erreur}")
    }
    fn doublons_annulee(&self) -> &'static str {
        "Duplicate search cancelled: partial results."
    }
    fn doublons_termine(&self, groupes: usize, paires: usize) -> String {
        format!(
            "Search finished: {groupes} group{} of duplicates, {paires} pair{} of near-identical \
             folders.",
            s_en(groupes as u64),
            s_en(paires as u64)
        )
    }
    fn doublons_impossible(&self, erreur: &str) -> String {
        format!("Search impossible: {erreur}")
    }
    fn recherche_arretee(&self) -> &'static str {
        "the search stopped abruptly"
    }
    fn c_est_l_exemplaire_image(&self) -> &'static str {
        "This is the kept copy (★): Enter on another image to keep that one."
    }
    fn c_est_l_exemplaire_copie(&self) -> &'static str {
        "This is the kept copy (★): Enter on another copy to keep that one."
    }
    fn image_protegee(&self) -> &'static str {
        "This image is in a protected location: it is kept."
    }
    fn copie_protegee(&self) -> &'static str {
        "This copy is in a protected location: it is kept."
    }
    fn image_retiree(&self, nom: &str) -> String {
        format!("\"{nom}\" removed from the basket.")
    }
    fn image_ajoutee(&self, nom: &str) -> String {
        format!(
            "\"{nom}\" added to the basket (to check: it looks like the ★ copy, without being \
             identical)."
        )
    }
    fn copie_ajoutee(&self, nom: &str) -> String {
        format!("\"{nom}\" added to the basket.")
    }
    fn garde_dans_le_panier(&self) -> &'static str {
        "The kept copy is in the basket: remove it first."
    }
    fn garde_dans_le_panier_court(&self) -> &'static str {
        "the kept copy is in the basket"
    }
    fn deja_dans_le_panier(&self, nom: &str) -> String {
        format!("\"{nom}\" is already in the basket.")
    }
    fn images_retirees(&self) -> &'static str {
        "Images removed from the basket."
    }
    fn copies_retirees(&self) -> &'static str {
        "Copies removed from the basket."
    }
    fn toutes_copies_retirees(&self) -> &'static str {
        "All copies removed from the basket."
    }
    fn images_ajoutees(&self, n: usize, refus: Option<&str>) -> String {
        let s = s_en(n as u64);
        match refus {
            None => format!("{n} image{s} added to the basket (to check); the ★ copy stays."),
            Some(r) => format!("{n} image{s} added; the others: {r}."),
        }
    }
    fn copies_ajoutees(&self, n: usize, refus: Option<&str>) -> String {
        let s = s_en(n as u64);
        match refus {
            None => format!(
                "{n} cop{} added to the basket; the ★ copy stays.",
                if s.is_empty() { "y" } else { "ies" }
            ),
            Some(r) => format!(
                "{n} cop{} added; the others: {r}.",
                if s.is_empty() { "y" } else { "ies" }
            ),
        }
    }
    fn copies_ajoutees_tout(&self, n: usize, taille: &str, refusees: usize) -> String {
        let copies = if n == 1 { "copy" } else { "copies" };
        let mut texte = format!("{n} {copies} added to the basket ({taille}); the ★ copies stay.");
        if refusees > 0 {
            texte.push_str(&format!(
                " {refusees} refused (Space on a copy to know why)."
            ));
        }
        texte.push_str(" p: open the basket, then Free the space.");
        texte
    }
    fn exemplaire_change(&self) -> &'static str {
        "Kept copy changed (★)."
    }
    fn images_ouvertes(&self) -> &'static str {
        "images opened to compare them (★ first)"
    }
    fn dossiers_ouverts(&self) -> &'static str {
        "folders opened to compare them"
    }
    fn copies_ouvertes(&self) -> &'static str {
        "copies opened to compare them (★ first)"
    }
    fn presque_depliez(&self) -> &'static str {
        "Near-identical: unfold the pair (→), then Space on the folder to remove."
    }
    fn version_ajoutee(
        &self,
        nom: &str,
        perdus: &str,
        n: usize,
        taille: &str,
        autre: &str,
    ) -> String {
        if n == 1 {
            format!(
                "\"{nom}\" added to the basket: {perdus} file ({taille}) does not exist in \
                 \"{autre}\" or is there in another version."
            )
        } else {
            format!(
                "\"{nom}\" added to the basket: {perdus} files ({taille}) do not exist in \
                 \"{autre}\" or are there in another version."
            )
        }
    }
    fn pas_les_deux_versions(&self, autre: &str) -> String {
        format!("\"{autre}\" is in the basket: both versions are not removed.")
    }

    fn copie_n_existe_plus(&self) -> &'static str {
        "the copy no longer exists"
    }
    fn copie_relecture(&self, erreur: &str) -> String {
        format!("the copy cannot be read again ({erreur})")
    }
    fn garde_n_existe_plus(&self) -> &'static str {
        "the kept copy no longer exists"
    }
    fn garde_autre_taille(&self) -> &'static str {
        "the kept copy no longer has the same size"
    }
    fn garde_a_change(&self, erreur: &str) -> String {
        format!("the kept copy has changed ({erreur})")
    }
    fn contenu_plus_identique(&self) -> &'static str {
        "its content is no longer identical to that of the kept copy"
    }
    fn copie_plus_le_dossier(&self) -> &'static str {
        "the copy is no longer the folder found by the search"
    }
    fn garde_remplace(&self) -> &'static str {
        "the kept copy no longer exists or was replaced"
    }
    fn arborescence_illisible(&self, erreur: &str) -> String {
        format!("unreadable tree ({erreur})")
    }
    fn arborescence_differente(&self) -> &'static str {
        "its tree is no longer identical to that of the kept copy"
    }
    fn fichier_illisible(&self, fichier: &str, erreur: &str) -> String {
        format!("\"{fichier}\" unreadable ({erreur})")
    }
    fn plus_identique_dans_garde(&self, fichier: &str) -> String {
        format!("\"{fichier}\" is no longer identical in the kept copy")
    }
    fn image_n_existe_plus(&self) -> &'static str {
        "the image no longer exists"
    }
    fn image_plus_comparable(&self, raison: &str) -> String {
        format!("the image can no longer be compared ({raison})")
    }
    fn garde_plus_comparable(&self, raison: &str) -> String {
        format!("the kept copy can no longer be compared ({raison})")
    }
    fn ne_ressemble_plus(&self) -> &'static str {
        "it no longer looks enough like the kept copy"
    }
    fn plus_le_dossier_trouve(&self) -> &'static str {
        "it is no longer the folder found by the search"
    }
    fn autre_version_remplacee(&self) -> &'static str {
        "the other version no longer exists or was replaced"
    }
    fn apparu_ou_change(&self, fichier: &str) -> String {
        format!("\"{fichier}\" appeared or changed since the search")
    }
    fn plus_dans_l_autre_version(&self, fichier: &str) -> String {
        format!("\"{fichier}\" is no longer in the other version")
    }
    fn plus_identique_dans_l_autre(&self, fichier: &str) -> String {
        format!("\"{fichier}\" is no longer identical in the other version")
    }
    fn fichier_special(&self) -> &'static str {
        "special file"
    }
    fn plus_le_meme_fichier(&self) -> &'static str {
        "it is no longer the same file as at the scan"
    }
    fn change_depuis_le_scan(&self) -> &'static str {
        "the file changed since the scan"
    }
    fn pas_un_dossier_doublon(&self) -> &'static str {
        "it is not a folder"
    }
    fn fichier_a_change(&self) -> &'static str {
        "the file changed"
    }
    fn lecture_annulee(&self) -> &'static str {
        "search cancelled"
    }
}

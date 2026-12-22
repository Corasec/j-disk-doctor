//! Les textes de la mise à la corbeille (E9-7) : fenêtre du panier,
//! simulation, confirmation, compte rendu, libération de l'espace, vue
//! Corbeille et restauration ; messages de l'ajout au panier ; pourquoi un
//! élément reste en place (blocages) ou n'est pas restauré.

use super::{Anglais, Francais};

fn s_fr(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

fn s_en(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Un libellé de bouton des fenêtres du panier et de la corbeille.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoutonCorbeille {
    Retirer,
    ViderLePanier,
    Simuler,
    Executer,
    RetourAuPanier,
    MettreALaCorbeille,
    LibererMaintenant,
    SupprimerDefinitivement,
    Restaurer,
    Supprimer,
    ViderLaCorbeille,
}

/// Les textes de la mise à la corbeille.
pub trait TextesCorbeille {
    fn bouton_corbeille(&self, bouton: BoutonCorbeille) -> &'static str;

    // --- Fenêtre du panier ----------------------------------------------------
    /// « 3 éléments · 2,0 Mo » (panier et corbeille).
    fn elements_taille(&self, n: usize, taille: &str) -> String;
    /// Élément, Taille, Risque, Action.
    fn colonnes_panier(&self) -> [&'static str; 4];
    fn panier_vide_explication(&self) -> &'static str;
    fn avertissement_element(&self, nom: &str, avertissement: &str) -> String;
    fn corbeille_meme_disque(&self) -> &'static str;
    fn aide_panier(&self) -> &'static str;
    /// La colonne Action : ce qui arrivera à l'élément.
    fn action_corbeille(&self) -> &'static str;

    // --- Simulation -------------------------------------------------------------
    fn simulation_resume(&self, partiraient: usize, taille: &str, bloques: usize) -> String;
    fn simulation_rien_touche(&self) -> &'static str;
    fn serait_creee(&self) -> &'static str;
    fn simulation_fin(&self) -> &'static str;
    fn simulation_message(&self, partiraient: usize, bloques: usize) -> String;

    // --- Confirmation -----------------------------------------------------------
    fn confirmer_mise_a_la_corbeille(&self, n: usize, taille: &str) -> String;
    fn recuperables_depuis_la_corbeille(&self) -> &'static str;
    fn libere_une_fois_videe(&self) -> &'static str;
    fn dont_a_verifier(&self, n: usize) -> String;
    /// AUDIT P-1 : la mesure des blocs partagés du panier est en cours.
    fn partage_en_cours(&self) -> &'static str;
    /// AUDIT P-1 : blocs partagés avec un instantané ou une autre copie.
    fn partages_peut_etre_gardes(&self, taille: &str) -> String;
    /// AUDIT P-1 : éléments dont le partage n'a pas pu être vérifié.
    fn partage_non_verifie(&self, n: usize) -> String;
    fn aide_confirmation(&self) -> &'static str;
    fn perdus_en_retirant(&self, nombre: &str, n: usize, taille: &str) -> String;
    fn absents_de_l_autre(&self, autre: &str) -> String;
    fn autres_presque_identiques(&self, n: usize) -> String;

    // --- Compte rendu et libération ---------------------------------------------
    fn compte_rendu_resume(&self, reussis: usize, taille: &str, bloques: usize) -> String;
    fn journal_incomplet(&self, erreur: &str) -> String;
    fn recette_note(&self) -> &'static str;
    fn rescannes_note(&self) -> &'static str;
    fn confirmer_liberation(&self, n: usize, taille: &str) -> String;
    fn seulement_ce_que_vous_venez(&self) -> &'static str;
    fn ils_ne_seront_plus_recuperables(&self) -> &'static str;
    fn espace_rendu(&self, taille: &str) -> String;
    fn non_liberes_liens(&self, taille: &str) -> String;
    fn instantanes_note(&self) -> &'static str;
    fn pour_recreer(&self) -> &'static str;
    fn reste_dans_la_corbeille(&self, chemin: &str, raison: &str) -> String;

    // --- Vue Corbeille ----------------------------------------------------------
    /// Élément (origine), Date, Taille.
    fn colonnes_corbeille(&self) -> [&'static str; 3];
    fn la_corbeille_est_vide(&self) -> &'static str;
    fn origine_inconnue(&self, nom: &str) -> String;
    fn confirmer_vidage(&self, n: usize, taille: &str) -> String;
    fn tout_son_contenu(&self) -> &'static str;
    fn confirmer_suppression(&self, nom: &str, taille: &str) -> String;
    fn plus_recuperable(&self) -> &'static str;

    // --- Messages -----------------------------------------------------------------
    fn corbeille_introuvable(&self, erreur: &str) -> String;
    fn corbeille_introuvable_rien_fait(&self, erreur: &str) -> String;
    fn tailles_en_cours(&self) -> &'static str;
    fn tailles_au_prochain_scan(&self) -> &'static str;
    fn rien_mis_a_la_corbeille(&self) -> &'static str;
    fn mis_a_la_corbeille(&self, n: usize, taille: &str, suite: &str) -> String;
    fn espace_libere(&self, taille: &str) -> String;
    fn non_liberes_court(&self, taille: &str) -> String;
    fn instantanes_court(&self) -> &'static str;
    fn non_supprimes(&self, n: usize) -> String;
    fn restaure_dans(&self, nom: &str, dossier: &str) -> String;
    fn pas_restaure(&self, nom: &str, raison: &str) -> String;
    fn dossier_exclu_panier(&self) -> &'static str;
    /// AUDIT P-3 : Espace sur un instantané non monté.
    fn instantane_panier(&self) -> &'static str;
    fn partira_deja_avec(&self, nom: &str, parent: &str) -> String;
    fn ajoute_au_panier(&self, nom: &str) -> String;
    fn ajoute_remplace(&self, nom: &str, remplaces: usize) -> String;
    fn deja_au_panier(&self, nom: &str) -> String;
    fn garde_partirait(&self, nom: &str, garde: &str) -> String;

    // --- Blocages : pourquoi un élément reste en place ------------------------------
    fn il_n_existe_plus(&self) -> &'static str;
    fn il_a_change(&self, detail: &str) -> String;
    fn cle_usb_remontee(&self) -> String;
    fn disque_monte_dedans(&self, point: &str) -> String;
    fn programmes_l_utilisent(&self, noms: &str) -> String;
    fn fermez_d_abord(&self, noms: &str) -> String;
    fn dans_la_corbeille(&self) -> &'static str;
    /// AUDIT P-9 : l'élément est la racine d'un sous-volume btrfs.
    fn racine_de_sous_volume(&self) -> &'static str;
    fn laisse_par_securite(&self, detail: &str) -> String;
    fn autre_partition(&self) -> &'static str;
    fn corbeille_inutilisable(&self, detail: &str) -> String;
    fn chemin_sans_parent(&self) -> &'static str;
    fn dossier_du_chemin_lien(&self) -> &'static str;
    fn ouverture_dossier_impossible(&self, erreur: &str) -> String;
    fn plus_le_meme_element(&self) -> &'static str;
    fn nature_changee(&self) -> &'static str;
    fn remplace_pendant_verifications(&self) -> &'static str;
    fn ecriture_info_impossible(&self, erreur: &str) -> String;
    fn systeme_refuse_deplacer(&self, dossier: &str) -> String;
    fn element_occupe(&self) -> &'static str;
    fn deplacement_impossible(&self, erreur: &str) -> String;
    fn aucun_nom_libre(&self) -> &'static str;
    fn pas_de_corbeille_sur(&self, partition: &str) -> String;
    /// macOS (D-105) : la corbeille du Mac n'est pas encore écrite.
    fn corbeille_pas_sur_ce_systeme(&self) -> &'static str;
    /// macOS (D-110) : pas de `.Trashes` créé par le Finder sur ce disque.
    fn pas_de_corbeille_finder(&self, disque: &str) -> String;
    /// macOS : l'accès à la corbeille est refusé par le système (TCC).
    fn acces_complet_au_disque(&self) -> &'static str;
    /// macOS : `lsof` ou `ps` n'a pas pu répondre.
    fn programmes_inverifiables(&self, outil: &str, raison: &str) -> String;
    fn ouverture_vrai_dossier(&self, dossier: &str) -> String;
    fn appartient_a(&self, dossier: &str, uid: u32) -> String;

    // --- Restauration et suppression définitive -----------------------------------
    fn origine_inconnue_trashinfo(&self) -> &'static str;
    fn origine_invalide(&self) -> &'static str;
    fn origine_anormale(&self) -> &'static str;
    fn dossier_origine_disparu(&self) -> &'static str;
    fn dossier_origine_lien(&self) -> &'static str;
    fn ouverture_origine_impossible(&self, erreur: &str) -> String;
    fn nom_deja_pris(&self) -> &'static str;
    fn origine_autre_disque(&self) -> &'static str;
    fn plus_dans_la_corbeille(&self) -> &'static str;
    /// Plus de dossiers imbriqués que de fichiers ouverts permis (AUDIT
    /// P-21) ; `limite` : la limite du système, si elle est connue.
    fn trop_profond(&self, limite: Option<u64>) -> String;
    fn restauration_impossible(&self, erreur: &str) -> String;
    fn montages_illisibles_rien_supprime(&self, erreur: &str) -> String;
    fn corbeille_introuvable_court(&self, erreur: &str) -> String;
    fn monte_dedans_rien_supprime(&self, point: &str) -> String;
    fn plus_le_meme_rien_supprime(&self) -> &'static str;
    fn supprime_sans_trashinfo(&self, erreur: &str) -> String;
    fn monte_pendant_suppression(&self, nom: &str) -> String;
    /// AUDIT P-10 : un instantané btrfs dans ce qu'on vide.
    fn instantane_pendant_suppression(&self, nom: &str) -> String;
    /// AUDIT P-10 : un sous-volume btrfs que le noyau ne permet pas de
    /// vérifier, ou de supprimer.
    fn sous_volume_a_supprimer_a_la_main(&self, nom: &str) -> String;
    fn change_pendant_suppression(&self, nom: &str) -> String;
    fn suppression_impossible(&self, nom: &str, erreur: &str) -> String;
}

impl TextesCorbeille for Francais {
    fn bouton_corbeille(&self, bouton: BoutonCorbeille) -> &'static str {
        match bouton {
            BoutonCorbeille::Retirer => "Retirer",
            BoutonCorbeille::ViderLePanier => "Vider le panier",
            BoutonCorbeille::Simuler => "Simuler",
            BoutonCorbeille::Executer => "Exécuter…",
            BoutonCorbeille::RetourAuPanier => "Retour au panier",
            BoutonCorbeille::MettreALaCorbeille => "Mettre à la corbeille",
            BoutonCorbeille::LibererMaintenant => "Libérer l'espace maintenant…",
            BoutonCorbeille::SupprimerDefinitivement => "Supprimer définitivement",
            BoutonCorbeille::Restaurer => "Restaurer",
            BoutonCorbeille::Supprimer => "Supprimer…",
            BoutonCorbeille::ViderLaCorbeille => "Vider la corbeille",
        }
    }

    fn elements_taille(&self, n: usize, taille: &str) -> String {
        format!("{n} élément{} · {taille}", s_fr(n))
    }
    fn colonnes_panier(&self) -> [&'static str; 4] {
        ["Élément", "Taille", "Risque", "Action"]
    }
    fn panier_vide_explication(&self) -> &'static str {
        "Le panier est vide. Dans chaque onglet qui montre des cases [ ] (Explorateur, Gros \
         fichiers, Caches, Dev, Doublons…) : Espace, ou clic sur la case, ajoute l'élément choisi."
    }
    fn avertissement_element(&self, nom: &str, avertissement: &str) -> String {
        format!("⚠ {nom} : {avertissement}.")
    }
    fn corbeille_meme_disque(&self) -> &'static str {
        "⚠ La corbeille est sur le même disque : l'espace n'est libéré qu'une fois la corbeille \
         vidée. Vous pourrez le faire juste après l'exécution."
    }
    fn aide_panier(&self) -> &'static str {
        "   ↑↓ · Espace retirer · s simuler · Échap fermer"
    }
    fn action_corbeille(&self) -> &'static str {
        "corbeille"
    }

    fn simulation_resume(&self, partiraient: usize, taille: &str, bloques: usize) -> String {
        let (p, b) = (
            if partiraient > 1 { "ent" } else { "t" },
            if bloques > 1 { "ent" } else { "t" },
        );
        format!(
            "{partiraient} partirai{p} à la corbeille ({taille}) · {bloques} resterai{b} en place"
        )
    }
    fn simulation_rien_touche(&self) -> &'static str {
        "Les vérifications de l'exécution, faites maintenant ; rien n'a été déplacé, créé ni \
         noté au journal."
    }
    fn serait_creee(&self) -> &'static str {
        " (serait créée)"
    }
    fn simulation_fin(&self) -> &'static str {
        "L'espace ne serait rendu qu'une fois la corbeille vidée. La situation peut changer \
         d'ici l'exécution : tout est revérifié à ce moment-là."
    }
    fn simulation_message(&self, partiraient: usize, bloques: usize) -> String {
        let (p, b) = (
            if partiraient > 1 { "ent" } else { "t" },
            if bloques > 1 { "ent" } else { "t" },
        );
        format!(
            "Simulation : {partiraient} partirai{p}, {bloques} resterai{b} en place. Rien n'a \
             été touché."
        )
    }

    fn confirmer_mise_a_la_corbeille(&self, n: usize, taille: &str) -> String {
        format!("Mettre à la corbeille {n} élément{} ({taille}) ?", s_fr(n))
    }
    fn recuperables_depuis_la_corbeille(&self) -> &'static str {
        "Récupérables depuis la corbeille du gestionnaire de fichiers."
    }
    fn libere_une_fois_videe(&self) -> &'static str {
        "L'espace ne sera libéré qu'une fois la corbeille vidée."
    }
    fn dont_a_verifier(&self, n: usize) -> String {
        format!(
            "⚠ Dont {n} élément{} « à vérifier » : relisez-les avant de confirmer.",
            s_fr(n)
        )
    }
    fn partage_en_cours(&self) -> &'static str {
        "Recherche des blocs partagés (instantanés, copies)…"
    }
    fn partages_peut_etre_gardes(&self, taille: &str) -> String {
        format!(
            "Dont {taille} partagés avec un instantané ou une autre copie : peut-être pas \
             libérés, même la corbeille vidée."
        )
    }
    fn partage_non_verifie(&self, n: usize) -> String {
        format!(
            "Partage non vérifié pour {n} élément{} (ZFS, ou trop de fichiers) : un \
             instantané peut garder leurs données.",
            s_fr(n)
        )
    }
    fn aide_confirmation(&self) -> &'static str {
        "   Tab changer · Entrée valider"
    }
    fn perdus_en_retirant(&self, nombre: &str, n: usize, taille: &str) -> String {
        let s = s_fr(n);
        format!("⚠ {nombre} fichier{s} ({taille}) perdu{s} en retirant")
    }
    fn absents_de_l_autre(&self, autre: &str) -> String {
        format!("absents de {autre}, ou dans une autre version.")
    }
    fn autres_presque_identiques(&self, n: usize) -> String {
        let s = s_fr(n);
        format!("⚠ … et {n} autre{s} dossier{s} presque identique{s}.")
    }

    fn compte_rendu_resume(&self, reussis: usize, taille: &str, bloques: usize) -> String {
        format!(
            "{reussis} mis à la corbeille ({taille}) · {bloques} laissé{} en place",
            s_fr(bloques)
        )
    }
    fn journal_incomplet(&self, erreur: &str) -> String {
        format!("⚠ Journal incomplet : {erreur}")
    }
    fn recette_note(&self) -> &'static str {
        "↻ : la commande qui recrée le dossier (C les copie ; gardée aussi dans le Journal)."
    }
    fn rescannes_note(&self) -> &'static str {
        "Les dossiers concernés sont rescannés : les tailles se mettent à jour d'elles-mêmes."
    }
    fn confirmer_liberation(&self, n: usize, taille: &str) -> String {
        format!(
            "Supprimer définitivement {n} élément{} ({taille}) de la corbeille ?",
            s_fr(n)
        )
    }
    fn seulement_ce_que_vous_venez(&self) -> &'static str {
        "Seulement ce que vous venez d'y mettre : le reste n'est pas touché."
    }
    fn ils_ne_seront_plus_recuperables(&self) -> &'static str {
        "Ils ne seront plus récupérables."
    }
    fn espace_rendu(&self, taille: &str) -> String {
        format!("Espace rendu au disque : {taille}")
    }
    fn non_liberes_liens(&self, taille: &str) -> String {
        format!("{taille} non libérés : ces fichiers ont d'autres noms ailleurs (liens physiques).")
    }
    fn instantanes_note(&self) -> &'static str {
        "Disque btrfs ou ZFS : si un instantané contient ces fichiers, l'espace ne reviendra \
         qu'une fois l'instantané supprimé."
    }
    fn pour_recreer(&self) -> &'static str {
        "Pour recréer ces dossiers plus tard (C les copie) :"
    }
    fn reste_dans_la_corbeille(&self, chemin: &str, raison: &str) -> String {
        format!("{chemin} : {raison} (resté dans la corbeille)")
    }

    fn colonnes_corbeille(&self) -> [&'static str; 3] {
        ["Élément (origine)", "Date", "Taille"]
    }
    fn la_corbeille_est_vide(&self) -> &'static str {
        "La corbeille est vide."
    }
    fn origine_inconnue(&self, nom: &str) -> String {
        format!("{nom} (origine inconnue)")
    }
    fn confirmer_vidage(&self, n: usize, taille: &str) -> String {
        format!("Vider la corbeille : {n} élément{} ({taille}) ?", s_fr(n))
    }
    fn tout_son_contenu(&self) -> &'static str {
        "Tout son contenu, y compris ce que d'autres programmes y ont mis."
    }
    fn confirmer_suppression(&self, nom: &str, taille: &str) -> String {
        format!("Supprimer définitivement « {nom} » ({taille}) ?")
    }
    fn plus_recuperable(&self) -> &'static str {
        "Ce ne sera plus récupérable."
    }

    fn corbeille_introuvable(&self, erreur: &str) -> String {
        format!("Corbeille introuvable : {erreur}")
    }
    fn corbeille_introuvable_rien_fait(&self, erreur: &str) -> String {
        format!("Corbeille introuvable, rien n'a été fait : {erreur}")
    }
    fn tailles_en_cours(&self) -> &'static str {
        "Tailles en cours de mise à jour."
    }
    fn tailles_au_prochain_scan(&self) -> &'static str {
        "Tailles à jour au prochain scan."
    }
    fn rien_mis_a_la_corbeille(&self) -> &'static str {
        "Rien n'a été mis à la corbeille : les raisons sont dans le compte rendu."
    }
    fn mis_a_la_corbeille(&self, n: usize, taille: &str, suite: &str) -> String {
        format!(
            "{n} élément{} mis à la corbeille ({taille}). {suite}",
            s_fr(n)
        )
    }
    fn espace_libere(&self, taille: &str) -> String {
        format!("Espace libéré : {taille}.")
    }
    fn non_liberes_court(&self, taille: &str) -> String {
        format!(" {taille} non libérés (fichiers à plusieurs noms).")
    }
    fn instantanes_court(&self) -> &'static str {
        " btrfs/ZFS : un instantané peut encore garder ces données."
    }
    fn non_supprimes(&self, n: usize) -> String {
        if n > 1 {
            format!(" {n} éléments n'ont pas pu être supprimés.")
        } else {
            " 1 élément n'a pas pu être supprimé.".to_string()
        }
    }
    fn restaure_dans(&self, nom: &str, dossier: &str) -> String {
        format!("« {nom} » restauré dans {dossier}.")
    }
    fn pas_restaure(&self, nom: &str, raison: &str) -> String {
        format!("« {nom} » n'a pas été restauré : {raison}.")
    }
    fn dossier_exclu_panier(&self) -> &'static str {
        "Dossier exclu des scans : son contenu est inconnu, il ne peut pas aller au panier."
    }
    fn instantane_panier(&self) -> &'static str {
        "Instantané : jamais au panier ; à supprimer avec l'outil qui l'a créé (snapper, \
         Timeshift, btrfs subvolume delete)."
    }
    fn partira_deja_avec(&self, nom: &str, parent: &str) -> String {
        format!("« {nom} » partira déjà avec {parent} (dans le panier).")
    }
    fn ajoute_au_panier(&self, nom: &str) -> String {
        format!("« {nom} » ajouté au panier.")
    }
    fn ajoute_remplace(&self, nom: &str, remplaces: usize) -> String {
        format!(
            "« {nom} » ajouté au panier ; il remplace {remplaces} élément{} qu'il contient.",
            s_fr(remplaces)
        )
    }
    fn deja_au_panier(&self, nom: &str) -> String {
        format!("« {nom} » est déjà dans le panier.")
    }
    fn garde_partirait(&self, nom: &str, garde: &str) -> String {
        format!(
            "« {nom} » ne peut pas aller au panier : l'exemplaire gardé d'un groupe de doublons \
             ({garde}) partirait aussi, et il doit en rester un."
        )
    }

    fn il_n_existe_plus(&self) -> &'static str {
        "il n'existe plus"
    }
    fn il_a_change(&self, detail: &str) -> String {
        format!(
            "il a changé depuis le scan ({detail}) : {}",
            POUR_REPRENDRE_FR
        )
    }
    fn cle_usb_remontee(&self) -> String {
        format!(
            "sur une clé USB ou une carte mémoire (vfat, exFAT), jdd ne reconnaît plus un \
             fichier après un débranchement ou un redémarrage : {POUR_REPRENDRE_FR}"
        )
    }
    fn disque_monte_dedans(&self, point: &str) -> String {
        format!("un disque est monté à l'intérieur ({point}) : démontez-le d'abord")
    }
    fn programmes_l_utilisent(&self, noms: &str) -> String {
        format!("des programmes l'utilisent : {noms}")
    }
    fn fermez_d_abord(&self, noms: &str) -> String {
        format!("fermez d'abord : {noms}")
    }
    fn dans_la_corbeille(&self) -> &'static str {
        "il contient la corbeille ou il est dedans"
    }
    fn racine_de_sous_volume(&self) -> &'static str {
        "c'est la racine d'un sous-volume btrfs : à supprimer avec « btrfs subvolume delete »"
    }
    fn laisse_par_securite(&self, detail: &str) -> String {
        format!("laissé en place par sécurité : {detail}")
    }
    fn autre_partition(&self) -> &'static str {
        "pas de corbeille sur sa partition : il faudrait le copier, ce que l'outil ne fait jamais"
    }
    fn corbeille_inutilisable(&self, detail: &str) -> String {
        format!("corbeille inutilisable : {detail}")
    }
    fn chemin_sans_parent(&self) -> &'static str {
        "chemin sans dossier parent"
    }
    fn dossier_du_chemin_lien(&self) -> &'static str {
        "un dossier du chemin est devenu un lien"
    }
    fn ouverture_dossier_impossible(&self, erreur: &str) -> String {
        format!("ouverture du dossier impossible : {erreur}")
    }
    fn plus_le_meme_element(&self) -> &'static str {
        "ce n'est plus le même élément"
    }
    fn nature_changee(&self) -> &'static str {
        "sa nature a changé"
    }
    fn remplace_pendant_verifications(&self) -> &'static str {
        "il a été remplacé pendant les vérifications"
    }
    fn ecriture_info_impossible(&self, erreur: &str) -> String {
        format!("écriture de l'info impossible : {erreur}")
    }
    fn systeme_refuse_deplacer(&self, dossier: &str) -> String {
        format!("le système refuse de le déplacer (droits du dossier {dossier} ?)")
    }
    fn element_occupe(&self) -> &'static str {
        "élément occupé (point de montage ?)"
    }
    fn deplacement_impossible(&self, erreur: &str) -> String {
        format!("déplacement impossible : {erreur}")
    }
    fn aucun_nom_libre(&self) -> &'static str {
        "aucun nom libre dans la corbeille"
    }
    fn pas_de_corbeille_sur(&self, partition: &str) -> String {
        format!("pas de corbeille possible sur la partition {partition} (droits insuffisants ?)")
    }
    fn corbeille_pas_sur_ce_systeme(&self) -> &'static str {
        "la corbeille de jdd n'a pas encore été essayée sur macOS : rien n'a été déplacé ni \
         supprimé (pour l'essayer : docs/ESSAI-MACOS.md)"
    }
    fn pas_de_corbeille_finder(&self, disque: &str) -> String {
        format!(
            "pas de corbeille du Finder sur {disque} : mettez d'abord un fichier de ce disque à \
             la corbeille depuis le Finder, puis recommencez"
        )
    }
    fn acces_complet_au_disque(&self) -> &'static str {
        "macOS refuse l'accès à la corbeille : donnez à votre terminal l'« Accès complet au \
         disque » (Réglages Système › Confidentialité et sécurité), puis relancez jdd"
    }
    fn programmes_inverifiables(&self, outil: &str, raison: &str) -> String {
        format!(
            "impossible de vérifier quels programmes l'utilisent ({outil} : {raison}) : laissé \
             en place par prudence"
        )
    }
    fn ouverture_vrai_dossier(&self, dossier: &str) -> String {
        format!("ouverture de {dossier} impossible (ce doit être un vrai dossier, pas un lien)")
    }
    fn appartient_a(&self, dossier: &str, uid: u32) -> String {
        format!("{dossier} appartient à l'utilisateur {uid} : corbeille refusée")
    }

    fn origine_inconnue_trashinfo(&self) -> &'static str {
        "emplacement d'origine inconnu (pas de .trashinfo lisible)"
    }
    fn origine_invalide(&self) -> &'static str {
        "emplacement d'origine invalide"
    }
    fn origine_anormale(&self) -> &'static str {
        "chemin d'origine anormal (« .. » ou « . ») : restauration refusée"
    }
    fn dossier_origine_disparu(&self) -> &'static str {
        "le dossier d'origine n'existe plus"
    }
    fn dossier_origine_lien(&self) -> &'static str {
        "un dossier du chemin d'origine est devenu un lien"
    }
    fn ouverture_origine_impossible(&self, erreur: &str) -> String {
        format!("ouverture du dossier d'origine impossible : {erreur}")
    }
    fn nom_deja_pris(&self) -> &'static str {
        "un élément porte déjà ce nom à l'origine"
    }
    fn origine_autre_disque(&self) -> &'static str {
        "l'origine est sur un autre disque que la corbeille"
    }
    fn plus_dans_la_corbeille(&self) -> &'static str {
        "il n'est plus dans la corbeille"
    }
    fn trop_profond(&self, limite: Option<u64>) -> String {
        let limite = limite.map_or_else(String::new, |l| format!(" ({l})"));
        format!(
            "dossiers imbriqués trop profondément : il faudrait plus de fichiers ouverts à la fois \
             que le système n'en permet{limite}. Relevez la limite (ulimit -n) puis relancez jdd"
        )
    }
    fn restauration_impossible(&self, erreur: &str) -> String {
        format!("restauration impossible : {erreur}")
    }
    fn montages_illisibles_rien_supprime(&self, erreur: &str) -> String {
        format!("table des montages illisible, rien n'a été supprimé : {erreur}")
    }
    fn corbeille_introuvable_court(&self, erreur: &str) -> String {
        format!("corbeille introuvable : {erreur}")
    }
    fn monte_dedans_rien_supprime(&self, point: &str) -> String {
        format!(
            "un disque ou un dossier est monté à l'intérieur ({point}) : démontez-le d'abord ; \
             rien n'a été supprimé"
        )
    }
    fn plus_le_meme_rien_supprime(&self) -> &'static str {
        "ce n'est plus le même élément : rien n'a été supprimé"
    }
    fn supprime_sans_trashinfo(&self, erreur: &str) -> String {
        format!("supprimé, mais pas son .trashinfo : {erreur}")
    }
    fn monte_pendant_suppression(&self, nom: &str) -> String {
        format!("un disque ou un dossier est monté dans « {nom} » : suppression arrêtée")
    }
    fn instantane_pendant_suppression(&self, nom: &str) -> String {
        format!(
            "« {nom} » est un instantané btrfs : à supprimer avec l'outil qui l'a créé ; \
             suppression arrêtée"
        )
    }
    fn sous_volume_a_supprimer_a_la_main(&self, nom: &str) -> String {
        format!(
            "« {nom} » est un sous-volume btrfs que ce noyau ne laisse pas supprimer ici : \
             « btrfs subvolume delete » le fera ; suppression arrêtée"
        )
    }
    fn change_pendant_suppression(&self, nom: &str) -> String {
        format!("« {nom} » a changé pendant la suppression : arrêtée")
    }
    fn suppression_impossible(&self, nom: &str, erreur: &str) -> String {
        format!("suppression de « {nom} » impossible : {erreur}")
    }
}

/// Le geste qui débloque un élément qu'on ne reconnaît plus. Le panier
/// garde l'identité vue à l'ajout, même après un rescan : il ne suit jamais
/// en silence un autre fichier (S-4). C'est à l'utilisateur de le remettre,
/// après avoir vu ce qu'est devenu le fichier.
const POUR_REPRENDRE_FR: &str = "retirez-le du panier, rescannez son dossier (R dans \
     l'Explorateur), puis remettez-le au panier si c'est toujours lui que vous voulez enlever";
const POUR_REPRENDRE_EN: &str = "remove it from the basket, rescan its folder (R in the \
     Explorer), then put it back in the basket if it is still the one you want to remove";

impl TextesCorbeille for Anglais {
    fn bouton_corbeille(&self, bouton: BoutonCorbeille) -> &'static str {
        match bouton {
            BoutonCorbeille::Retirer => "Remove",
            BoutonCorbeille::ViderLePanier => "Empty the basket",
            BoutonCorbeille::Simuler => "Simulate",
            BoutonCorbeille::Executer => "Run…",
            BoutonCorbeille::RetourAuPanier => "Back to the basket",
            BoutonCorbeille::MettreALaCorbeille => "Move to the trash",
            BoutonCorbeille::LibererMaintenant => "Free the space now…",
            BoutonCorbeille::SupprimerDefinitivement => "Delete permanently",
            BoutonCorbeille::Restaurer => "Restore",
            BoutonCorbeille::Supprimer => "Delete…",
            BoutonCorbeille::ViderLaCorbeille => "Empty the trash",
        }
    }

    fn elements_taille(&self, n: usize, taille: &str) -> String {
        format!("{n} item{} · {taille}", s_en(n))
    }
    fn colonnes_panier(&self) -> [&'static str; 4] {
        ["Item", "Size", "Risk", "Action"]
    }
    fn panier_vide_explication(&self) -> &'static str {
        "The basket is empty. In each tab showing boxes [ ] (Explorer, Large files, Caches, Dev, \
         Duplicates…): Space, or a click on the box, adds the chosen item."
    }
    fn avertissement_element(&self, nom: &str, avertissement: &str) -> String {
        format!("⚠ {nom}: {avertissement}.")
    }
    fn corbeille_meme_disque(&self) -> &'static str {
        "⚠ The trash is on the same disk: the space is only freed once the trash is emptied. \
         You can do it right after running."
    }
    fn aide_panier(&self) -> &'static str {
        "   ↑↓ · Space remove · s simulate · Esc close"
    }
    fn action_corbeille(&self) -> &'static str {
        "trash"
    }

    fn simulation_resume(&self, partiraient: usize, taille: &str, bloques: usize) -> String {
        format!("{partiraient} would go to the trash ({taille}) · {bloques} would stay in place")
    }
    fn simulation_rien_touche(&self) -> &'static str {
        "The same checks as the real run, done now: nothing was moved, created or logged."
    }
    fn serait_creee(&self) -> &'static str {
        " (would be created)"
    }
    fn simulation_fin(&self) -> &'static str {
        "The space would only be given back once the trash is emptied. Things may change \
         before the run: everything is checked again then."
    }
    fn simulation_message(&self, partiraient: usize, bloques: usize) -> String {
        format!(
            "Simulation: {partiraient} would go, {bloques} would stay in place. Nothing was \
             touched."
        )
    }

    fn confirmer_mise_a_la_corbeille(&self, n: usize, taille: &str) -> String {
        format!("Move {n} item{} ({taille}) to the trash?", s_en(n))
    }
    fn recuperables_depuis_la_corbeille(&self) -> &'static str {
        "Recoverable from the file manager's trash."
    }
    fn libere_une_fois_videe(&self) -> &'static str {
        "The space will only be freed once the trash is emptied."
    }
    fn dont_a_verifier(&self, n: usize) -> String {
        format!(
            "⚠ Including {n} item{} \"to check\": read them again before confirming.",
            s_en(n)
        )
    }
    fn partage_en_cours(&self) -> &'static str {
        "Looking for shared blocks (snapshots, copies)…"
    }
    fn partages_peut_etre_gardes(&self, taille: &str) -> String {
        format!(
            "Including {taille} shared with a snapshot or another copy: may not be freed, \
             even once the trash is emptied."
        )
    }
    fn partage_non_verifie(&self, n: usize) -> String {
        format!(
            "Sharing not checked for {n} item{} (ZFS, or too many files): a snapshot may \
             keep their data.",
            s_en(n)
        )
    }
    fn aide_confirmation(&self) -> &'static str {
        "   Tab switch · Enter confirm"
    }
    fn perdus_en_retirant(&self, nombre: &str, n: usize, taille: &str) -> String {
        format!("⚠ {nombre} file{} ({taille}) lost by removing", s_en(n))
    }
    fn absents_de_l_autre(&self, autre: &str) -> String {
        format!("missing from {autre}, or in another version.")
    }
    fn autres_presque_identiques(&self, n: usize) -> String {
        format!("⚠ … and {n} other near-identical folder{}.", s_en(n))
    }

    fn compte_rendu_resume(&self, reussis: usize, taille: &str, bloques: usize) -> String {
        format!("{reussis} moved to the trash ({taille}) · {bloques} left in place")
    }
    fn journal_incomplet(&self, erreur: &str) -> String {
        format!("⚠ Log incomplete: {erreur}")
    }
    fn recette_note(&self) -> &'static str {
        "↻: the command that recreates the folder (C copies them; also kept in the Log)."
    }
    fn rescannes_note(&self) -> &'static str {
        "The folders concerned are rescanned: the sizes update by themselves."
    }
    fn confirmer_liberation(&self, n: usize, taille: &str) -> String {
        format!(
            "Permanently delete {n} item{} ({taille}) from the trash?",
            s_en(n)
        )
    }
    fn seulement_ce_que_vous_venez(&self) -> &'static str {
        "Only what you just put there: the rest is not touched."
    }
    fn ils_ne_seront_plus_recuperables(&self) -> &'static str {
        "They will no longer be recoverable."
    }
    fn espace_rendu(&self, taille: &str) -> String {
        format!("Space given back to the disk: {taille}")
    }
    fn non_liberes_liens(&self, taille: &str) -> String {
        format!("{taille} not freed: these files have other names elsewhere (hard links).")
    }
    fn instantanes_note(&self) -> &'static str {
        "btrfs or ZFS disk: if a snapshot contains these files, the space will only come back \
         once the snapshot is deleted."
    }
    fn pour_recreer(&self) -> &'static str {
        "To recreate these folders later (C copies them):"
    }
    fn reste_dans_la_corbeille(&self, chemin: &str, raison: &str) -> String {
        format!("{chemin}: {raison} (left in the trash)")
    }

    fn colonnes_corbeille(&self) -> [&'static str; 3] {
        ["Item (origin)", "Date", "Size"]
    }
    fn la_corbeille_est_vide(&self) -> &'static str {
        "The trash is empty."
    }
    fn origine_inconnue(&self, nom: &str) -> String {
        format!("{nom} (unknown origin)")
    }
    fn confirmer_vidage(&self, n: usize, taille: &str) -> String {
        format!("Empty the trash: {n} item{} ({taille})?", s_en(n))
    }
    fn tout_son_contenu(&self) -> &'static str {
        "All its content, including what other programs put there."
    }
    fn confirmer_suppression(&self, nom: &str, taille: &str) -> String {
        format!("Permanently delete \"{nom}\" ({taille})?")
    }
    fn plus_recuperable(&self) -> &'static str {
        "It will no longer be recoverable."
    }

    fn corbeille_introuvable(&self, erreur: &str) -> String {
        format!("Trash not found: {erreur}")
    }
    fn corbeille_introuvable_rien_fait(&self, erreur: &str) -> String {
        format!("Trash not found, nothing was done: {erreur}")
    }
    fn tailles_en_cours(&self) -> &'static str {
        "Sizes being updated."
    }
    fn tailles_au_prochain_scan(&self) -> &'static str {
        "Sizes up to date at the next scan."
    }
    fn rien_mis_a_la_corbeille(&self) -> &'static str {
        "Nothing was moved to the trash: the reasons are in the report."
    }
    fn mis_a_la_corbeille(&self, n: usize, taille: &str, suite: &str) -> String {
        format!("{n} item{} moved to the trash ({taille}). {suite}", s_en(n))
    }
    fn espace_libere(&self, taille: &str) -> String {
        format!("Space freed: {taille}.")
    }
    fn non_liberes_court(&self, taille: &str) -> String {
        format!(" {taille} not freed (files with several names).")
    }
    fn instantanes_court(&self) -> &'static str {
        " btrfs/ZFS: a snapshot may still keep this data."
    }
    fn non_supprimes(&self, n: usize) -> String {
        if n == 1 {
            " 1 item could not be deleted.".to_string()
        } else {
            format!(" {n} items could not be deleted.")
        }
    }
    fn restaure_dans(&self, nom: &str, dossier: &str) -> String {
        format!("\"{nom}\" restored to {dossier}.")
    }
    fn pas_restaure(&self, nom: &str, raison: &str) -> String {
        format!("\"{nom}\" was not restored: {raison}.")
    }
    fn dossier_exclu_panier(&self) -> &'static str {
        "Folder excluded from scans: its content is unknown, it cannot go to the basket."
    }
    fn instantane_panier(&self) -> &'static str {
        "Snapshot: never in the basket; delete it with the tool that created it (snapper, \
         Timeshift, btrfs subvolume delete)."
    }
    fn partira_deja_avec(&self, nom: &str, parent: &str) -> String {
        format!("\"{nom}\" will already go with {parent} (in the basket).")
    }
    fn ajoute_au_panier(&self, nom: &str) -> String {
        format!("\"{nom}\" added to the basket.")
    }
    fn ajoute_remplace(&self, nom: &str, remplaces: usize) -> String {
        format!(
            "\"{nom}\" added to the basket; it replaces {remplaces} item{} it contains.",
            s_en(remplaces)
        )
    }
    fn deja_au_panier(&self, nom: &str) -> String {
        format!("\"{nom}\" is already in the basket.")
    }
    fn garde_partirait(&self, nom: &str, garde: &str) -> String {
        format!(
            "\"{nom}\" cannot go to the basket: the kept copy of a group of duplicates ({garde}) \
             would go too, and one must remain."
        )
    }

    fn il_n_existe_plus(&self) -> &'static str {
        "it no longer exists"
    }
    fn il_a_change(&self, detail: &str) -> String {
        format!("it has changed since the scan ({detail}): {POUR_REPRENDRE_EN}")
    }
    fn cle_usb_remontee(&self) -> String {
        format!(
            "on a USB stick or memory card (vfat, exFAT), jdd no longer recognises a file after \
             unplugging or a restart: {POUR_REPRENDRE_EN}"
        )
    }
    fn disque_monte_dedans(&self, point: &str) -> String {
        format!("a disk is mounted inside ({point}): unmount it first")
    }
    fn programmes_l_utilisent(&self, noms: &str) -> String {
        format!("programs are using it: {noms}")
    }
    fn fermez_d_abord(&self, noms: &str) -> String {
        format!("close first: {noms}")
    }
    fn dans_la_corbeille(&self) -> &'static str {
        "it contains the trash or is inside it"
    }
    fn racine_de_sous_volume(&self) -> &'static str {
        "it is the root of a btrfs subvolume: delete it with \"btrfs subvolume delete\""
    }
    fn laisse_par_securite(&self, detail: &str) -> String {
        format!("left in place for safety: {detail}")
    }
    fn autre_partition(&self) -> &'static str {
        "no trash on its partition: it would have to be copied, which the tool never does"
    }
    fn corbeille_inutilisable(&self, detail: &str) -> String {
        format!("unusable trash: {detail}")
    }
    fn chemin_sans_parent(&self) -> &'static str {
        "path without a parent folder"
    }
    fn dossier_du_chemin_lien(&self) -> &'static str {
        "a folder of the path has become a link"
    }
    fn ouverture_dossier_impossible(&self, erreur: &str) -> String {
        format!("cannot open the folder: {erreur}")
    }
    fn plus_le_meme_element(&self) -> &'static str {
        "it is no longer the same item"
    }
    fn nature_changee(&self) -> &'static str {
        "its type has changed"
    }
    fn remplace_pendant_verifications(&self) -> &'static str {
        "it was replaced during the checks"
    }
    fn ecriture_info_impossible(&self, erreur: &str) -> String {
        format!("cannot write the info: {erreur}")
    }
    fn systeme_refuse_deplacer(&self, dossier: &str) -> String {
        format!("the system refuses to move it (permissions of the folder {dossier}?)")
    }
    fn element_occupe(&self) -> &'static str {
        "item busy (mount point?)"
    }
    fn deplacement_impossible(&self, erreur: &str) -> String {
        format!("cannot move: {erreur}")
    }
    fn aucun_nom_libre(&self) -> &'static str {
        "no free name in the trash"
    }
    fn pas_de_corbeille_sur(&self, partition: &str) -> String {
        format!("no trash possible on the partition {partition} (insufficient permissions?)")
    }
    fn corbeille_pas_sur_ce_systeme(&self) -> &'static str {
        "jdd's trash has not been tried on macOS yet: nothing was moved or deleted (to try \
         it: docs/ESSAI-MACOS.md)"
    }
    fn pas_de_corbeille_finder(&self, disque: &str) -> String {
        format!(
            "no Finder trash on {disque}: first move a file of this disk to the trash from the \
             Finder, then try again"
        )
    }
    fn acces_complet_au_disque(&self) -> &'static str {
        "macOS denies access to the trash: give your terminal \"Full Disk Access\" (System \
         Settings › Privacy & Security), then restart jdd"
    }
    fn programmes_inverifiables(&self, outil: &str, raison: &str) -> String {
        format!("cannot check which programs use it ({outil}: {raison}): left in place to be safe")
    }
    fn ouverture_vrai_dossier(&self, dossier: &str) -> String {
        format!("cannot open {dossier} (it must be a real folder, not a link)")
    }
    fn appartient_a(&self, dossier: &str, uid: u32) -> String {
        format!("{dossier} belongs to the user {uid}: trash refused")
    }

    fn origine_inconnue_trashinfo(&self) -> &'static str {
        "unknown original location (no readable .trashinfo)"
    }
    fn origine_invalide(&self) -> &'static str {
        "invalid original location"
    }
    fn origine_anormale(&self) -> &'static str {
        "abnormal original path (\"..\" or \".\"): restore refused"
    }
    fn dossier_origine_disparu(&self) -> &'static str {
        "the original folder no longer exists"
    }
    fn dossier_origine_lien(&self) -> &'static str {
        "a folder of the original path has become a link"
    }
    fn ouverture_origine_impossible(&self, erreur: &str) -> String {
        format!("cannot open the original folder: {erreur}")
    }
    fn nom_deja_pris(&self) -> &'static str {
        "an item already has this name at the original location"
    }
    fn origine_autre_disque(&self) -> &'static str {
        "the original location is on another disk than the trash"
    }
    fn plus_dans_la_corbeille(&self) -> &'static str {
        "it is no longer in the trash"
    }
    fn trop_profond(&self, limite: Option<u64>) -> String {
        let limite = limite.map_or_else(String::new, |l| format!(" ({l})"));
        format!(
            "folders nested too deeply: more files would have to be open at once than the system \
             allows{limite}. Raise the limit (ulimit -n), then start jdd again"
        )
    }
    fn restauration_impossible(&self, erreur: &str) -> String {
        format!("cannot restore: {erreur}")
    }
    fn montages_illisibles_rien_supprime(&self, erreur: &str) -> String {
        format!("unreadable mount table, nothing was deleted: {erreur}")
    }
    fn corbeille_introuvable_court(&self, erreur: &str) -> String {
        format!("trash not found: {erreur}")
    }
    fn monte_dedans_rien_supprime(&self, point: &str) -> String {
        format!(
            "a disk or folder is mounted inside ({point}): unmount it first; nothing was deleted"
        )
    }
    fn plus_le_meme_rien_supprime(&self) -> &'static str {
        "it is no longer the same item: nothing was deleted"
    }
    fn supprime_sans_trashinfo(&self, erreur: &str) -> String {
        format!("deleted, but not its .trashinfo: {erreur}")
    }
    fn monte_pendant_suppression(&self, nom: &str) -> String {
        format!("a disk or folder is mounted in \"{nom}\": deletion stopped")
    }
    fn instantane_pendant_suppression(&self, nom: &str) -> String {
        format!(
            "\"{nom}\" is a btrfs snapshot: delete it with the tool that created it; \
             deletion stopped"
        )
    }
    fn sous_volume_a_supprimer_a_la_main(&self, nom: &str) -> String {
        format!(
            "\"{nom}\" is a btrfs subvolume this kernel does not let us delete here: \
             \"btrfs subvolume delete\" will; deletion stopped"
        )
    }
    fn change_pendant_suppression(&self, nom: &str) -> String {
        format!("\"{nom}\" changed during the deletion: stopped")
    }
    fn suppression_impossible(&self, nom: &str, erreur: &str) -> String {
        format!("cannot delete \"{nom}\": {erreur}")
    }
}

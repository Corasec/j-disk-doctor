//! Les textes de l'onglet Caches (E9-7) : liste par famille, fiche d'un
//! cache. Les noms des caches et des familles viennent des règles (traduites
//! avec elles).

use super::{Anglais, Francais};

/// Les textes de l'onglet Caches.
pub trait TextesCaches {
    fn resume_caches(&self, n: usize, taille: &str) -> String;
    /// La colonne du nom (les autres : Taille, Risque de l'Explorateur).
    fn colonne_cache(&self) -> &'static str;
    /// 9 colonnes au plus.
    fn colonne_dossiers(&self) -> &'static str;
    fn aucun_cache(&self) -> &'static str;
    /// Un cache dont une partie des dossiers a sa propre ligne (AUDIT A-7).
    fn le_reste(&self, nom: &str) -> String;
    fn taille_et_dossiers(&self, taille: &str, n: usize) -> String;
    fn sans_les_caches_a_part(&self, a_part: &str, total: &str) -> String;
    fn deja_compris_dans(&self, parent: &str) -> String;
    fn x_commande_officielle(&self) -> &'static str;
    fn commande_regle_personnelle(&self) -> &'static str;
    fn ne_peut_pas_aller_au_panier(&self) -> &'static str;
    fn cache_ajoute(&self, nom: &str, dossiers: usize) -> String;
    fn cache_en_partie(&self, nom: &str, ajoutes: usize, nombre: usize, raison: &str) -> String;
}

impl TextesCaches for Francais {
    fn resume_caches(&self, n: usize, taille: &str) -> String {
        let s = if n > 1 { "s" } else { "" };
        format!(" {n} cache{s} régénérable{s} · {taille} récupérables")
    }
    fn colonne_cache(&self) -> &'static str {
        "Cache"
    }
    fn colonne_dossiers(&self) -> &'static str {
        "Dossiers"
    }
    fn aucun_cache(&self) -> &'static str {
        " Aucun cache reconnu dans le dernier scan."
    }
    fn le_reste(&self, nom: &str) -> String {
        format!("{nom} (le reste)")
    }
    fn taille_et_dossiers(&self, taille: &str, n: usize) -> String {
        format!("{taille} · {n} dossier{}", if n > 1 { "s" } else { "" })
    }
    fn sans_les_caches_a_part(&self, a_part: &str, total: &str) -> String {
        format!(
            "Sans les {a_part} des caches listés à part. Au panier, le dossier part en entier \
             ({total})."
        )
    }
    fn deja_compris_dans(&self, parent: &str) -> String {
        format!("  déjà compris dans {parent}")
    }
    fn x_commande_officielle(&self) -> &'static str {
        "x : lancer la commande officielle (après confirmation) ; C : la copier."
    }
    fn commande_regle_personnelle(&self) -> &'static str {
        "Commande d'une règle personnelle : à lancer vous-même ; C pour la copier."
    }
    fn ne_peut_pas_aller_au_panier(&self) -> &'static str {
        "Ne peut pas aller au panier."
    }
    fn cache_ajoute(&self, nom: &str, dossiers: usize) -> String {
        if dossiers > 1 {
            format!("« {nom} » ajouté au panier ({dossiers} dossiers).")
        } else {
            format!("« {nom} » ajouté au panier.")
        }
    }
    fn cache_en_partie(&self, nom: &str, ajoutes: usize, nombre: usize, raison: &str) -> String {
        let s = if ajoutes > 1 { "s" } else { "" };
        format!("« {nom} » : {ajoutes} dossier{s} sur {nombre} ajouté{s} ; les autres : {raison}.")
    }
}

impl TextesCaches for Anglais {
    fn resume_caches(&self, n: usize, taille: &str) -> String {
        let s = if n == 1 { "" } else { "s" };
        format!(" {n} regenerable cache{s} · {taille} reclaimable")
    }
    fn colonne_cache(&self) -> &'static str {
        "Cache"
    }
    fn colonne_dossiers(&self) -> &'static str {
        "Folders"
    }
    fn aucun_cache(&self) -> &'static str {
        " No cache recognised in the last scan."
    }
    fn le_reste(&self, nom: &str) -> String {
        format!("{nom} (the rest)")
    }
    fn taille_et_dossiers(&self, taille: &str, n: usize) -> String {
        format!("{taille} · {n} folder{}", if n == 1 { "" } else { "s" })
    }
    fn sans_les_caches_a_part(&self, a_part: &str, total: &str) -> String {
        format!(
            "Without the {a_part} of the caches listed apart. In the basket, the whole folder \
             goes ({total})."
        )
    }
    fn deja_compris_dans(&self, parent: &str) -> String {
        format!("  already included in {parent}")
    }
    fn x_commande_officielle(&self) -> &'static str {
        "x: run the official command (after confirmation); C: copy it."
    }
    fn commande_regle_personnelle(&self) -> &'static str {
        "Command of a personal rule: run it yourself; C to copy it."
    }
    fn ne_peut_pas_aller_au_panier(&self) -> &'static str {
        "Cannot go to the basket."
    }
    fn cache_ajoute(&self, nom: &str, dossiers: usize) -> String {
        if dossiers > 1 {
            format!("« {nom} » added to the basket ({dossiers} folders).")
        } else {
            format!("« {nom} » added to the basket.")
        }
    }
    fn cache_en_partie(&self, nom: &str, ajoutes: usize, nombre: usize, raison: &str) -> String {
        let s = if ajoutes == 1 { "" } else { "s" };
        format!("« {nom} »: {ajoutes} folder{s} out of {nombre} added; the others: {raison}.")
    }
}

//! Les textes du panier (E9-7) : pour l'instant, les raisons d'un refus et
//! les messages d'ajout et de retrait communs à plusieurs onglets ; la
//! fenêtre du panier, la confirmation et le compte rendu suivront.

use super::{Anglais, Francais};
use crate::panier::admissibilite::Refus;

/// Le chemin d'un dépôt, abrégé (`~/projet-a`).
fn depot_abrege(depot: &std::path::Path) -> String {
    let home = crate::regles::Environnement::actuel().map(|e| e.home);
    crate::format::abreger(depot, home.as_deref())
}

/// Les textes du panier.
pub trait TextesPanier {
    /// Pourquoi un élément ne va pas au panier.
    fn refus(&self, refus: &Refus) -> String;
    fn droits_parent(&self, parent: &str) -> String;
    fn droits_dossier_partage(&self, parent: &str) -> String;
    fn droits_dossier(&self) -> &'static str;
    fn retire_du_panier(&self, nom: &str) -> String;
    fn ajoute_au_panier_taille(&self, nom: &str, taille: &str) -> String;
    fn deja_couvert_par_le_panier(&self, nom: &str) -> String;
    fn ne_peut_pas_aller_au_panier_car(&self, nom: &str, raison: &str) -> String;
}

impl TextesPanier for Francais {
    fn refus(&self, refus: &Refus) -> String {
        match refus {
            Refus::Protege { regle } => format!("protégé ({regle}) : jamais proposé au nettoyage"),
            Refus::ContientProtege { regle } => {
                format!(
                    "contient un élément protégé ({regle}) : choisissez plutôt ses sous-dossiers"
                )
            }
            Refus::DansHistoriqueGit => "fait partie de l'historique d'un dépôt git : en retirer \
                 une partie abîmerait le dépôt (git gc le compacte ; .git entier peut partir)"
                .into(),
            Refus::Partition => "une partition entière ne va pas au panier".into(),
            Refus::PetitsFichiers => {
                "les petits fichiers ne se choisissent pas un par un : prenez leur dossier".into()
            }
            Refus::CommandeOfficielle { commande } => {
                format!("se nettoie avec sa commande officielle ({commande}) : touche x")
            }
            Refus::ADesinstaller { regle } => format!(
                "tenu par un gestionnaire de logiciels ({regle}) : on désinstalle par lui, \
                 jamais à la main"
            ),
            Refus::Paquet {
                paquets,
                dossier: false,
            } => format!(
                "appartient au paquet {paquets} : se désinstalle par l'onglet 9 Applis, jamais \
                 à la main"
            ),
            Refus::Paquet {
                paquets,
                dossier: true,
            } => format!(
                "contient des fichiers du paquet {paquets} : un paquet se désinstalle par \
                 l'onglet 9 Applis, jamais à la main"
            ),
            Refus::PasLesDroits { raison } => format!("droits insuffisants : {raison}"),
            Refus::Disparu => "n'existe plus sur le disque : relancez un scan".into(),
            Refus::DepotGit { depot, raison } => {
                format!("dépôt git {} : {}", depot_abrege(depot), raison.texte())
            }
            Refus::GitIntrouvable => {
                "dans un dépôt git ou en contient un, mais git est introuvable pour le vérifier"
                    .into()
            }
            Refus::Index(erreur) => format!("lecture de l'index impossible : {erreur}"),
        }
    }
    fn droits_parent(&self, parent: &str) -> String {
        format!("le dossier {parent} n'est pas modifiable par vous")
    }
    fn droits_dossier_partage(&self, parent: &str) -> String {
        format!("{parent} est un dossier partagé : seul le propriétaire peut déplacer cet élément")
    }
    fn droits_dossier(&self) -> &'static str {
        "ce dossier n'est pas modifiable par vous"
    }
    fn retire_du_panier(&self, nom: &str) -> String {
        format!("« {nom} » retiré du panier.")
    }
    fn ajoute_au_panier_taille(&self, nom: &str, taille: &str) -> String {
        format!("« {nom} » ajouté au panier ({taille}).")
    }
    fn deja_couvert_par_le_panier(&self, nom: &str) -> String {
        format!("« {nom} » est déjà couvert par le panier.")
    }
    fn ne_peut_pas_aller_au_panier_car(&self, nom: &str, raison: &str) -> String {
        format!("« {nom} » ne peut pas aller au panier : {raison}.")
    }
}

impl TextesPanier for Anglais {
    fn refus(&self, refus: &Refus) -> String {
        match refus {
            Refus::Protege { regle } => format!("protected ({regle}): never offered for cleaning"),
            Refus::ContientProtege { regle } => {
                format!("contains a protected item ({regle}): choose its subfolders instead")
            }
            Refus::DansHistoriqueGit => "part of the history of a git repository: removing a \
                 part of it would damage the repository (git gc compacts it; the whole .git can \
                 go)"
            .into(),
            Refus::Partition => "a whole partition does not go to the basket".into(),
            Refus::PetitsFichiers => {
                "small files are not chosen one by one: take their folder".into()
            }
            Refus::CommandeOfficielle { commande } => {
                format!("cleaned with its official command ({commande}): key x")
            }
            Refus::ADesinstaller { regle } => {
                format!("held by a software manager ({regle}): uninstall through it, never by hand")
            }
            Refus::Paquet {
                paquets,
                dossier: false,
            } => format!(
                "belongs to the package {paquets}: uninstall it from tab 9 Apps, never by hand"
            ),
            Refus::Paquet {
                paquets,
                dossier: true,
            } => format!(
                "contains files of the package {paquets}: a package is uninstalled from tab 9 \
                 Apps, never by hand"
            ),
            Refus::PasLesDroits { raison } => format!("insufficient permissions: {raison}"),
            Refus::Disparu => "no longer on the disk: run a new scan".into(),
            Refus::DepotGit { depot, raison } => {
                format!("git repository {}: {}", depot_abrege(depot), raison.texte())
            }
            Refus::GitIntrouvable => {
                "in a git repository or contains one, but git cannot be found to check it".into()
            }
            Refus::Index(erreur) => format!("cannot read the index: {erreur}"),
        }
    }
    fn droits_parent(&self, parent: &str) -> String {
        format!("you cannot modify the folder {parent}")
    }
    fn droits_dossier_partage(&self, parent: &str) -> String {
        format!("{parent} is a shared folder: only the owner can move this item")
    }
    fn droits_dossier(&self) -> &'static str {
        "you cannot modify this folder"
    }
    fn retire_du_panier(&self, nom: &str) -> String {
        format!("\"{nom}\" removed from the basket.")
    }
    fn ajoute_au_panier_taille(&self, nom: &str, taille: &str) -> String {
        format!("\"{nom}\" added to the basket ({taille}).")
    }
    fn deja_couvert_par_le_panier(&self, nom: &str) -> String {
        format!("\"{nom}\" is already covered by the basket.")
    }
    fn ne_peut_pas_aller_au_panier_car(&self, nom: &str, raison: &str) -> String {
        format!("\"{nom}\" cannot go to the basket: {raison}.")
    }
}

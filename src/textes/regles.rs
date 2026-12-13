//! Les textes des règles (E9-7) : familles et méthodes affichées dans les
//! fiches, erreurs de chargement des règles de l'utilisateur et des chemins
//! (règles et exclusions des scans).
//!
//! Les textes propres à chaque règle (`nom`, `c_est_quoi`…) ne sont pas
//! ici : ils sont dans les fichiers de règles, traduits par la sous-table
//! `[regle.en]` (voir `docs/REGLES.md`).

use super::{Anglais, Francais};
use crate::regles::Methode;

/// Les textes des règles.
pub trait TextesRegles {
    /// Le nom affiché d'une famille. `famille` est la valeur écrite dans la
    /// règle, qui reste la clé (regroupement de l'onglet Caches) ; une
    /// famille inconnue s'affiche telle qu'écrite.
    fn famille<'a>(&self, famille: &'a str) -> &'a str;
    /// « corbeille », « commande officielle », « désinstaller ».
    fn methode(&self, methode: Methode) -> &'static str;

    // --- Erreurs de chargement -----------------------------------------------
    /// « fichier : message » (erreur de syntaxe, lecture).
    fn erreur_fichier_regles(&self, source: &str, message: &str) -> String;
    /// « fichier, règle « id » : message ».
    fn erreur_regle(&self, source: &str, id: &str, message: &str) -> String;
    fn id_invalide(&self) -> &'static str;
    fn id_deja_utilise(&self) -> &'static str;
    fn nom_et_c_est_quoi_obligatoires(&self) -> &'static str;
    fn chemin_necessaire(&self) -> &'static str;
    fn commande_demandee(&self) -> &'static str;
    fn commande_sans_methode(&self) -> &'static str;
    fn argument_vide(&self) -> &'static str;
    /// `code` : le point de code, écrit « U+001B ».
    fn caractere_de_controle(&self, code: u32) -> String;
    /// Le dossier des règles ne se lit pas.
    fn dossier_regles_illisible(&self, dossier: &str) -> String;
    /// S-12 : le fichier appartient à un autre utilisateur.
    fn regles_d_un_autre(&self, chemin: &str) -> String;
    /// S-12 : d'autres utilisateurs peuvent le modifier.
    fn regles_modifiables(&self, chemin: &str) -> String;

    // --- Erreurs des chemins (règles et exclusions) --------------------------
    fn variable_inconnue(&self, chemin: &str, variable: &str) -> String;
    fn debut_de_chemin(&self, chemin: &str) -> String;
    fn parent_interdit(&self, chemin: &str) -> String;
    fn racine_interdite(&self, chemin: &str) -> String;
    fn un_seul_joker(&self, chemin: &str) -> String;
    fn joker_seul(&self, chemin: &str) -> String;
    fn joker_en_dernier(&self, chemin: &str) -> String;
    fn joker_trop_haut(&self, chemin: &str) -> String;
}

impl TextesRegles for Francais {
    fn famille<'a>(&self, famille: &'a str) -> &'a str {
        famille
    }

    fn methode(&self, methode: Methode) -> &'static str {
        match methode {
            Methode::Corbeille => "corbeille",
            Methode::Commande => "commande officielle",
            Methode::Desinstaller => "désinstaller",
        }
    }

    fn erreur_fichier_regles(&self, source: &str, message: &str) -> String {
        format!("{source} : {message}")
    }
    fn erreur_regle(&self, source: &str, id: &str, message: &str) -> String {
        format!("{source}, règle « {id} » : {message}")
    }
    fn id_invalide(&self) -> &'static str {
        "l'id ne doit contenir que des minuscules, chiffres et tirets"
    }
    fn id_deja_utilise(&self) -> &'static str {
        "id déjà utilisé dans ce fichier"
    }
    fn nom_et_c_est_quoi_obligatoires(&self) -> &'static str {
        "« nom » et « c_est_quoi » sont obligatoires"
    }
    fn chemin_necessaire(&self) -> &'static str {
        "au moins un chemin est nécessaire"
    }
    fn commande_demandee(&self) -> &'static str {
        "methode = \"commande\" demande une commande"
    }
    fn commande_sans_methode(&self) -> &'static str {
        "une commande n'a de sens qu'avec methode = \"commande\""
    }
    fn argument_vide(&self) -> &'static str {
        "argument vide dans la commande"
    }
    fn caractere_de_controle(&self, code: u32) -> String {
        format!("caractère de contrôle U+{code:04X} dans la commande")
    }
    fn dossier_regles_illisible(&self, dossier: &str) -> String {
        format!("{dossier} : lecture impossible")
    }
    fn regles_d_un_autre(&self, chemin: &str) -> String {
        format!("{chemin} ignoré : il n'appartient pas à l'utilisateur")
    }
    fn regles_modifiables(&self, chemin: &str) -> String {
        format!(
            "{chemin} ignoré : d'autres utilisateurs peuvent le modifier (corriger avec chmod go-w)"
        )
    }

    fn variable_inconnue(&self, chemin: &str, variable: &str) -> String {
        format!(
            "« {chemin} » : variable inconnue {variable} (seules ~ et les variables XDG sont permises)"
        )
    }
    fn debut_de_chemin(&self, chemin: &str) -> String {
        format!("« {chemin} » : un chemin doit commencer par ~, $XDG_… ou /")
    }
    fn parent_interdit(&self, chemin: &str) -> String {
        format!("« {chemin} » : « .. » est interdit dans un chemin")
    }
    fn racine_interdite(&self, chemin: &str) -> String {
        format!("« {chemin} » : la racine / ne peut pas être une règle")
    }
    fn un_seul_joker(&self, chemin: &str) -> String {
        format!("« {chemin} » : un seul « ** » par chemin")
    }
    fn joker_seul(&self, chemin: &str) -> String {
        format!(
            "« {chemin} » : « ** » doit être seul entre deux / (par exemple ~/.config/**/Cache)"
        )
    }
    fn joker_en_dernier(&self, chemin: &str) -> String {
        format!("« {chemin} » : « ** » ne peut pas terminer un chemin, il doit être suivi d'un nom")
    }
    fn joker_trop_haut(&self, chemin: &str) -> String {
        format!(
            "« {chemin} » : « ** » trop près de la racine (au moins deux dossiers avant, \
             ou un après ~ et $XDG_…)"
        )
    }
}

impl TextesRegles for Anglais {
    fn famille<'a>(&self, famille: &'a str) -> &'a str {
        match famille {
            "Bureau" => "Desktop",
            "Données personnelles" => "Personal data",
            "Éditeurs" => "Editors",
            "Navigateurs" => "Browsers",
            "Système" => "System",
            autre => autre,
        }
    }

    fn methode(&self, methode: Methode) -> &'static str {
        match methode {
            Methode::Corbeille => "trash",
            Methode::Commande => "official command",
            Methode::Desinstaller => "uninstall",
        }
    }

    fn erreur_fichier_regles(&self, source: &str, message: &str) -> String {
        format!("{source}: {message}")
    }
    fn erreur_regle(&self, source: &str, id: &str, message: &str) -> String {
        format!("{source}, rule \"{id}\": {message}")
    }
    fn id_invalide(&self) -> &'static str {
        "the id may only contain lowercase letters, digits and hyphens"
    }
    fn id_deja_utilise(&self) -> &'static str {
        "id already used in this file"
    }
    fn nom_et_c_est_quoi_obligatoires(&self) -> &'static str {
        "\"nom\" and \"c_est_quoi\" are required"
    }
    fn chemin_necessaire(&self) -> &'static str {
        "at least one path is needed"
    }
    fn commande_demandee(&self) -> &'static str {
        "methode = \"commande\" needs a command"
    }
    fn commande_sans_methode(&self) -> &'static str {
        "a command only makes sense with methode = \"commande\""
    }
    fn argument_vide(&self) -> &'static str {
        "empty argument in the command"
    }
    fn caractere_de_controle(&self, code: u32) -> String {
        format!("control character U+{code:04X} in the command")
    }
    fn dossier_regles_illisible(&self, dossier: &str) -> String {
        format!("{dossier}: cannot be read")
    }
    fn regles_d_un_autre(&self, chemin: &str) -> String {
        format!("{chemin} ignored: it does not belong to the user")
    }
    fn regles_modifiables(&self, chemin: &str) -> String {
        format!("{chemin} ignored: other users can modify it (fix with chmod go-w)")
    }

    fn variable_inconnue(&self, chemin: &str, variable: &str) -> String {
        format!(
            "\"{chemin}\": unknown variable {variable} (only ~ and the XDG variables are allowed)"
        )
    }
    fn debut_de_chemin(&self, chemin: &str) -> String {
        format!("\"{chemin}\": a path must start with ~, $XDG_… or /")
    }
    fn parent_interdit(&self, chemin: &str) -> String {
        format!("\"{chemin}\": \"..\" is not allowed in a path")
    }
    fn racine_interdite(&self, chemin: &str) -> String {
        format!("\"{chemin}\": the root / cannot be a rule")
    }
    fn un_seul_joker(&self, chemin: &str) -> String {
        format!("\"{chemin}\": only one \"**\" per path")
    }
    fn joker_seul(&self, chemin: &str) -> String {
        format!(
            "\"{chemin}\": \"**\" must stand alone between two / (for example ~/.config/**/Cache)"
        )
    }
    fn joker_en_dernier(&self, chemin: &str) -> String {
        format!("\"{chemin}\": \"**\" cannot end a path, it must be followed by a name")
    }
    fn joker_trop_haut(&self, chemin: &str) -> String {
        format!(
            "\"{chemin}\": \"**\" too close to the root (at least two folders before it, \
             or one after ~ and $XDG_…)"
        )
    }
}

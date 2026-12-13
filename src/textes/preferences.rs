//! Les textes du fichier de préférences (E9-9, E9-7) : les avertissements
//! sur une valeur refusée et le commentaire écrit en tête du fichier. Les
//! clés du fichier, elles, restent les mêmes dans toutes les langues (un
//! fichier écrit en français se relit en anglais).

use std::ops::RangeInclusive;

use super::{Anglais, Francais};

/// Ce que le commentaire de tête énumère : les valeurs possibles de chaque
/// clé, déjà mises en texte (« auto, fr, en »).
pub struct Entete {
    pub themes: String,
    pub langues: String,
    pub tris_explorateur: String,
    pub tris_gros: String,
    pub types: String,
    pub tailles: String,
    pub ages: String,
    pub tags: RangeInclusive<i64>,
    pub retention: RangeInclusive<i64>,
}

/// Les textes du fichier de préférences.
pub trait TextesPreferences {
    fn lecture_impossible(&self, erreur: &str) -> String;
    fn version_plus_recente(&self, version: i64) -> String;
    fn version_nombre(&self) -> &'static str;
    fn cle_inconnue(&self, cle: &str) -> String;
    fn pas_une_section(&self, section: &str) -> String;
    fn liste_attendue(&self, nom: &str) -> String;
    fn pas_un_chemin(&self, nom: &str, element: &str) -> String;
    fn booleen_attendu(&self, nom: &str, defaut: bool) -> String;
    fn valeur_non_proposee(&self, nom: &str, valeur: &str, proposees: &str) -> String;
    fn seuil_non_propose(&self, nom: &str, valeur: &str, proposes: &str) -> String;
    fn hors_bornes(
        &self,
        nom: &str,
        valeur: &str,
        bornes: &RangeInclusive<i64>,
        defaut: i64,
    ) -> String;
    fn preferences_abimees(&self, raison: &str) -> String;
    fn entete_preferences(&self, e: &Entete) -> String;
}

impl TextesPreferences for Francais {
    fn lecture_impossible(&self, erreur: &str) -> String {
        format!("lecture impossible : {erreur}")
    }
    fn version_plus_recente(&self, version: i64) -> String {
        format!(
            "fichier écrit par une version plus récente de jdd (version {version}) : \
             seules les clés connues sont lues"
        )
    }
    fn version_nombre(&self) -> &'static str {
        "« version » : un nombre est attendu"
    }
    fn cle_inconnue(&self, cle: &str) -> String {
        format!("clé inconnue « {cle} » (faute de frappe ?)")
    }
    fn pas_une_section(&self, section: &str) -> String {
        format!("« {section} » doit être une section [{section}] : ignorée")
    }
    fn liste_attendue(&self, nom: &str) -> String {
        format!("« {nom} » : une liste de chemins est attendue ([\"~/Archives\"]), ignorée")
    }
    fn pas_un_chemin(&self, nom: &str, element: &str) -> String {
        format!("« {nom} » : {element} n'est pas un chemin entre guillemets, ignoré")
    }
    fn booleen_attendu(&self, nom: &str, defaut: bool) -> String {
        format!("« {nom} » : true ou false attendu, valeur par défaut ({defaut}) gardée")
    }
    fn valeur_non_proposee(&self, nom: &str, valeur: &str, proposees: &str) -> String {
        format!(
            "« {nom} » : {valeur} n'est pas une valeur proposée ({proposees}), valeur par défaut gardée"
        )
    }
    fn seuil_non_propose(&self, nom: &str, valeur: &str, proposes: &str) -> String {
        format!(
            "« {nom} » : {valeur} n'est pas une valeur proposée ({proposes}), valeur par défaut (0) gardée"
        )
    }
    fn hors_bornes(
        &self,
        nom: &str,
        valeur: &str,
        bornes: &RangeInclusive<i64>,
        defaut: i64,
    ) -> String {
        format!(
            "« {nom} » : {valeur} hors des bornes ({} à {}), valeur par défaut ({defaut}) gardée",
            bornes.start(),
            bornes.end()
        )
    }
    fn preferences_abimees(&self, raison: &str) -> String {
        format!(
            "le fichier de préférences est illisible ({raison}) : il n'est pas modifié \
             tant qu'il n'est pas corrigé"
        )
    }
    fn entete_preferences(&self, e: &Entete) -> String {
        format!(
            "# Préférences de J Disk Doctor (jdd), enregistrées dès qu'un réglage\n\
             # change (fenêtre Réglages : touche « , »). Ce fichier s'édite aussi à la\n\
             # main ; il est lu au lancement. Une valeur refusée reprend sa valeur par\n\
             # défaut, avec un message. Les commentaires ajoutés ici ne sont pas gardés.\n\
             #\n\
             # [affichage]      defilement_horizontal : true ou false\n\
             #                  theme : {}\n\
             #                  langue : {} (auto : d'après LC_ALL, LC_MESSAGES, LANG)\n\
             # [explorateur]    detaille : true ou false\n\
             #                  tri : {}\n\
             # [gros_fichiers]  tri : {}\n\
             #                  type : {}\n\
             #                  taille_min_mo : {}\n\
             #                  age_min_jours : {}\n\
             # [docker]         tags_gardes : {} à {}\n\
             #                  retention_cache_jours : {} à {}\n\
             # [scan]           exclusions : dossiers jamais parcourus, écrits comme dans les\n\
             #                  règles : [\"~/Archives\", \"/mnt/sauvegardes\", \"~/VMs/*/disques\"]\n\
             #                  (refusés : /, le dossier personnel entier, un chemin relatif)\n\
             # [alerte]         « disque presque plein » quand il reste à la fois moins de\n\
             #                  pourcent_libre % (1 à 100) et moins de go_libres Go (1 à 100000)\n",
            e.themes,
            e.langues,
            e.tris_explorateur,
            e.tris_gros,
            e.types,
            e.tailles,
            e.ages,
            e.tags.start(),
            e.tags.end(),
            e.retention.start(),
            e.retention.end(),
        )
    }
}

impl TextesPreferences for Anglais {
    fn lecture_impossible(&self, erreur: &str) -> String {
        format!("cannot read: {erreur}")
    }
    fn version_plus_recente(&self, version: i64) -> String {
        format!(
            "file written by a newer version of jdd (version {version}): \
             only the known keys are read"
        )
    }
    fn version_nombre(&self) -> &'static str {
        "\"version\": a number is expected"
    }
    fn cle_inconnue(&self, cle: &str) -> String {
        format!("unknown key \"{cle}\" (typo?)")
    }
    fn pas_une_section(&self, section: &str) -> String {
        format!("\"{section}\" must be a section [{section}]: ignored")
    }
    fn liste_attendue(&self, nom: &str) -> String {
        format!("\"{nom}\": a list of paths is expected ([\"~/Archives\"]), ignored")
    }
    fn pas_un_chemin(&self, nom: &str, element: &str) -> String {
        format!("\"{nom}\": {element} is not a path in quotes, ignored")
    }
    fn booleen_attendu(&self, nom: &str, defaut: bool) -> String {
        format!("\"{nom}\": true or false expected, default value ({defaut}) kept")
    }
    fn valeur_non_proposee(&self, nom: &str, valeur: &str, proposees: &str) -> String {
        format!("\"{nom}\": {valeur} is not one of the values offered ({proposees}), default kept")
    }
    fn seuil_non_propose(&self, nom: &str, valeur: &str, proposes: &str) -> String {
        format!(
            "\"{nom}\": {valeur} is not one of the values offered ({proposes}), default (0) kept"
        )
    }
    fn hors_bornes(
        &self,
        nom: &str,
        valeur: &str,
        bornes: &RangeInclusive<i64>,
        defaut: i64,
    ) -> String {
        format!(
            "\"{nom}\": {valeur} out of bounds ({} to {}), default value ({defaut}) kept",
            bornes.start(),
            bornes.end()
        )
    }
    fn preferences_abimees(&self, raison: &str) -> String {
        format!(
            "the preferences file is unreadable ({raison}): it is left unchanged until it is fixed"
        )
    }
    fn entete_preferences(&self, e: &Entete) -> String {
        format!(
            "# J Disk Doctor (jdd) preferences, saved as soon as a setting changes\n\
             # (Settings window: \",\" key). This file can also be edited by hand;\n\
             # it is read at start-up. A refused value falls back to its default,\n\
             # with a message. Comments added here are not kept. The keys are in\n\
             # French, whatever the language of the interface.\n\
             #\n\
             # [affichage]      defilement_horizontal (scroll cut names): true or false\n\
             #                  theme: {}\n\
             #                  langue (language): {} (auto: from LC_ALL, LC_MESSAGES, LANG)\n\
             # [explorateur]    detaille (detailed): true or false\n\
             #                  tri (sort): {}\n\
             # [gros_fichiers]  tri (large files, sort): {}\n\
             #                  type: {}\n\
             #                  taille_min_mo (minimum size, MB): {}\n\
             #                  age_min_jours (minimum age, days): {}\n\
             # [docker]         tags_gardes (tags kept): {} to {}\n\
             #                  retention_cache_jours (build cache, days): {} to {}\n\
             # [scan]           exclusions: folders never read, written as in the\n\
             #                  rules: [\"~/Archives\", \"/mnt/backups\", \"~/VMs/*/disks\"]\n\
             #                  (refused: /, the whole home folder, a relative path)\n\
             # [alerte]         \"disk almost full\" when both less than pourcent_libre %\n\
             #                  (1 to 100) and less than go_libres GB (1 to 100000) are free\n",
            e.themes,
            e.langues,
            e.tris_explorateur,
            e.tris_gros,
            e.types,
            e.tailles,
            e.ages,
            e.tags.start(),
            e.tags.end(),
            e.retention.start(),
            e.retention.end(),
        )
    }
}

//! Les préférences, retenues d'une session à l'autre (E9-9, D-37).
//!
//! Un fichier TOML, `$XDG_CONFIG_HOME/j-disk-doctor/preferences.toml`,
//! enregistré **dès qu'un réglage change**. Il s'édite aussi à la main.
//!
//! - Fichier absent : valeurs par défaut.
//! - Fichier abîmé (syntaxe) : valeurs par défaut, et le fichier **n'est
//!   jamais réécrit** tant qu'il n'est pas corrigé.
//! - Valeur fausse ou hors bornes : cette clé seule reprend sa valeur par
//!   défaut, avec un avertissement qui la nomme.
//! - Clé inconnue : avertissement (faute de frappe ?), et elle est gardée
//!   à la réécriture (elle vient peut-être d'une version plus récente).
//! - Écriture sûre : fichier provisoire puis renommage ; un fichier à moitié
//!   écrit est impossible.

use crate::erreur::EnFrancais;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::textes::Langue;
use crate::types::TypeFichier;
use crate::ui::explorateur::Tri;
use crate::ui::gros_fichiers::{SEUILS_AGE, SEUILS_TAILLE, TriGros};

/// Nom du fichier, dans le dossier de configuration de l'application.
pub const NOM_FICHIER: &str = "preferences.toml";
/// Version du format écrit.
pub const VERSION: i64 = 1;
/// Tags Docker gardés par dépôt : bornes acceptées dans le fichier.
pub const BORNES_TAGS: RangeInclusive<i64> = 1..=20;
/// Rétention du cache de construction Docker, en jours.
pub const BORNES_RETENTION: RangeInclusive<i64> = 1..=365;

const MO: u64 = 1024 * 1024;
const JOUR: i64 = 24 * 3600;

/// Le chemin du fichier, d'après le dossier de configuration
/// (`$XDG_CONFIG_HOME`, par défaut `~/.config`).
pub fn chemin(config: &Path) -> PathBuf {
    config.join("j-disk-doctor").join(NOM_FICHIER)
}

/// Le thème choisi dans les Réglages (E9-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChoixTheme {
    /// D'après le fond du terminal (et `NO_COLOR`).
    #[default]
    Automatique,
    Sombre,
    Clair,
    SansCouleur,
}

impl ChoixTheme {
    pub const TOUS: [ChoixTheme; 4] = [
        ChoixTheme::Automatique,
        ChoixTheme::Sombre,
        ChoixTheme::Clair,
        ChoixTheme::SansCouleur,
    ];

    pub fn suivant(self) -> Self {
        let i = Self::TOUS.iter().position(|&c| c == self).unwrap_or(0);
        Self::TOUS[(i + 1) % Self::TOUS.len()]
    }
}

/// La langue choisie dans les Réglages (E9-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChoixLangue {
    /// D'après `LC_ALL`, `LC_MESSAGES`, `LANG` (voir `crate::textes`).
    #[default]
    Automatique,
    Francais,
    Anglais,
}

impl ChoixLangue {
    pub const TOUS: [ChoixLangue; 3] = [
        ChoixLangue::Automatique,
        ChoixLangue::Francais,
        ChoixLangue::Anglais,
    ];

    pub fn suivant(self) -> Self {
        let i = Self::TOUS.iter().position(|&c| c == self).unwrap_or(0);
        Self::TOUS[(i + 1) % Self::TOUS.len()]
    }

    /// La langue à employer : celle choisie, ou en automatique celle de
    /// l'environnement (`automatique`, passée en paramètre pour les tests).
    pub fn resoudre(self, automatique: Langue) -> Langue {
        match self {
            ChoixLangue::Automatique => automatique,
            ChoixLangue::Francais => Langue::Francais,
            ChoixLangue::Anglais => Langue::Anglais,
        }
    }
}

/// Les réglages retenus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    /// `Maj+←/→` et la molette horizontale font défiler les noms coupés (E9-4).
    pub defilement_horizontal: bool,
    /// Thème de couleurs (E9-1).
    pub theme: ChoixTheme,
    /// Langue de l'interface (E9-7).
    pub langue: ChoixLangue,
    pub explorateur_detaille: bool,
    pub explorateur_tri: Tri,
    /// `None` : tous les types.
    pub gros_type: Option<TypeFichier>,
    /// Indice dans `SEUILS_TAILLE`.
    pub gros_seuil_taille: usize,
    /// Indice dans `SEUILS_AGE`.
    pub gros_seuil_age: usize,
    pub gros_tri: TriGros,
    pub docker_tags_gardes: usize,
    pub docker_retention_jours: i64,
    /// Dossiers jamais parcourus par le scan (E1-9), tels qu'écrits
    /// (`~/Archives`) ; vérifiés par `scan::exclusions`.
    pub exclusions: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            defilement_horizontal: true,
            theme: ChoixTheme::Automatique,
            langue: ChoixLangue::Automatique,
            explorateur_detaille: false,
            explorateur_tri: Tri::Taille,
            gros_type: None,
            gros_seuil_taille: 0,
            gros_seuil_age: 0,
            gros_tri: TriGros::Taille,
            docker_tags_gardes: 1,
            docker_retention_jours: 7,
            exclusions: Vec::new(),
        }
    }
}

// Les noms écrits dans le fichier : des mots simples, sans accent, stables
// même si les libellés de l'interface changent.
const TRIS_EXPLORATEUR: [(Tri, &str); 4] = [
    (Tri::Taille, "taille"),
    (Tri::Nom, "nom"),
    (Tri::Fichiers, "fichiers"),
    (Tri::Recent, "recent"),
];
const THEMES: [(ChoixTheme, &str); 4] = [
    (ChoixTheme::Automatique, "auto"),
    (ChoixTheme::Sombre, "sombre"),
    (ChoixTheme::Clair, "clair"),
    (ChoixTheme::SansCouleur, "sans_couleur"),
];
const LANGUES: [(ChoixLangue, &str); 3] = [
    (ChoixLangue::Automatique, "auto"),
    (ChoixLangue::Francais, "fr"),
    (ChoixLangue::Anglais, "en"),
];
const TRIS_GROS: [(TriGros, &str); 3] = [
    (TriGros::Taille, "taille"),
    (TriGros::Age, "age"),
    (TriGros::Nom, "nom"),
];
const TYPES: [(Option<TypeFichier>, &str); 10] = [
    (None, "tous"),
    (Some(TypeFichier::Video), "video"),
    (Some(TypeFichier::Audio), "audio"),
    (Some(TypeFichier::Image), "image"),
    (Some(TypeFichier::Archive), "archive"),
    (Some(TypeFichier::ImageDisque), "image_disque"),
    (Some(TypeFichier::Paquet), "paquet"),
    (Some(TypeFichier::BaseDeDonnees), "base_de_donnees"),
    (Some(TypeFichier::Document), "document"),
    (Some(TypeFichier::Autre), "autre"),
];

/// Les seuils de taille, en Mo, tels qu'écrits dans le fichier.
fn tailles_mo() -> Vec<i64> {
    SEUILS_TAILLE
        .iter()
        .map(|(octets, _)| i64::try_from(octets / MO).unwrap_or(i64::MAX))
        .collect()
}

/// Les seuils d'âge, en jours.
fn ages_jours() -> Vec<i64> {
    SEUILS_AGE.iter().map(|(s, _)| s / JOUR).collect()
}

/// Les sections et leurs clés connues.
const CLES: [(&str, &[&str]); 5] = [
    ("affichage", &["defilement_horizontal", "theme", "langue"]),
    ("explorateur", &["detaille", "tri"]),
    (
        "gros_fichiers",
        &["tri", "type", "taille_min_mo", "age_min_jours"],
    ),
    ("docker", &["tags_gardes", "retention_cache_jours"]),
    ("scan", &["exclusions"]),
];

/// Le fichier de préférences tel qu'il a été lu, pour le réécrire.
#[derive(Debug, Clone)]
pub struct Fichier {
    pub chemin: PathBuf,
    /// Le contenu lu, clés inconnues comprises : elles sont gardées.
    table: Table,
    /// `Some` : le fichier est illisible (la raison) ; il n'est pas réécrit.
    pub abime: Option<String>,
}

/// Ce que donne la lecture du fichier.
#[derive(Debug, Clone)]
pub struct Chargement {
    pub preferences: Preferences,
    pub fichier: Fichier,
    /// Les clés ignorées ou remplacées, une phrase chacune.
    pub avertissements: Vec<String>,
}

/// Lit le fichier. Ne renvoie jamais d'erreur : au pire, les valeurs par
/// défaut et la raison dans `fichier.abime`.
pub fn charger(chemin: &Path) -> Chargement {
    let fichier = |table, abime| Fichier {
        chemin: chemin.to_path_buf(),
        table,
        abime,
    };
    let texte = match fs::read_to_string(chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Chargement {
                preferences: Preferences::default(),
                fichier: fichier(Table::new(), None),
                avertissements: Vec::new(),
            };
        }
        Err(e) => {
            return Chargement {
                preferences: Preferences::default(),
                fichier: fichier(
                    Table::new(),
                    Some(format!("lecture impossible : {}", e.fr())),
                ),
                avertissements: Vec::new(),
            };
        }
    };
    match texte.parse::<Table>() {
        Ok(table) => {
            let (preferences, avertissements) = interpreter(&table);
            Chargement {
                preferences,
                fichier: fichier(table, None),
                avertissements,
            }
        }
        Err(e) => {
            // « ligne N : … », en français (le détail d'une faute de
            // syntaxe, en anglais, reste entre guillemets).
            let raison = crate::erreur::toml(&e, &texte);
            Chargement {
                preferences: Preferences::default(),
                fichier: fichier(Table::new(), Some(raison)),
                avertissements: Vec::new(),
            }
        }
    }
}

/// Lit les clés connues d'une table, avec un avertissement pour chaque
/// valeur refusée et chaque clé inconnue.
fn interpreter(table: &Table) -> (Preferences, Vec<String>) {
    let mut p = Preferences::default();
    let mut avertissements = Vec::new();
    let defaut = Preferences::default();

    // Clés inconnues, et sections qui n'en sont pas.
    for (cle, valeur) in table {
        if cle == "version" {
            match valeur.as_integer() {
                Some(v) if v > VERSION => avertissements.push(format!(
                    "fichier écrit par une version plus récente de jdd (version {v}) : \
                     seules les clés connues sont lues"
                )),
                Some(_) => {}
                None => avertissements.push("« version » : un nombre est attendu".into()),
            }
            continue;
        }
        match CLES.iter().find(|(section, _)| section == cle) {
            None => avertissements.push(format!("clé inconnue « {cle} » (faute de frappe ?)")),
            Some((section, connues)) => match valeur.as_table() {
                None => avertissements.push(format!(
                    "« {section} » doit être une section [{section}] : ignorée"
                )),
                Some(contenu) => {
                    for sous_cle in contenu.keys() {
                        if !connues.contains(&sous_cle.as_str()) {
                            avertissements.push(format!(
                                "clé inconnue « {section}.{sous_cle} » (faute de frappe ?)"
                            ));
                        }
                    }
                }
            },
        }
    }

    let lire = |section: &str, cle: &str| -> Option<(String, &Value)> {
        let v = table.get(section)?.as_table()?.get(cle)?;
        Some((format!("{section}.{cle}"), v))
    };

    if let Some((nom, v)) = lire("affichage", "defilement_horizontal") {
        p.defilement_horizontal =
            booleen(&nom, v, defaut.defilement_horizontal, &mut avertissements);
    }
    if let Some((nom, v)) = lire("affichage", "theme") {
        p.theme = choix(&nom, v, &THEMES, defaut.theme, &mut avertissements);
    }
    if let Some((nom, v)) = lire("affichage", "langue") {
        p.langue = choix(&nom, v, &LANGUES, defaut.langue, &mut avertissements);
    }
    if let Some((nom, v)) = lire("explorateur", "detaille") {
        p.explorateur_detaille = booleen(&nom, v, defaut.explorateur_detaille, &mut avertissements);
    }
    if let Some((nom, v)) = lire("explorateur", "tri") {
        p.explorateur_tri = choix(
            &nom,
            v,
            &TRIS_EXPLORATEUR,
            defaut.explorateur_tri,
            &mut avertissements,
        );
    }
    if let Some((nom, v)) = lire("gros_fichiers", "tri") {
        p.gros_tri = choix(&nom, v, &TRIS_GROS, defaut.gros_tri, &mut avertissements);
    }
    if let Some((nom, v)) = lire("gros_fichiers", "type") {
        p.gros_type = choix(&nom, v, &TYPES, defaut.gros_type, &mut avertissements);
    }
    if let Some((nom, v)) = lire("gros_fichiers", "taille_min_mo") {
        p.gros_seuil_taille = seuil(&nom, v, &tailles_mo(), &mut avertissements);
    }
    if let Some((nom, v)) = lire("gros_fichiers", "age_min_jours") {
        p.gros_seuil_age = seuil(&nom, v, &ages_jours(), &mut avertissements);
    }
    if let Some((nom, v)) = lire("docker", "tags_gardes") {
        p.docker_tags_gardes = entier(
            &nom,
            v,
            BORNES_TAGS,
            defaut.docker_tags_gardes as i64,
            &mut avertissements,
        ) as usize;
    }
    if let Some((nom, v)) = lire("docker", "retention_cache_jours") {
        p.docker_retention_jours = entier(
            &nom,
            v,
            BORNES_RETENTION,
            defaut.docker_retention_jours,
            &mut avertissements,
        );
    }
    if let Some((nom, v)) = lire("scan", "exclusions") {
        p.exclusions = liste_de_textes(&nom, v, &mut avertissements);
    }
    (p, avertissements)
}

/// Une liste de textes ; un élément qui n'en est pas un est ignoré, les
/// autres sont gardés.
fn liste_de_textes(nom: &str, v: &Value, avertissements: &mut Vec<String>) -> Vec<String> {
    let Some(liste) = v.as_array() else {
        avertissements.push(format!(
            "« {nom} » : une liste de chemins est attendue ([\"~/Archives\"]), ignorée"
        ));
        return Vec::new();
    };
    let mut textes = Vec::new();
    for element in liste {
        match element.as_str() {
            Some(t) => textes.push(t.to_string()),
            None => avertissements.push(format!(
                "« {nom} » : {element} n'est pas un chemin entre guillemets, ignoré"
            )),
        }
    }
    textes
}

fn booleen(nom: &str, v: &Value, defaut: bool, avertissements: &mut Vec<String>) -> bool {
    v.as_bool().unwrap_or_else(|| {
        avertissements.push(format!(
            "« {nom} » : true ou false attendu, valeur par défaut ({defaut}) gardée"
        ));
        defaut
    })
}

fn choix<T: Copy>(
    nom: &str,
    v: &Value,
    possibles: &[(T, &str)],
    defaut: T,
    avertissements: &mut Vec<String>,
) -> T {
    let trouve = v
        .as_str()
        .and_then(|s| possibles.iter().find(|(_, mot)| *mot == s));
    match trouve {
        Some((valeur, _)) => *valeur,
        None => {
            let mots: Vec<&str> = possibles.iter().map(|(_, m)| *m).collect();
            avertissements.push(format!(
                "« {nom} » : {v} n'est pas une valeur proposée ({}), valeur par défaut gardée",
                mots.join(", ")
            ));
            defaut
        }
    }
}

/// Un seuil parmi une liste : renvoie son indice (0, « tous », sinon).
fn seuil(nom: &str, v: &Value, possibles: &[i64], avertissements: &mut Vec<String>) -> usize {
    match v
        .as_integer()
        .and_then(|n| possibles.iter().position(|p| *p == n))
    {
        Some(i) => i,
        None => {
            let liste: Vec<String> = possibles.iter().map(i64::to_string).collect();
            avertissements.push(format!(
                "« {nom} » : {v} n'est pas une valeur proposée ({}), valeur par défaut (0) gardée",
                liste.join(", ")
            ));
            0
        }
    }
}

/// Un nombre entre deux bornes. Hors bornes : la valeur par défaut, pas la
/// borne la plus proche, qui cacherait une faute de frappe.
fn entier(
    nom: &str,
    v: &Value,
    bornes: RangeInclusive<i64>,
    defaut: i64,
    avertissements: &mut Vec<String>,
) -> i64 {
    match v.as_integer() {
        Some(n) if bornes.contains(&n) => n,
        _ => {
            avertissements.push(format!(
                "« {nom} » : {v} hors des bornes ({} à {}), valeur par défaut ({defaut}) gardée",
                bornes.start(),
                bornes.end()
            ));
            defaut
        }
    }
}

impl Fichier {
    /// Écrit ces préférences, en gardant les clés inconnues du fichier lu.
    /// Refusé si le fichier est abîmé : on n'écrase pas ce que l'utilisateur
    /// est peut-être en train de corriger.
    pub fn enregistrer(&mut self, p: &Preferences) -> Result<(), String> {
        if let Some(raison) = &self.abime {
            return Err(format!(
                "le fichier de préférences est illisible ({raison}) : il n'est pas modifié \
                 tant qu'il n'est pas corrigé"
            ));
        }
        let mut table = self.table.clone();
        table.insert("version".into(), Value::Integer(VERSION));
        let valeurs: [(&str, &str, Value); 12] = [
            (
                "affichage",
                "defilement_horizontal",
                Value::Boolean(p.defilement_horizontal),
            ),
            ("affichage", "theme", mot(&THEMES, p.theme)),
            ("affichage", "langue", mot(&LANGUES, p.langue)),
            (
                "explorateur",
                "detaille",
                Value::Boolean(p.explorateur_detaille),
            ),
            (
                "explorateur",
                "tri",
                mot(&TRIS_EXPLORATEUR, p.explorateur_tri),
            ),
            ("gros_fichiers", "tri", mot(&TRIS_GROS, p.gros_tri)),
            ("gros_fichiers", "type", mot(&TYPES, p.gros_type)),
            (
                "gros_fichiers",
                "taille_min_mo",
                Value::Integer(tailles_mo().get(p.gros_seuil_taille).copied().unwrap_or(0)),
            ),
            (
                "gros_fichiers",
                "age_min_jours",
                Value::Integer(ages_jours().get(p.gros_seuil_age).copied().unwrap_or(0)),
            ),
            (
                "docker",
                "tags_gardes",
                Value::Integer(p.docker_tags_gardes as i64),
            ),
            (
                "docker",
                "retention_cache_jours",
                Value::Integer(p.docker_retention_jours),
            ),
            (
                "scan",
                "exclusions",
                Value::Array(p.exclusions.iter().cloned().map(Value::String).collect()),
            ),
        ];
        for (section, cle, valeur) in valeurs {
            let entree = table
                .entry(section.to_string())
                .or_insert_with(|| Value::Table(Table::new()));
            // Une section abîmée (`docker = 3`) est remplacée.
            if !entree.is_table() {
                *entree = Value::Table(Table::new());
            }
            if let Value::Table(t) = entree {
                t.insert(cle.to_string(), valeur);
            }
        }
        let corps = toml::to_string(&table).map_err(|e| e.to_string())?;
        ecrire_atomiquement(&self.chemin, &format!("{}\n{corps}", entete()))
            .map_err(|e| format!("{} : {}", self.chemin.display(), crate::erreur::io(&e)))?;
        self.table = table;
        Ok(())
    }
}

/// Le mot écrit dans le fichier pour cette valeur.
fn mot<T: PartialEq>(liste: &[(T, &str)], valeur: T) -> Value {
    let mot = liste
        .iter()
        .find(|(v, _)| *v == valeur)
        .map_or(liste[0].1, |(_, m)| *m);
    Value::String(mot.to_string())
}

/// Le commentaire en tête du fichier : à quoi sert chaque clé.
fn entete() -> String {
    let mots = |liste: &[&str]| liste.join(", ");
    let nombres = |liste: Vec<i64>| {
        liste
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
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
         #                  (refusés : /, le dossier personnel entier, un chemin relatif)\n",
        mots(&THEMES.map(|(_, m)| m)),
        mots(&LANGUES.map(|(_, m)| m)),
        mots(&TRIS_EXPLORATEUR.map(|(_, m)| m)),
        mots(&TRIS_GROS.map(|(_, m)| m)),
        mots(&TYPES.map(|(_, m)| m)),
        nombres(tailles_mo()),
        nombres(ages_jours()),
        BORNES_TAGS.start(),
        BORNES_TAGS.end(),
        BORNES_RETENTION.start(),
        BORNES_RETENTION.end(),
    )
}

/// Écrit `texte` dans `chemin` sans jamais laisser un fichier à moitié
/// écrit : un fichier provisoire dans le même dossier, puis un renommage
/// (atomique sur un même système de fichiers).
///
/// Si `chemin` est un lien symbolique (fichiers de configuration gérés
/// ailleurs, par exemple dans un dépôt), on remplace sa **cible** : le lien
/// reste en place.
fn ecrire_atomiquement(chemin: &Path, texte: &str) -> std::io::Result<()> {
    let cible = match fs::symlink_metadata(chemin) {
        Ok(m) if m.file_type().is_symlink() => fs::canonicalize(chemin)?,
        _ => chemin.to_path_buf(),
    };
    let dossier = cible
        .parent()
        .ok_or_else(|| std::io::Error::other("chemin sans dossier"))?;
    fs::create_dir_all(dossier)?;
    let provisoire = dossier.join(format!(".{NOM_FICHIER}.{}.tmp", std::process::id()));
    // Un reste d'une écriture interrompue.
    let _ = fs::remove_file(&provisoire);
    let ecrire = || -> std::io::Result<()> {
        // `create_new` : échoue si le nom existe déjà, même sous forme de lien.
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&provisoire)?;
        f.write_all(texte.as_bytes())?;
        // Les droits du fichier remplacé sont gardés.
        if let Ok(m) = fs::metadata(&cible) {
            f.set_permissions(m.permissions())?;
        }
        // `sync_all` : sur le disque avant le renommage, même en cas de coupure.
        f.sync_all()?;
        fs::rename(&provisoire, &cible)
    };
    ecrire().inspect_err(|_| {
        let _ = fs::remove_file(&provisoire);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_seuils_ecrits_correspondent_a_ceux_de_l_onglet() {
        assert_eq!(tailles_mo(), [0, 100, 500, 1024, 5120]);
        assert_eq!(ages_jours(), [0, 30, 182, 365, 730]);
        assert_eq!(TYPES.len(), TypeFichier::TOUS.len() + 1, "un nom par type");
    }

    #[test]
    fn l_entete_liste_les_valeurs_possibles() {
        let texte = entete();
        assert!(
            texte.contains("tri : taille, nom, fichiers, recent"),
            "{texte}"
        );
        assert!(texte.contains("tags_gardes : 1 à 20"), "{texte}");
        assert!(texte.lines().all(|l| l.starts_with('#')), "{texte}");
    }
}

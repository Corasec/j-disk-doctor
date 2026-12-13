//! Index SQLite : le résultat d'un scan, enregistré sur le disque.
//!
//! - `emplacement` : où ranger l'index et à qui il appartient (D-22) ;
//! - `ecriture` : enregistrement d'un scan, avec remplacement d'un bloc ;
//! - `lecture` : consultation de l'index (par l'interface) ;
//! - `greffe` : rescan ciblé, le nouveau scan d'un dossier remplace le sien (E1-7).
//!
//! Contenu (D-21) : tous les dossiers avec leurs totaux, les gros fichiers un
//! par un, les petits fichiers résumés par dossier. Les noms sont stockés en
//! octets bruts (`BLOB`) : un nom de fichier Linux n'est pas forcément de l'UTF-8.

pub mod ecriture;
pub mod emplacement;
pub mod greffe;
pub mod lecture;
mod restes;

pub use ecriture::{Scan, enregistrer};
pub use greffe::{Greffe, greffer};
pub use lecture::{Index, Resume, SignatureDossier};

/// Version du schéma. À augmenter à chaque changement de structure : un index
/// d'une autre version est refusé, il suffit alors de relancer un scan.
pub const VERSION_SCHEMA: i64 = 8;

/// Structure de la base. Les tailles sont en octets, les dates en secondes
/// depuis le 1er janvier 1970.
const SCHEMA: &str = "
CREATE TABLE meta (
    cle    TEXT PRIMARY KEY,
    valeur TEXT NOT NULL
);

-- Un dossier par ligne. La racine d'une partition a parent_id NULL et son
-- chemin complet comme nom.
CREATE TABLE dossiers (
    id                      INTEGER PRIMARY KEY,
    parent_id               INTEGER REFERENCES dossiers(id),
    nom                     BLOB NOT NULL,
    fichiers                INTEGER NOT NULL,
    sous_dossiers           INTEGER NOT NULL,
    taille_apparente        INTEGER NOT NULL,
    taille_disque           INTEGER NOT NULL,
    petits_fichiers         INTEGER NOT NULL,
    petits_taille_apparente INTEGER NOT NULL,
    petits_taille_disque    INTEGER NOT NULL,
    plus_recent             INTEGER NOT NULL,
    illisible               INTEGER NOT NULL,
    -- Identité du dossier (version 2) : revérifiée avant toute action (S-4).
    peripherique            INTEGER NOT NULL,
    inode                   INTEGER NOT NULL,
    -- Fichiers repères présents dans le dossier (version 3), un bit par
    -- repère de dev::reperes::REPERES.
    reperes                 INTEGER NOT NULL,
    -- Exclu des scans par l'utilisateur (version 4, E1-9) : contenu non lu.
    exclu                   INTEGER NOT NULL,
    -- Date de naissance en nanosecondes (version 8, E4-17), revérifiée
    -- avec l'identité ; NULL si le système de fichiers ne la donne pas.
    naissance               INTEGER
);

-- Les fichiers dont la taille sur disque dépasse le seuil.
CREATE TABLE fichiers (
    id               INTEGER PRIMARY KEY,
    dossier_id       INTEGER NOT NULL REFERENCES dossiers(id),
    nom              BLOB NOT NULL,
    taille_apparente INTEGER NOT NULL,
    taille_disque    INTEGER NOT NULL,
    modifie          INTEGER NOT NULL,
    accede           INTEGER NOT NULL,
    proprietaire     INTEGER NOT NULL,
    inode            INTEGER NOT NULL,
    liens            INTEGER NOT NULL,
    peripherique     INTEGER NOT NULL,
    -- Date de naissance en nanosecondes (version 8, E4-17), ou NULL.
    naissance        INTEGER
);

-- Les partitions (ou le dossier) scannées.
CREATE TABLE racines (
    dossier_id INTEGER NOT NULL REFERENCES dossiers(id),
    chemin     BLOB NOT NULL,
    type_fs    TEXT NOT NULL,
    source     TEXT NOT NULL,
    -- Espace occupé et capacité du système de fichiers à la fin du scan
    -- (version 6, E1-8 : l'historique) ; 0 si inconnus ou si la racine
    -- n'est pas une partition entière (scan d'un dossier).
    occupe     INTEGER NOT NULL,
    capacite   INTEGER NOT NULL
);

CREATE TABLE illisibles (
    chemin BLOB NOT NULL,
    raison TEXT NOT NULL
);

-- Les dossiers rescannés seuls depuis le scan complet (version 5, E1-7),
-- avec la date du rescan : leurs chiffres sont plus récents que date_scan.
CREATE TABLE rescans (
    dossier_id INTEGER NOT NULL REFERENCES dossiers(id),
    date       INTEGER NOT NULL
);

-- L'espace de chaque type de fichier dans un dossier, sous-dossiers compris
-- (version 7, E2-7 : la répartition) ; seulement pour les dossiers d'au
-- moins 1 Mo et les racines, et les types présents. `type` : le numéro de
-- `TypeFichier::code`.
CREATE TABLE types (
    dossier_id INTEGER NOT NULL REFERENCES dossiers(id),
    type       INTEGER NOT NULL,
    taille     INTEGER NOT NULL,
    PRIMARY KEY (dossier_id, type)
) WITHOUT ROWID;

CREATE TABLE montages_ignores (
    point     BLOB NOT NULL,
    type_fs   TEXT NOT NULL,
    categorie TEXT NOT NULL
);
";

/// Index créés après le remplissage (plus rapide que de les tenir à jour ligne par ligne).
const INDEX_SQL: &str = "
CREATE INDEX dossiers_parent ON dossiers(parent_id);
CREATE INDEX fichiers_dossier ON fichiers(dossier_id);
CREATE INDEX fichiers_taille ON fichiers(taille_disque DESC);
";

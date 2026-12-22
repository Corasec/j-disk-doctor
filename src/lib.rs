//! J Disk Doctor : comprendre, nettoyer et sauvegarder une machine Linux de développeur.
//!
//! Le code est organisé en bibliothèque (`lib.rs`) + un petit binaire (`main.rs`).
//! Intérêt : les tests d'intégration du dossier `tests/` peuvent utiliser
//! directement les modules déclarés ici.

// `pub mod x;` déclare un module : Rust cherche son code dans `src/x.rs`
// ou `src/x/mod.rs`. `pub` le rend visible hors de la bibliothèque.
pub mod applis;
pub mod atime;
pub mod caches;
pub mod cli;
pub mod commande;
pub mod corbeille;
pub mod date;
pub mod dev;
pub mod docker;
pub mod doublons;
pub mod erreur;
pub mod externe;
pub mod format;
pub mod historique;
pub mod index;
pub mod journal;
pub mod ouvrir;
pub mod panier;
pub mod partage;
pub mod planification;
pub mod plateforme;
pub mod preferences;
pub mod presse_papiers;
pub mod regles;
pub mod repartition;
pub mod ressources;
pub mod restauration;
pub mod risque;
pub mod scan;
pub mod snapshot;
pub mod surveillance;
pub mod textes;
pub mod types;
pub mod ui;

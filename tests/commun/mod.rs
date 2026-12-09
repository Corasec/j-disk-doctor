//! Outils partagés par plusieurs fichiers de tests. Un sous-dossier de
//! `tests/` n'est pas compilé comme un test à part : chaque fichier qui
//! en a besoin le déclare avec `mod commun;`.

#![allow(dead_code)]

pub mod photos;
pub mod systeme_factice;

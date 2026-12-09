//! Module Dev (E5, maquette 6) : les projets de l'utilisateur, leurs dossiers
//! régénérables, puis les outils installés et qui les utilise.
//!
//! - `reperes` : les fichiers qui disent ce qu'est un dossier (projet Node,
//!   Rust, site WordPress, environnement Python…), notés pendant le scan ;
//! - `projets` : les projets, leurs dossiers régénérables et leur état git ;
//! - `recettes` : la commande qui recrée un dossier régénérable (E5-12).

pub mod besoins;
pub mod inutilises;
pub mod outils;
pub mod projets;
pub mod recettes;
pub mod reperes;

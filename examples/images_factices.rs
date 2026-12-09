//! Fabrique des images factices dans un dossier personnel d'essai, pour
//! `scripts/essai-terminal.sh` (images similaires, E7-5) : une photo
//! inventée, sa version « reçue par messagerie » (redimensionnée, en JPEG),
//! une autre photo sans rapport et une photo HEIC (non examinée).
//!
//! Usage : `cargo run --release --example images_factices -- <dossier>`
//!
//! Les photos sont dessinées par le programme (ondes, cercles, grain) :
//! aucune image réelle, rien n'est stocké dans le dépôt.

use std::path::Path;

// `#[path]` : reprend le générateur des tests tel quel, sans le recopier.
#[path = "../tests/commun/photos.rs"]
mod photos;

fn ecrire(chemin: &Path, octets: &[u8]) {
    std::fs::create_dir_all(chemin.parent().expect("dossier parent")).expect("création du dossier");
    std::fs::write(chemin, octets).expect("écriture de l'image");
}

fn main() {
    let Some(dossier) = std::env::args_os().nth(1) else {
        eprintln!("usage : images_factices <dossier personnel d'essai>");
        std::process::exit(2);
    };
    let h = Path::new(&dossier);
    let original = photos::photo(21, 1800, 1350);
    ecrire(&h.join("Images/2024/plage.png"), &photos::png(&original));
    ecrire(
        &h.join("Téléchargements/plage-recue.jpg"),
        &photos::jpeg(&photos::redimensionner(&original, 1600, 1200), 95, None),
    );
    ecrire(
        &h.join("Images/2024/montagne.png"),
        &photos::png(&photos::photo(22, 1800, 1350)),
    );
    ecrire(&h.join("Images/iphone/IMG_0001.heic"), &[0u8; 1_200_000]);
}

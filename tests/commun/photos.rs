//! Photos inventées pour les tests des images similaires (E7-5) : dessinées
//! par le test lui-même, jamais stockées dans le dépôt.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageEncoder, ImageFormat, Rgb, RgbImage};

/// Une « photo » inventée : des ondes et des cercles qui dépendent de
/// `graine`, et un grain léger (comme le bruit d'un capteur) qui la rend
/// difficile à compresser, donc lourde.
pub fn photo(graine: u32, largeur: u32, hauteur: u32) -> RgbImage {
    let g = f64::from(graine);
    RgbImage::from_fn(largeur, hauteur, |x, y| {
        let u = f64::from(x) / f64::from(largeur);
        let v = f64::from(y) / f64::from(hauteur);
        let a = (u * (3.0 + g) * 3.1 + v * (2.0 + g * 0.7) * 2.3).sin();
        let b = ((u - 0.3 - g * 0.05) * (v + 0.2) * (9.0 + g)).cos();
        let c =
            (((u - 0.5).powi(2) + (v - 0.4 - g * 0.03).powi(2)).sqrt() * (14.0 + 3.0 * g)).sin();
        // Grain : un nombre pseudo-aléatoire tiré de la position.
        let h = (x.wrapping_mul(73_856_093)
            ^ y.wrapping_mul(19_349_663)
            ^ graine.wrapping_mul(83_492_791))
            % 25;
        let grain = f64::from(h) - 12.0;
        let lum = 128.0 + 50.0 * a + 40.0 * b + 30.0 * c + grain;
        let borne = |v: f64| v.clamp(0.0, 255.0) as u8;
        Rgb([
            borne(lum),
            borne(lum * 0.8 + 30.0 * b + grain),
            borne(255.0 - lum * 0.6 - grain),
        ])
    })
}

pub fn redimensionner(image: &RgbImage, largeur: u32, hauteur: u32) -> RgbImage {
    image::imageops::resize(image, largeur, hauteur, FilterType::Triangle)
}

pub fn png(image: &RgbImage) -> Vec<u8> {
    let mut octets = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut octets), ImageFormat::Png)
        .unwrap();
    octets
}

pub fn jpeg(image: &RgbImage, qualite: u8, exif: Option<Vec<u8>>) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut encodeur = JpegEncoder::new_with_quality(&mut octets, qualite);
    if let Some(exif) = exif {
        encodeur.set_exif_metadata(exif).unwrap();
    }
    encodeur
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    octets
}

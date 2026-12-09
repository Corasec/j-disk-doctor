//! Images similaires (E7-5) : la même photo redimensionnée, recompressée,
//! convertie ou pivotée, sans être une copie exacte.
//!
//! - **Quels fichiers** : ceux des doublons (données de l'utilisateur, D-14),
//!   au moins 1 Mo (index, D-21). Formats décodés en Rust pur : JPEG, PNG,
//!   WebP, GIF, TIFF, BMP. HEIC, AVIF et RAW sont comptés, pas examinés.
//! - **Empreinte** : l'image est décodée, remise à l'endroit (orientation
//!   EXIF), passée en niveaux de gris et réduite à une petite grille de
//!   moyennes. Un *dHash* note, pour chaque case, si elle est plus claire
//!   que sa voisine de droite : ce motif résiste au redimensionnement, à la
//!   recompression et aux petits changements de luminosité. Deux empreintes :
//!   une courte (9×8 cases, 64 bits) pour trier vite, une fine (17×16 cases,
//!   256 bits) pour confirmer.
//! - **Seuil strict** (D-44) : au plus 5 bits différents sur 64, au plus 20
//!   sur 256, et les mêmes proportions (à 2 % près). Une image presque unie
//!   (page blanche, ciel) n'est pas comparée : son motif ne veut rien dire.
//! - **Groupes sans chaîne** : chaque membre ressemble directement à
//!   l'exemplaire gardé (★), qui est la meilleure qualité.
//! - **Sécurité** : lecture seule ; décodage limité en taille et en mémoire
//!   (une « bombe de décompression » est écartée) ; un plantage du décodeur
//!   est rattrapé ; avant la corbeille, les deux images sont redécodées et
//!   doivent toujours se ressembler ([`verifier_avant_corbeille`]).

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use image::metadata::Orientation;
use image::{DynamicImage, GrayImage, ImageDecoder, ImageError, ImageReader, Limits};
use rayon::prelude::*;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use super::empreintes::{Cle, Empreintes};
use super::{Copie, Preferences, Raison, Selection, choisir_garde, ouvrir_verifie};
use crate::index::Index;
use crate::panier::{ExemplaireGarde, Identite};
use crate::regles::Regles;

/// Au plus 5 bits différents sur les 64 de l'empreinte courte.
pub const SEUIL_COURT: u32 = 5;
/// Au plus 20 bits différents sur les 256 de l'empreinte fine.
pub const SEUIL_FIN: u32 = 20;
/// Écart de proportions toléré (largeur / hauteur), relatif.
const ECART_PROPORTIONS: f64 = 0.02;
/// En dessous de cet écart type des niveaux de gris (sur 255), l'image est
/// presque unie : pas comparée.
const CONTRASTE_MIN: f64 = 3.0;
/// Mémoire au plus pour une image décodée (256 Mio : environ 85 millions de
/// pixels en couleurs). Au-delà, l'image est écartée.
const MAX_OCTETS: u64 = 256 * 1024 * 1024;
/// Largeur ou hauteur au plus.
const MAX_COTE: u32 = 40_000;
/// Décodages en même temps, au plus : borne la mémoire utilisée.
const FILS_MAX: usize = 4;

/// L'empreinte d'une image.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Empreinte {
    /// Dimensions, une fois l'image remise à l'endroit.
    pub largeur: u32,
    pub hauteur: u32,
    /// dHash 9×8 : 64 bits.
    pub courte: u64,
    /// dHash 17×16 : 256 bits.
    pub fine: [u64; 4],
}

impl Empreinte {
    pub fn pixels(&self) -> u64 {
        u64::from(self.largeur) * u64::from(self.hauteur)
    }
}

/// Pourquoi une image n'a pas d'empreinte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ecart {
    /// Format non reconnu, fichier abîmé, ou plantage du décodeur.
    Illisible,
    /// Plus grande que les limites de décodage (D-44).
    TropGrande,
    /// Presque unie : son motif ne permet pas de la comparer.
    Uniforme,
    /// Le fichier n'est plus celui du scan (pas gardé en mémoire).
    Change,
}

impl Ecart {
    pub fn explication(self) -> &'static str {
        match self {
            Ecart::Illisible => "illisible ou abîmée",
            Ecart::TropGrande => "trop grande pour être décodée sans risque",
            Ecart::Uniforme => "trop uniforme pour être comparée",
            Ecart::Change => "elle a changé depuis le scan",
        }
    }
}

/// Le résultat de l'analyse d'une image.
pub type Analyse = Result<Empreinte, Ecart>;

/// Ce que l'outil fait d'un fichier, d'après son extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    /// Un format décodé.
    Lisible,
    /// Une image qu'on ne sait pas décoder en Rust pur : comptée et
    /// signalée (« 120 photos HEIC non examinées »).
    NonExaminee(&'static str),
}

/// La sorte d'image d'un nom de fichier ; `None` si ce n'est pas une image
/// connue. Le contenu décide ensuite du décodeur : un `.jpg` qui est en fait
/// un PNG est lu comme un PNG.
pub fn sorte(nom: &OsStr) -> Option<Sorte> {
    let nom = nom.to_string_lossy().to_lowercase();
    let extension = nom.rsplit_once('.').map(|(_, e)| e)?;
    Some(match extension {
        "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "webp" | "gif" | "tif" | "tiff" | "bmp" => {
            Sorte::Lisible
        }
        "heic" | "heif" => Sorte::NonExaminee("HEIC"),
        "avif" => Sorte::NonExaminee("AVIF"),
        "cr2" | "cr3" | "crw" | "nef" | "nrw" | "arw" | "srf" | "sr2" | "dng" | "orf" | "rw2"
        | "raf" | "pef" | "srw" | "raw" | "x3f" | "3fr" | "rwl" | "iiq" | "erf" | "kdc" => {
            Sorte::NonExaminee("RAW")
        }
        _ => return None,
    })
}

// --- Décodage ----------------------------------------------------------------------

thread_local! {
    /// Vrai pendant un décodage, sur ce fil : un plantage y est rattrapé,
    /// et le gestionnaire de plantage de l'interface ne doit rien faire
    /// (voir [`plantage_rattrape`]).
    static DECODAGE: Cell<bool> = const { Cell::new(false) };
}

/// Le plantage en cours vient-il d'un décodeur d'image, rattrapé ? Le
/// gestionnaire de plantage de l'interface ne touche alors pas au terminal.
pub fn plantage_rattrape() -> bool {
    DECODAGE.with(Cell::get)
}

/// Analyse une image : décodage, puis empreinte. Le fichier doit être celui
/// du scan (même identité, même taille), ouvert sans suivre de lien.
pub fn analyser(chemin: &Path, identite: Identite, taille: u64) -> Analyse {
    // `catch_unwind` arrête un plantage (« panic ») au lieu de le laisser
    // remonter et fermer le programme. `AssertUnwindSafe` promet au
    // compilateur qu'aucune donnée à moitié modifiée ne survit au plantage :
    // vrai ici, tout ce que touche le décodage est jeté avec lui.
    DECODAGE.with(|d| d.set(true));
    let resultat = catch_unwind(AssertUnwindSafe(|| decoder(chemin, identite, taille)));
    DECODAGE.with(|d| d.set(false));
    resultat.unwrap_or(Err(Ecart::Illisible))
}

fn decoder(chemin: &Path, identite: Identite, taille: u64) -> Analyse {
    let mut fichier = ouvrir_verifie(chemin, identite, taille).map_err(|_| Ecart::Change)?;
    // Les premiers octets disent si c'est un JPEG, quel que soit son nom.
    let mut debut = [0u8; 3];
    let jpeg = fichier.read_exact(&mut debut).is_ok() && debut == [0xFF, 0xD8, 0xFF];
    fichier.rewind().map_err(|_| Ecart::Illisible)?;
    if jpeg {
        match decoder_jpeg(BufReader::new(fichier)) {
            // Un JPEG que la voie rapide refuse (CMYK…) : on retente avec
            // le décodeur général, depuis le début du fichier.
            Err(Ecart::Illisible) => {}
            resultat => return resultat,
        }
        fichier = ouvrir_verifie(chemin, identite, taille).map_err(|_| Ecart::Change)?;
    }
    decoder_general(BufReader::new(fichier))
}

/// JPEG, la grande majorité des photos : décodé **directement en niveaux de
/// gris** (zune-jpeg ne calcule pas les couleurs), quatre fois plus vite.
fn decoder_jpeg(lecteur: BufReader<File>) -> Analyse {
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::Luma)
        .set_max_width(usize::from(u16::MAX))
        .set_max_height(usize::from(u16::MAX));
    let mut decodeur = JpegDecoder::new_with_options(lecteur, options);
    decodeur.decode_headers().map_err(|_| Ecart::Illisible)?;
    let infos = decodeur.info().ok_or(Ecart::Illisible)?;
    let (largeur, hauteur) = (u32::from(infos.width), u32::from(infos.height));
    // Les dimensions annoncées par l'en-tête, avant de rien allouer (une
    // bombe de décompression s'arrête ici). Le décodeur garde les trois
    // couleurs en cours de route : le budget compte trois octets par pixel.
    if largeur > MAX_COTE
        || hauteur > MAX_COTE
        || u64::from(largeur) * u64::from(hauteur) * 3 > MAX_OCTETS
    {
        return Err(Ecart::TropGrande);
    }
    let orientation = decodeur
        .exif()
        .and_then(|exif| Orientation::from_exif_chunk(exif))
        .unwrap_or(Orientation::NoTransforms);
    let pixels = decodeur.decode().map_err(|_| Ecart::Illisible)?;
    let gris = GrayImage::from_raw(largeur, hauteur, pixels).ok_or(Ecart::Illisible)?;
    let mut image = DynamicImage::ImageLuma8(gris);
    image.apply_orientation(orientation);
    empreinte_de(&image)
}

/// Les autres formats (PNG, WebP, GIF, TIFF, BMP), avec les limites de la
/// crate `image`.
fn decoder_general(lecteur: BufReader<File>) -> Analyse {
    let mut lecteur = ImageReader::new(lecteur)
        .with_guessed_format()
        .map_err(|_| Ecart::Illisible)?;
    // `Limits` est « non exhaustive » : on part des valeurs par défaut et on
    // change les champs un par un.
    let mut limites = Limits::default();
    limites.max_image_width = Some(MAX_COTE);
    limites.max_image_height = Some(MAX_COTE);
    limites.max_alloc = Some(MAX_OCTETS);
    lecteur.limits(limites);
    let mut decodeur = lecteur.into_decoder().map_err(ecart)?;
    // La taille annoncée par l'en-tête, avant de rien allouer : une bombe de
    // décompression (quelques Ko qui annoncent des milliards de pixels)
    // s'arrête ici.
    if decodeur.total_bytes() > MAX_OCTETS {
        return Err(Ecart::TropGrande);
    }
    let orientation = decodeur.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decodeur).map_err(ecart)?;
    image.apply_orientation(orientation);
    empreinte_de(&image)
}

fn ecart(erreur: ImageError) -> Ecart {
    match erreur {
        ImageError::Limits(_) => Ecart::TropGrande,
        _ => Ecart::Illisible,
    }
}

/// L'empreinte d'une image décodée.
pub fn empreinte_de(image: &DynamicImage) -> Analyse {
    let (largeur, hauteur) = (image.width(), image.height());
    if largeur < 17 || hauteur < 16 {
        return Err(Ecart::Illisible);
    }
    // Niveaux de gris et couleurs 8 bits (presque toutes les photos) : lus
    // tels quels. Les autres (transparence, 16 bits…) sont convertis d'abord.
    let (courte, fine) = match image {
        DynamicImage::ImageLuma8(gris) => grilles::<1>(gris.as_raw(), largeur as usize),
        DynamicImage::ImageRgb8(rgb) => grilles::<3>(rgb.as_raw(), largeur as usize),
        autre => grilles::<1>(autre.to_luma8().as_raw(), largeur as usize),
    };
    if ecart_type(&fine) < CONTRASTE_MIN {
        return Err(Ecart::Uniforme);
    }
    let bits_courts = dhash(&courte, 9, 8);
    let bits_fins = dhash(&fine, 17, 16);
    Ok(Empreinte {
        largeur,
        hauteur,
        courte: bits_courts[0],
        fine: [bits_fins[0], bits_fins[1], bits_fins[2], bits_fins[3]],
    })
}

/// Une grille de moyennes en cours de remplissage.
struct Grille {
    colonnes: usize,
    lignes: usize,
    hauteur: usize,
    /// La case de chaque colonne de pixels, calculée une seule fois.
    case_x: Vec<usize>,
    sommes: Vec<u64>,
}

impl Grille {
    fn nouvelle(colonnes: usize, lignes: usize, largeur: usize, hauteur: usize) -> Self {
        Self {
            colonnes,
            lignes,
            hauteur,
            case_x: (0..largeur).map(|x| x * colonnes / largeur).collect(),
            sommes: vec![0; colonnes * lignes],
        }
    }

    /// Le rang de la première case de la ligne de cases où tombe la ligne
    /// de pixels `y`.
    fn debut(&self, y: usize) -> usize {
        (y * self.lignes / self.hauteur) * self.colonnes
    }

    /// La moyenne de chaque case. Le nombre de pixels d'une case se déduit
    /// de ses colonnes et de ses lignes : inutile de les compter un par un.
    fn moyennes(&self) -> Vec<f64> {
        let mut par_colonne = vec![0u64; self.colonnes];
        for &c in &self.case_x {
            par_colonne[c] += 1;
        }
        let mut par_ligne = vec![0u64; self.lignes];
        for y in 0..self.hauteur {
            par_ligne[y * self.lignes / self.hauteur] += 1;
        }
        self.sommes
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let n = par_colonne[i % self.colonnes] * par_ligne[i / self.colonnes];
                if n == 0 { 0.0 } else { s as f64 / n as f64 }
            })
            .collect()
    }
}

/// Les deux grilles de moyennes (9×8 et 17×16), en un seul passage sur les
/// pixels. `CANAUX` : 1 (niveaux de gris) ou 3 (rouge, vert, bleu, convertis
/// en gris au passage). Un paramètre `const` : le compilateur produit une
/// version de la fonction pour chaque valeur, sans test dans la boucle.
fn grilles<const CANAUX: usize>(pixels: &[u8], largeur: usize) -> (Vec<f64>, Vec<f64>) {
    let hauteur = pixels.len() / (largeur * CANAUX);
    let mut courte = Grille::nouvelle(9, 8, largeur, hauteur);
    let mut fine = Grille::nouvelle(17, 16, largeur, hauteur);
    for (y, ligne) in pixels.chunks_exact(largeur * CANAUX).enumerate() {
        let (debut_c, debut_f) = (courte.debut(y), fine.debut(y));
        // `as_chunks` : des morceaux de taille fixe, connue à la compilation.
        for (x, p) in ligne.as_chunks::<CANAUX>().0.iter().enumerate() {
            let gris = if CANAUX == 1 {
                u64::from(p[0])
            } else {
                // Luminance (pondération usuelle 0,30 / 0,59 / 0,11), en entiers.
                (77 * u64::from(p[0]) + 150 * u64::from(p[1]) + 29 * u64::from(p[2])) >> 8
            };
            courte.sommes[debut_c + courte.case_x[x]] += gris;
            fine.sommes[debut_f + fine.case_x[x]] += gris;
        }
    }
    (courte.moyennes(), fine.moyennes())
}

fn ecart_type(valeurs: &[f64]) -> f64 {
    let n = valeurs.len() as f64;
    let moyenne = valeurs.iter().sum::<f64>() / n;
    (valeurs.iter().map(|v| (v - moyenne).powi(2)).sum::<f64>() / n).sqrt()
}

/// dHash d'une grille de `colonnes` × `lignes` : un bit par paire de cases
/// voisines d'une même ligne, à 1 si celle de gauche est plus sombre.
/// `(colonnes - 1) × lignes` bits, rangés par mots de 64.
pub fn dhash(grille: &[f64], colonnes: usize, lignes: usize) -> Vec<u64> {
    let bits = (colonnes - 1) * lignes;
    let mut mots = vec![0u64; bits.div_ceil(64)];
    let mut k = 0;
    for y in 0..lignes {
        for x in 0..colonnes - 1 {
            if grille[y * colonnes + x] < grille[y * colonnes + x + 1] {
                mots[k / 64] |= 1 << (k % 64);
            }
            k += 1;
        }
    }
    mots
}

// --- Comparaison -------------------------------------------------------------------

/// Bits différents des empreintes fines (0 à 256).
pub fn distance_fine(a: &Empreinte, b: &Empreinte) -> u32 {
    a.fine
        .iter()
        .zip(&b.fine)
        .map(|(x, y)| (x ^ y).count_ones())
        .sum()
}

fn memes_proportions(a: &Empreinte, b: &Empreinte) -> bool {
    let ra = f64::from(a.largeur) / f64::from(a.hauteur);
    let rb = f64::from(b.largeur) / f64::from(b.hauteur);
    (ra - rb).abs() / ra.max(rb) <= ECART_PROPORTIONS
}

/// Deux images sont-elles des versions l'une de l'autre (seuil strict) ?
pub fn proches(a: &Empreinte, b: &Empreinte) -> bool {
    memes_proportions(a, b)
        && (a.courte ^ b.courte).count_ones() <= SEUIL_COURT
        && distance_fine(a, b) <= SEUIL_FIN
}

/// Ressemblance affichée, en pour cent (d'après l'empreinte fine).
pub fn ressemblance(a: &Empreinte, b: &Empreinte) -> u8 {
    let d = distance_fine(a, b);
    ((256 - d) * 100 / 256) as u8
}

// --- Groupes -----------------------------------------------------------------------

/// Une image et son empreinte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSimilaire {
    pub copie: Copie,
    pub empreinte: Empreinte,
}

/// Des images qui sont des versions les unes des autres.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupeImages {
    pub images: Vec<ImageSimilaire>,
    /// L'exemplaire gardé (★), rang dans `images`.
    pub garde: usize,
    pub raison: Raison,
}

impl GroupeImages {
    pub fn exemplaire_garde(&self) -> &ImageSimilaire {
        &self.images[self.garde]
    }

    /// Ressemblance de l'image `rang` avec l'exemplaire gardé, en pour cent.
    pub fn ressemblance(&self, rang: usize) -> u8 {
        ressemblance(
            &self.images[rang].empreinte,
            &self.exemplaire_garde().empreinte,
        )
    }

    /// Les images qui peuvent partir : toutes sauf l'exemplaire gardé et les
    /// protégées.
    pub fn supprimables(&self) -> impl Iterator<Item = &ImageSimilaire> {
        self.images
            .iter()
            .enumerate()
            .filter(move |(i, im)| *i != self.garde && im.copie.supprimable())
            .map(|(_, im)| im)
    }

    /// Ce que libère la suppression de toutes les images supprimables.
    pub fn gain(&self) -> u64 {
        self.supprimables().map(|im| im.copie.taille_disque).sum()
    }

    /// Change l'exemplaire gardé.
    pub fn garder(&mut self, rang: usize) {
        if rang < self.images.len() {
            self.garde = rang;
            self.raison = Raison::Choisi;
        }
    }

    /// Le renseignement que le panier garde pour une image de ce groupe :
    /// revérifiée par ressemblance avant la corbeille.
    pub fn pour_le_panier(&self) -> ExemplaireGarde {
        let garde = &self.exemplaire_garde().copie;
        ExemplaireGarde {
            chemin: garde.chemin.clone(),
            identite: garde.identite,
            presque: None,
            image: true,
        }
    }
}

/// L'exemplaire gardé proposé : la meilleure résolution, puis à résolution
/// égale le fichier le plus lourd (le moins compressé, à 5 % près), puis les
/// règles des doublons (D-14 : dossier de référence, hors des dossiers de
/// passage, chemin court, le plus ancien).
pub fn choisir_garde_image(
    images: &[ImageSimilaire],
    preferences: &Preferences,
) -> (usize, Raison) {
    let pixels_max = images
        .iter()
        .map(|im| im.empreinte.pixels())
        .max()
        .unwrap_or(0);
    let meilleurs: Vec<usize> = (0..images.len())
        .filter(|&i| images[i].empreinte.pixels() == pixels_max)
        .collect();
    if let [seul] = meilleurs[..] {
        return (seul, Raison::MeilleureResolution);
    }
    let taille_max = meilleurs
        .iter()
        .map(|&i| images[i].copie.taille)
        .max()
        .unwrap_or(0);
    let lourds: Vec<usize> = meilleurs
        .into_iter()
        .filter(|&i| images[i].copie.taille * 100 >= taille_max * 95)
        .collect();
    if let [seul] = lourds[..] {
        return (seul, Raison::MoinsCompressee);
    }
    let copies: Vec<Copie> = lourds.iter().map(|&i| images[i].copie.clone()).collect();
    let (rang, raison) = choisir_garde(&copies, preferences);
    (lourds[rang], raison)
}

/// Forme les groupes. Les images sont prises de la meilleure à la moins
/// bonne ; chacune encore libre devient la référence d'un groupe, avec les
/// images libres qui lui ressemblent **directement** (pas de chaîne : si A
/// ressemble à B et B à C, sans que A ressemble à C, A et C ne sont pas
/// ensemble). Les groupes sont rangés du plus gros gain au plus petit.
pub fn grouper(mut images: Vec<ImageSimilaire>, preferences: &Preferences) -> Vec<GroupeImages> {
    // Un seul nom par fichier réel (liens physiques, E7-2).
    let mut vues = HashSet::new();
    images.retain(|im| vues.insert(im.copie.identite));
    images.sort_by_key(|im| {
        (
            std::cmp::Reverse(im.empreinte.pixels()),
            std::cmp::Reverse(im.copie.taille),
        )
    });
    let mut pris = vec![false; images.len()];
    let mut groupes = Vec::new();
    for i in 0..images.len() {
        if pris[i] {
            continue;
        }
        let membres: Vec<usize> = std::iter::once(i)
            .chain(
                (i + 1..images.len())
                    .filter(|&j| !pris[j] && proches(&images[i].empreinte, &images[j].empreinte)),
            )
            .collect();
        if membres.len() < 2 {
            continue;
        }
        let mut groupe: Vec<ImageSimilaire> = membres.iter().map(|&j| images[j].clone()).collect();
        let (garde, _) = choisir_garde_image(&groupe, preferences);
        // Chaque membre doit ressembler directement à l'exemplaire gardé
        // (il peut différer de la référence quand deux images sont à égalité).
        let reference = groupe[garde].empreinte;
        groupe.retain(|im| proches(&im.empreinte, &reference));
        let (garde, raison) = choisir_garde_image(&groupe, preferences);
        let groupe = GroupeImages {
            images: groupe,
            garde,
            raison,
        };
        if groupe.images.len() >= 2 && groupe.gain() > 0 {
            for &j in &membres {
                if groupe
                    .images
                    .iter()
                    .any(|im| im.copie.identite == images[j].copie.identite)
                {
                    pris[j] = true;
                }
            }
            groupes.push(groupe);
        }
    }
    groupes.sort_by_key(|g| std::cmp::Reverse(g.gain()));
    groupes
}

// --- Recherche ---------------------------------------------------------------------

/// L'avancement de la recherche, lu par l'interface pendant qu'elle tourne.
#[derive(Debug, Default)]
pub struct AvancementImages {
    pub images_total: AtomicU64,
    pub images_faites: AtomicU64,
    /// Images vraiment décodées (les autres viennent de la mémoire).
    pub decodees: AtomicU64,
    annule: AtomicBool,
}

impl AvancementImages {
    pub fn annuler(&self) {
        self.annule.store(true, Ordering::Relaxed);
    }

    pub fn est_annule(&self) -> bool {
        self.annule.load(Ordering::Relaxed)
    }
}

/// Les images à examiner, et celles qu'on ne sait pas décoder.
#[derive(Debug, Default)]
pub struct Candidates {
    pub images: Vec<Copie>,
    /// Par sorte (« HEIC », « RAW »…), le nombre d'images non examinées.
    pub non_examinees: BTreeMap<&'static str, u64>,
}

/// Les images de l'index, avec le filtre des doublons (données de
/// l'utilisateur seulement). `deja_proposees` : fichiers déjà proposés comme
/// doublons exacts, pas proposés une seconde fois.
pub fn candidates(
    index: &Index,
    regles: &Regles,
    deja_proposees: &HashSet<PathBuf>,
) -> anyhow::Result<Candidates> {
    let mut selection = Selection::nouvelle(index, regles)?;
    let mut resultat = Candidates::default();
    for (dossier, f) in index.tous_les_fichiers()? {
        // L'extension d'abord : elle ne coûte rien.
        let Some(sorte) = sorte(&f.nom) else {
            continue;
        };
        let Some(copie) = selection.copie(dossier, &f)? else {
            continue;
        };
        if deja_proposees.contains(&copie.chemin) {
            continue;
        }
        match sorte {
            Sorte::Lisible => resultat.images.push(copie),
            Sorte::NonExaminee(nom) => *resultat.non_examinees.entry(nom).or_default() += 1,
        }
    }
    Ok(resultat)
}

fn cle(copie: &Copie) -> Cle {
    Cle {
        peripherique: copie.identite.peripherique,
        inode: copie.identite.inode,
        taille: copie.taille,
        modifie: copie.modifie,
    }
}

/// Analyse chaque image : depuis la mémoire si elle n'a pas changé, sinon en
/// la décodant (quelques-unes à la fois, en parallèle). Les nouvelles
/// analyses sont gardées en mémoire, même si la recherche est annulée.
pub fn analyser_toutes(
    images: Vec<Copie>,
    memoire: &mut Empreintes,
    avancement: &AvancementImages,
) -> anyhow::Result<Vec<(Copie, Analyse)>> {
    avancement
        .images_total
        .store(images.len() as u64, Ordering::Relaxed);
    let mut connues = Vec::new();
    let mut a_decoder = Vec::new();
    for copie in images {
        match memoire.lire(cle(&copie))? {
            Some(analyse) => connues.push((copie, analyse)),
            None => a_decoder.push(copie),
        }
    }
    avancement
        .images_faites
        .store(connues.len() as u64, Ordering::Relaxed);

    let fils = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .min(FILS_MAX);
    let groupe_de_fils = rayon::ThreadPoolBuilder::new().num_threads(fils).build()?;
    // `install` fait tourner le calcul dans ce groupe de fils, pas dans
    // celui de tout le programme : au plus `FILS_MAX` décodages à la fois.
    let decodees: Vec<(Copie, Analyse)> = groupe_de_fils.install(|| {
        a_decoder
            .into_par_iter()
            .filter_map(|copie| {
                if avancement.est_annule() {
                    return None;
                }
                let analyse = analyser(&copie.chemin, copie.identite, copie.taille);
                avancement.decodees.fetch_add(1, Ordering::Relaxed);
                avancement.images_faites.fetch_add(1, Ordering::Relaxed);
                Some((copie, analyse))
            })
            .collect()
    });
    let a_noter: Vec<(Cle, Analyse)> = decodees
        .iter()
        .filter(|(_, a)| *a != Err(Ecart::Change))
        .map(|(c, a)| (cle(c), *a))
        .collect();
    memoire.noter(&a_noter)?;
    connues.extend(decodees);
    Ok(connues)
}

/// Ce que trouve la recherche d'images similaires.
#[derive(Debug, Default)]
pub struct ResultatsImages {
    pub groupes: Vec<GroupeImages>,
    /// Images examinées (avec une empreinte).
    pub examinees: u64,
    /// Par sorte (« HEIC », « RAW »…), les images non examinées.
    pub non_examinees: BTreeMap<&'static str, u64>,
    /// Images écartées, par raison.
    pub ecartees: BTreeMap<&'static str, u64>,
}

/// Toute la recherche : candidates, analyses (mémoire ou décodage), groupes.
/// Après une recherche complète, la mémoire oublie les fichiers disparus.
pub fn rechercher(
    index: &Index,
    regles: &Regles,
    preferences: &Preferences,
    memoire: &mut Empreintes,
    deja_proposees: &HashSet<PathBuf>,
    avancement: &AvancementImages,
) -> anyhow::Result<ResultatsImages> {
    let candidates = candidates(index, regles, deja_proposees)?;
    let presentes: HashSet<Cle> = candidates.images.iter().map(cle).collect();
    let analyses = analyser_toutes(candidates.images, memoire, avancement)?;
    if !avancement.est_annule() {
        memoire.oublier_sauf(&presentes)?;
    }
    let mut resultats = ResultatsImages {
        non_examinees: candidates.non_examinees,
        ..ResultatsImages::default()
    };
    let mut avec_empreinte = Vec::new();
    for (copie, analyse) in analyses {
        match analyse {
            Ok(empreinte) => avec_empreinte.push(ImageSimilaire { copie, empreinte }),
            Err(e) => *resultats.ecartees.entry(e.explication()).or_default() += 1,
        }
    }
    resultats.examinees = avec_empreinte.len() as u64;
    resultats.groupes = grouper(avec_empreinte, preferences);
    Ok(resultats)
}

/// Juste avant de mettre une image similaire à la corbeille (équivalent de
/// S-14) : elle et l'exemplaire gardé sont redécodés ; l'exemplaire gardé
/// doit être toujours là, le même, et les deux doivent encore se ressembler.
/// Sinon, l'image reste en place.
pub fn verifier_avant_corbeille(
    copie: &Path,
    identite_copie: Identite,
    garde: &ExemplaireGarde,
) -> Result<(), String> {
    let taille = std::fs::symlink_metadata(copie)
        .map_err(|_| "l'image n'existe plus".to_string())?
        .len();
    let a = analyser(copie, identite_copie, taille)
        .map_err(|e| format!("l'image ne peut plus être comparée ({})", e.explication()))?;
    let taille_garde = std::fs::symlink_metadata(&garde.chemin)
        .map_err(|_| "l'exemplaire gardé n'existe plus".to_string())?
        .len();
    let b = analyser(&garde.chemin, garde.identite, taille_garde).map_err(|e| {
        format!(
            "l'exemplaire gardé ne peut plus être comparé ({})",
            e.explication()
        )
    })?;
    if !proches(&a, &b) {
        return Err("elle ne ressemble plus assez à l'exemplaire gardé".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empreinte(courte: u64, fine: [u64; 4]) -> Empreinte {
        Empreinte {
            largeur: 4000,
            hauteur: 3000,
            courte,
            fine,
        }
    }

    fn image(nom: &str, inode: u64, e: Empreinte, taille: u64) -> ImageSimilaire {
        ImageSimilaire {
            copie: Copie {
                chemin: PathBuf::from(format!("/home/ana/Images/{nom}")),
                identite: Identite {
                    peripherique: 1,
                    inode,
                },
                taille,
                taille_disque: taille,
                modifie: 0,
                protegee: false,
                dossier: None,
            },
            empreinte: e,
        }
    }

    #[test]
    fn le_dhash_note_les_cases_plus_sombres_que_leur_voisine() {
        // Une ligne qui monte puis descend : 10 < 20 (1), 20 > 5 (0).
        let grille = [10.0, 20.0, 5.0];
        assert_eq!(dhash(&grille, 3, 1), vec![0b01]);
    }

    #[test]
    fn chaque_case_vaut_la_moyenne_des_pixels_qu_elle_couvre() {
        // 17 × 16 pixels qui valent 10 × leur colonne : dans la grille fine,
        // une colonne de pixels par case ; dans la courte (9 cases pour 17
        // colonnes), la première case couvre les colonnes 0 et 1.
        let pixels: Vec<u8> = (0..16).flat_map(|_| (0..17).map(|x| x * 10)).collect();

        let (courte, fine) = grilles::<1>(&pixels, 17);

        assert_eq!(fine[..3], [0.0, 10.0, 20.0]);
        assert_eq!(fine[17], 0.0, "deuxième ligne de cases");
        assert_eq!(courte[0], 5.0);
    }

    #[test]
    fn les_couleurs_sont_converties_en_gris() {
        // Un gris moyen en couleurs (100, 100, 100) reste 100.
        let pixels = vec![100u8; 17 * 16 * 3];
        let (_, fine) = grilles::<3>(&pixels, 17);
        assert!(fine.iter().all(|&v| v == 100.0), "{fine:?}");
    }

    #[test]
    fn une_image_unie_est_ecartee() {
        let unie = DynamicImage::new_luma8(400, 300);
        assert_eq!(empreinte_de(&unie), Err(Ecart::Uniforme));
    }

    #[test]
    fn les_proportions_doivent_etre_les_memes() {
        let a = empreinte(0, [0; 4]);
        let b = Empreinte {
            largeur: 3000,
            hauteur: 3000,
            ..a
        };
        let c = Empreinte {
            largeur: 1600,
            hauteur: 1200,
            ..a
        };
        assert!(!proches(&a, &b));
        assert!(proches(&a, &c));
    }

    #[test]
    fn les_deux_empreintes_doivent_etre_proches() {
        let a = empreinte(0, [0; 4]);
        assert!(proches(&a, &empreinte(0b11111, [0xFFFFF, 0, 0, 0])));
        assert!(
            !proches(&a, &empreinte(0b111111, [0, 0, 0, 0])),
            "6 bits sur 64"
        );
        assert!(
            !proches(&a, &empreinte(0, [0x1FFFFF, 0, 0, 0])),
            "21 bits sur 256"
        );
    }

    #[test]
    fn la_ressemblance_se_compte_sur_l_empreinte_fine() {
        let a = empreinte(0, [0; 4]);
        assert_eq!(ressemblance(&a, &a), 100);
        assert_eq!(ressemblance(&a, &empreinte(0, [0xFFFF, 0, 0, 0])), 93);
    }

    #[test]
    fn pas_de_chaine_chaque_membre_ressemble_au_garde() {
        // A ressemble à B (4 bits), B à C (4 bits), A pas à C (8 bits).
        let a = image("a.jpg", 1, empreinte(0, [0; 4]), 3_000_000);
        let b = image("b.jpg", 2, empreinte(0b1111, [0b1111, 0, 0, 0]), 2_000_000);
        let c = image(
            "c.jpg",
            3,
            empreinte(0b1111_1111, [0b1111_1111, 0, 0, 0]),
            1_000_000,
        );

        let groupes = grouper(vec![c, b, a], &Preferences::default());

        assert_eq!(groupes.len(), 1);
        let noms: Vec<_> = groupes[0]
            .images
            .iter()
            .map(|im| im.copie.chemin.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(noms, ["a.jpg", "b.jpg"]);
    }

    #[test]
    fn le_garde_est_la_meilleure_resolution_puis_le_moins_compresse() {
        let grande = image("grande.jpg", 1, empreinte(0, [0; 4]), 1_000_000);
        let petite = image(
            "petite.jpg",
            2,
            Empreinte {
                largeur: 1600,
                hauteur: 1200,
                ..empreinte(0, [0; 4])
            },
            5_000_000,
        );
        let lourde = image("lourde.png", 3, empreinte(0, [0; 4]), 9_000_000);
        let preferences = Preferences::default();

        assert_eq!(
            choisir_garde_image(&[petite.clone(), grande.clone()], &preferences),
            (1, Raison::MeilleureResolution)
        );
        assert_eq!(
            choisir_garde_image(&[grande, petite, lourde], &preferences),
            (2, Raison::MoinsCompressee)
        );
    }

    #[test]
    fn une_image_protegee_n_est_jamais_proposee() {
        let mut protegee = image("vieille.jpg", 2, empreinte(0, [0; 4]), 1_000_000);
        protegee.copie.protegee = true;
        let grande = image("grande.jpg", 1, empreinte(0, [0; 4]), 4_000_000);

        let groupes = grouper(vec![protegee, grande], &Preferences::default());

        // La seule autre image est protégée : rien à gagner, pas de groupe.
        assert!(groupes.is_empty());
    }

    #[test]
    fn les_extensions_disent_ce_qui_est_examine() {
        assert_eq!(sorte(OsStr::new("IMG_0001.JPG")), Some(Sorte::Lisible));
        assert_eq!(
            sorte(OsStr::new("IMG_0002.heic")),
            Some(Sorte::NonExaminee("HEIC"))
        );
        assert_eq!(
            sorte(OsStr::new("DSC_3.NEF")),
            Some(Sorte::NonExaminee("RAW"))
        );
        assert_eq!(sorte(OsStr::new("notes.txt")), None);
        assert_eq!(sorte(OsStr::new("sans-extension")), None);
    }
}

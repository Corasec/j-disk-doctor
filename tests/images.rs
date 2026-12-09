//! Images similaires (E7-5) de bout en bout, sur des photos inventées que le
//! test dessine lui-même (ondes, cercles, grain), puis redimensionne,
//! recompresse, convertit ou pivote. Aucune image n'est stockée dans le dépôt.

use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageEncoder, ImageFormat, Rgb, RgbImage};
use j_disk_doctor::doublons::Preferences;
use j_disk_doctor::doublons::empreintes::Empreintes;
use j_disk_doctor::doublons::images::{
    self, AvancementImages, Ecart, Empreinte, analyser, proches, ressemblance,
};
use j_disk_doctor::index::{Index, Scan, enregistrer};
use j_disk_doctor::panier::{ExemplaireGarde, Identite};
use j_disk_doctor::regles::{Environnement, Regles};
use j_disk_doctor::scan::parcours::{Options, SEUIL_GROS_FICHIER, scanner};
use j_disk_doctor::scan::progression::Progression;
use tempfile::TempDir;

/// Une « photo » inventée : des ondes et des cercles qui dépendent de
/// `graine`, et un grain léger (comme le bruit d'un capteur) qui la rend
/// difficile à compresser, donc lourde.
fn photo(graine: u32, largeur: u32, hauteur: u32) -> RgbImage {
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

fn redimensionner(image: &RgbImage, largeur: u32, hauteur: u32) -> RgbImage {
    image::imageops::resize(image, largeur, hauteur, FilterType::Triangle)
}

fn png(image: &RgbImage) -> Vec<u8> {
    let mut octets = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut octets), ImageFormat::Png)
        .unwrap();
    octets
}

fn jpeg(image: &RgbImage, qualite: u8, exif: Option<Vec<u8>>) -> Vec<u8> {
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

/// Les données EXIF minimales d'une orientation (6 : à tourner d'un quart
/// de tour vers la droite pour l'afficher).
fn exif_orientation(valeur: u8) -> Vec<u8> {
    vec![
        b'I', b'I', 0x2A, 0x00, 8, 0, 0, 0, // en-tête TIFF, petit-boutiste
        1, 0, // une seule entrée
        0x12, 0x01, 3, 0, 1, 0, 0, 0, valeur, 0, 0, 0, // Orientation (SHORT)
        0, 0, 0, 0, // pas d'autre répertoire
    ]
}

fn ecrire(chemin: &Path, octets: &[u8]) -> PathBuf {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, octets).unwrap();
    chemin.to_path_buf()
}

fn identite(chemin: &Path) -> (Identite, u64) {
    let m = fs::metadata(chemin).unwrap();
    (
        Identite {
            peripherique: m.dev(),
            inode: m.ino(),
        },
        m.len(),
    )
}

fn analyse(chemin: &Path) -> Result<Empreinte, Ecart> {
    let (identite, taille) = identite(chemin);
    analyser(chemin, identite, taille)
}

// --- Ce qui se ressemble, ce qui ne se ressemble pas ---------------------------------

#[test]
fn une_photo_redimensionnee_recompressee_ou_convertie_ressemble_a_l_originale() {
    // Préparer : l'original en PNG, et ce qu'en font une messagerie, un
    // export pour le web, une conversion
    let dossier = TempDir::new().unwrap();
    let original = photo(1, 1600, 1200);
    let fichiers = [
        ecrire(&dossier.path().join("original.png"), &png(&original)),
        ecrire(
            &dossier.path().join("messagerie.jpg"),
            &jpeg(&redimensionner(&original, 800, 600), 70, None),
        ),
        ecrire(
            &dossier.path().join("web.jpg"),
            &jpeg(&redimensionner(&original, 1024, 768), 40, None),
        ),
        ecrire(
            &dossier.path().join("converti.jpg"),
            &jpeg(&original, 90, None),
        ),
    ];

    // Agir
    let empreintes: Vec<Empreinte> = fichiers.iter().map(|f| analyse(f).unwrap()).collect();

    // Vérifier : chaque version ressemble à l'original, à plus de 92 %
    for (fichier, e) in fichiers.iter().zip(&empreintes).skip(1) {
        assert!(
            proches(&empreintes[0], e),
            "{} : ressemblance {} %",
            fichier.display(),
            ressemblance(&empreintes[0], e)
        );
        assert!(ressemblance(&empreintes[0], e) >= 92);
    }
    assert_eq!((empreintes[1].largeur, empreintes[1].hauteur), (800, 600));
}

#[test]
fn des_photos_differentes_ne_se_ressemblent_pas() {
    let dossier = TempDir::new().unwrap();
    let empreintes: Vec<Empreinte> = (1..=6)
        .map(|graine| {
            let f = ecrire(
                &dossier.path().join(format!("photo-{graine}.jpg")),
                &jpeg(&photo(graine, 800, 600), 85, None),
            );
            analyse(&f).unwrap()
        })
        .collect();

    for (i, a) in empreintes.iter().enumerate() {
        for (j, b) in empreintes.iter().enumerate().skip(i + 1) {
            assert!(
                !proches(a, b),
                "photos {} et {} : ressemblance {} %",
                i + 1,
                j + 1,
                ressemblance(a, b)
            );
        }
    }
}

#[test]
fn un_recadrage_n_est_pas_rapproche_en_mode_strict() {
    // Seuil strict (D-44) : seulement la même image, pas un autre cadrage.
    let dossier = TempDir::new().unwrap();
    let original = photo(2, 1600, 1200);
    let recadree = image::imageops::crop_imm(&original, 160, 120, 1280, 960).to_image();
    let a = analyse(&ecrire(
        &dossier.path().join("a.jpg"),
        &jpeg(&original, 90, None),
    ))
    .unwrap();
    let b = analyse(&ecrire(
        &dossier.path().join("b.jpg"),
        &jpeg(&recadree, 90, None),
    ))
    .unwrap();

    assert!(!proches(&a, &b), "ressemblance {} %", ressemblance(&a, &b));
}

#[test]
fn une_photo_pivotee_par_son_etiquette_exif_ressemble_a_l_originale() {
    // Préparer : les pixels couchés, et l'étiquette qui dit de les redresser
    let dossier = TempDir::new().unwrap();
    let original = photo(3, 1200, 900);
    let couchee = image::imageops::rotate270(&original);
    let droite = ecrire(
        &dossier.path().join("droite.jpg"),
        &jpeg(&original, 90, None),
    );
    let pivotee = ecrire(
        &dossier.path().join("pivotee.jpg"),
        &jpeg(&couchee, 90, Some(exif_orientation(6))),
    );

    // Agir
    let a = analyse(&droite).unwrap();
    let b = analyse(&pivotee).unwrap();

    // Vérifier : remise à l'endroit, elle a les dimensions de l'original
    assert_eq!((b.largeur, b.hauteur), (1200, 900));
    assert!(proches(&a, &b), "ressemblance {} %", ressemblance(&a, &b));
}

// --- Fichiers piégés ou abîmés ----------------------------------------------------------

/// CRC-32 des blocs PNG (polynôme 0xEDB88320).
fn crc32(octets: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &o in octets {
        crc ^= u32::from(o);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn bloc_png(sorte: &[u8; 4], donnees: &[u8]) -> Vec<u8> {
    let mut bloc = (donnees.len() as u32).to_be_bytes().to_vec();
    let mut corps = sorte.to_vec();
    corps.extend_from_slice(donnees);
    bloc.extend_from_slice(&corps);
    bloc.extend_from_slice(&crc32(&corps).to_be_bytes());
    bloc
}

#[test]
fn une_bombe_de_decompression_est_ecartee_sans_rien_allouer() {
    // Préparer : quelques octets qui annoncent 30 000 × 30 000 pixels
    // (2,7 Go une fois décodés)
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&30_000u32.to_be_bytes());
    ihdr.extend_from_slice(&30_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut octets = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    octets.extend(bloc_png(b"IHDR", &ihdr));
    octets.extend(bloc_png(b"IDAT", &[0x78, 0x9C, 0x03, 0, 0, 0, 0, 1]));
    octets.extend(bloc_png(b"IEND", &[]));
    let dossier = TempDir::new().unwrap();
    let bombe = ecrire(&dossier.path().join("bombe.png"), &octets);

    assert_eq!(analyse(&bombe), Err(Ecart::TropGrande));
}

#[test]
fn un_fichier_abime_ou_deguise_est_illisible() {
    let dossier = TempDir::new().unwrap();
    let deguise = ecrire(&dossier.path().join("pas-une-image.jpg"), &[7u8; 5000]);
    let mut tronque = png(&photo(4, 400, 300));
    tronque.truncate(tronque.len() / 3);
    let tronque = ecrire(&dossier.path().join("tronquee.png"), &tronque);

    assert_eq!(analyse(&deguise), Err(Ecart::Illisible));
    assert_eq!(analyse(&tronque), Err(Ecart::Illisible));
}

#[test]
fn un_fichier_remplace_depuis_le_scan_n_est_pas_analyse() {
    let dossier = TempDir::new().unwrap();
    let f = ecrire(
        &dossier.path().join("a.jpg"),
        &jpeg(&photo(5, 400, 300), 80, None),
    );
    let (mut identite, taille) = identite(&f);
    identite.inode += 1;

    assert_eq!(analyser(&f, identite, taille), Err(Ecart::Change));
}

// --- Recherche dans l'index, mémoire des empreintes --------------------------------------

/// Scanne `h` dans un index jetable.
fn indexer(h: &Path) -> (TempDir, Index) {
    let rapport = scanner(h, &Options::default(), &Progression::default()).unwrap();
    let donnees = TempDir::new().unwrap();
    let fichier_index = donnees.path().join("index.sqlite");
    let scan = Scan {
        rapports: std::slice::from_ref(&rapport),
        selection: None,
        duree: Duration::from_millis(1),
        privilegie: false,
        seuil_gros_fichier: SEUIL_GROS_FICHIER,
    };
    enregistrer(&fichier_index, &scan, None).unwrap();
    (donnees, Index::ouvrir(&fichier_index).unwrap())
}

/// Écrit une image d'au moins 1 Mo (seuil de l'index).
fn ecrire_gros(chemin: &Path, octets: &[u8]) -> PathBuf {
    assert!(
        octets.len() as u64 > SEUIL_GROS_FICHIER,
        "{} : {} octets, trop petit pour l'index",
        chemin.display(),
        octets.len()
    );
    ecrire(chemin, octets)
}

/// Un dossier personnel inventé : une photo et sa version reçue par
/// messagerie, une autre photo sans rapport, une photo HEIC.
fn album(h: &Path) -> (PathBuf, PathBuf) {
    let original = photo(6, 1800, 1350);
    let gardee = ecrire_gros(&h.join("Images/2024/plage.png"), &png(&original));
    let recue = ecrire_gros(
        &h.join("Téléchargements/plage-recue.jpg"),
        &jpeg(&redimensionner(&original, 1600, 1200), 95, None),
    );
    ecrire_gros(
        &h.join("Images/2024/montagne.png"),
        &png(&photo(7, 1800, 1350)),
    );
    ecrire_gros(&h.join("Images/iphone/IMG_0001.heic"), &[0u8; 1_200_000]);
    (gardee, recue)
}

/// Un dossier personnel jetable au nom visible : `TempDir::new()` donnerait
/// `/tmp/.tmpXXXX`, un dossier caché, donc exclu comme ceux des applications.
fn personnel() -> TempDir {
    tempfile::Builder::new()
        .prefix("jdd-images-")
        .tempdir()
        .unwrap()
}

fn rechercher(
    h: &Path,
    memoire: &mut Empreintes,
    avancement: &AvancementImages,
) -> images::ResultatsImages {
    let (_donnees, index) = indexer(h);
    let env = Environnement::depuis(h, |_| None);
    images::rechercher(
        &index,
        &Regles::default(),
        &Preferences::pour(&env),
        memoire,
        &HashSet::new(),
        avancement,
    )
    .unwrap()
}

#[test]
fn la_recherche_trouve_la_version_recue_et_garde_l_originale() {
    // Préparer
    let h = personnel();
    let (gardee, recue) = album(h.path());
    let mut memoire = Empreintes::en_memoire().unwrap();

    // Agir
    let resultats = rechercher(h.path(), &mut memoire, &AvancementImages::default());

    // Vérifier : un groupe, l'original gardé (★), la version reçue proposée
    assert_eq!(resultats.groupes.len(), 1, "{:#?}", resultats.groupes);
    let groupe = &resultats.groupes[0];
    assert_eq!(groupe.exemplaire_garde().copie.chemin, gardee);
    let proposees: Vec<_> = groupe.supprimables().map(|im| &im.copie.chemin).collect();
    assert_eq!(proposees, [&recue]);
    assert_eq!(resultats.examinees, 3);
    assert_eq!(resultats.non_examinees.get("HEIC"), Some(&1));
    assert!(resultats.ecartees.is_empty(), "{:?}", resultats.ecartees);
}

#[test]
fn la_seconde_recherche_reprend_les_empreintes_gardees() {
    let h = personnel();
    album(h.path());
    let mut memoire = Empreintes::en_memoire().unwrap();
    let premiere = AvancementImages::default();
    rechercher(h.path(), &mut memoire, &premiere);

    let seconde = AvancementImages::default();
    let resultats = rechercher(h.path(), &mut memoire, &seconde);

    assert_eq!(premiere.decodees.load(Ordering::Relaxed), 3);
    assert_eq!(seconde.decodees.load(Ordering::Relaxed), 0, "rien redécodé");
    assert_eq!(resultats.groupes.len(), 1);
}

#[test]
fn une_image_disparue_est_oubliee_par_la_memoire() {
    let h = personnel();
    album(h.path());
    let mut memoire = Empreintes::en_memoire().unwrap();
    rechercher(h.path(), &mut memoire, &AvancementImages::default());
    fs::remove_file(h.path().join("Images/2024/montagne.png")).unwrap();

    rechercher(h.path(), &mut memoire, &AvancementImages::default());

    assert_eq!(memoire.nombre().unwrap(), 2);
}

// --- Revérification avant la corbeille -------------------------------------------------

fn garde(chemin: &Path) -> ExemplaireGarde {
    ExemplaireGarde {
        chemin: chemin.to_path_buf(),
        identite: identite(chemin).0,
        presque: None,
        image: true,
    }
}

#[test]
fn avant_la_corbeille_les_deux_images_doivent_encore_se_ressembler() {
    // Préparer
    let h = personnel();
    let (gardee, recue) = album(h.path());
    let exemplaire = garde(&gardee);
    let identite_recue = identite(&recue).0;

    // Tant que rien n'a changé : elle peut partir
    assert_eq!(
        images::verifier_avant_corbeille(&recue, identite_recue, &exemplaire),
        Ok(())
    );

    // L'exemplaire gardé remplacé par une autre photo : elle reste
    fs::remove_file(&gardee).unwrap();
    ecrire(&gardee, &png(&photo(8, 1800, 1350)));
    let refus = images::verifier_avant_corbeille(&recue, identite_recue, &exemplaire);
    assert!(refus.is_err(), "{refus:?}");

    // Même si l'on note le nouvel exemplaire : il ne lui ressemble pas
    let refus = images::verifier_avant_corbeille(&recue, identite_recue, &garde(&gardee));
    assert_eq!(
        refus,
        Err("elle ne ressemble plus assez à l'exemplaire gardé".into())
    );

    // L'exemplaire gardé supprimé : elle reste
    fs::remove_file(&gardee).unwrap();
    let refus = images::verifier_avant_corbeille(&recue, identite_recue, &exemplaire);
    assert_eq!(refus, Err("l'exemplaire gardé n'existe plus".into()));
}

#[test]
fn la_verification_du_panier_passe_par_la_ressemblance() {
    // `doublons::verifier_avant_corbeille` (S-14) aiguille vers les images
    // quand l'exemplaire gardé est marqué comme tel.
    let h = personnel();
    let (gardee, recue) = album(h.path());

    let resultat = j_disk_doctor::doublons::verifier_avant_corbeille(
        &recue,
        identite(&recue).0,
        &garde(&gardee),
    );

    assert_eq!(resultat, Ok(()), "pas de comparaison octet par octet");
}

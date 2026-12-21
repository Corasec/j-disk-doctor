//! Dossiers identiques (E7-4) : même arborescence, même contenu, petits
//! fichiers compris.
//!
//! 1. **Signature dans l'index** : nombre de fichiers, de sous-dossiers et
//!    taille, cumulés sur tout le contenu. Deux dossiers identiques ont la
//!    même ; un dossier et son unique sous-dossier jamais (le parent compte
//!    un sous-dossier de plus).
//! 2. **Arborescence** relevée sur le disque : chemins relatifs, types,
//!    tailles, cibles des liens symboliques.
//! 3. **Contenu** : une empreinte xxh3 de toute l'arborescence et de tous
//!    les fichiers.
//!
//! Avant la corbeille, les deux arborescences sont recomparées **octet par
//! octet** ([`verifier_avant_corbeille`], S-14).

use crate::erreur::Traduite;
use crate::textes::t;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use xxhash_rust::xxh3::Xxh3;

use super::{
    Avancement, Copie, Groupe, InfosDossier, Preferences, Projets, TAMPON, choisir_garde, comparer,
    ouvrir_verifie, zone_exclue,
};
use crate::index::Index;
use crate::panier::{ExemplaireGarde, Identite};
use crate::partage::{self, Blocs};
use crate::regles::{Environnement, Regles};
use crate::risque::Risque;

/// Taille minimale d'un dossier examiné.
/// 10 Mo, comme jdd les affiche partout (1 Mo = 1 024 Ko) : le seuil
/// annoncé dans l'onglet Doublons (AUDIT D-3).
pub const SEUIL: u64 = 10 * 1024 * 1024;

/// Un élément de l'arborescence d'un dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Genre {
    Dossier,
    Fichier {
        taille: u64,
    },
    /// Lien symbolique : jamais suivi, seule sa cible (le texte) compte.
    Lien(OsString),
}

#[derive(Debug, Clone)]
pub(super) struct Entree {
    /// Chemin relatif au dossier examiné.
    pub(super) relatif: PathBuf,
    pub(super) genre: Genre,
    pub(super) identite: Identite,
    /// Place occupée sur le disque.
    pub(super) disque: u64,
}

/// Relève l'arborescence de `racine`, triée par chemin. Échoue sur un
/// fichier spécial (tube, périphérique…) ou un élément illisible : le dossier
/// n'est alors pas proposé.
pub(super) fn inventaire(racine: &Path) -> io::Result<Vec<Entree>> {
    let mut entrees = Vec::new();
    let mut a_voir = vec![PathBuf::new()];
    while let Some(relatif) = a_voir.pop() {
        for element in std::fs::read_dir(racine.join(&relatif))? {
            let element = element?;
            let relatif = relatif.join(element.file_name());
            // `symlink_metadata` : un lien est décrit, jamais suivi.
            let infos = std::fs::symlink_metadata(racine.join(&relatif))?;
            let genre = if infos.file_type().is_symlink() {
                Genre::Lien(std::fs::read_link(racine.join(&relatif))?.into_os_string())
            } else if infos.is_dir() {
                a_voir.push(relatif.clone());
                Genre::Dossier
            } else if infos.is_file() {
                Genre::Fichier {
                    taille: infos.len(),
                }
            } else {
                return Err(io::Error::other(t().fichier_special()));
            };
            entrees.push(Entree {
                relatif,
                genre,
                identite: Identite::de(&infos),
                disque: infos.blocks() * 512,
            });
        }
    }
    entrees.sort_by(|a, b| a.relatif.cmp(&b.relatif));
    Ok(entrees)
}

/// Ajoute la description d'un élément (sans le contenu) à une empreinte.
/// Chaque champ est suivi d'un séparateur ou a une longueur fixe : deux
/// arborescences différentes ne peuvent pas donner la même suite d'octets.
fn decrire(calcul: &mut Xxh3, entree: &Entree) {
    calcul.update(entree.relatif.as_os_str().as_bytes());
    calcul.update(&[0]);
    match &entree.genre {
        Genre::Dossier => calcul.update(b"d"),
        Genre::Fichier { taille } => {
            calcul.update(b"f");
            calcul.update(&taille.to_le_bytes());
        }
        Genre::Lien(cible) => {
            calcul.update(b"l");
            calcul.update(cible.as_bytes());
            calcul.update(&[0]);
        }
    }
}

/// Empreinte de l'arborescence seule (rapide : rien n'est lu).
fn empreinte_structure(entrees: &[Entree]) -> u128 {
    let mut calcul = Xxh3::new();
    for e in entrees {
        decrire(&mut calcul, e);
    }
    calcul.digest128()
}

/// Empreinte de l'arborescence et du contenu de tous les fichiers. Un
/// fichier modifié depuis le relevé (identité ou taille) fait échouer.
fn empreinte_contenu(
    racine: &Path,
    entrees: &[Entree],
    avancement: &Avancement,
) -> io::Result<u128> {
    let mut calcul = Xxh3::new();
    let mut tampon = vec![0u8; TAMPON];
    for e in entrees {
        decrire(&mut calcul, e);
        if let Genre::Fichier { taille } = e.genre {
            let mut fichier = ouvrir_verifie(&racine.join(&e.relatif), e.identite, taille)?;
            loop {
                if avancement.est_annule() {
                    return Err(io::Error::other(t().lecture_annulee()));
                }
                let lus = fichier.read(&mut tampon)?;
                if lus == 0 {
                    break;
                }
                calcul.update(&tampon[..lus]);
                avancement
                    .octets_lus
                    .fetch_add(lus as u64, Ordering::Relaxed);
            }
        }
    }
    Ok(calcul.digest128())
}

/// Étape 1 : les dossiers de même signature, exclusions faites. Mêmes
/// exclusions que pour les fichiers ; en plus, un dossier situé **dans** un
/// projet ou un dépôt git n'est jamais proposé (deux projets peuvent partager
/// un dossier `static/plugins` : le retirer de l'un le casserait). Un projet
/// entier, lui, peut l'être : c'est une copie complète.
pub fn candidats(index: &Index, regles: &Regles) -> anyhow::Result<Vec<Vec<Copie>>> {
    let home = Environnement::actuel().map(|e| e.home);
    let depots = index.tous_les_depots_git()?;
    let mut projets = Projets {
        home: home.clone(),
        ..Projets::default()
    };
    let mut groupes: Vec<Vec<Copie>> = Vec::new();
    let mut signature_courante = None;
    for s in index.dossiers_de_meme_signature(SEUIL)? {
        let chemin = index.chemin(s.id)?;
        let dans_un_projet = depots.iter().any(|d| chemin.starts_with(d) && chemin != *d)
            || projets.contient(&chemin);
        let regle = regles.pour(&chemin);
        if zone_exclue(&chemin, home.as_deref())
            || dans_un_projet
            || regle.is_some_and(|c| c.regle.risque != Risque::Protege)
        {
            continue;
        }
        let copie = Copie {
            protegee: regle.is_some(),
            chemin,
            identite: Identite {
                peripherique: s.peripherique,
                inode: s.inode,
                naissance: s.naissance,
            },
            taille: s.taille_apparente,
            taille_disque: s.taille_disque,
            blocs: crate::partage::Blocs::Prives,
            modifie: s.plus_recent,
            dossier: Some(InfosDossier {
                id: s.id,
                fichiers: s.fichiers,
                sous_dossiers: s.sous_dossiers,
            }),
        };
        let signature = (s.fichiers, s.sous_dossiers, s.taille_apparente);
        if signature_courante == Some(signature) {
            if let Some(groupe) = groupes.last_mut() {
                groupe.push(copie);
            }
        } else {
            signature_courante = Some(signature);
            groupes.push(vec![copie]);
        }
    }
    groupes.retain(|g| g.len() >= 2 && g.iter().any(Copie::supprimable));
    Ok(groupes)
}

/// Étapes 2 et 3 : les groupes de dossiers identiques, du plus gros au plus
/// petit. Une fois deux dossiers reconnus identiques, leurs sous-dossiers
/// (identiques eux aussi, forcément) ne sont pas proposés en plus.
pub fn rechercher(
    candidats: Vec<Vec<Copie>>,
    preferences: &Preferences,
    avancement: &Avancement,
) -> Vec<Groupe> {
    let total: usize = candidats.iter().map(Vec::len).sum();
    avancement
        .dossiers_total
        .store(total as u64, Ordering::Relaxed);
    let mut confirmes: Vec<PathBuf> = Vec::new();
    let mut groupes = Vec::new();
    for meme_signature in candidats {
        if avancement.est_annule() {
            break;
        }
        let nombre = meme_signature.len() as u64;
        let restants: Vec<Copie> = meme_signature
            .into_iter()
            .filter(|c| !confirmes.iter().any(|d| c.chemin.starts_with(d)))
            .collect();
        for identiques in identiques(restants, avancement) {
            confirmes.extend(identiques.iter().map(|(c, _)| c.chemin.clone()));
            if let Some(groupe) = former_groupe(identiques, preferences) {
                avancement.groupes.fetch_add(1, Ordering::Relaxed);
                groupes.push(groupe);
            }
        }
        avancement
            .dossiers_faits
            .fetch_add(nombre, Ordering::Relaxed);
    }
    groupes
}

/// Répartit des dossiers de même signature en paquets identiques
/// (arborescence, puis contenu). Un dossier illisible ou changé est écarté.
fn identiques(copies: Vec<Copie>, avancement: &Avancement) -> Vec<Vec<(Copie, Vec<Entree>)>> {
    if copies.len() < 2 {
        return Vec::new();
    }
    // Deux noms du même dossier (montage lié) : un seul compte.
    let mut vus = HashSet::new();
    let mut par_structure: HashMap<u128, Vec<(Copie, Vec<Entree>)>> = HashMap::new();
    for copie in copies {
        if !vus.insert(copie.identite) {
            continue;
        }
        if let Ok(entrees) = inventaire(&copie.chemin) {
            par_structure
                .entry(empreinte_structure(&entrees))
                .or_default()
                .push((copie, entrees));
        }
    }
    let mut paquets = Vec::new();
    for meme_structure in par_structure.into_values().filter(|p| p.len() >= 2) {
        let mut par_contenu: HashMap<u128, Vec<(Copie, Vec<Entree>)>> = HashMap::new();
        for (copie, entrees) in meme_structure {
            if let Ok(e) = empreinte_contenu(&copie.chemin, &entrees, avancement) {
                par_contenu.entry(e).or_default().push((copie, entrees));
            }
        }
        paquets.extend(par_contenu.into_values().filter(|p| p.len() >= 2));
    }
    paquets
}

/// Forme le groupe : la place que libère chaque copie est recalculée sans
/// les fichiers partagés par liens physiques avec une autre copie (les
/// supprimer ne libère rien). Aucun groupe si rien ne serait libéré.
fn former_groupe(
    identiques: Vec<(Copie, Vec<Entree>)>,
    preferences: &Preferences,
) -> Option<Groupe> {
    let mut nombre_par_identite: HashMap<Identite, usize> = HashMap::new();
    for (_, entrees) in &identiques {
        for e in entrees {
            *nombre_par_identite.entry(e.identite).or_default() += 1;
        }
    }
    let copies: Vec<Copie> = identiques
        .into_iter()
        .map(|(mut copie, entrees)| {
            let propres = || {
                entrees
                    .iter()
                    .filter(|e| nombre_par_identite[&e.identite] == 1)
            };
            copie.taille_disque = propres().map(|e| e.disque).sum();
            // Les blocs de tous ses fichiers (copies « reflink », D-105).
            if !partage::possible(&copie.chemin) {
                return copie;
            }
            copie.blocs = Blocs::reunir(propres().filter_map(|e| {
                match e.genre {
                    Genre::Fichier { taille } => Some(
                        ouvrir_verifie(&copie.chemin.join(&e.relatif), e.identite, taille)
                            .map_or(Blocs::NonVerifiables, |f| partage::relever(&f)),
                    ),
                    _ => None,
                }
            }));
            copie
        })
        .collect();
    if !copies.iter().any(Copie::supprimable) {
        return None;
    }
    let (garde, raison) = choisir_garde(&copies, preferences);
    let groupe = Groupe {
        copies,
        garde,
        raison,
        petit: false,
    };
    (groupe.gain_brut() > 0).then_some(groupe)
}

/// S-14 pour un dossier, juste avant la corbeille : les deux dossiers sont
/// toujours ceux de la recherche, leurs arborescences sont identiques et
/// chaque fichier l'est **octet par octet**. Sinon, la copie reste en place.
pub(super) fn verifier_avant_corbeille(
    copie: &Path,
    identite_copie: Identite,
    garde: &ExemplaireGarde,
) -> Result<(), String> {
    let meme_dossier = |chemin: &Path, identite: Identite| {
        std::fs::symlink_metadata(chemin).is_ok_and(|m| {
            // Sur btrfs, le numéro de périphérique change au remontage
            // (AUDIT P-4).
            m.is_dir()
                && identite.designe(m.dev(), m.ino(), crate::panier::naissance(&m), || {
                    std::fs::File::open(chemin).is_ok_and(crate::panier::sur_btrfs)
                })
        })
    };
    if !meme_dossier(copie, identite_copie) {
        return Err(crate::textes::t().copie_plus_le_dossier().into());
    }
    if !meme_dossier(&garde.chemin, garde.identite) {
        return Err(crate::textes::t().garde_remplace().into());
    }
    let illisible = |e: io::Error| crate::textes::t().arborescence_illisible(&e.texte());
    let a = inventaire(copie).map_err(illisible)?;
    let b = inventaire(&garde.chemin).map_err(illisible)?;
    let meme_arborescence = a.len() == b.len()
        && a.iter()
            .zip(&b)
            .all(|(x, y)| x.relatif == y.relatif && x.genre == y.genre);
    if !meme_arborescence {
        return Err(crate::textes::t().arborescence_differente().into());
    }
    for (x, y) in a.iter().zip(&b) {
        if let Genre::Fichier { taille } = x.genre {
            let ouvrir = |racine: &Path, e: &Entree| {
                ouvrir_verifie(&racine.join(&e.relatif), e.identite, taille).map_err(|err| {
                    crate::textes::t().fichier_illisible(
                        &e.relatif.display().to_string(),
                        &crate::erreur::io(&err),
                    )
                })
            };
            let mut fa = ouvrir(copie, x)?;
            let mut fb = ouvrir(&garde.chemin, y)?;
            comparer(&mut fa, &mut fb).map_err(|_| {
                crate::textes::t().plus_identique_dans_garde(&x.relatif.display().to_string())
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Une modification à faire subir à un dossier de test.
    type Modification = fn(&Path);

    fn ecrire(chemin: &Path, contenu: &[u8]) {
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, contenu).unwrap();
    }

    /// Un petit album : des fichiers (petits), un sous-dossier vide, un lien.
    fn album(racine: &Path) {
        ecrire(&racine.join("photo1.jpg"), b"pixels 1");
        ecrire(&racine.join("photo2.jpg"), b"pixels 2");
        ecrire(&racine.join("2024/ete/plage.jpg"), b"sable et mer");
        fs::create_dir_all(racine.join("vide")).unwrap();
        std::os::unix::fs::symlink("photo1.jpg", racine.join("couverture.jpg")).unwrap();
    }

    fn copie(chemin: &Path) -> Copie {
        let m = fs::metadata(chemin).unwrap();
        Copie {
            chemin: chemin.to_path_buf(),
            identite: Identite::de(&m),
            taille: 0,
            taille_disque: 0,
            blocs: crate::partage::Blocs::Prives,
            modifie: 0,
            protegee: false,
            dossier: Some(InfosDossier {
                id: 0,
                fichiers: 0,
                sous_dossiers: 0,
            }),
        }
    }

    fn chercher(dossiers: &[PathBuf]) -> Vec<Groupe> {
        rechercher(
            vec![dossiers.iter().map(|d| copie(d)).collect()],
            &Preferences::default(),
            &Avancement::default(),
        )
    }

    #[test]
    fn deux_dossiers_identiques_forment_un_groupe() {
        let tmp = TempDir::new().unwrap();
        let (a, b) = (
            tmp.path().join("Images/album"),
            tmp.path().join("Downloads/album"),
        );
        album(&a);
        album(&b);

        let groupes = chercher(&[a.clone(), b.clone()]);

        assert_eq!(groupes.len(), 1);
        assert!(groupes[0].est_dossier());
        assert!(groupes[0].gain() > 0);
    }

    #[test]
    fn la_moindre_difference_empeche_le_groupe() {
        let modifications: [(&str, Modification); 5] = [
            ("un octet d'un petit fichier", |d| {
                ecrire(&d.join("2024/ete/plage.jpg"), b"sable et meR")
            }),
            ("un nom de fichier", |d| {
                fs::rename(d.join("photo2.jpg"), d.join("photo3.jpg")).unwrap()
            }),
            ("un dossier vide en plus", |d| {
                fs::create_dir(d.join("autre")).unwrap()
            }),
            ("la cible d'un lien", |d| {
                fs::remove_file(d.join("couverture.jpg")).unwrap();
                std::os::unix::fs::symlink("photo2.jpg", d.join("couverture.jpg")).unwrap();
            }),
            ("un fichier vide en plus", |d| {
                ecrire(&d.join("vide/.gitkeep"), b"")
            }),
        ];
        for (quoi, modifier) in modifications {
            let tmp = TempDir::new().unwrap();
            let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
            album(&a);
            album(&b);
            modifier(&b);

            assert!(chercher(&[a, b]).is_empty(), "différence non vue : {quoi}");
        }
    }

    #[test]
    fn une_copie_par_liens_physiques_ne_libere_rien_et_n_est_pas_proposee() {
        let tmp = TempDir::new().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        ecrire(&a.join("gros.bin"), &vec![1; 50_000]);
        fs::create_dir_all(&b).unwrap();
        fs::hard_link(a.join("gros.bin"), b.join("gros.bin")).unwrap();

        let groupes = chercher(&[a, b]);

        // Seul le dossier lui-même (quelques Kio) serait libéré : rien ne
        // compte du fichier partagé.
        assert!(groupes.iter().all(|g| g.gain() < 50_000), "{groupes:#?}");
    }

    #[test]
    fn les_sous_dossiers_de_dossiers_identiques_ne_sont_pas_proposes_en_plus() {
        let tmp = TempDir::new().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        album(&a);
        album(&b);

        let groupes = rechercher(
            vec![
                vec![copie(&a), copie(&b)],
                vec![copie(&a.join("2024")), copie(&b.join("2024"))],
            ],
            &Preferences::default(),
            &Avancement::default(),
        );

        assert_eq!(groupes.len(), 1);
        assert_eq!(groupes[0].copies.len(), 2);
    }

    // --- S-14 ------------------------------------------------------------------------

    fn garde(c: &Copie) -> ExemplaireGarde {
        ExemplaireGarde {
            chemin: c.chemin.clone(),
            identite: c.identite,
            presque: None,
            image: false,
        }
    }

    #[test]
    fn un_dossier_identique_a_l_exemplaire_garde_peut_partir() {
        let tmp = TempDir::new().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        album(&a);
        album(&b);
        let (ca, cb) = (copie(&a), copie(&b));

        assert_eq!(
            super::super::verifier_avant_corbeille(&b, cb.identite, &garde(&ca)),
            Ok(())
        );
    }

    #[test]
    fn rien_ne_part_si_l_exemplaire_garde_a_change_depuis() {
        let changements: [(&str, Modification); 3] = [
            ("n'est plus identique", |d| {
                ecrire(&d.join("photo1.jpg"), b"pixels X")
            }),
            ("arborescence", |d| ecrire(&d.join("nouvelle.jpg"), b"x")),
            ("n'existe plus", |d| fs::remove_dir_all(d).unwrap()),
        ];
        for (attendu, changer) in changements {
            let tmp = TempDir::new().unwrap();
            let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
            album(&a);
            album(&b);
            let (ca, cb) = (copie(&a), copie(&b));
            changer(&a);

            let refus =
                super::super::verifier_avant_corbeille(&b, cb.identite, &garde(&ca)).unwrap_err();

            assert!(refus.contains(attendu), "{attendu} : {refus}");
        }
    }
}

//! État de l'onglet Docker (maquette 7) : le moteur est interrogé dans un
//! autre fil à la première ouverture de l'onglet (ou sur `a`, actualiser) ;
//! quatre sous-onglets : Images, Conteneurs, Volumes, Cache de construction.

use std::ffi::OsStr;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::curseur::Curseur;
use crate::dev::projets::Projet;
use crate::docker::{self, Choix, Inventaire, Moteur, Reference};

/// Les sous-onglets, dans l'ordre de `Tab`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SousOngletDocker {
    #[default]
    Images,
    Conteneurs,
    Volumes,
    Cache,
}

impl SousOngletDocker {
    pub const TOUS: [SousOngletDocker; 4] = [
        SousOngletDocker::Images,
        SousOngletDocker::Conteneurs,
        SousOngletDocker::Volumes,
        SousOngletDocker::Cache,
    ];

    fn rang(self) -> usize {
        Self::TOUS.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// Où en est la lecture du moteur.
#[derive(Debug, Default)]
pub enum Lecture {
    /// Pas encore demandée.
    #[default]
    AFaire,
    /// Ni docker ni podman dans le `PATH`.
    SansMoteur,
    EnCours(Receiver<Result<Inventaire, String>>),
    Prete(Inventaire),
    Echec(String),
}

/// Une ligne du sous-onglet Images : un dépôt, ou une de ses images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LigneImage {
    Depot(String),
    Image(usize),
}

/// Les nombres de tags gardés par dépôt que propose `g` (E6-2).
pub const TAGS_GARDES: [usize; 4] = [1, 2, 3, 5];

/// Les durées de rétention proposées pour le cache (`j` pour changer).
pub const RETENTIONS: [i64; 4] = [1, 7, 30, 90];

/// La valeur proposée qui suit `actuelle` dans `cycle` (trié), et la
/// première après la dernière. Une valeur hors du cycle, écrite à la main
/// dans les préférences (4 tags), passe à la proposée suivante (5).
fn suivant_dans<T: Copy + PartialOrd>(cycle: &[T], actuelle: T) -> T {
    cycle
        .iter()
        .copied()
        .find(|v| *v > actuelle)
        .unwrap_or(cycle[0])
}

#[derive(Debug)]
pub struct OngletDocker {
    /// Le moteur montré, parmi [`Self::moteurs`].
    pub moteur: Option<Moteur>,
    /// Les moteurs installés (Docker et Podman peuvent cohabiter, AUDIT
    /// P-19) ; `m` passe de l'un à l'autre.
    pub moteurs: Vec<Moteur>,
    pub lecture: Lecture,
    pub sous_onglet: SousOngletDocker,
    /// Un curseur par sous-onglet (le cache n'a pas de liste).
    pub curseurs: [Curseur; 3],
    /// Tags les plus récents gardés par dépôt (E6-2).
    pub garder: usize,
    /// Rétention du cache de construction, en jours.
    pub jours_cache: i64,
    pub references: Vec<Reference>,
    pub noms_projets: Vec<String>,
    /// La sélection de nettoyage, séparée du panier (D-33) : ces
    /// suppressions ne passent pas par la corbeille.
    pub choisis: Vec<Choix>,
}

impl Default for OngletDocker {
    fn default() -> Self {
        Self {
            moteur: None,
            moteurs: Vec::new(),
            lecture: Lecture::AFaire,
            sous_onglet: SousOngletDocker::Images,
            curseurs: Default::default(),
            garder: 1,
            jours_cache: 7,
            references: Vec::new(),
            noms_projets: Vec::new(),
            choisis: Vec::new(),
        }
    }
}

impl OngletDocker {
    /// Lance la lecture du moteur en arrière-plan. `projets` : leurs images
    /// citées sont gardées.
    pub fn charger(&mut self, path: &OsStr, projets: &[Projet]) {
        self.references = docker::references(projets);
        self.noms_projets = projets.iter().map(Projet::nom).collect();
        // Le moteur montré reste le même d'une lecture à l'autre, s'il est
        // encore là.
        let montre = self.moteur.as_ref().map(|m| m.nom.clone());
        self.moteurs = docker::moteurs(path);
        self.moteur = self
            .moteurs
            .iter()
            .find(|m| Some(&m.nom) == montre.as_ref())
            .or(self.moteurs.first())
            .cloned();
        let Some(moteur) = self.moteur.clone() else {
            self.lecture = Lecture::SansMoteur;
            return;
        };
        let (envoi, reception) = channel();
        let langue = crate::textes::langue_du_fil();
        std::thread::spawn(move || {
            crate::textes::pour_ce_fil(langue);
            let _ = envoi.send(docker::lire(&moteur));
        });
        self.lecture = Lecture::EnCours(reception);
    }

    /// Relève la réponse du moteur si elle est arrivée.
    pub fn relever(&mut self) {
        let Lecture::EnCours(reception) = &self.lecture else {
            return;
        };
        let resultat = match reception.try_recv() {
            Ok(resultat) => resultat,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(crate::textes::t().lecture_moteur_arretee().into())
            }
        };
        self.lecture = match resultat {
            Ok(mut inventaire) => {
                docker::evaluer(
                    &mut inventaire,
                    &self.references,
                    &self.noms_projets,
                    self.garder,
                );
                // Ne reste choisi que ce qui existe encore et reste proposé.
                self.choisis.retain(|c| proposable(&inventaire, c));
                Lecture::Prete(inventaire)
            }
            Err(raison) => Lecture::Echec(raison),
        };
        self.curseurs = Default::default();
    }

    pub fn en_cours(&self) -> bool {
        matches!(self.lecture, Lecture::EnCours(_))
    }

    pub fn inventaire(&self) -> Option<&Inventaire> {
        match &self.lecture {
            Lecture::Prete(inventaire) => Some(inventaire),
            _ => None,
        }
    }

    /// Les lignes des images : les dépôts du plus lourd au plus léger,
    /// chacun suivi de ses images, de la plus récente à la plus ancienne ;
    /// les images sans nom à la fin.
    pub fn lignes_images(&self) -> Vec<LigneImage> {
        let Some(inv) = self.inventaire() else {
            return Vec::new();
        };
        let mut depots: Vec<(String, u64)> = Vec::new();
        for image in &inv.images {
            match depots.iter_mut().find(|(d, _)| *d == image.depot) {
                Some((_, t)) => *t += image.taille,
                None => depots.push((image.depot.clone(), image.taille)),
            }
        }
        depots.sort_by(|a, b| {
            (a.0 == "<none>")
                .cmp(&(b.0 == "<none>"))
                .then(b.1.cmp(&a.1))
                .then(a.0.cmp(&b.0))
        });
        let mut lignes = Vec::new();
        for (depot, _) in depots {
            let mut images: Vec<usize> = (0..inv.images.len())
                .filter(|&i| inv.images[i].depot == depot)
                .collect();
            images.sort_by_key(|&i| std::cmp::Reverse(inv.images[i].creee));
            lignes.push(LigneImage::Depot(depot));
            lignes.extend(images.into_iter().map(LigneImage::Image));
        }
        lignes
    }

    /// Nombre de lignes du sous-onglet affiché.
    pub fn nombre_de_lignes(&self) -> usize {
        let Some(inv) = self.inventaire() else {
            return 0;
        };
        match self.sous_onglet {
            SousOngletDocker::Images => self.lignes_images().len(),
            SousOngletDocker::Conteneurs => inv.conteneurs.len(),
            SousOngletDocker::Volumes => inv.volumes.len(),
            SousOngletDocker::Cache => 0,
        }
    }

    /// Le curseur du sous-onglet affiché (aucun pour le cache).
    pub fn curseur(&mut self) -> Option<&mut Curseur> {
        let rang = self.sous_onglet.rang();
        self.curseurs.get_mut(rang)
    }

    pub fn selection(&self) -> usize {
        self.curseurs
            .get(self.sous_onglet.rang())
            .map_or(0, |c| c.selection)
    }

    pub fn deplacer(&mut self, delta: isize) {
        let n = self.nombre_de_lignes();
        if let Some(c) = self.curseur() {
            c.deplacer(delta, n);
        }
    }

    pub fn aller(&mut self, ligne: usize) {
        let n = self.nombre_de_lignes();
        if let Some(c) = self.curseur() {
            c.aller(ligne, n);
        }
    }

    /// L'autre moteur, quand Docker et Podman sont là tous les deux.
    pub fn autre_moteur(&self) -> Option<&Moteur> {
        let montre = self.moteur.as_ref()?;
        self.moteurs.iter().find(|m| m.nom != montre.nom)
    }

    /// Passe à l'autre moteur (`m`) : la sélection, faite chez le premier,
    /// est vidée (ses commandes iraient au mauvais moteur). `false` : un
    /// seul moteur. La lecture est à relancer ensuite.
    pub fn moteur_suivant(&mut self) -> bool {
        let Some(autre) = self.autre_moteur().cloned() else {
            return false;
        };
        self.moteur = Some(autre);
        self.choisis.clear();
        self.curseurs = Default::default();
        true
    }

    /// Sous-onglet suivant, ou `false` après le dernier (`Tab` passe alors à
    /// l'onglet suivant).
    pub fn sous_onglet_suivant(&mut self) -> bool {
        match SousOngletDocker::TOUS.get(self.sous_onglet.rang() + 1) {
            Some(s) => {
                self.sous_onglet = *s;
                true
            }
            None => false,
        }
    }

    pub fn sous_onglet_precedent(&mut self) -> bool {
        match self.sous_onglet.rang().checked_sub(1) {
            Some(r) => {
                self.sous_onglet = SousOngletDocker::TOUS[r];
                true
            }
            None => false,
        }
    }

    /// Nombre suivant de tags gardés par dépôt (1, 2, 3, 5 ; E6-2). Les
    /// statuts sont recalculés sur l'inventaire déjà lu, sans réinterroger
    /// le moteur ; une image devenue gardée sort de la sélection.
    pub fn tags_suivants(&mut self) {
        self.garder = suivant_dans(&TAGS_GARDES, self.garder);
        if let Lecture::Prete(inventaire) = &mut self.lecture {
            docker::evaluer(
                inventaire,
                &self.references,
                &self.noms_projets,
                self.garder,
            );
            self.choisis.retain(|c| proposable(inventaire, c));
        }
    }

    /// Rétention suivante du cache (1, 7, 30, 90 jours). Un cache déjà
    /// choisi suit la nouvelle durée.
    pub fn retention_suivante(&mut self) {
        self.jours_cache = suivant_dans(&RETENTIONS, self.jours_cache);
        for c in &mut self.choisis {
            if let Choix::Cache(jours) = c {
                *jours = self.jours_cache;
            }
        }
    }

    pub fn est_choisi(&self, choix: &Choix) -> bool {
        self.choisis.contains(choix)
    }

    /// `Espace` : ajoute ou retire la ligne choisie de la sélection (un
    /// dépôt : toutes ses images proposées). Renvoie le message à afficher.
    pub fn basculer(&mut self) -> String {
        let t = crate::textes::t();
        let Some(inv) = self.inventaire() else {
            return t.pas_encore_repondu().into();
        };
        let selection = self.selection();
        let (choix, nom): (Vec<Choix>, String) = match self.sous_onglet {
            SousOngletDocker::Images => match self.lignes_images().get(selection) {
                Some(LigneImage::Image(i)) => {
                    let image = &inv.images[*i];
                    if let Some(r) = &image.gardee {
                        return t.image_gardee(&image.nom(), &r.texte());
                    }
                    (vec![Choix::Image(image.reference())], image.nom())
                }
                Some(LigneImage::Depot(depot)) => (
                    inv.images
                        .iter()
                        .filter(|i| i.depot == *depot && i.gardee.is_none())
                        .map(|i| Choix::Image(i.reference()))
                        .collect(),
                    depot.clone(),
                ),
                None => return String::new(),
            },
            SousOngletDocker::Conteneurs => match inv.conteneurs.get(selection) {
                Some(c) => {
                    if let Some(r) = &c.gardee {
                        return t.conteneur_garde(&c.nom, &r.texte());
                    }
                    (vec![Choix::Conteneur(c.id.clone())], c.nom.clone())
                }
                None => return String::new(),
            },
            SousOngletDocker::Volumes => match inv.volumes.get(selection) {
                Some(v) => {
                    if let Some(r) = &v.gardee {
                        return t.volume_garde(&r.texte());
                    }
                    (vec![Choix::Volume(v.nom.clone())], t.le_volume().into())
                }
                None => return String::new(),
            },
            SousOngletDocker::Cache => {
                if self.moteur.as_ref().is_some_and(|m| m.nom != "docker") {
                    return t.sans_buildkit().into();
                }
                let deja = self.choisis.iter().any(|c| matches!(c, Choix::Cache(_)));
                self.choisis.retain(|c| !matches!(c, Choix::Cache(_)));
                if deja {
                    return t.cache_retire().into();
                }
                self.choisis.push(Choix::Cache(self.jours_cache));
                return t.cache_selectionne(self.jours_cache);
            }
        };
        if choix.is_empty() {
            return t.tout_garde_dans(&nom);
        }
        if choix.iter().all(|c| self.choisis.contains(c)) {
            self.choisis.retain(|c| !choix.contains(c));
            t.retire_de_la_selection(&nom)
        } else {
            for c in choix {
                if !self.choisis.contains(&c) {
                    self.choisis.push(c);
                }
            }
            t.selectionne_x(&nom)
        }
    }

    /// La place que libérerait la sélection (estimation).
    pub fn gain_selection(&self, maintenant: i64) -> u64 {
        let Some(inv) = self.inventaire() else {
            return 0;
        };
        self.choisis
            .iter()
            .map(|c| match c {
                Choix::Image(r) => inv
                    .images
                    .iter()
                    .position(|i| i.reference() == *r)
                    .map_or(0, |i| inv.gain_image(i)),
                Choix::Conteneur(id) => inv
                    .conteneurs
                    .iter()
                    .find(|c| c.id == *id)
                    .map_or(0, |c| c.taille),
                Choix::Volume(n) => inv
                    .volumes
                    .iter()
                    .find(|v| v.nom == *n)
                    .map_or(0, |v| v.taille),
                Choix::Cache(jours) => inv.cache_liberable(*jours, maintenant),
            })
            .sum()
    }
}

/// Ce choix désigne-t-il un élément présent et proposé ?
fn proposable(inv: &Inventaire, choix: &Choix) -> bool {
    match choix {
        Choix::Image(r) => inv
            .images
            .iter()
            .any(|i| i.reference() == *r && i.gardee.is_none()),
        Choix::Conteneur(id) => inv
            .conteneurs
            .iter()
            .any(|c| c.id == *id && c.gardee.is_none()),
        Choix::Volume(n) => inv
            .volumes
            .iter()
            .any(|v| v.nom == *n && v.gardee.is_none()),
        Choix::Cache(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_parcourt_les_quatre_sous_onglets_puis_laisse_la_main() {
        // Préparer
        let mut o = OngletDocker::default();

        // Agir / vérifier
        for attendu in [
            SousOngletDocker::Conteneurs,
            SousOngletDocker::Volumes,
            SousOngletDocker::Cache,
        ] {
            assert!(o.sous_onglet_suivant());
            assert_eq!(o.sous_onglet, attendu);
        }
        assert!(!o.sous_onglet_suivant(), "après le cache : onglet suivant");
        assert!(o.sous_onglet_precedent());
    }

    #[test]
    fn une_valeur_hors_du_cycle_passe_a_la_proposee_suivante() {
        assert_eq!(suivant_dans(&TAGS_GARDES, 4), 5);
        assert_eq!(
            suivant_dans(&TAGS_GARDES, 12),
            1,
            "après la dernière, la première"
        );
        assert_eq!(suivant_dans(&RETENTIONS, 14), 30);
    }

    #[test]
    fn la_retention_du_cache_tourne_sur_les_durees_proposees() {
        let mut o = OngletDocker::default();
        assert_eq!(o.jours_cache, 7, "7 jours par défaut (validé)");
        o.retention_suivante();
        assert_eq!(o.jours_cache, 30);
        o.retention_suivante();
        o.retention_suivante();
        assert_eq!(o.jours_cache, 1);
    }

    #[test]
    fn sans_docker_ni_podman_l_onglet_le_dit() {
        // Préparer : un PATH vide.
        let mut o = OngletDocker::default();

        // Agir
        o.charger(OsStr::new("/dossier-inexistant-jdd"), &[]);

        // Vérifier
        assert!(matches!(o.lecture, Lecture::SansMoteur));
    }
}

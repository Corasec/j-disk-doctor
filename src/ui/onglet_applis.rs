//! État de l'onglet Applications (E10, D-26, D-35) : l'inventaire est lu
//! dans un autre fil à la première ouverture (ou sur `a`) ; quatre
//! sous-onglets : Paquets, Jeux, À la main, Restes (d'applis désinstallées). Une appli se déplie (→) sur
//! ses traces, chacune avec sa case du panier. Un paquet désinstallé par
//! sa commande reste affiché, déplié, pour proposer ses traces.
//!
//! Lecture en deux temps (AUDIT L6-7) : l'inventaire arrive d'abord, sans
//! la taille des installations manuelles ; elles sont mesurées ensuite, une
//! à une, par le même fil, et la liste « À la main » est triée à la fin.

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::curseur::Curseur;
use crate::applis::{self, Appli, Inventaire, Sources, Trace};

/// Une ligne de la liste : une appli (son rang dans la liste complète du
/// sous-onglet), ou l'une de ses traces quand elle est dépliée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LigneApplis {
    Appli(usize),
    Trace(usize, usize),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SousOngletApplis {
    #[default]
    Paquets,
    Jeux,
    Manuelles,
    Restes,
}

impl SousOngletApplis {
    pub const TOUS: [SousOngletApplis; 4] = [
        SousOngletApplis::Paquets,
        SousOngletApplis::Jeux,
        SousOngletApplis::Manuelles,
        SousOngletApplis::Restes,
    ];

    /// Sa place parmi les sous-onglets (0, 1, 2, 3).
    pub fn rang(self) -> usize {
        Self::TOUS.iter().position(|s| *s == self).unwrap_or(0)
    }
}

#[derive(Debug, Default)]
pub enum LectureApplis {
    #[default]
    AFaire,
    EnCours(Receiver<MessageApplis>),
    Prete(Inventaire),
}

/// Ce que le fil de lecture envoie : l'inventaire, puis la taille de
/// chaque appli à mesurer (`taille_a_venir`) : installations manuelles,
/// applis macOS et logiciels Homebrew (D-112), par leur sous-onglet et
/// leur rang dans la liste reçue.
#[derive(Debug)]
pub enum MessageApplis {
    Inventaire(Inventaire),
    Taille(SousOngletApplis, usize, u64),
}

/// La mesure des installations manuelles, après l'arrivée de l'inventaire.
#[derive(Debug)]
pub struct MesureManuelles {
    reception: Receiver<MessageApplis>,
    pub faites: usize,
    pub total: usize,
}

#[derive(Debug, Default)]
pub struct OngletApplis {
    pub lecture: LectureApplis,
    pub sous_onglet: SousOngletApplis,
    pub curseurs: [Curseur; 4],
    /// Paquets : tous ceux installés à la demande, pas seulement ceux qui
    /// apportent un lanceur au menu (`t`).
    pub tous_les_paquets: bool,
    /// Les applis dépliées, par sous-onglet (rang dans la liste complète).
    pub deplies: [HashSet<usize>; 4],
    /// Les paquets désinstallés par leur commande pendant la session (rang
    /// dans la liste des paquets) : ils restent pour leurs traces.
    pub desinstalles: HashSet<usize>,
    /// La mesure des installations manuelles, tant qu'elle n'est pas finie.
    pub mesure: Option<MesureManuelles>,
}

impl OngletApplis {
    /// Lance la lecture de l'inventaire en arrière-plan : l'inventaire,
    /// puis la taille de chaque installation manuelle. Une nouvelle lecture
    /// (`a`) abandonne la précédente : son fil s'arrête au premier envoi
    /// refusé.
    pub fn charger(&mut self, sources: Sources, regles: crate::regles::Regles) {
        let (envoi, reception) = channel();
        // Les raisons et les notes s'écrivent pendant la lecture.
        let langue = crate::textes::langue_du_fil();
        std::thread::spawn(move || {
            crate::textes::pour_ce_fil(langue);
            let inventaire = applis::inventorier_sans_mesure(&sources, &regles);
            let a_mesurer: Vec<(SousOngletApplis, usize, Appli)> = [
                (SousOngletApplis::Paquets, &inventaire.paquets),
                (SousOngletApplis::Manuelles, &inventaire.manuelles),
            ]
            .into_iter()
            .flat_map(|(sous_onglet, liste)| {
                liste
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.taille_a_venir)
                    .map(move |(rang, a)| (sous_onglet, rang, a.clone()))
            })
            .collect();
            if envoi.send(MessageApplis::Inventaire(inventaire)).is_err() {
                return;
            }
            for (sous_onglet, rang, appli) in &a_mesurer {
                let taille = applis::mesurer_manuelle(appli);
                if envoi
                    .send(MessageApplis::Taille(*sous_onglet, *rang, taille))
                    .is_err()
                {
                    return;
                }
            }
        });
        self.recevoir(reception);
    }

    /// Attend l'inventaire, puis les tailles, de ce canal (le fil de
    /// [`Self::charger`], ou un test qui envoie lui-même).
    pub fn recevoir(&mut self, reception: Receiver<MessageApplis>) {
        self.lecture = LectureApplis::EnCours(reception);
        self.mesure = None;
    }

    /// Relève l'inventaire s'il est prêt, puis les tailles mesurées depuis
    /// le dernier passage.
    pub fn relever(&mut self) {
        if let LectureApplis::EnCours(reception) = &self.lecture {
            match reception.try_recv() {
                Ok(MessageApplis::Inventaire(inventaire)) => {
                    let total = inventaire
                        .paquets
                        .iter()
                        .chain(&inventaire.manuelles)
                        .filter(|a| a.taille_a_venir)
                        .count();
                    let LectureApplis::EnCours(reception) =
                        std::mem::replace(&mut self.lecture, LectureApplis::Prete(inventaire))
                    else {
                        unreachable!("lecture en cours vérifiée juste avant")
                    };
                    self.mesure = (total > 0).then_some(MesureManuelles {
                        reception,
                        faites: 0,
                        total,
                    });
                }
                // Une taille avant l'inventaire : impossible, le fil envoie
                // l'inventaire d'abord.
                Ok(MessageApplis::Taille(..)) | Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.lecture = LectureApplis::Prete(Inventaire {
                        avertissements: vec![crate::textes::t().lecture_applis_arretee().into()],
                        ..Inventaire::default()
                    });
                }
            }
            self.curseurs = Default::default();
            self.deplies = Default::default();
            self.desinstalles.clear();
        }
        self.relever_tailles();
    }

    /// Les tailles arrivées ; à la dernière (ou si le fil s'arrête), la
    /// liste « À la main » est triée, la sélection et les applis dépliées
    /// suivent leur appli.
    fn relever_tailles(&mut self) {
        let Some(mesure) = &mut self.mesure else {
            return;
        };
        let LectureApplis::Prete(inventaire) = &mut self.lecture else {
            return;
        };
        let mut fini = false;
        loop {
            match mesure.reception.try_recv() {
                Ok(MessageApplis::Taille(sous_onglet, rang, taille)) => {
                    let liste = match sous_onglet {
                        SousOngletApplis::Paquets => &mut inventaire.paquets,
                        _ => &mut inventaire.manuelles,
                    };
                    if let Some(appli) = liste.get_mut(rang) {
                        appli.taille = taille;
                        appli.taille_a_venir = false;
                    }
                    mesure.faites += 1;
                }
                Ok(MessageApplis::Inventaire(_)) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    fini = true;
                    break;
                }
            }
        }
        if fini || mesure.faites >= mesure.total {
            self.mesure = None;
            self.trier(SousOngletApplis::Paquets);
            self.trier(SousOngletApplis::Manuelles);
        }
    }

    /// Trie une liste par taille (Paquets ou « À la main ») ; la ligne
    /// choisie, les applis dépliées et les paquets désinstallés restent
    /// sur les mêmes applis.
    fn trier(&mut self, sous_onglet: SousOngletApplis) {
        let r = sous_onglet.rang();
        let choisie = self.curseurs[r].selection;
        let lignes_avant = self.lignes(sous_onglet);
        let LectureApplis::Prete(inventaire) = &mut self.lecture else {
            return;
        };
        let liste = match sous_onglet {
            SousOngletApplis::Paquets => &mut inventaire.paquets,
            _ => &mut inventaire.manuelles,
        };
        // Le rang de départ de chaque appli suit le tri.
        let mut ordre: Vec<(usize, Appli)> =
            std::mem::take(liste).into_iter().enumerate().collect();
        ordre.sort_by(|(_, a), (_, b)| b.taille.cmp(&a.taille).then(a.nom.cmp(&b.nom)));
        let nouveau_rang = |ancien: usize| ordre.iter().position(|(i, _)| *i == ancien);
        let deplies: HashSet<usize> = self.deplies[r]
            .iter()
            .filter_map(|&i| nouveau_rang(i))
            .collect();
        let ligne = lignes_avant.get(choisie).map(|l| match *l {
            LigneApplis::Appli(i) => LigneApplis::Appli(nouveau_rang(i).unwrap_or(i)),
            LigneApplis::Trace(i, t) => LigneApplis::Trace(nouveau_rang(i).unwrap_or(i), t),
        });
        if sous_onglet == SousOngletApplis::Paquets {
            self.desinstalles = self
                .desinstalles
                .iter()
                .filter_map(|&i| nouveau_rang(i))
                .collect();
        }
        *liste = ordre.into_iter().map(|(_, a)| a).collect();
        self.deplies[r] = deplies;
        if let Some(ligne) = ligne
            && let Some(position) = self.lignes(sous_onglet).iter().position(|l| *l == ligne)
        {
            self.curseurs[r].selection = position;
        }
    }

    pub fn en_cours(&self) -> bool {
        matches!(self.lecture, LectureApplis::EnCours(_))
    }

    /// La mesure des installations manuelles : (faites, total), tant
    /// qu'elle dure.
    pub fn mesure_en_cours(&self) -> Option<(usize, usize)> {
        self.mesure.as_ref().map(|m| (m.faites, m.total))
    }

    pub fn inventaire(&self) -> Option<&Inventaire> {
        match &self.lecture {
            LectureApplis::Prete(inventaire) => Some(inventaire),
            _ => None,
        }
    }

    /// La liste complète d'un sous-onglet.
    pub fn liste(&self, sous_onglet: SousOngletApplis) -> &[Appli] {
        let Some(inv) = self.inventaire() else {
            return &[];
        };
        match sous_onglet {
            SousOngletApplis::Paquets => &inv.paquets,
            SousOngletApplis::Jeux => &inv.jeux,
            SousOngletApplis::Manuelles => &inv.manuelles,
            SousOngletApplis::Restes => &inv.restes,
        }
    }

    /// Les rangs (dans la liste complète) des applis montrées dans un
    /// sous-onglet : les paquets sans lanceur seulement avec `t` ; un
    /// paquet désinstallé reste toujours.
    fn rangs_visibles(&self, sous_onglet: SousOngletApplis) -> Vec<usize> {
        self.liste(sous_onglet)
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                sous_onglet != SousOngletApplis::Paquets
                    || self.tous_les_paquets
                    || a.lanceur.is_some()
                    || self.desinstalles.contains(i)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Les applis montrées dans un sous-onglet.
    pub fn visibles(&self, sous_onglet: SousOngletApplis) -> Vec<&Appli> {
        let liste = self.liste(sous_onglet);
        self.rangs_visibles(sous_onglet)
            .into_iter()
            .map(|i| &liste[i])
            .collect()
    }

    /// Les lignes d'un sous-onglet : chaque appli, suivie de ses traces si
    /// elle est dépliée.
    pub fn lignes(&self, sous_onglet: SousOngletApplis) -> Vec<LigneApplis> {
        let liste = self.liste(sous_onglet);
        let deplies = &self.deplies[sous_onglet.rang()];
        let mut lignes = Vec::new();
        for i in self.rangs_visibles(sous_onglet) {
            lignes.push(LigneApplis::Appli(i));
            if deplies.contains(&i) {
                lignes.extend((0..liste[i].traces.len()).map(|t| LigneApplis::Trace(i, t)));
            }
        }
        lignes
    }

    /// La ligne choisie.
    pub fn ligne_choisie(&self) -> Option<LigneApplis> {
        let i = self.curseurs[self.sous_onglet.rang()].selection;
        self.lignes(self.sous_onglet).get(i).copied()
    }

    /// Le rang de l'appli choisie (ou de celle de la trace choisie).
    pub fn rang_choisi(&self) -> Option<usize> {
        match self.ligne_choisie()? {
            LigneApplis::Appli(i) | LigneApplis::Trace(i, _) => Some(i),
        }
    }

    /// L'appli choisie, ou celle de la trace choisie.
    pub fn selection(&self) -> Option<&Appli> {
        self.liste(self.sous_onglet).get(self.rang_choisi()?)
    }

    /// La trace choisie, si la ligne choisie en est une.
    pub fn trace_choisie(&self) -> Option<&Trace> {
        match self.ligne_choisie()? {
            LigneApplis::Trace(i, t) => self.liste(self.sous_onglet).get(i)?.traces.get(t),
            LigneApplis::Appli(_) => None,
        }
    }

    /// Ce paquet a-t-il été désinstallé pendant la session ?
    pub fn desinstalle(&self, sous_onglet: SousOngletApplis, rang: usize) -> bool {
        sous_onglet == SousOngletApplis::Paquets && self.desinstalles.contains(&rang)
    }

    pub fn curseur(&mut self) -> &mut Curseur {
        &mut self.curseurs[self.sous_onglet.rang()]
    }

    pub fn deplacer(&mut self, delta: isize) {
        let n = self.lignes(self.sous_onglet).len();
        self.curseur().deplacer(delta, n);
    }

    pub fn aller(&mut self, ligne: usize) {
        let n = self.lignes(self.sous_onglet).len();
        self.curseur().aller(ligne, n);
    }

    /// Choisit la ligne d'une appli.
    fn aller_a_appli(&mut self, rang: usize) {
        if let Some(l) = self
            .lignes(self.sous_onglet)
            .iter()
            .position(|l| *l == LigneApplis::Appli(rang))
        {
            self.aller(l);
        }
    }

    /// Déplie ou replie l'appli choisie ; la sélection revient sur elle.
    pub fn basculer_depli(&mut self) {
        let Some(i) = self.rang_choisi() else {
            return;
        };
        let deplies = &mut self.deplies[self.sous_onglet.rang()];
        if !deplies.remove(&i) {
            deplies.insert(i);
        }
        self.aller_a_appli(i);
    }

    /// Le paquet `id` vient d'être désinstallé par sa commande : il reste
    /// affiché, déplié sur ses traces, et choisi (D-35). Renvoie son nom
    /// et son nombre de traces, ou `None` s'il n'est plus dans la liste.
    pub fn marquer_desinstalle(&mut self, id: &str) -> Option<(String, usize)> {
        let i = self
            .liste(SousOngletApplis::Paquets)
            .iter()
            .position(|a| a.id == id)?;
        let appli = &self.liste(SousOngletApplis::Paquets)[i];
        let retour = (appli.nom.clone(), appli.traces.len());
        self.desinstalles.insert(i);
        self.deplies[SousOngletApplis::Paquets.rang()].insert(i);
        self.sous_onglet = SousOngletApplis::Paquets;
        self.aller_a_appli(i);
        Some(retour)
    }

    /// `t` : tous les paquets demandés, ou seulement ceux du menu.
    pub fn basculer_tous(&mut self) {
        self.tous_les_paquets = !self.tous_les_paquets;
        self.curseurs[SousOngletApplis::Paquets.rang()] = Curseur::default();
    }

    /// Sous-onglet suivant, ou `false` après le dernier.
    pub fn sous_onglet_suivant(&mut self) -> bool {
        match SousOngletApplis::TOUS.get(self.sous_onglet.rang() + 1) {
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
                self.sous_onglet = SousOngletApplis::TOUS[r];
                true
            }
            None => false,
        }
    }
}

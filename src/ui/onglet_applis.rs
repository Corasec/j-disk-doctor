//! État de l'onglet Applications (E10, D-26) : l'inventaire est lu dans
//! un autre fil à la première ouverture (ou sur `a`) ; trois
//! sous-onglets : Paquets, Jeux, À la main. Lecture seule.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::curseur::Curseur;
use crate::applis::{self, Appli, Inventaire, Sources};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SousOngletApplis {
    #[default]
    Paquets,
    Jeux,
    Manuelles,
}

impl SousOngletApplis {
    pub const TOUS: [SousOngletApplis; 3] = [
        SousOngletApplis::Paquets,
        SousOngletApplis::Jeux,
        SousOngletApplis::Manuelles,
    ];

    fn rang(self) -> usize {
        Self::TOUS.iter().position(|s| *s == self).unwrap_or(0)
    }
}

#[derive(Debug, Default)]
pub enum LectureApplis {
    #[default]
    AFaire,
    EnCours(Receiver<Inventaire>),
    Prete(Inventaire),
}

#[derive(Debug, Default)]
pub struct OngletApplis {
    pub lecture: LectureApplis,
    pub sous_onglet: SousOngletApplis,
    pub curseurs: [Curseur; 3],
    /// Paquets : tous ceux installés à la demande, pas seulement ceux qui
    /// apportent un lanceur au menu (`t`).
    pub tous_les_paquets: bool,
}

impl OngletApplis {
    /// Lance la lecture de l'inventaire en arrière-plan.
    pub fn charger(&mut self, sources: Sources) {
        let (envoi, reception) = channel();
        std::thread::spawn(move || {
            let _ = envoi.send(applis::inventorier(&sources));
        });
        self.lecture = LectureApplis::EnCours(reception);
    }

    /// Relève l'inventaire s'il est prêt.
    pub fn relever(&mut self) {
        let LectureApplis::EnCours(reception) = &self.lecture else {
            return;
        };
        self.lecture = match reception.try_recv() {
            Ok(inventaire) => LectureApplis::Prete(inventaire),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => LectureApplis::Prete(Inventaire {
                avertissements: vec!["La lecture des applications s'est arrêtée.".into()],
                ..Inventaire::default()
            }),
        };
        self.curseurs = Default::default();
    }

    pub fn en_cours(&self) -> bool {
        matches!(self.lecture, LectureApplis::EnCours(_))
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
        }
    }

    /// Les applis montrées dans un sous-onglet : les paquets sans lanceur
    /// seulement avec `t`.
    pub fn visibles(&self, sous_onglet: SousOngletApplis) -> Vec<&Appli> {
        self.liste(sous_onglet)
            .iter()
            .filter(|a| {
                sous_onglet != SousOngletApplis::Paquets
                    || self.tous_les_paquets
                    || a.lanceur.is_some()
            })
            .collect()
    }

    pub fn selection(&self) -> Option<&Appli> {
        let i = self.curseurs[self.sous_onglet.rang()].selection;
        self.visibles(self.sous_onglet).get(i).copied()
    }

    pub fn curseur(&mut self) -> &mut Curseur {
        &mut self.curseurs[self.sous_onglet.rang()]
    }

    pub fn deplacer(&mut self, delta: isize) {
        let n = self.visibles(self.sous_onglet).len();
        self.curseur().deplacer(delta, n);
    }

    pub fn aller(&mut self, ligne: usize) {
        let n = self.visibles(self.sous_onglet).len();
        self.curseur().aller(ligne, n);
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

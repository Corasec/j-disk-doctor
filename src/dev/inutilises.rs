//! Les outils installés qu'aucun projet n'utilise (E5-10, maquette 6c) : la
//! vue « gain rapide » du module Dev.
//!
//! Règles validées (D-32), toutes du côté prudent. Une version est proposée
//! seulement si :
//! - elle n'est pas installée par le système, ni la version par défaut de son
//!   gestionnaire (celle des projets qui ne précisent rien) ;
//! - aucun projet ne peut l'utiliser ;
//! - son outil est demandé par au moins un projet, dans une autre version
//!   (sans aucune demande lue, l'absence d'utilisateur ne prouve rien) ;
//! - aucune demande de cet outil ne reste sans version installée (le projet
//!   tourne alors sûrement avec l'une d'elles).
//!
//! Une image système Android suit sa propre règle : elle sert aux
//! émulateurs, pas aux projets ; elle est proposée si aucun ne l'utilise.
//! Les venv isolés et les émulateurs ne sont pas des versions : ils restent
//! dans l'onglet Outils installés.

use super::besoins::Besoin;
use super::outils::{Groupe, Installe};
use crate::textes::t;

/// La famille d'une version : l'outil, et pour le SDK Android la sorte de
/// paquet (une plateforme ne remplace pas un NDK).
fn famille(groupe: &Groupe, installe: &Installe) -> String {
    if groupe.outil == "Android SDK" {
        let sorte = installe.libelle.split(';').next().unwrap_or_default();
        format!("Android SDK {sorte}")
    } else {
        groupe.outil.clone()
    }
}

fn famille_besoin(besoin: &Besoin) -> String {
    if besoin.outil == "Android SDK" {
        let sorte = besoin.texte.split(';').next().unwrap_or_default();
        format!("Android SDK {sorte}")
    } else {
        besoin.outil.clone()
    }
}

/// Les demandes des projets pour la famille de cette version (projet,
/// besoin) : ce que la fiche montre pour expliquer la proposition.
pub fn demandes_de_la_famille<'a>(
    groupes: &[Groupe],
    besoins: &'a [Vec<Besoin>],
    g: usize,
    v: usize,
) -> Vec<(usize, &'a Besoin)> {
    let famille = famille(&groupes[g], &groupes[g].versions[v]);
    besoins
        .iter()
        .enumerate()
        .flat_map(|(p, liste)| liste.iter().map(move |b| (p, b)))
        .filter(|(_, b)| famille_besoin(b) == famille)
        .collect()
}

/// Pourquoi une version n'est pas proposée, ou `None` si elle l'est.
pub fn raison_de_garder(
    groupes: &[Groupe],
    besoins: &[Vec<Besoin>],
    g: usize,
    v: usize,
) -> Option<String> {
    let groupe = &groupes[g];
    let installe = &groupe.versions[v];
    if groupe.systeme {
        return Some(t().garde_distribution().into());
    }
    if groupe.gestionnaire == "venv isolés" || groupe.gestionnaire == "AVD" {
        return Some(t().garde_pas_une_version().into());
    }
    if installe.defaut {
        return Some(t().garde_par_defaut().into());
    }
    if installe.libelle.starts_with("system-images;") {
        return (!installe.emulateurs.is_empty())
            .then(|| t().garde_emulateur(&installe.emulateurs.join(", ")));
    }
    if !installe.utilisateurs.is_empty() {
        return Some(t().garde_projets(installe.utilisateurs.len()));
    }
    let famille = famille(groupe, installe);
    let demandes: Vec<&Besoin> = besoins
        .iter()
        .flatten()
        .filter(|b| famille_besoin(b) == famille)
        .collect();
    if demandes.is_empty() {
        return Some(t().garde_sans_demande().into());
    }
    let orpheline = demandes.iter().find(|b| {
        !groupes
            .iter()
            .any(|gr| gr.versions.iter().any(|iv| b.satisfait_par(gr, iv)))
    });
    if let Some(b) = orpheline {
        return Some(t().garde_orpheline(&b.outil, &b.texte));
    }
    None
}

/// Les versions proposées (groupe, version), de la plus grosse à la plus
/// petite.
pub fn inutilises(groupes: &[Groupe], besoins: &[Vec<Besoin>]) -> Vec<(usize, usize)> {
    let mut trouves: Vec<(usize, usize)> = groupes
        .iter()
        .enumerate()
        .flat_map(|(g, groupe)| (0..groupe.versions.len()).map(move |v| (g, v)))
        .filter(|&(g, v)| raison_de_garder(groupes, besoins, g, v).is_none())
        .collect();
    trouves.sort_by_key(|&(g, v)| std::cmp::Reverse(groupes[g].versions[v].taille_disque));
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::besoins::{Demande, analyser_plages};
    use crate::panier::Identite;
    use std::path::PathBuf;

    fn version(nom: &str, taille: u64) -> Installe {
        Installe {
            version: nom.into(),
            libelle: nom.into(),
            chemin: PathBuf::from(format!("/v/{nom}")),
            id: 0,
            identite: Identite::default(),
            taille_disque: taille,
            plus_recent: 0,
            defaut: false,
            desinstaller: Vec::new(),
            reinstaller: Vec::new(),
            globaux: Vec::new(),
            utilisateurs: Vec::new(),
            emulateurs: Vec::new(),
        }
    }

    fn groupe(outil: &str, versions: Vec<Installe>) -> Groupe {
        Groupe {
            outil: outil.into(),
            gestionnaire: "test".into(),
            systeme: false,
            versions,
        }
    }

    fn besoin(outil: &str, texte: &str) -> Besoin {
        let demande = if outil == "Android SDK" {
            Demande::Nom(texte.into())
        } else {
            analyser_plages(texte).unwrap()
        };
        Besoin {
            outil: outil.into(),
            demande,
            texte: texte.into(),
            source: "test".into(),
        }
    }

    /// Node 14, 16 (utilisée), 18 (par défaut) ; un projet demande 16.
    fn node() -> Vec<Groupe> {
        let mut v16 = version("v16.20.2", 20);
        v16.utilisateurs = vec![0];
        let mut v18 = version("v18.20.5", 30);
        v18.defaut = true;
        vec![groupe("Node", vec![version("v14.21.3", 10), v16, v18])]
    }

    #[test]
    fn seule_la_version_ni_utilisee_ni_par_defaut_est_proposee() {
        // Préparer
        let groupes = node();
        let besoins = vec![vec![besoin("Node", "16")]];

        // Agir
        let trouves = inutilises(&groupes, &besoins);

        // Vérifier
        assert_eq!(trouves, [(0, 0)], "seule la 14");
        assert!(
            raison_de_garder(&groupes, &besoins, 0, 2)
                .unwrap()
                .contains("par défaut")
        );
    }

    #[test]
    fn sans_aucune_demande_de_l_outil_rien_n_est_propose() {
        // Préparer : aucun projet ne dit quel Node il utilise.
        let groupes = node();

        // Agir / vérifier
        assert!(inutilises(&groupes, &[vec![]]).is_empty());
    }

    #[test]
    fn une_demande_sans_version_installee_bloque_tout_l_outil() {
        // Préparer : un projet veut Node 20, absent.
        let groupes = node();
        let besoins = vec![vec![besoin("Node", "16")], vec![besoin("Node", "20")]];

        // Agir / vérifier
        assert!(inutilises(&groupes, &besoins).is_empty());
        assert!(
            raison_de_garder(&groupes, &besoins, 0, 0)
                .unwrap()
                .contains("Node 20")
        );
    }

    #[test]
    fn le_systeme_n_est_jamais_propose() {
        // Préparer
        let mut groupes = node();
        groupes[0].systeme = true;

        // Agir / vérifier
        assert!(inutilises(&groupes, &[vec![besoin("Node", "16")]]).is_empty());
    }

    #[test]
    fn chaque_sorte_de_paquet_android_est_jugee_a_part() {
        // Préparer : la plateforme 34 est demandée ; un NDK manquant ne
        // bloque pas les plateformes ; build-tools jamais demandés.
        let mut p34 = version("platforms;android-34", 5);
        p34.utilisateurs = vec![0];
        let groupes = vec![groupe(
            "Android SDK",
            vec![
                version("platforms;android-30", 5),
                p34,
                version("build-tools;30.0.3", 5),
            ],
        )];
        let besoins = vec![vec![
            besoin("Android SDK", "platforms;android-34"),
            besoin("Android SDK", "ndk;26.1.10909125"),
        ]];

        // Agir
        let trouves = inutilises(&groupes, &besoins);

        // Vérifier
        assert_eq!(
            trouves,
            [(0, 0)],
            "android-30 seule ; build-tools : aucune demande"
        );
    }

    #[test]
    fn une_image_systeme_est_proposee_si_aucun_emulateur_ne_l_utilise() {
        // Préparer
        let mut utilisee = version("system-images;android-34;google_apis;x86_64", 9);
        utilisee.emulateurs = vec!["Pixel_7".into()];
        let groupes = vec![groupe(
            "Android SDK",
            vec![
                version("system-images;android-30;default;x86_64", 8),
                utilisee,
            ],
        )];

        // Agir
        let trouves = inutilises(&groupes, &[vec![]]);

        // Vérifier
        assert_eq!(trouves, [(0, 0)]);
        assert!(
            raison_de_garder(&groupes, &[vec![]], 0, 1)
                .unwrap()
                .contains("Pixel_7")
        );
    }

    #[test]
    fn la_raison_de_garder_une_version_est_en_anglais() {
        // Préparer : un projet veut Node 20, absent ; 16 est par défaut.
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let groupes = node();
        let besoins = vec![vec![besoin("Node", "20")]];

        // Agir / vérifier
        let raison = raison_de_garder(&groupes, &besoins, 0, 0).unwrap();
        assert!(raison.starts_with("a project asks for Node 20"), "{raison}");
        let mut systeme = node();
        systeme[0].systeme = true;
        assert_eq!(
            raison_de_garder(&systeme, &besoins, 0, 0).as_deref(),
            Some("installed by the distribution")
        );
    }
}

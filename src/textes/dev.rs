//! Les textes de l'onglet Dev (E9-7) : sous-onglets Outils installés,
//! Projets et Inutilisés, leurs fiches et leurs messages ; les sortes de
//! dossiers régénérables ; ce que dit git d'un dépôt.

use super::{Anglais, Francais};
use crate::dev::projets::Sorte;
use crate::panier::admissibilite::TravailGit;
use crate::ui::onglet_dev::{SousOnglet, Tri};

/// Ce que montre la colonne Git d'un projet (15 colonnes au plus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColonneGit {
    Propre,
    NonCommite,
    NonPousse,
    AVerifier,
}

/// Les textes de l'onglet Dev.
pub trait TextesDev {
    // --- Ce que savent les modules dev ---------------------------------------------
    fn sorte(&self, sorte: Sorte) -> &'static str;
    /// Comment recréer un dossier, quand la recette exacte n'est pas connue.
    fn sorte_recreer(&self, sorte: Sorte) -> &'static str;
    /// « historique git », pour le panier.
    fn historique_git_court(&self) -> &'static str;
    fn paquets_python_inconnus(&self) -> &'static str;
    /// Le nom affiché d'un gestionnaire d'outils dont le nom est un mot
    /// (`système`, `venv isolés`), `None` pour un nom propre (nvm, pyenv).
    fn gestionnaire(&self, nom: &str) -> Option<&'static str>;
    fn image_illisible(&self, emulateur: &str) -> String;

    // --- Git ------------------------------------------------------------------------
    fn travail_git(&self, travail: &TravailGit) -> String;
    /// L'avertissement d'un dossier ignoré par git d'un dépôt pas en règle.
    fn ignore_par_git(&self, depot: &str, raison: &str) -> String;
    fn verification_git_en_cours(&self) -> &'static str;
    fn colonne_git(&self, colonne: ColonneGit) -> &'static str;

    // --- Sous-onglets ------------------------------------------------------------------
    /// Le titre d'un sous-onglet, du plus long (`niveau` 0) au plus court (2).
    fn sous_onglet_dev(&self, o: SousOnglet, niveau: usize, nombre: &str, taille: &str) -> String;
    fn tri_dev(&self, tri: Tri) -> &'static str;
    /// « · tri : régénérable », après les sous-onglets.
    fn tri_dev_ligne(&self, tri: &str) -> String;

    // --- Projets ------------------------------------------------------------------
    fn aucun_projet(&self) -> &'static str;
    /// Projet, Activité (9 colonnes), Git, Régén. (10).
    fn colonnes_projets(&self) -> [&'static str; 4];
    fn au_total(&self, taille: &str) -> String;
    fn reperes(&self, liste: &str) -> String;
    fn pas_de_depot_git(&self) -> &'static str;
    fn derniere_modification(&self, quand: &str) -> String;
    fn git_verification(&self) -> &'static str;
    fn dernier_commit(&self, quand: &str) -> String;
    fn aucun_commit(&self) -> &'static str;
    fn git_propre(&self) -> &'static str;
    fn projet_inactif(&self) -> &'static str;
    fn aucun_regenerable(&self) -> &'static str;
    fn dossiers_regenerables(&self, taille: &str) -> String;
    fn espace_projet(&self, git_en_danger: bool) -> &'static str;
    fn outils_demandes(&self) -> &'static str;
    fn pas_installe(&self) -> &'static str;

    // --- Outils installés ---------------------------------------------------------
    fn aucun_outil(&self) -> &'static str;
    /// Outil / version, Taille (10), Modifié (9), Projets (8).
    fn colonnes_outils(&self) -> [&'static str; 4];
    fn n_versions_groupe(&self, n: usize, paquets: bool) -> String;
    /// « (défaut) », après une version.
    fn marque_defaut(&self) -> &'static str;
    /// Aucun projet, dans la colonne Projets (8 colonnes au plus).
    fn aucun_projet_court(&self) -> &'static str;
    fn n_versions_taille(&self, n: usize, taille: &str) -> String;
    fn par_gestionnaire(&self, gestionnaire: &str) -> String;
    fn taille_modifiee(&self, taille: &str, quand: &str) -> String;
    fn version_par_defaut(&self) -> &'static str;
    fn paquets_globaux(&self, n: usize) -> String;
    fn installe_par_distribution(&self) -> &'static str;
    fn pas_de_commande_officielle_corbeille(&self) -> &'static str;
    fn desinstaller_proprement(&self) -> &'static str;
    fn pas_de_reinstallation(&self) -> &'static str;
    fn reinstaller(&self, commande: &str) -> String;
    fn aucun_projet_ne_la_demande(&self) -> &'static str;
    fn version_par_defaut_explication(&self) -> &'static str;
    fn utilisee_par(&self, n: usize) -> String;
    /// « >=18 dans package.json ».
    fn demande_dans(&self, demande: &str, source: &str) -> String;

    // --- Inutilisés -------------------------------------------------------------------
    fn rien_a_proposer(&self) -> &'static str;
    /// Version, Outil, Taille.
    fn colonnes_inutilises(&self) -> [&'static str; 3];
    fn aucun_emulateur(&self) -> &'static str;
    fn aucun_projet_ne_peut(&self) -> &'static str;
    fn x_lancer_commande(&self) -> &'static str;
    fn espace_corbeille(&self, raison: &str) -> String;

    // --- Messages -----------------------------------------------------------------
    fn outils_lecture_seule(&self) -> &'static str;
    fn aucun_regenerable_projet(&self, nom: &str) -> String;
    fn dossiers_retires(&self, nom: &str) -> String;
    fn suivi_par_git(&self, nom: &str) -> String;
    fn n_dossiers_ajoutes(&self, n: usize, nom: &str, taille: &str) -> String;
    /// « Refusé : … », ajouté au message précédent.
    fn refuse(&self, raison: &str) -> String;
    fn se_desinstalle_x(&self, nom: &str, commande: &str) -> String;
    fn pas_de_commande_officielle(&self) -> &'static str;
    fn nom_de_version_inhabituel(&self) -> &'static str;
    fn pas_un_programme_du_path(&self, programme: &str) -> String;
    fn on_perd_version(&self, outil: &str, gestionnaire: &str) -> String;
    fn espace_dossier_au_panier(&self, raison: &str) -> String;
    /// --- Pourquoi une version d'outil est gardée (Inutilisés) ---
    fn garde_distribution(&self) -> &'static str;
    fn garde_pas_une_version(&self) -> &'static str;
    fn garde_par_defaut(&self) -> &'static str;
    fn garde_emulateur(&self, emulateurs: &str) -> String;
    fn garde_projets(&self, n: usize) -> String;
    fn garde_sans_demande(&self) -> &'static str;
    fn garde_orpheline(&self, outil: &str, version: &str) -> String;
}

impl TextesDev for Francais {
    fn sorte(&self, sorte: Sorte) -> &'static str {
        match sorte {
            Sorte::ModulesNode => "dépendances Node",
            Sorte::CacheWeb => "cache de construction web",
            Sorte::CibleCargo => "compilation Rust",
            Sorte::EnvironnementPython => "environnement Python",
            Sorte::Gradle => "construction Gradle",
            Sorte::Dart => "construction Dart / Flutter",
            Sorte::VendorComposer => "dépendances PHP",
            Sorte::CacheMarque => "cache (CACHEDIR.TAG)",
        }
    }
    fn sorte_recreer(&self, sorte: Sorte) -> &'static str {
        match sorte {
            Sorte::ModulesNode => "npm install (ou yarn, pnpm install)",
            Sorte::CacheWeb => "recréé à la prochaine construction",
            Sorte::CibleCargo => "cargo build",
            Sorte::EnvironnementPython => "python -m venv, puis pip install -r requirements.txt",
            Sorte::Gradle => "./gradlew build",
            Sorte::Dart => "flutter pub get / flutter build",
            Sorte::VendorComposer => "composer install",
            Sorte::CacheMarque => "recréé par l'outil qui l'a marqué",
        }
    }
    fn historique_git_court(&self) -> &'static str {
        "historique git"
    }
    fn paquets_python_inconnus(&self) -> &'static str {
        "ses paquets ne sont pas connus : à réinstaller à la main"
    }
    fn gestionnaire(&self, _nom: &str) -> Option<&'static str> {
        // Les clés sont déjà en français.
        None
    }
    fn image_illisible(&self, emulateur: &str) -> String {
        format!("{emulateur} (image illisible)")
    }

    fn travail_git(&self, travail: &TravailGit) -> String {
        let s = |n: usize| if n > 1 { "s" } else { "" };
        match travail {
            TravailGit::NonCommite(n) => {
                let s = s(*n);
                format!("{n} fichier{s} modifié{s} ou non suivi{s}, non commité{s}")
            }
            TravailGit::Stash(n) => {
                let s = s(*n);
                format!("{n} modification{s} mise{s} de côté (stash)")
            }
            TravailGit::JamaisPoussee(b) => format!("branche « {b} » jamais poussée"),
            TravailGit::NonPoussee(b) => format!("branche « {b} » : commits non poussés"),
            TravailGit::AutreProprietaire => {
                "appartient à un autre utilisateur, impossible à vérifier".into()
            }
            TravailGit::Lancement(erreur) => format!("git n'a pas pu être lancé ({erreur})"),
            TravailGit::Delai(s) => format!(
                "git ne répond pas après {s} s (dépôt très gros, ou disque réseau lent ?) : \
                 impossible à vérifier, laissé de côté"
            ),
            TravailGit::Echec(m) if m.is_empty() => {
                "vérification impossible (erreur de git)".into()
            }
            TravailGit::Echec(m) => format!("vérification impossible ({m})"),
        }
    }
    fn ignore_par_git(&self, depot: &str, raison: &str) -> String {
        format!("Ignoré par git dans {depot} ({raison}) : le code reste")
    }
    fn verification_git_en_cours(&self) -> &'static str {
        "vérification git en cours, patientez un instant"
    }
    fn colonne_git(&self, colonne: ColonneGit) -> &'static str {
        match colonne {
            ColonneGit::Propre => "propre",
            ColonneGit::NonCommite => "⚠ non commité",
            ColonneGit::NonPousse => "⚠ non poussé",
            ColonneGit::AVerifier => "⚠ à vérifier",
        }
    }

    fn sous_onglet_dev(&self, o: SousOnglet, niveau: usize, nombre: &str, taille: &str) -> String {
        match (o, niveau) {
            (SousOnglet::Outils, 0) => format!("Outils installés ({taille})"),
            (SousOnglet::Outils, 1) => format!("Outils ({taille})"),
            (SousOnglet::Outils, _) => "Outils".into(),
            (SousOnglet::Projets, 0) => format!("Projets ({nombre} · {taille} régén.)"),
            (SousOnglet::Projets, 1) => format!("Projets ({nombre} · {taille})"),
            (SousOnglet::Projets, _) => "Projets".into(),
            (SousOnglet::Inutilises, 0 | 1) => format!("Inutilisés ({nombre} · {taille})"),
            (SousOnglet::Inutilises, _) => "Inutilisés".into(),
        }
    }
    fn tri_dev(&self, tri: Tri) -> &'static str {
        match tri {
            Tri::Regenerable => "régénérable",
            Tri::Inactifs => "inactifs d'abord",
        }
    }
    fn tri_dev_ligne(&self, tri: &str) -> String {
        format!(" · tri : {tri}")
    }

    fn aucun_projet(&self) -> &'static str {
        "Aucun projet trouvé (dépôt git, package.json, Cargo.toml…). Le scan couvre-t-il vos \
         dossiers de travail ?"
    }
    fn colonnes_projets(&self) -> [&'static str; 4] {
        ["Projet", "Activité", "Git", "Régén."]
    }
    fn au_total(&self, taille: &str) -> String {
        format!("{taille} au total")
    }
    fn reperes(&self, liste: &str) -> String {
        format!("Repères : {liste}")
    }
    fn pas_de_depot_git(&self) -> &'static str {
        "Pas de dépôt git."
    }
    fn derniere_modification(&self, quand: &str) -> String {
        format!("Dernière modification {quand}")
    }
    fn git_verification(&self) -> &'static str {
        "Git : vérification en cours…"
    }
    fn dernier_commit(&self, quand: &str) -> String {
        format!("Dernier commit {quand}")
    }
    fn aucun_commit(&self) -> &'static str {
        "Aucun commit."
    }
    fn git_propre(&self) -> &'static str {
        "Git propre et poussé."
    }
    fn projet_inactif(&self) -> &'static str {
        "Inactif depuis plus de 6 mois : ses dossiers régénérables sont de bons candidats."
    }
    fn aucun_regenerable(&self) -> &'static str {
        "Aucun dossier régénérable."
    }
    fn dossiers_regenerables(&self, taille: &str) -> String {
        format!("Dossiers régénérables ({taille}) :")
    }
    fn espace_projet(&self, git_en_danger: bool) -> &'static str {
        if git_en_danger {
            "Espace : au panier, seulement les dossiers ignorés par git (le code reste) ; les \
             autres attendent un dépôt commité et poussé."
        } else {
            "Espace : au panier (sur le projet : tous ses dossiers). → : les voir un par un. Un \
             dossier suivi par git n'est jamais pris."
        }
    }
    fn outils_demandes(&self) -> &'static str {
        "Outils demandés :"
    }
    fn pas_installe(&self) -> &'static str {
        "  ⚠ pas installé (ou pas repéré)"
    }

    fn aucun_outil(&self) -> &'static str {
        "Aucun outil trouvé (nvm, pyenv, SDK Android, Gradle, rustup, SDKMAN, asdf…). Le scan \
         couvre-t-il le dossier personnel, dossiers cachés compris ?"
    }
    fn colonnes_outils(&self) -> [&'static str; 4] {
        ["Outil / version", "Taille", "Modifié", "Projets"]
    }
    fn n_versions_groupe(&self, n: usize, paquets: bool) -> String {
        format!(" · {n} {}", if paquets { "paquets" } else { "versions" })
    }
    fn marque_defaut(&self) -> &'static str {
        "(défaut)"
    }
    fn aucun_projet_court(&self) -> &'static str {
        "aucun"
    }
    fn n_versions_taille(&self, n: usize, taille: &str) -> String {
        format!("{n} version{} · {taille}", if n > 1 { "s" } else { "" })
    }
    fn par_gestionnaire(&self, gestionnaire: &str) -> String {
        format!("par {gestionnaire}")
    }
    fn taille_modifiee(&self, taille: &str, quand: &str) -> String {
        format!("{taille} · modifié {quand}")
    }
    fn version_par_defaut(&self) -> &'static str {
        "Version par défaut du gestionnaire."
    }
    fn paquets_globaux(&self, n: usize) -> String {
        format!("Paquets globaux ({n}) :")
    }
    fn installe_par_distribution(&self) -> &'static str {
        "Installé par la distribution : à désinstaller avec son gestionnaire de paquets, jamais \
         à la main."
    }
    fn pas_de_commande_officielle_corbeille(&self) -> &'static str {
        "Pas de commande officielle : le dossier lui-même peut partir à la corbeille."
    }
    fn desinstaller_proprement(&self) -> &'static str {
        "Désinstaller proprement :"
    }
    fn pas_de_reinstallation(&self) -> &'static str {
        "Pas de commande pour la réinstaller : son contenu serait perdu."
    }
    fn reinstaller(&self, commande: &str) -> String {
        format!("↻ Réinstaller : {commande}")
    }
    fn aucun_projet_ne_la_demande(&self) -> &'static str {
        "Aucun projet ne la demande."
    }
    fn version_par_defaut_explication(&self) -> &'static str {
        "C'est la version par défaut : celle des projets qui ne précisent rien."
    }
    fn utilisee_par(&self, n: usize) -> String {
        format!("Utilisée par {n} projet{} :", if n > 1 { "s" } else { "" })
    }
    fn demande_dans(&self, demande: &str, source: &str) -> String {
        format!("{demande} dans {source}")
    }

    fn rien_a_proposer(&self) -> &'static str {
        "Rien à proposer. Une version n'apparaît ici que si aucun projet ne peut l'utiliser, \
         alors que son outil est demandé par d'autres projets ; jamais la version par défaut, \
         ni celle du système. La fiche de l'onglet Outils installés dit pourquoi une version \
         est gardée."
    }
    fn colonnes_inutilises(&self) -> [&'static str; 3] {
        ["Version", "Outil", "Taille"]
    }
    fn aucun_emulateur(&self) -> &'static str {
        "Aucun émulateur (AVD) ne l'utilise."
    }
    fn aucun_projet_ne_peut(&self) -> &'static str {
        "Aucun projet ne peut l'utiliser. Les projets demandent :"
    }
    fn x_lancer_commande(&self) -> &'static str {
        "x : lancer la commande officielle"
    }
    fn espace_corbeille(&self, raison: &str) -> String {
        format!("Espace : au panier, puis à la corbeille. {raison}")
    }

    fn outils_lecture_seule(&self) -> &'static str {
        "Outils installés : lecture seule. Les versions qu'aucun projet n'utilise sont dans le \
         sous-onglet Inutilisés."
    }
    fn aucun_regenerable_projet(&self, nom: &str) -> String {
        format!("« {nom} » n'a aucun dossier régénérable.")
    }
    fn dossiers_retires(&self, nom: &str) -> String {
        format!("Dossiers de « {nom} » retirés du panier.")
    }
    fn suivi_par_git(&self, nom: &str) -> String {
        format!("« {nom} » est suivi par git")
    }
    fn n_dossiers_ajoutes(&self, n: usize, nom: &str, taille: &str) -> String {
        let s = if n > 1 { "s" } else { "" };
        format!("{n} dossier{s} de « {nom} » ajouté{s} au panier ({taille}).")
    }
    fn refuse(&self, raison: &str) -> String {
        format!(" Refusé : {raison}.")
    }
    fn se_desinstalle_x(&self, nom: &str, commande: &str) -> String {
        format!(
            "« {nom} » se désinstalle avec sa commande officielle : x pour lancer « {commande} »."
        )
    }
    fn pas_de_commande_officielle(&self) -> &'static str {
        "Pas de commande officielle."
    }
    fn nom_de_version_inhabituel(&self) -> &'static str {
        "Nom de version inhabituel : la commande n'est pas lancée."
    }
    fn pas_un_programme_du_path(&self, programme: &str) -> String {
        format!(
            "« {programme} » n'est pas un programme du PATH (fonction du shell, ou outil \
             absent) : sa commande n'est pas lancée."
        )
    }
    fn on_perd_version(&self, outil: &str, gestionnaire: &str) -> String {
        format!("Cette version de {outil} ; réinstallable avec {gestionnaire}.")
    }
    fn espace_dossier_au_panier(&self, raison: &str) -> String {
        format!("{raison} Espace : le dossier au panier.")
    }
    fn garde_distribution(&self) -> &'static str {
        "installée par la distribution"
    }
    fn garde_pas_une_version(&self) -> &'static str {
        "pas une version d'outil"
    }
    fn garde_par_defaut(&self) -> &'static str {
        "version par défaut : celle des projets qui ne précisent rien"
    }
    fn garde_emulateur(&self, emulateurs: &str) -> String {
        format!("utilisée par l'émulateur {emulateurs}")
    }
    fn garde_projets(&self, n: usize) -> String {
        format!("utilisée par {n} projet{}", if n > 1 { "s" } else { "" })
    }
    fn garde_sans_demande(&self) -> &'static str {
        "aucun projet ne dit quelle version il utilise"
    }
    fn garde_orpheline(&self, outil: &str, version: &str) -> String {
        format!(
            "un projet demande {outil} {version}, pas installée : il utilise peut-être celle-ci"
        )
    }
}

impl TextesDev for Anglais {
    fn sorte(&self, sorte: Sorte) -> &'static str {
        match sorte {
            Sorte::ModulesNode => "Node dependencies",
            Sorte::CacheWeb => "web build cache",
            Sorte::CibleCargo => "Rust build",
            Sorte::EnvironnementPython => "Python environment",
            Sorte::Gradle => "Gradle build",
            Sorte::Dart => "Dart / Flutter build",
            Sorte::VendorComposer => "PHP dependencies",
            Sorte::CacheMarque => "cache (CACHEDIR.TAG)",
        }
    }
    fn sorte_recreer(&self, sorte: Sorte) -> &'static str {
        match sorte {
            Sorte::ModulesNode => "npm install (or yarn, pnpm install)",
            Sorte::CacheWeb => "recreated by the next build",
            Sorte::CibleCargo => "cargo build",
            Sorte::EnvironnementPython => "python -m venv, then pip install -r requirements.txt",
            Sorte::Gradle => "./gradlew build",
            Sorte::Dart => "flutter pub get / flutter build",
            Sorte::VendorComposer => "composer install",
            Sorte::CacheMarque => "recreated by the tool that tagged it",
        }
    }
    fn historique_git_court(&self) -> &'static str {
        "git history"
    }
    fn paquets_python_inconnus(&self) -> &'static str {
        "its packages are unknown: reinstall them by hand"
    }
    fn gestionnaire(&self, nom: &str) -> Option<&'static str> {
        match nom {
            "système" => Some("system"),
            "venv isolés" => Some("standalone venvs"),
            _ => None,
        }
    }
    fn image_illisible(&self, emulateur: &str) -> String {
        format!("{emulateur} (unreadable image)")
    }

    fn travail_git(&self, travail: &TravailGit) -> String {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        match travail {
            TravailGit::NonCommite(n) => {
                format!("{n} modified or untracked file{}, not committed", s(*n))
            }
            TravailGit::Stash(n) => format!("{n} change{} set aside (stash)", s(*n)),
            TravailGit::JamaisPoussee(b) => format!("branch « {b} » never pushed"),
            TravailGit::NonPoussee(b) => format!("branch « {b} »: commits not pushed"),
            TravailGit::AutreProprietaire => "belongs to another user, cannot be checked".into(),
            TravailGit::Lancement(erreur) => format!("git could not be started ({erreur})"),
            TravailGit::Delai(s) => format!(
                "git does not answer after {s} s (very large repository, or slow network \
                 drive?): cannot be checked, left aside"
            ),
            TravailGit::Echec(m) if m.is_empty() => "cannot be checked (git error)".into(),
            TravailGit::Echec(m) => format!("cannot be checked ({m})"),
        }
    }
    fn ignore_par_git(&self, depot: &str, raison: &str) -> String {
        format!("Ignored by git in {depot} ({raison}): the code stays")
    }
    fn verification_git_en_cours(&self) -> &'static str {
        "git check in progress, wait a moment"
    }
    fn colonne_git(&self, colonne: ColonneGit) -> &'static str {
        match colonne {
            ColonneGit::Propre => "clean",
            ColonneGit::NonCommite => "⚠ uncommitted",
            ColonneGit::NonPousse => "⚠ not pushed",
            ColonneGit::AVerifier => "⚠ check",
        }
    }

    fn sous_onglet_dev(&self, o: SousOnglet, niveau: usize, nombre: &str, taille: &str) -> String {
        match (o, niveau) {
            (SousOnglet::Outils, 0) => format!("Installed tools ({taille})"),
            (SousOnglet::Outils, 1) => format!("Tools ({taille})"),
            (SousOnglet::Outils, _) => "Tools".into(),
            (SousOnglet::Projets, 0) => format!("Projects ({nombre} · {taille} regen.)"),
            (SousOnglet::Projets, 1) => format!("Projects ({nombre} · {taille})"),
            (SousOnglet::Projets, _) => "Projects".into(),
            (SousOnglet::Inutilises, 0 | 1) => format!("Unused ({nombre} · {taille})"),
            (SousOnglet::Inutilises, _) => "Unused".into(),
        }
    }
    fn tri_dev(&self, tri: Tri) -> &'static str {
        match tri {
            Tri::Regenerable => "regenerable",
            Tri::Inactifs => "inactive first",
        }
    }
    fn tri_dev_ligne(&self, tri: &str) -> String {
        format!(" · sort: {tri}")
    }

    fn aucun_projet(&self) -> &'static str {
        "No project found (git repository, package.json, Cargo.toml…). Does the scan cover \
         your work folders?"
    }
    fn colonnes_projets(&self) -> [&'static str; 4] {
        ["Project", "Activity", "Git", "Regen."]
    }
    fn au_total(&self, taille: &str) -> String {
        format!("{taille} in total")
    }
    fn reperes(&self, liste: &str) -> String {
        format!("Markers: {liste}")
    }
    fn pas_de_depot_git(&self) -> &'static str {
        "Not a git repository."
    }
    fn derniere_modification(&self, quand: &str) -> String {
        format!("Last modified {quand}")
    }
    fn git_verification(&self) -> &'static str {
        "Git: checking…"
    }
    fn dernier_commit(&self, quand: &str) -> String {
        format!("Last commit {quand}")
    }
    fn aucun_commit(&self) -> &'static str {
        "No commits."
    }
    fn git_propre(&self) -> &'static str {
        "Git clean and pushed."
    }
    fn projet_inactif(&self) -> &'static str {
        "Inactive for more than 6 months: its regenerable folders are good candidates."
    }
    fn aucun_regenerable(&self) -> &'static str {
        "No regenerable folders."
    }
    fn dossiers_regenerables(&self, taille: &str) -> String {
        format!("Regenerable folders ({taille}):")
    }
    fn espace_projet(&self, git_en_danger: bool) -> &'static str {
        if git_en_danger {
            "Space: to the basket, only the folders ignored by git (the code stays); the others \
             wait for a committed and pushed repository."
        } else {
            "Space: to the basket (on the project: all its folders). →: see them one by one. A \
             folder tracked by git is never taken."
        }
    }
    fn outils_demandes(&self) -> &'static str {
        "Required tools:"
    }
    fn pas_installe(&self) -> &'static str {
        "  ⚠ not installed (or not found)"
    }

    fn aucun_outil(&self) -> &'static str {
        "No tool found (nvm, pyenv, Android SDK, Gradle, rustup, SDKMAN, asdf…). Does the scan \
         cover the home folder, hidden folders included?"
    }
    fn colonnes_outils(&self) -> [&'static str; 4] {
        ["Tool / version", "Size", "Modified", "Projects"]
    }
    fn n_versions_groupe(&self, n: usize, paquets: bool) -> String {
        format!(" · {n} {}", if paquets { "packages" } else { "versions" })
    }
    fn marque_defaut(&self) -> &'static str {
        "(default)"
    }
    fn aucun_projet_court(&self) -> &'static str {
        "none"
    }
    fn n_versions_taille(&self, n: usize, taille: &str) -> String {
        format!("{n} version{} · {taille}", if n == 1 { "" } else { "s" })
    }
    fn par_gestionnaire(&self, gestionnaire: &str) -> String {
        format!("via {gestionnaire}")
    }
    fn taille_modifiee(&self, taille: &str, quand: &str) -> String {
        format!("{taille} · modified {quand}")
    }
    fn version_par_defaut(&self) -> &'static str {
        "The manager's default version."
    }
    fn paquets_globaux(&self, n: usize) -> String {
        format!("Global packages ({n}):")
    }
    fn installe_par_distribution(&self) -> &'static str {
        "Installed by the distribution: uninstall it with its package manager, never by hand."
    }
    fn pas_de_commande_officielle_corbeille(&self) -> &'static str {
        "No official command: the folder itself can go to the trash."
    }
    fn desinstaller_proprement(&self) -> &'static str {
        "Uninstall cleanly:"
    }
    fn pas_de_reinstallation(&self) -> &'static str {
        "No command to reinstall it: its content would be lost."
    }
    fn reinstaller(&self, commande: &str) -> String {
        format!("↻ Reinstall: {commande}")
    }
    fn aucun_projet_ne_la_demande(&self) -> &'static str {
        "No project asks for it."
    }
    fn version_par_defaut_explication(&self) -> &'static str {
        "It is the default version: the one used by projects that do not name one."
    }
    fn utilisee_par(&self, n: usize) -> String {
        format!("Used by {n} project{}:", if n == 1 { "" } else { "s" })
    }
    fn demande_dans(&self, demande: &str, source: &str) -> String {
        format!("{demande} in {source}")
    }

    fn rien_a_proposer(&self) -> &'static str {
        "Nothing to suggest. A version only shows up here if no project can use it, while its \
         tool is required by other projects; never the default version, nor the system one. \
         The card of the Installed tools tab says why a version is kept."
    }
    fn colonnes_inutilises(&self) -> [&'static str; 3] {
        ["Version", "Tool", "Size"]
    }
    fn aucun_emulateur(&self) -> &'static str {
        "No emulator (AVD) uses it."
    }
    fn aucun_projet_ne_peut(&self) -> &'static str {
        "No project can use it. The projects ask for:"
    }
    fn x_lancer_commande(&self) -> &'static str {
        "x: run the official command"
    }
    fn espace_corbeille(&self, raison: &str) -> String {
        format!("Space: to the basket, then to the trash. {raison}")
    }

    fn outils_lecture_seule(&self) -> &'static str {
        "Installed tools: read only. The versions no project uses are in the Unused sub-tab."
    }
    fn aucun_regenerable_projet(&self, nom: &str) -> String {
        format!("« {nom} » has no regenerable folder.")
    }
    fn dossiers_retires(&self, nom: &str) -> String {
        format!("Folders of « {nom} » removed from the basket.")
    }
    fn suivi_par_git(&self, nom: &str) -> String {
        format!("« {nom} » is tracked by git")
    }
    fn n_dossiers_ajoutes(&self, n: usize, nom: &str, taille: &str) -> String {
        let s = if n == 1 { "" } else { "s" };
        format!("{n} folder{s} of « {nom} » added to the basket ({taille}).")
    }
    fn refuse(&self, raison: &str) -> String {
        format!(" Refused: {raison}.")
    }
    fn se_desinstalle_x(&self, nom: &str, commande: &str) -> String {
        format!("« {nom} » is uninstalled with its official command: x to run « {commande} ».")
    }
    fn pas_de_commande_officielle(&self) -> &'static str {
        "No official command."
    }
    fn nom_de_version_inhabituel(&self) -> &'static str {
        "Unusual version name: the command is not run."
    }
    fn pas_un_programme_du_path(&self, programme: &str) -> String {
        format!(
            "« {programme} » is not a program of the PATH (shell function, or missing tool): \
             its command is not run."
        )
    }
    fn on_perd_version(&self, outil: &str, gestionnaire: &str) -> String {
        format!("This version of {outil}; can be reinstalled with {gestionnaire}.")
    }
    fn espace_dossier_au_panier(&self, raison: &str) -> String {
        format!("{raison} Space: the folder to the basket.")
    }
    fn garde_distribution(&self) -> &'static str {
        "installed by the distribution"
    }
    fn garde_pas_une_version(&self) -> &'static str {
        "not a tool version"
    }
    fn garde_par_defaut(&self) -> &'static str {
        "default version: the one used by projects that do not specify any"
    }
    fn garde_emulateur(&self, emulateurs: &str) -> String {
        format!("used by the emulator {emulateurs}")
    }
    fn garde_projets(&self, n: usize) -> String {
        format!("used by {n} project{}", if n == 1 { "" } else { "s" })
    }
    fn garde_sans_demande(&self) -> &'static str {
        "no project says which version it uses"
    }
    fn garde_orpheline(&self, outil: &str, version: &str) -> String {
        format!("a project asks for {outil} {version}, not installed: it may be using this one")
    }
}

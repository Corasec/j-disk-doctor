//! Les règles : ce que l'outil sait des dossiers connus (caches, données,
//! éléments protégés), au format TOML (décision D-24).
//!
//! - Les règles fournies sont dans `integrees/*.toml`, intégrées au binaire.
//!   `macos.toml` n'est chargé que sur macOS ; les autres fichiers servent
//!   partout, et leurs règles donnent leurs chemins propres à macOS dans
//!   `chemins_macos` (D-111).
//! - L'utilisateur peut ajouter les siennes dans
//!   `$XDG_CONFIG_HOME/j-disk-doctor/regles/*.toml`. Une règle de
//!   l'utilisateur qui porte le même `id` qu'une règle fournie la remplace.
//!
//! Quand plusieurs règles couvrent un même chemin, une règle `protege`
//! l'emporte toujours ; sinon, la plus précise (le chemin le plus long) gagne.

pub mod motif;

use crate::erreur::Traduite;
use crate::textes::t;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::plateforme::Systeme;
use crate::risque::Risque;
pub use motif::{Environnement, Motif};

/// Les fichiers de règles fournis. `include_str!` copie le contenu du
/// fichier dans le binaire au moment de la compilation.
///
/// L'ordre compte : à profondeur égale, la première règle définie gagne.
/// `bureau.toml` (motifs génériques comme `$XDG_CONFIG_HOME/*/CachedData`)
/// vient donc en dernier, pour que les règles propres à une appli passent avant.
const INTEGREES: &[(&str, &str)] = &[
    ("protege.toml", include_str!("integrees/protege.toml")),
    (
        "navigateurs.toml",
        include_str!("integrees/navigateurs.toml"),
    ),
    ("dev.toml", include_str!("integrees/dev.toml")),
    ("android.toml", include_str!("integrees/android.toml")),
    ("systeme.toml", include_str!("integrees/systeme.toml")),
    ("bureau.toml", include_str!("integrees/bureau.toml")),
];

/// Les règles propres à macOS (D-111), chargées seulement sur macOS.
/// Placées juste avant `bureau.toml`, pour la même raison que plus haut.
const INTEGREES_MAC: (&str, &str) = ("macos.toml", include_str!("integrees/macos.toml"));

/// Les fichiers de règles fournis pour ce système, dans l'ordre.
fn fichiers_integres(systeme: Systeme) -> Vec<(&'static str, &'static str)> {
    let mut fichiers = INTEGREES.to_vec();
    if systeme == Systeme::Mac {
        let bureau = fichiers.len() - 1;
        fichiers.insert(bureau, INTEGREES_MAC);
    }
    fichiers
}

/// Comment enlever ce que couvre une règle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Methode {
    /// Mise à la corbeille, restaurable.
    #[default]
    Corbeille,
    /// La commande officielle de l'outil concerné (champ `commande`).
    Commande,
    /// Désinstaller le logiciel (gestionnaire de paquets, lanceur…).
    Desinstaller,
}

impl Methode {
    pub fn libelle(self) -> &'static str {
        crate::textes::t().methode(self)
    }
}

/// Une règle telle qu'écrite dans le fichier, avant vérification.
///
/// `deny_unknown_fields` : un champ mal orthographié (`risk` au lieu de
/// `risque`) est une erreur, au lieu d'être ignoré en silence.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegleEcrite {
    id: String,
    nom: String,
    famille: String,
    #[serde(default)]
    chemins: Vec<String>,
    /// Les chemins propres à macOS (`~/Library/Caches/pip`…) : toujours
    /// vérifiés, utilisés seulement sur macOS (D-111). Sous Linux, ils ne
    /// coûtent donc rien à chaque fichier comparé aux règles.
    #[serde(default)]
    chemins_macos: Vec<String>,
    risque: Risque,
    c_est_quoi: String,
    // `default` : champ facultatif, vide s'il est absent.
    #[serde(default)]
    on_perd: String,
    #[serde(default)]
    recuperer: String,
    #[serde(default)]
    methode: Methode,
    #[serde(default)]
    commande: Vec<String>,
    #[serde(default)]
    fermer_avant: Vec<String>,
    /// La sous-table `[regle.en]` : les textes à afficher quand l'interface
    /// est en anglais (D-97). `Option` : absente, la règle s'affiche avec
    /// ses textes de base dans toutes les langues.
    #[serde(default)]
    en: Option<TextesTraduits>,
}

/// Les textes d'une règle dans une autre langue (sous-table `[regle.en]`).
/// Seulement des textes : une traduction ne peut changer ni les chemins,
/// ni le risque, ni la commande. Un champ absent reprend le texte de base.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextesTraduits {
    pub nom: Option<String>,
    pub c_est_quoi: Option<String>,
    pub on_perd: Option<String>,
    pub recuperer: Option<String>,
}

/// Un fichier de règles : une liste de tables `[[regle]]`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FichierRegles {
    #[serde(default)]
    regle: Vec<RegleEcrite>,
}

/// Une règle vérifiée, ses chemins résolus pour cette machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regle {
    pub id: String,
    /// Les textes de base : lire par [`Regle::nom`], [`Regle::c_est_quoi`],
    /// [`Regle::on_perd`] et [`Regle::recuperer`], qui tiennent compte de la
    /// langue.
    nom: String,
    /// La famille telle qu'écrite : la clé de regroupement. L'affichage
    /// passe par [`Regle::famille_affichee`].
    pub famille: String,
    /// Les chemins tels qu'écrits (pour l'affichage), ceux de
    /// `chemins_macos` compris sur macOS.
    pub chemins: Vec<String>,
    motifs: Vec<Motif>,
    pub risque: Risque,
    c_est_quoi: String,
    on_perd: String,
    recuperer: String,
    /// Les textes de la sous-table `[regle.en]`.
    pub en: TextesTraduits,
    pub methode: Methode,
    /// La commande officielle : une liste d'arguments, jamais une ligne de
    /// shell (règle de sécurité S-10).
    pub commande: Vec<String>,
    /// Programmes à fermer avant d'agir.
    pub fermer_avant: Vec<String>,
    /// Règle fournie avec l'outil (intégrée au binaire) ? Seules celles-ci
    /// peuvent lancer leur commande depuis l'outil ; celle d'une règle de
    /// l'utilisateur est seulement affichée, à copier (D-13).
    pub integree: bool,
}

/// Une règle qui couvre un chemin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Correspondance<'a> {
    pub regle: &'a Regle,
    /// `true` : la règle désigne ce chemin lui-même. `false` : le chemin est
    /// à l'intérieur de ce que désigne la règle (risque hérité).
    pub exacte: bool,
}

/// L'ensemble des règles chargées.
#[derive(Debug, Clone, Default)]
pub struct Regles {
    regles: Vec<Regle>,
}

impl Regle {
    /// Le texte à afficher : la traduction de la langue en cours si la
    /// règle en a une, sinon le texte de base.
    fn texte<'a>(&'a self, base: &'a str, traduit: &'a Option<String>) -> &'a str {
        match crate::textes::langue() {
            crate::textes::Langue::Anglais => traduit.as_deref().unwrap_or(base),
            crate::textes::Langue::Francais => base,
        }
    }

    /// Le nom affiché.
    pub fn nom(&self) -> &str {
        self.texte(&self.nom, &self.en.nom)
    }

    /// Ce que c'est, en une phrase.
    pub fn c_est_quoi(&self) -> &str {
        self.texte(&self.c_est_quoi, &self.en.c_est_quoi)
    }

    /// Ce qu'on perd en le supprimant (vide si la règle ne le dit pas).
    pub fn on_perd(&self) -> &str {
        self.texte(&self.on_perd, &self.en.on_perd)
    }

    /// Comment le récupérer (vide si la règle ne le dit pas).
    pub fn recuperer(&self) -> &str {
        self.texte(&self.recuperer, &self.en.recuperer)
    }

    /// La famille affichée, dans la langue en cours.
    pub fn famille_affichee(&self) -> &str {
        crate::textes::t().famille(&self.famille)
    }

    /// Les chemins de la règle, résolus pour cette machine.
    pub fn motifs(&self) -> &[Motif] {
        &self.motifs
    }
}

impl Regles {
    /// Les règles fournies avec l'outil.
    pub fn integrees(env: &Environnement) -> Self {
        let mut regles = Self::default();
        for (nom, texte) in fichiers_integres(env.systeme) {
            // Une règle fournie invalide est un bogue, détecté par les tests
            // (`les_regles_integrees_sont_toutes_valides`).
            let mut lues = analyser(texte, nom, env)
                .unwrap_or_else(|erreur| panic!("règle intégrée invalide : {erreur}"));
            for regle in &mut lues {
                regle.integree = true;
            }
            regles.ajouter(lues);
        }
        regles
    }

    /// Les règles fournies, puis celles de l'utilisateur dans `dossier`.
    /// Renvoie aussi les avertissements (fichier ignoré, erreur de syntaxe…) :
    /// une erreur dans une règle de l'utilisateur ne bloque pas l'outil.
    pub fn charger(env: &Environnement, dossier: Option<&Path>) -> (Self, Vec<String>) {
        let mut regles = Self::integrees(env);
        let mut avertissements = Vec::new();
        if let Some(dossier) = dossier {
            for (nom, resultat) in lire_dossier_utilisateur(dossier) {
                match resultat.and_then(|texte| analyser(&texte, &nom, env)) {
                    Ok(lues) => regles.ajouter(lues),
                    Err(erreur) => avertissements.push(erreur),
                }
            }
        }
        (regles, avertissements)
    }

    /// Protège aussi, **d'après leur contenu**, les dossiers de clés trouvés
    /// par le scan où qu'ils soient (AUDIT P-11) : la variable qui les
    /// déplace (`GNUPGHOME`…) peut manquer à l'environnement de jdd (posée
    /// pour la seule session graphique, par exemple). Ils prennent les
    /// textes de la règle fournie `modele` (`cles-gpg`), sous l'id
    /// `<modele>-par-contenu` ; ceux qu'elle couvre déjà sont laissés.
    /// Remplace la liste précédente (nouveau scan).
    pub fn proteger_par_contenu(&mut self, modele: &str, dossiers: &[PathBuf]) {
        let id = format!("{modele}-par-contenu");
        self.regles.retain(|r| r.id != id);
        let Some(base) = self.regles.iter().find(|r| r.id == modele) else {
            return;
        };
        let motifs: Vec<Motif> = dossiers
            .iter()
            .filter(|d| !base.motifs.iter().any(|m| m.couvre(d) == Some(true)))
            .filter_map(|d| Motif::exact(d))
            .collect();
        if motifs.is_empty() {
            return;
        }
        let mut regle = base.clone();
        regle.id = id;
        regle.motifs = motifs;
        self.regles.push(regle);
    }

    /// Ajoute des règles ; une règle de même `id` qu'une existante la remplace.
    pub fn ajouter(&mut self, regles: Vec<Regle>) {
        for regle in regles {
            match self.regles.iter_mut().find(|r| r.id == regle.id) {
                Some(existante) => *existante = regle,
                None => self.regles.push(regle),
            }
        }
    }

    pub fn len(&self) -> usize {
        self.regles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regles.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Regle> {
        self.regles.iter()
    }

    /// La règle qui s'applique à ce chemin, s'il y en a une.
    pub fn pour(&self, chemin: &Path) -> Option<Correspondance<'_>> {
        // Toutes les règles qui couvrent le chemin, avec la profondeur du
        // dossier reconnu et la présence d'un `**`.
        let candidates = self.regles.iter().flat_map(|regle| {
            regle.motifs.iter().filter_map(move |motif| {
                motif
                    .couverture(chemin)
                    .map(|(exacte, profondeur)| (regle, exacte, profondeur, motif.a_joker()))
            })
        });
        // Le meilleur candidat : protégé d'abord, puis le dossier reconnu le
        // plus profond, puis, à égalité, le motif sans `**` (écrit pour ce
        // dossier précis). La comparaison stricte `>` garde le premier défini
        // en cas d'égalité. Comparer deux tuples compare le premier élément,
        // puis le second, etc.
        let mut meilleure: Option<(&Regle, bool, usize, bool)> = None;
        for candidate in candidates {
            let cle = |(r, _, p, joker): (&Regle, bool, usize, bool)| {
                (r.risque == Risque::Protege, p, !joker)
            };
            if meilleure.is_none_or(|m| cle(candidate) > cle(m)) {
                meilleure = Some(candidate);
            }
        }
        meilleure.map(|(regle, exacte, _, _)| Correspondance { regle, exacte })
    }

    /// Une règle protégée qui désigne quelque chose **à l'intérieur** de ce
    /// chemin : le dossier ne peut alors pas partir en entier (règle S-6).
    pub fn protege_a_l_interieur(&self, chemin: &Path) -> Option<&Regle> {
        self.regles
            .iter()
            .find(|r| r.risque == Risque::Protege && r.motifs.iter().any(|m| m.est_dans(chemin)))
    }

    /// Comme [`protege_a_l_interieur`](Self::protege_a_l_interieur), mais
    /// seulement si l'élément protégé **existe** sur le disque (AUDIT A-4) :
    /// `~/.var` ne contient un profil Firefox que si Firefox flatpak y en a
    /// créé un. Prudent : dans le doute (illisible, erreur), il existe.
    /// Quelques appels système, sans lire de contenu : assez rapide pour
    /// chaque ligne affichée.
    pub fn protege_present_dedans(&self, chemin: &Path) -> Option<&Regle> {
        self.regles.iter().find(|r| {
            r.risque == Risque::Protege
                && r.motifs
                    .iter()
                    .any(|m| m.est_dans(chemin) && m.existe_dans(chemin))
        })
    }
}

/// Lit et vérifie un fichier de règles. `source` sert aux messages d'erreur.
pub fn analyser(texte: &str, source: &str, env: &Environnement) -> Result<Vec<Regle>, String> {
    let fichier: FichierRegles = toml::from_str(texte).map_err(|erreur| {
        t().erreur_fichier_regles(source, &crate::erreur::toml(&erreur, texte))
    })?;

    let mut regles: Vec<Regle> = Vec::new();
    for ecrite in fichier.regle {
        let erreur = |message: String| t().erreur_regle(source, &ecrite.id, &message);

        if ecrite.id.is_empty()
            || !ecrite
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(erreur(t().id_invalide().into()));
        }
        if regles.iter().any(|r| r.id == ecrite.id) {
            return Err(erreur(t().id_deja_utilise().into()));
        }
        let traduit_vide =
            |texte: &Option<String>| texte.as_ref().is_some_and(|x| x.trim().is_empty());
        if ecrite.nom.trim().is_empty()
            || ecrite.c_est_quoi.trim().is_empty()
            || ecrite
                .en
                .as_ref()
                .is_some_and(|en| traduit_vide(&en.nom) || traduit_vide(&en.c_est_quoi))
        {
            return Err(erreur(t().nom_et_c_est_quoi_obligatoires().into()));
        }
        if ecrite.chemins.is_empty() && ecrite.chemins_macos.is_empty() {
            return Err(erreur(t().chemin_necessaire().into()));
        }
        match (ecrite.methode, ecrite.commande.is_empty()) {
            (Methode::Commande, true) => {
                return Err(erreur(t().commande_demandee().into()));
            }
            (Methode::Corbeille | Methode::Desinstaller, false) => {
                return Err(erreur(t().commande_sans_methode().into()));
            }
            _ => {}
        }
        if ecrite.commande.iter().any(|argument| argument.is_empty()) {
            return Err(erreur(t().argument_vide().into()));
        }
        // S-11 : une séquence d'échappement pourrait masquer une partie de la
        // commande affichée.
        if let Some(c) = ecrite
            .commande
            .iter()
            .find_map(|a| crate::commande::caractere_interdit(a))
        {
            return Err(erreur(t().caractere_de_controle(u32::from(c))));
        }

        // Les chemins macOS sont vérifiés sur tous les systèmes : une faute
        // se voit sous Linux aussi, sans attendre un Mac.
        let analyser_tous = |chemins: &[String]| {
            chemins
                .iter()
                .map(|c| Motif::analyser(c, env))
                .collect::<Result<Vec<_>, _>>()
                .map_err(erreur)
        };
        let mut motifs = analyser_tous(&ecrite.chemins)?;
        let motifs_mac = analyser_tous(&ecrite.chemins_macos)?;
        let mut chemins = ecrite.chemins;
        if env.systeme == Systeme::Mac {
            motifs.extend(motifs_mac);
            chemins.extend(ecrite.chemins_macos);
        }

        regles.push(Regle {
            id: ecrite.id,
            nom: ecrite.nom,
            famille: ecrite.famille,
            chemins,
            motifs,
            risque: ecrite.risque,
            c_est_quoi: ecrite.c_est_quoi,
            on_perd: ecrite.on_perd,
            recuperer: ecrite.recuperer,
            methode: ecrite.methode,
            commande: ecrite.commande,
            fermer_avant: ecrite.fermer_avant,
            en: ecrite.en.unwrap_or_default(),
            // Une règle lue depuis un texte est d'abord « de l'utilisateur » ;
            // `Regles::integrees` marque les siennes.
            integree: false,
        });
    }
    Ok(regles)
}

/// Le dossier des règles de l'utilisateur.
pub fn dossier_utilisateur(env: &Environnement) -> PathBuf {
    env.config.join("j-disk-doctor").join("regles")
}

/// Les fichiers `*.toml` du dossier de l'utilisateur, dans l'ordre
/// alphabétique, avec leur contenu ou la raison pour laquelle ils sont ignorés.
pub(crate) fn lire_dossier_utilisateur(dossier: &Path) -> Vec<(String, Result<String, String>)> {
    if !dossier.exists() {
        return Vec::new();
    }
    if let Err(raison) = verifier_fiable(dossier) {
        return vec![(dossier.display().to_string(), Err(raison))];
    }
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return vec![(
            dossier.display().to_string(),
            Err(t().dossier_regles_illisible(&dossier.display().to_string())),
        )];
    };
    let mut fichiers: Vec<PathBuf> = entrees
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    fichiers.sort();

    fichiers
        .into_iter()
        .map(|chemin| {
            let nom = chemin.display().to_string();
            let contenu = verifier_fiable(&chemin).and_then(|()| {
                std::fs::read_to_string(&chemin)
                    .map_err(|e| t().erreur_fichier_regles(&nom, &e.texte()))
            });
            (nom, contenu)
        })
        .collect()
}

/// Règle S-12 : un fichier (ou dossier) de règles doit appartenir à
/// l'utilisateur et ne pas être modifiable par les autres. Sinon, quelqu'un
/// d'autre pourrait faire passer ses données pour régénérables.
///
/// - Modifiable par tous : toujours refusé.
/// - Modifiable par le groupe : accepté seulement si c'est le groupe
///   principal de l'utilisateur. Beaucoup de distributions (Debian, Ubuntu,
///   Fedora…) donnent à chaque utilisateur un groupe privé dont il est le seul
///   membre, et créent les fichiers modifiables par ce groupe (umask 002).
///
/// Les liens symboliques sont suivis (gestionnaires de dotfiles comme
/// `stow`), mais c'est la cible qui est vérifiée.
fn verifier_fiable(chemin: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let infos = std::fs::metadata(chemin).map_err(|e| {
        t().erreur_fichier_regles(&chemin.display().to_string(), &crate::erreur::io(&e))
    })?;
    let moi = rustix::process::geteuid().as_raw();
    if infos.uid() != moi {
        return Err(t().regles_d_un_autre(&chemin.display().to_string()));
    }
    let par_tous = infos.mode() & 0o002 != 0;
    let par_un_autre_groupe =
        infos.mode() & 0o020 != 0 && infos.gid() != rustix::process::getegid().as_raw();
    if par_tous || par_un_autre_groupe {
        return Err(t().regles_modifiables(&chemin.display().to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linux, quel que soit le système qui lance les tests : les tests
    /// compilés pour macOS (`scripts/compiler-macos.sh`) attendent la même
    /// chose.
    fn env() -> Environnement {
        Environnement {
            systeme: Systeme::Linux,
            ..Environnement::depuis(Path::new("/home/ana"), |_| None)
        }
    }

    /// Le même dossier personnel, sur macOS (D-111).
    fn env_mac() -> Environnement {
        Environnement {
            systeme: Systeme::Mac,
            ..Environnement::depuis(Path::new("/Users/ana"), |_| None)
        }
    }

    const UNE_REGLE: &str = r#"
[[regle]]
id = "gradle-caches"
nom = "Caches de Gradle"
famille = "Dev"
chemins = ["~/.gradle/caches"]
risque = "regenerable"
c_est_quoi = "Bibliothèques téléchargées par Gradle."
"#;

    fn regles(texte: &str) -> Regles {
        let mut r = Regles::default();
        r.ajouter(analyser(texte, "test.toml", &env()).unwrap());
        r
    }

    fn erreur(texte: &str) -> String {
        analyser(texte, "test.toml", &env()).unwrap_err()
    }

    // --- Lecture et vérification -------------------------------------------------

    #[test]
    fn une_regle_minimale_est_lue_avec_les_valeurs_par_defaut() {
        let lues = analyser(UNE_REGLE, "test.toml", &env()).unwrap();

        assert_eq!(lues.len(), 1);
        assert_eq!(lues[0].risque, Risque::Regenerable);
        assert_eq!(lues[0].methode, Methode::Corbeille);
        assert!(lues[0].commande.is_empty());
    }

    #[test]
    fn un_champ_inconnu_est_une_erreur() {
        let texte = UNE_REGLE.replace("famille", "familly");
        assert!(erreur(&texte).contains("familly"));
    }

    #[test]
    fn un_risque_inconnu_est_une_erreur() {
        let texte = UNE_REGLE.replace("\"regenerable\"", "\"jetable\"");
        assert!(erreur(&texte).contains("jetable"));
    }

    #[test]
    fn l_erreur_de_syntaxe_indique_le_fichier_et_la_ligne() {
        let message = erreur("[[regle]]\nid = ");
        assert!(message.starts_with("test.toml"), "{message}");
        assert!(message.contains("ligne 2"), "{message}");
    }

    #[test]
    fn la_methode_commande_exige_une_commande_et_inversement() {
        let sans = UNE_REGLE.to_string() + "methode = \"commande\"\n";
        let en_trop = UNE_REGLE.to_string() + "commande = [\"gradle\", \"--stop\"]\n";
        assert!(erreur(&sans).contains("demande une commande"));
        assert!(erreur(&en_trop).contains("n'a de sens"));
    }

    #[test]
    fn une_commande_est_une_liste_d_arguments_et_pas_une_ligne_de_shell() {
        // Une chaîne seule (au lieu d'une liste) est refusée par le format.
        let texte = UNE_REGLE.to_string()
            + "methode = \"commande\"\ncommande = \"npm cache clean; rm -rf ~\"\n";
        assert!(analyser(&texte, "test.toml", &env()).is_err());
    }

    #[test]
    fn une_commande_avec_un_caractere_de_controle_est_refusee() {
        // Préparer : une séquence d'échappement qui effacerait la ligne
        // affichée (`\u001b` en TOML = caractère ÉCHAP).
        let texte = UNE_REGLE.to_string()
            + "methode = \"commande\"\ncommande = [\"rm\", \"-rf\", \"~\\u001b[2K\"]\n";

        // Agir
        let message = erreur(&texte);

        // Vérifier
        assert!(
            message.contains("caractère de contrôle U+001B"),
            "{message}"
        );
    }

    #[test]
    fn un_id_invalide_ou_en_double_est_refuse() {
        assert!(
            erreur(&UNE_REGLE.replace("gradle-caches", "Gradle Caches")).contains("minuscules")
        );
        assert!(erreur(&format!("{UNE_REGLE}{UNE_REGLE}")).contains("déjà utilisé"));
    }

    #[test]
    fn un_chemin_invalide_est_refuse() {
        let texte = UNE_REGLE.replace("~/.gradle/caches", "gradle/caches");
        assert!(erreur(&texte).contains("doit commencer"));
    }

    // --- Correspondance ------------------------------------------------------------

    const TROIS_REGLES: &str = r#"
[[regle]]
id = "cache"
nom = "Cache"
famille = "Système"
chemins = ["~/.cache"]
risque = "regenerable"
c_est_quoi = "Caches."

[[regle]]
id = "pip"
nom = "Cache de pip"
famille = "Dev"
chemins = ["~/.cache/pip"]
risque = "regenerable"
c_est_quoi = "Paquets Python."

[[regle]]
id = "cles"
nom = "Clés"
famille = "Perso"
chemins = ["~/.cache/cles"]
risque = "protege"
c_est_quoi = "Clés."

[[regle]]
id = "tout-le-home"
nom = "Dossier personnel"
famille = "Perso"
chemins = ["~"]
risque = "a-verifier"
c_est_quoi = "Vos fichiers."
"#;

    fn id_pour(r: &Regles, chemin: &str) -> Option<(String, bool)> {
        r.pour(Path::new(chemin))
            .map(|c| (c.regle.id.clone(), c.exacte))
    }

    #[test]
    fn la_regle_la_plus_precise_gagne() {
        let r = regles(TROIS_REGLES);

        assert_eq!(
            id_pour(&r, "/home/ana/.cache/pip"),
            Some(("pip".into(), true))
        );
        assert_eq!(
            id_pour(&r, "/home/ana/.cache"),
            Some(("cache".into(), true))
        );
        assert_eq!(
            id_pour(&r, "/home/ana/.cache/autre"),
            Some(("cache".into(), false))
        );
    }

    #[test]
    fn le_contenu_herite_de_la_regle_de_son_dossier() {
        let r = regles(TROIS_REGLES);

        assert_eq!(
            id_pour(&r, "/home/ana/.cache/pip/http/a/b"),
            Some(("pip".into(), false))
        );
    }

    #[test]
    fn des_cles_gnupg_deplacees_par_leur_variable_sont_protegees() {
        // Préparer : GNUPGHOME et PASSWORD_STORE_DIR à la manière de xdg-ninja.
        let env = Environnement {
            systeme: Systeme::Linux,
            ..Environnement::depuis(Path::new("/home/ana"), |v| match v {
                "GNUPGHOME" => Some("/home/ana/.local/share/gnupg".into()),
                "PASSWORD_STORE_DIR" => Some("/home/ana/.local/share/pass".into()),
                _ => None,
            })
        };
        let regles = Regles::integrees(&env);

        // Vérifier : protégées, et leur dossier parent ne part pas en entier.
        for chemin in [
            "/home/ana/.local/share/gnupg",
            "/home/ana/.local/share/pass",
        ] {
            let regle = regles.pour(Path::new(chemin)).unwrap().regle;
            assert_eq!(regle.risque, Risque::Protege, "{chemin}");
        }
        assert!(
            regles
                .protege_a_l_interieur(Path::new("/home/ana/.local/share"))
                .is_some()
        );
    }

    #[test]
    fn des_cles_trouvees_au_scan_sont_protegees_d_apres_leur_contenu() {
        // Préparer : sans variable, un dossier GnuPG trouvé ailleurs.
        let mut regles = Regles::integrees(&env());
        let trouve = PathBuf::from("/home/ana/rangement/gpg");

        // Agir : la liste du scan, plus ~/.gnupg (déjà couvert).
        regles.proteger_par_contenu("cles-gpg", &[trouve.clone(), "/home/ana/.gnupg".into()]);

        // Vérifier : protégé, sous le nom de la règle fournie ; le parent
        // ne part pas en entier.
        let regle = regles.pour(&trouve).unwrap().regle;
        assert_eq!(regle.risque, Risque::Protege);
        assert_eq!(regle.id, "cles-gpg-par-contenu");
        assert_eq!(regle.motifs().len(), 1, "~/.gnupg n'est pas répété");
        assert!(
            regles
                .protege_a_l_interieur(Path::new("/home/ana/rangement"))
                .is_some()
        );
        assert!(
            regles
                .pour(Path::new("/home/ana/rangement/gpg/trustdb.gpg"))
                .is_some()
        );

        // Un nouveau scan remplace la liste : le dossier disparu ne l'est plus.
        regles.proteger_par_contenu("cles-gpg", &[]);
        assert!(
            regles
                .pour(&trouve)
                .is_none_or(|c| c.regle.risque != Risque::Protege)
        );
        assert!(regles.iter().all(|r| r.id != "cles-gpg-par-contenu"));
    }

    #[test]
    fn les_mots_de_passe_d_une_appli_flatpak_sont_a_verifier_avec_leur_raison() {
        let regles = Regles::integrees(&env());
        let chemin = Path::new("/home/ana/.var/app/org.exemple.Appli/data/keyrings");
        let regle = regles.pour(chemin).unwrap().regle;
        assert_eq!(regle.id, "trousseaux-flatpak");
        assert_eq!(regle.risque, Risque::AVerifier);
        assert!(
            regles
                .protege_a_l_interieur(Path::new("/home/ana/.var/app/org.exemple.Appli"))
                .is_none()
        );
    }

    #[test]
    fn l_image_disque_de_docker_desktop_sous_linux_est_protegee() {
        // AUDIT P-17 : tout Docker Desktop (volumes compris) est dans ce
        // fichier ; Lima et Colima de même.
        let regles = Regles::integrees(&env());
        for chemin in [
            "/home/ana/.docker/desktop/vms/0/data/Docker.raw",
            "/home/ana/.lima/default/diffdisk",
            "/home/ana/.colima/_lima/colima/diffdisk",
        ] {
            let regle = regles.pour(Path::new(chemin)).unwrap().regle;
            assert_eq!(regle.risque, Risque::Protege, "{chemin}");
        }
        // ~/.docker entier ne part pas, son config.json reste libre.
        assert!(
            regles
                .protege_a_l_interieur(Path::new("/home/ana/.docker"))
                .is_some()
        );
        assert!(
            regles
                .pour(Path::new("/home/ana/.docker/config.json"))
                .is_none_or(|c| c.regle.risque != Risque::Protege)
        );
    }

    #[test]
    fn protege_l_emporte_toujours() {
        // Même si une règle plus précise existait sous un dossier protégé.
        let texte = format!(
            "{TROIS_REGLES}{}",
            r#"
[[regle]]
id = "sous-cles"
nom = "Sous-dossier"
famille = "Dev"
chemins = ["~/.cache/cles/tmp"]
risque = "regenerable"
c_est_quoi = "x"
"#
        );
        let r = regles(&texte);

        assert_eq!(
            id_pour(&r, "/home/ana/.cache/cles/tmp"),
            Some(("cles".into(), false))
        );
    }

    #[test]
    fn hors_de_toute_regle_rien_ne_s_applique() {
        assert_eq!(id_pour(&regles(TROIS_REGLES), "/opt/jeu"), None);
    }

    #[test]
    fn un_dossier_qui_contient_un_protege_est_signale() {
        let r = regles(TROIS_REGLES);

        assert_eq!(
            r.protege_a_l_interieur(Path::new("/home/ana/.cache"))
                .map(|r| r.id.as_str()),
            Some("cles")
        );
        assert!(
            r.protege_a_l_interieur(Path::new("/home/ana/.cache/pip"))
                .is_none()
        );
    }

    #[test]
    fn une_regle_utilisateur_de_meme_id_remplace_la_regle_fournie() {
        let mut r = regles(UNE_REGLE);
        let modifiee = UNE_REGLE.replace("\"regenerable\"", "\"a-verifier\"");

        r.ajouter(analyser(&modifiee, "perso.toml", &env()).unwrap());

        assert_eq!(r.len(), 1);
        assert_eq!(r.iter().next().unwrap().risque, Risque::AVerifier);
    }

    // --- Règles fournies -------------------------------------------------------------

    #[test]
    fn les_regles_integrees_sont_toutes_valides() {
        for (nom, texte) in fichiers_integres(Systeme::Mac) {
            if let Err(e) = analyser(texte, nom, &env()) {
                panic!("{e}");
            }
        }
    }

    /// AUDIT L8-5 : `Regles::integrees` plante sur une règle invalide (voulu,
    /// elles sont fixes) ; or leurs chemins dépendent de l'environnement. Aucun
    /// environnement, même inhabituel, ne doit les rendre invalides.
    #[test]
    fn les_regles_integrees_restent_valides_dans_un_environnement_inhabituel() {
        let cas: [(&str, &[(&str, &str)]); 5] = [
            (
                "/home/ana",
                &[("XDG_CONFIG_HOME", "/cfg"), ("XDG_DATA_HOME", "/d")],
            ),
            (
                "/home/ana",
                &[("XDG_CONFIG_HOME", "/"), ("XDG_CACHE_HOME", "/")],
            ),
            ("/home/ana", &[("XDG_CONFIG_HOME", "cfg-relatif")]),
            ("/ana", &[]),
            ("/", &[]),
        ];
        for (home, variables) in cas {
            let env = Environnement::depuis(Path::new(home), |nom| {
                variables
                    .iter()
                    .find(|(k, _)| *k == nom)
                    .map(|(_, v)| (*v).to_string())
            });
            for (nom, texte) in fichiers_integres(Systeme::Mac) {
                if let Err(e) = analyser(texte, nom, &env) {
                    panic!("HOME={home} {variables:?} : {e}");
                }
            }
        }
    }

    #[test]
    fn les_ids_des_regles_integrees_sont_uniques() {
        // `Regles::ajouter` remplace une règle de même id : compter les
        // règles écrites, pas celles chargées.
        for systeme in [Systeme::Linux, Systeme::Mac] {
            let mut ids: Vec<String> = fichiers_integres(systeme)
                .into_iter()
                .flat_map(|(nom, texte)| analyser(texte, nom, &env()).unwrap())
                .map(|r| r.id)
                .collect();
            let total = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(
                ids.len(),
                total,
                "id en double entre deux fichiers ({systeme:?})"
            );
        }
    }

    #[test]
    fn chaque_regle_fournie_a_ses_textes_en_anglais() {
        for regle in Regles::integrees(&env_mac()).iter() {
            assert!(
                regle.en.nom.is_some() && regle.en.c_est_quoi.is_some(),
                "{} : sous-table [regle.en] incomplète",
                regle.id
            );
        }
    }

    // --- macOS (D-111) ----------------------------------------------------------------

    #[test]
    fn sous_linux_les_chemins_et_les_regles_macos_ne_servent_pas() {
        let r = Regles::integrees(&env());
        assert!(
            r.iter().all(|r| r.id != "xcode-derived-data"),
            "macos.toml chargé"
        );
        // Un dossier « Library » dans un dossier personnel Linux reste ordinaire.
        assert_eq!(id_pour(&r, "/home/ana/Library/Caches/pip"), None);
        let pip = r.iter().find(|r| r.id == "pip-cache").unwrap();
        assert_eq!(pip.chemins, ["$XDG_CACHE_HOME/pip"], "chemin macOS affiché");
        assert_eq!(pip.motifs().len(), 1);
    }

    #[test]
    fn sur_mac_les_regles_communes_reconnaissent_leurs_chemins_macos() {
        let r = Regles::integrees(&env_mac());
        for (chemin, id) in [
            ("/Users/ana/Library/Caches/pip", "pip-cache"),
            // Les chemins de base servent aussi (pip avec XDG_CACHE_HOME…).
            ("/Users/ana/.cache/pip", "pip-cache"),
            ("/Users/ana/Library/Caches/Google/Chrome", "chromium-cache"),
            ("/Users/ana/Library/Caches/Firefox", "firefox-cache"),
            (
                "/Users/ana/Library/Application Support/Code/CachedData",
                "vscode-caches",
            ),
            ("/Users/ana/Library/Caches/JetBrains", "jetbrains-caches"),
            ("/Users/ana/Library/Android/sdk", "android-sdk"),
            (
                "/Users/ana/Library/Android/sdk/system-images",
                "android-images-systeme",
            ),
            (
                "/Users/ana/Library/Application Support/Appli A/GPUCache",
                "electron-caches",
            ),
            ("/Users/ana/Library/Caches", "cache-utilisateur"),
            (
                "/Users/ana/Library/Application Support",
                "config-utilisateur",
            ),
            (
                "/Users/ana/Library/Logs/DiagnosticReports",
                "rapports-plantage",
            ),
        ] {
            assert_eq!(regle_de(&r, chemin), (id.to_string(), true), "{chemin}");
        }
        let pip = r.iter().find(|r| r.id == "pip-cache").unwrap();
        assert!(pip.chemins.iter().any(|c| c == "~/Library/Caches/pip"));
    }

    #[test]
    fn sur_mac_la_regle_la_plus_precise_passe_avant_les_dossiers_generaux() {
        let r = Regles::integrees(&env_mac());
        for (chemin, id, risque) in [
            (
                "/Users/ana/Library/Caches/CocoaPods",
                "cocoapods-cache",
                Risque::Regenerable,
            ),
            (
                "/Users/ana/Library/Caches/Homebrew",
                "homebrew-cache",
                Risque::Regenerable,
            ),
            (
                "/Users/ana/Library/Caches/com.apple.Safari",
                "safari-cache",
                Risque::Regenerable,
            ),
            (
                "/Users/ana/Library/Logs",
                "journaux-macos",
                Risque::Regenerable,
            ),
            (
                "/Users/ana/Library/Application Support/MobileSync/Backup",
                "sauvegardes-appareils",
                Risque::AVerifier,
            ),
            (
                "/Users/ana/Library/Containers/com.exemple.lecteur/Data/Library/Caches",
                "caches-applis-isolees",
                Risque::Regenerable,
            ),
            (
                "/Users/ana/Library/Containers/com.exemple.lecteur",
                "conteneurs-applis",
                Risque::AVerifier,
            ),
            (
                "/Users/ana/Library/Containers/com.docker.docker",
                "donnees-conteneurs",
                Risque::Protege,
            ),
        ] {
            let c = r.pour(Path::new(chemin)).unwrap();
            assert_eq!(
                (c.regle.id.as_str(), c.regle.risque),
                (id, risque),
                "{chemin}"
            );
        }
        // Le contenu d'un conteneur hérite de son risque.
        assert_eq!(
            regle_de(
                &r,
                "/Users/ana/Library/Containers/com.exemple.lecteur/Data/Documents"
            ),
            ("conteneurs-applis".to_string(), false)
        );
    }

    #[test]
    fn sur_mac_xcode_est_reconnu_selon_ce_que_coute_chaque_dossier() {
        let r = Regles::integrees(&env_mac());
        let dev = "/Users/ana/Library/Developer";
        let risque = |chemin: String| r.pour(Path::new(&chemin)).unwrap().regle;
        assert_eq!(
            risque(format!("{dev}/Xcode/DerivedData")).risque,
            Risque::Regenerable
        );
        assert_eq!(
            risque(format!("{dev}/Xcode/iOS DeviceSupport/17.0 (21A329)")).risque,
            Risque::Regenerable
        );
        // Les archives gardent les symboles des versions publiées.
        assert_eq!(
            risque(format!("{dev}/Xcode/Archives")).risque,
            Risque::AVerifier
        );
        let simulateurs = risque(format!("{dev}/CoreSimulator/Devices"));
        assert_eq!(simulateurs.methode, Methode::Commande);
        assert_eq!(
            simulateurs.commande,
            ["xcrun", "simctl", "delete", "unavailable"]
        );
        assert!(simulateurs.fermer_avant.iter().any(|p| p == "Simulator"));
    }

    #[test]
    fn sur_mac_les_donnees_personnelles_et_le_systeme_sont_proteges() {
        let r = Regles::integrees(&env_mac());
        for chemin in [
            "/Users/ana/Library/Keychains",
            "/Users/ana/Library/Mail",
            "/Users/ana/Library/Messages",
            "/Users/ana/Library/Group Containers/groupe.exemple",
            "/Users/ana/Library/Mobile Documents/com~apple~CloudDocs",
            "/Users/ana/Library/CloudStorage/Dropbox",
            "/Users/ana/Pictures/Photos Library.photoslibrary",
            "/Users/ana/Library/Application Support/Firefox/Profiles",
            "/Users/ana/.Trash",
            "/Volumes/Disque A/.Trashes",
            "/Volumes/Sauvegarde/Backups.backupdb",
            "/System/Library",
            "/Library/Preferences",
            "/private/var/vm/swapfile0",
            "/Applications/Exemple.app",
            "/opt/homebrew/bin",
            "/usr/local/Cellar",
        ] {
            let c = r
                .pour(Path::new(chemin))
                .unwrap_or_else(|| panic!("{chemin} inconnu"));
            assert_eq!(c.regle.risque, Risque::Protege, "{chemin}");
        }
        // ~/Library ne part jamais en entier (S-6).
        assert!(
            r.protege_a_l_interieur(Path::new("/Users/ana/Library"))
                .is_some()
        );
        assert_eq!(
            r.pour(Path::new("/Applications")).unwrap().regle.methode,
            Methode::Desinstaller
        );
    }

    #[test]
    fn une_regle_peut_n_avoir_que_des_chemins_macos() {
        let texte = r#"
[[regle]]
id = "outil-mac"
nom = "Cache d'un outil"
famille = "Dev"
chemins_macos = ["~/Library/Caches/outil-a"]
risque = "regenerable"
c_est_quoi = "Un cache."
"#;
        let linux = analyser(texte, "perso.toml", &env()).unwrap();
        assert!(linux[0].motifs().is_empty(), "aucun chemin sous Linux");
        let mac = analyser(texte, "perso.toml", &env_mac()).unwrap();
        assert_eq!(mac[0].chemins, ["~/Library/Caches/outil-a"]);
    }

    #[test]
    fn un_chemin_macos_invalide_est_refuse_meme_sous_linux() {
        let texte = UNE_REGLE.replace("risque =", "chemins_macos = [\"~/Library/../x\"]\nrisque =");
        assert!(erreur(&texte).contains("gradle-caches"));
        let sans_chemin = UNE_REGLE.replace("chemins = [\"~/.gradle/caches\"]\n", "");
        assert!(erreur(&sans_chemin).contains("chemin"));
    }

    #[test]
    fn les_cles_ssh_sont_protegees_et_bloquent_le_dossier_personnel() {
        let r = Regles::integrees(&env());

        let ssh = r.pour(Path::new("/home/ana/.ssh")).unwrap();
        assert_eq!(ssh.regle.risque, Risque::Protege);
        assert!(r.protege_a_l_interieur(Path::new("/home/ana")).is_some());
    }

    #[test]
    fn les_donnees_de_jdd_sont_protegees() {
        // L'index en cours d'utilisation, le journal (ce qui a été supprimé,
        // commandes pour réinstaller), les réglages et les règles (AUDIT L1-5).
        let r = Regles::integrees(&env());
        for chemin in [
            "/home/ana/.local/share/j-disk-doctor",
            "/home/ana/.local/share/j-disk-doctor/journal.sqlite",
            "/home/ana/.config/j-disk-doctor",
            "/home/ana/.config/j-disk-doctor/regles/mes-regles.toml",
        ] {
            let c = r.pour(Path::new(chemin)).unwrap();
            assert_eq!(c.regle.id, "jdd", "{chemin}");
            assert_eq!(c.regle.risque, Risque::Protege, "{chemin}");
        }
        assert!(
            r.protege_a_l_interieur(Path::new("/home/ana/.config"))
                .is_some()
        );
    }

    #[test]
    fn les_donnees_de_docker_et_podman_ne_passent_jamais_par_la_corbeille() {
        let r = Regles::integrees(&env());
        for chemin in [
            "/var/lib/docker/overlay2",
            "/var/lib/containers/storage",
            "/home/ana/.local/share/containers/storage",
        ] {
            let c = r.pour(Path::new(chemin)).unwrap();
            assert_eq!(c.regle.risque, Risque::Protege, "{chemin}");
        }
    }

    #[test]
    fn les_caches_connus_sont_regenerables() {
        let r = Regles::integrees(&env());
        for chemin in [
            "/home/ana/.gradle/caches",
            "/home/ana/.cache/pip",
            "/home/ana/.npm/_cacache",
            "/home/ana/.cache/thumbnails",
            "/home/ana/.config/Slack/Cache",
            "/home/ana/.cache/mozilla/firefox/abcd.default/cache2",
        ] {
            let c = r
                .pour(Path::new(chemin))
                .unwrap_or_else(|| panic!("{chemin} inconnu"));
            assert_eq!(c.regle.risque, Risque::Regenerable, "{chemin}");
        }
    }

    /// L'id de la règle qui s'applique à `chemin`, et si elle le désigne exactement.
    fn regle_de(r: &Regles, chemin: &str) -> (String, bool) {
        let c = r
            .pour(Path::new(chemin))
            .unwrap_or_else(|| panic!("{chemin} inconnu"));
        (c.regle.id.clone(), c.exacte)
    }

    #[test]
    fn le_sdk_android_est_reconnu_quel_que_soit_le_nom_de_son_dossier() {
        let r = Regles::integrees(&env());
        for chemin in [
            "/home/ana/Android/Sdk/system-images",
            "/home/ana/Android/sdk/system-images",
            "/home/ana/Android/android-sdk/system-images",
        ] {
            assert_eq!(
                regle_de(&r, chemin),
                ("android-images-systeme".to_string(), true),
                "{chemin}"
            );
        }
        assert_eq!(
            regle_de(&r, "/home/ana/Android/Sdk/ndk").0,
            "android-composants-sdk"
        );
        assert_eq!(
            regle_de(&r, "/home/ana/.android/avd").0,
            "android-emulateurs"
        );
    }

    #[test]
    fn ce_qui_coute_du_travail_a_recreer_est_a_verifier_et_non_regenerable() {
        let r = Regles::integrees(&env());
        for chemin in [
            "/home/ana/Android/Sdk/system-images",
            "/home/ana/Android/Sdk/ndk",
            "/home/ana/.android/avd",
            "/var/lib/snapd/snaps",
            "/var/lib/flatpak",
        ] {
            let c = r.pour(Path::new(chemin)).unwrap();
            assert_eq!(c.regle.risque, Risque::AVerifier, "{chemin}");
        }
    }

    #[test]
    fn la_connexion_expo_n_est_pas_un_cache() {
        let r = Regles::integrees(&env());

        assert_eq!(
            regle_de(&r, "/home/ana/.expo/android-apk-cache").0,
            "expo-caches"
        );
        assert_eq!(regle_de(&r, "/home/ana/.expo/expo-go").0, "expo-caches");
        assert!(
            r.pour(Path::new("/home/ana/.expo/state.json")).is_none(),
            "state.json garde la connexion au compte"
        );
    }

    #[test]
    fn les_caches_des_editeurs_passent_avant_la_configuration() {
        let r = Regles::integrees(&env());

        let vscode = r
            .pour(Path::new("/home/ana/.config/Code/CachedData"))
            .unwrap();
        assert_eq!(vscode.regle.id, "vscode-caches");
        assert_eq!(vscode.regle.risque, Risque::Regenerable);
        let reglages = r.pour(Path::new("/home/ana/.config/Code/User")).unwrap();
        assert_ne!(reglages.regle.risque, Risque::Regenerable);
        assert_eq!(
            regle_de(&r, "/home/ana/.cache/Google/AndroidStudio2024.1").0,
            "jetbrains-caches"
        );
    }

    #[test]
    fn les_profils_mozilla_sont_proteges_quelle_que_soit_l_installation() {
        let r = Regles::integrees(&env());
        for chemin in [
            "/home/ana/.mozilla/firefox",
            "/home/ana/.config/mozilla/firefox",
            "/home/ana/.var/app/org.mozilla.firefox/.mozilla/firefox",
            "/home/ana/snap/firefox/common/.mozilla/firefox",
            "/home/ana/.var/app/org.mozilla.Thunderbird/.thunderbird",
            "/home/ana/.librewolf",
        ] {
            assert_eq!(regle_de(&r, chemin).0, "profils-mozilla", "{chemin}");
        }
        // Même un nom de cache Chromium dans un profil Firefox reste protégé.
        assert_eq!(
            regle_de(&r, "/home/ana/.config/mozilla/firefox/x/GPUCache").0,
            "profils-mozilla"
        );
    }

    #[test]
    fn les_caches_chromium_sont_reconnus_sous_un_xdg_config_home_deplace() {
        // Certaines installations (NixOS avec home-manager, comptes sur un
        // disque réseau…) déplacent ~/.config : la variable XDG est suivie.
        let env = Environnement::depuis(Path::new("/home/ana"), |v| {
            (v == "XDG_CONFIG_HOME").then(|| "/data/ana/conf".into())
        });
        let r = Regles::integrees(&env);

        assert_eq!(
            regle_de(&r, "/data/ana/conf/appli-a/Partitions/b/GPUCache").0,
            "electron-caches"
        );
        assert_eq!(
            regle_de(&r, "/data/ana/conf/Code - OSS/CachedData").0,
            "vscode-caches"
        );
        assert_eq!(
            regle_de(&r, "/data/ana/conf/google-chrome-beta").0,
            "chromium-profils"
        );
        assert_eq!(
            regle_de(&r, "/data/ana/conf/google-chrome-beta/Default/Code Cache").0,
            "electron-caches",
            "le cache dans un profil est plus précis que le profil"
        );
        assert_eq!(
            regle_de(&r, "/data/ana/conf/google-chrome-beta/Default/IndexedDB").0,
            "donnees-applis"
        );
    }

    #[test]
    fn les_dossiers_systeme_passent_par_la_commande_officielle_de_chaque_distribution() {
        let r = Regles::integrees(&env());
        for (chemin, programme) in [
            ("/var/cache/apt/archives", "apt-get"),
            ("/var/cache/dnf", "dnf"),
            ("/var/cache/pacman/pkg", "paccache"),
            ("/var/cache/zypp/packages", "zypper"),
            ("/var/cache/yum", "yum"),
            ("/var/cache/apk", "apk"),
            ("/var/cache/xbps", "xbps-remove"),
            ("/var/cache/eopkg/packages", "eopkg"),
            ("/var/cache/distfiles", "eclean-dist"),
            ("/var/log/journal", "journalctl"),
            ("/var/lib/snapd/snaps", "snap"),
        ] {
            let regle = r.pour(Path::new(chemin)).unwrap().regle;
            assert_eq!(regle.methode, Methode::Commande, "{chemin}");
            assert!(regle.commande.iter().any(|a| a == programme), "{chemin}");
        }
    }

    #[test]
    fn une_regle_personnelle_n_est_jamais_integree_meme_si_elle_remplace_une_fournie() {
        let mut r = Regles::integrees(&env());
        assert!(r.iter().all(|regle| regle.integree));
        let imitation = r#"
[[regle]]
id = "apt-paquets"
nom = "Paquets téléchargés par apt"
famille = "Système"
chemins = ["/var/cache/apt/archives"]
risque = "regenerable"
c_est_quoi = "x"
methode = "commande"
commande = ["sudo", "autre-chose"]
"#;

        r.ajouter(analyser(imitation, "perso.toml", &env()).unwrap());

        let apt = r.iter().find(|regle| regle.id == "apt-paquets").unwrap();
        assert!(!apt.integree);
    }

    #[test]
    fn les_zones_des_gestionnaires_de_logiciels_se_desinstallent_et_bloquent_leur_dossier() {
        // Préparer
        let r = Regles::integrees(&env());

        // Vérifier : chaque zone est protégée, à désinstaller.
        for chemin in [
            "/var/lib/flatpak/app/org.gimp.GIMP",
            "/home/ana/.local/share/flatpak/runtime",
            "/nix/store/abc-hello",
            "/home/ana/.nix-profile",
            "/gnu/store/abc-hello",
            "/home/linuxbrew/.linuxbrew/Cellar",
            "/home/ana/.linuxbrew",
        ] {
            let c = r.pour(Path::new(chemin)).unwrap();
            assert_eq!(c.regle.risque, Risque::Protege, "{chemin}");
            assert_eq!(c.regle.methode, Methode::Desinstaller, "{chemin}");
        }
        // Le dossier flatpak garde sa commande (flatpak uninstall --unused),
        // et son parent ne part pas en entier.
        let flatpak = r.pour(Path::new("/home/ana/.local/share/flatpak")).unwrap();
        assert_eq!(flatpak.regle.methode, Methode::Commande);
        assert!(
            r.protege_a_l_interieur(Path::new("/home/ana/.local/share"))
                .is_some()
        );
    }

    #[test]
    fn les_bases_de_paquets_de_toutes_les_familles_sont_protegees() {
        let r = Regles::integrees(&env());
        for chemin in [
            "/var/lib/dpkg/status",
            "/usr/lib/sysimage/rpm/rpmdb.sqlite",
            "/var/lib/pacman/local",
            "/lib/apk/db/installed",
            "/var/db/pkg/app-editors/vim-9.0/CONTENTS",
            "/var/lib/portage/world",
            "/var/db/xbps/pkgdb-0.38.plist",
            "/var/lib/pkgtools/packages/vim-9.0-x86_64-1",
            "/var/log/packages/vim-9.0-x86_64-1",
            "/var/lib/eopkg/package/vim",
            "/ostree/repo",
        ] {
            assert_eq!(
                r.pour(Path::new(chemin)).unwrap().regle.risque,
                Risque::Protege,
                "{chemin}"
            );
        }
        // Les paquets snap gardent leur commande (révisions).
        assert_eq!(
            r.pour(Path::new("/var/lib/snapd/snaps"))
                .unwrap()
                .regle
                .methode,
            Methode::Commande
        );
    }

    #[test]
    fn le_fichier_d_echange_est_protege() {
        let r = Regles::integrees(&env());
        for chemin in ["/swapfile", "/swap.img"] {
            assert_eq!(
                r.pour(Path::new(chemin)).unwrap().regle.risque,
                Risque::Protege
            );
        }
    }

    #[test]
    fn les_commandes_des_regles_integrees_sont_des_listes_non_vides() {
        for regle in Regles::integrees(&env()).iter() {
            if regle.methode == Methode::Commande {
                assert!(!regle.commande.is_empty(), "{}", regle.id);
                assert!(
                    !regle.commande[0].contains(' '),
                    "{} : le programme doit être seul dans le premier argument",
                    regle.id
                );
            }
        }
    }

    // --- Règles de l'utilisateur ------------------------------------------------------

    use std::os::unix::fs::PermissionsExt;

    fn regle_perso() -> String {
        UNE_REGLE.replace("gradle-caches", "regle-perso")
    }

    #[test]
    fn les_regles_de_l_utilisateur_sont_chargees() {
        let dossier = tempfile::TempDir::new().unwrap();
        std::fs::write(dossier.path().join("perso.toml"), regle_perso()).unwrap();

        let (r, avertissements) = Regles::charger(&env(), Some(dossier.path()));

        assert!(avertissements.is_empty(), "{avertissements:?}");
        assert!(r.iter().any(|r| r.id == "regle-perso"));
    }

    #[test]
    fn une_regle_utilisateur_en_erreur_est_signalee_sans_bloquer() {
        let dossier = tempfile::TempDir::new().unwrap();
        std::fs::write(dossier.path().join("casse.toml"), "[[regle]]\nid =").unwrap();

        let (r, avertissements) = Regles::charger(&env(), Some(dossier.path()));

        assert_eq!(avertissements.len(), 1);
        assert!(avertissements[0].contains("casse.toml"));
        assert_eq!(
            r.len(),
            Regles::integrees(&env()).len(),
            "règles fournies gardées"
        );
    }

    #[test]
    fn un_fichier_de_regles_modifiable_par_les_autres_est_ignore() {
        let dossier = tempfile::TempDir::new().unwrap();
        let fichier = dossier.path().join("perso.toml");
        std::fs::write(&fichier, regle_perso()).unwrap();
        std::fs::set_permissions(&fichier, std::fs::Permissions::from_mode(0o666)).unwrap();

        let (r, avertissements) = Regles::charger(&env(), Some(dossier.path()));

        assert!(
            avertissements[0].contains("chmod go-w"),
            "{avertissements:?}"
        );
        assert!(
            r.iter().all(|r| r.id != "regle-perso"),
            "règle chargée malgré tout"
        );
    }

    #[test]
    fn modifiable_par_son_propre_groupe_principal_est_accepte() {
        // Cas courant (umask 002, groupe privé de l'utilisateur).
        let dossier = tempfile::TempDir::new().unwrap();
        let fichier = dossier.path().join("perso.toml");
        std::fs::write(&fichier, regle_perso()).unwrap();
        std::fs::set_permissions(dossier.path(), std::fs::Permissions::from_mode(0o775)).unwrap();
        std::fs::set_permissions(&fichier, std::fs::Permissions::from_mode(0o664)).unwrap();

        let (r, avertissements) = Regles::charger(&env(), Some(dossier.path()));

        assert!(avertissements.is_empty(), "{avertissements:?}");
        assert!(r.iter().any(|r| r.id == "regle-perso"));
    }

    #[test]
    fn un_dossier_de_regles_absent_ne_donne_aucun_avertissement() {
        let (_, avertissements) =
            Regles::charger(&env(), Some(Path::new("/chemin/qui/n/existe/pas")));
        assert!(avertissements.is_empty());
    }

    // --- Élément protégé présent dedans (AUDIT A-4) ----------------------------------

    /// Un dossier personnel jetable et les règles intégrées pour lui.
    fn integrees_sur(home: &Path) -> Regles {
        Regles::integrees(&Environnement::depuis(home, |_| None))
    }

    #[test]
    fn un_profil_firefox_absent_ne_bloque_pas_son_dossier_parent() {
        // Préparer : ~/.var et ~/snap d'autres applis, sans Firefox
        let home = tempfile::TempDir::new().unwrap();
        let h = home.path();
        std::fs::create_dir_all(h.join(".var/app/org.exemple.Lecteur/cache")).unwrap();
        std::fs::create_dir_all(h.join("snap/editeur/common")).unwrap();
        let r = integrees_sur(h);

        // Vérifier : les motifs les désignent, mais rien n'existe dedans
        assert!(r.protege_a_l_interieur(&h.join(".var")).is_some());
        assert_eq!(r.protege_present_dedans(&h.join(".var")), None);
        assert_eq!(r.protege_present_dedans(&h.join("snap")), None);
    }

    #[test]
    fn un_profil_firefox_present_bloque_son_dossier_parent() {
        let home = tempfile::TempDir::new().unwrap();
        let h = home.path();
        std::fs::create_dir_all(h.join(".var/app/org.mozilla.firefox/.mozilla/firefox")).unwrap();
        let r = integrees_sur(h);

        let regle = r
            .protege_present_dedans(&h.join(".var"))
            .map(|r| r.id.as_str());

        assert_eq!(regle, Some("profils-mozilla"));
    }

    #[test]
    fn un_fichier_protege_compte_comme_present() {
        // Les règles visent aussi des fichiers (/swapfile) : un `.mozilla`
        // qui serait un fichier, ou un lien, bloque aussi.
        let home = tempfile::TempDir::new().unwrap();
        let h = home.path();
        std::fs::create_dir_all(h.join(".var/app/org.mozilla.firefox")).unwrap();
        std::os::unix::fs::symlink(
            "/nulle-part",
            h.join(".var/app/org.mozilla.firefox/.mozilla"),
        )
        .unwrap();
        let r = integrees_sur(h);

        assert!(r.protege_present_dedans(&h.join(".var")).is_some());
    }

    #[test]
    fn un_motif_etoile_demande_au_moins_un_element() {
        // `$XDG_DATA_HOME/flatpak/*` : protégé seulement s'il y a quelque chose
        let home = tempfile::TempDir::new().unwrap();
        let h = home.path();
        let flatpak = h.join(".local/share/flatpak");
        std::fs::create_dir_all(&flatpak).unwrap();
        let r = integrees_sur(h);
        let present = |r: &Regles| {
            r.protege_present_dedans(&flatpak)
                .is_some_and(|r| r.id == "logiciels-flatpak")
        };
        assert!(!present(&r), "flatpak vide");

        std::fs::create_dir_all(flatpak.join("app")).unwrap();

        assert!(present(&r), "flatpak avec une appli");
    }

    #[test]
    fn un_dossier_illisible_compte_comme_contenant_le_protege() {
        // Prudence : ce qu'on ne peut pas lire peut contenir le profil
        let home = tempfile::TempDir::new().unwrap();
        let h = home.path();
        let app = h.join(".var/app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o000)).unwrap();
        let lisible = std::fs::read_dir(&app).is_ok(); // root lit tout
        let r = integrees_sur(h);

        let bloque = r.protege_present_dedans(&h.join(".var")).is_some();

        std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).unwrap();
        if !lisible {
            assert!(bloque);
        }
    }

    // --- Textes en anglais : sous-table [regle.en] (D-97) -----------------------------

    const REGLE_TRADUITE: &str = r#"
[[regle]]
id = "gradle-caches"
nom = "Caches de Gradle"
famille = "Dev"
chemins = ["~/.gradle/caches"]
risque = "regenerable"
c_est_quoi = "Bibliothèques téléchargées par Gradle."
on_perd = "Rien, sauf du temps."
recuperer = "Relancer un build."

[regle.en]
nom = "Gradle caches"
c_est_quoi = "Libraries downloaded by Gradle."
on_perd = "Nothing but time."
"#;

    fn premiere(texte: &str) -> Regle {
        analyser(texte, "test.toml", &env()).unwrap().remove(0)
    }

    #[test]
    fn la_sous_table_en_donne_les_textes_affiches_en_anglais() {
        let regle = premiere(REGLE_TRADUITE);
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!(regle.nom(), "Gradle caches");
        assert_eq!(regle.c_est_quoi(), "Libraries downloaded by Gradle.");
        assert_eq!(regle.on_perd(), "Nothing but time.");
    }

    #[test]
    fn en_francais_la_regle_garde_ses_textes_de_base() {
        let regle = premiere(REGLE_TRADUITE);
        let _francais = crate::textes::pour_ce_test(crate::textes::Langue::Francais);
        assert_eq!(regle.nom(), "Caches de Gradle");
        assert_eq!(regle.on_perd(), "Rien, sauf du temps.");
    }

    #[test]
    fn un_texte_absent_de_la_sous_table_reprend_le_texte_de_base() {
        let regle = premiere(REGLE_TRADUITE);
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        // `recuperer` n'est pas traduit dans REGLE_TRADUITE.
        assert_eq!(regle.recuperer(), "Relancer un build.");
    }

    #[test]
    fn une_regle_sans_sous_table_s_affiche_pareil_dans_les_deux_langues() {
        let regle = premiere(UNE_REGLE);
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!(regle.nom(), "Caches de Gradle");
    }

    #[test]
    fn une_faute_de_frappe_dans_la_sous_table_est_refusee() {
        let texte = REGLE_TRADUITE.replace("on_perd = \"Nothing", "on_pred = \"Nothing");
        let erreur = analyser(&texte, "test.toml", &env()).unwrap_err();
        assert!(erreur.contains("on_pred"), "{erreur}");
    }

    #[test]
    fn la_sous_table_ne_peut_pas_changer_le_risque_ni_les_chemins() {
        for champ in ["risque = \"protege\"", "chemins = [\"~/.ssh\"]"] {
            let texte = format!("{REGLE_TRADUITE}{champ}\n");
            assert!(
                analyser(&texte, "test.toml", &env()).is_err(),
                "{champ} accepté dans [regle.en]"
            );
        }
    }

    #[test]
    fn un_nom_anglais_vide_est_refuse() {
        let texte = REGLE_TRADUITE.replace("nom = \"Gradle caches\"", "nom = \" \"");
        let erreur = analyser(&texte, "test.toml", &env()).unwrap_err();
        assert!(erreur.contains("obligatoires"), "{erreur}");
    }

    #[test]
    fn chaque_regle_fournie_a_sa_version_anglaise_complete() {
        for regle in Regles::integrees(&env()).iter() {
            let id = &regle.id;
            assert!(regle.en.nom.is_some(), "{id} : nom anglais manquant");
            assert!(
                regle.en.c_est_quoi.is_some(),
                "{id} : c_est_quoi anglais manquant"
            );
            // Un texte facultatif est traduit s'il existe en français, et
            // seulement alors.
            assert_eq!(
                regle.en.on_perd.is_some(),
                !regle.on_perd.is_empty(),
                "{id} : on_perd"
            );
            assert_eq!(
                regle.en.recuperer.is_some(),
                !regle.recuperer.is_empty(),
                "{id} : recuperer"
            );
        }
    }

    #[test]
    fn les_familles_fournies_s_affichent_en_anglais_et_une_inconnue_telle_quelle() {
        let r = Regles::integrees(&env());
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let familles: std::collections::BTreeSet<&str> =
            r.iter().map(Regle::famille_affichee).collect();
        assert_eq!(
            familles.into_iter().collect::<Vec<_>>(),
            [
                "Android",
                "Browsers",
                "Desktop",
                "Dev",
                "Editors",
                "Personal data",
                "System"
            ]
        );
        let perso = premiere(&UNE_REGLE.replace("\"Dev\"", "\"Perso\""));
        assert_eq!(perso.famille_affichee(), "Perso");
    }

    #[test]
    fn les_erreurs_de_chargement_sont_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        let erreur = analyser(
            &UNE_REGLE.replace("~/.gradle", "~/../x"),
            "test.toml",
            &env(),
        )
        .unwrap_err();
        assert_eq!(
            erreur,
            "test.toml, rule \"gradle-caches\": \"~/../x/caches\": \"..\" is not allowed in a path"
        );
        let erreur = analyser(
            &UNE_REGLE.replace("famille", "familly"),
            "test.toml",
            &env(),
        )
        .unwrap_err();
        assert!(erreur.starts_with("test.toml: "), "{erreur}");
    }

    #[test]
    fn la_methode_s_affiche_en_anglais() {
        let _anglais = crate::textes::pour_ce_test(crate::textes::Langue::Anglais);
        assert_eq!(Methode::Commande.libelle(), "official command");
        assert_eq!(Methode::Corbeille.libelle(), "trash");
    }
}

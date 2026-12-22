//! Les fichiers **repères** : leur présence dans un dossier dit ce qu'il est.
//!
//! Le scan voit passer tous les noms de fichiers : il note, pour chaque
//! dossier, lesquels de ces repères il contient, sous forme d'un masque de
//! bits (un bit par repère, dans l'ordre de [`REPERES`]). L'index le garde
//! (colonne `reperes`) : retrouver ensuite tous les projets du disque ne
//! demande aucune lecture supplémentaire (D-15).

/// Les repères, dans l'ordre de leurs bits. **Ne jamais réordonner** sans
/// changer la version du schéma de l'index : le masque enregistré en dépend.
/// Ajouter à la fin est sans risque (au plus 63 repères).
pub const REPERES: [&str; 31] = [
    // Projets (0 à 22).
    "package.json",
    "composer.json",
    "Cargo.toml",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "gradlew",
    "pyproject.toml",
    "setup.py",
    "requirements.txt",
    "manage.py",
    "Gemfile",
    "mix.exs",
    "pubspec.yaml",
    "CMakeLists.txt",
    "meson.build",
    "configure.ac",
    "Makefile",
    "artisan",
    "wp-settings.php",
    // Autres indices (23 et suivants) : ne font pas d'un dossier un projet.
    // Environnement virtuel Python.
    "pyvenv.cfg",
    // Dossier de cache marqué selon la convention CACHEDIR.TAG
    // (bford.info/cachedir) : `target/` de Cargo, par exemple.
    "CACHEDIR.TAG",
    // Versions d'outils demandées par un projet (E5-8).
    ".nvmrc",
    ".python-version",
    ".tool-versions",
    // Dossiers de clés reconnus à leur contenu (AUDIT P-11) : GnuPG
    // (`pubring.kbx` depuis GnuPG 2.1, `trustdb.gpg` toujours), coffre de
    // `pass` (`.gpg-id`, aussi dans ses sous-dossiers).
    "pubring.kbx",
    "trustdb.gpg",
    ".gpg-id",
];

/// Les repères `0..PROJETS` font d'un dossier un projet.
const PROJETS: usize = 23;

/// Le masque des repères de projet (pour chercher dans l'index).
pub const MASQUE_PROJETS: u64 = (1 << PROJETS) - 1;

/// Les repères d'un dossier GnuPG (`pubring.kbx`, `trustdb.gpg`).
pub const MASQUE_GNUPG: u64 = (1 << 28) | (1 << 29);

/// Le repère d'un coffre `pass` (`.gpg-id`).
pub const MASQUE_PASS: u64 = 1 << 30;

/// Un ensemble de repères (le masque d'un dossier).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Reperes(pub u64);

impl Reperes {
    /// Le bit d'un nom de fichier, s'il est un repère.
    pub fn bit(nom: &[u8]) -> Option<u64> {
        REPERES
            .iter()
            .position(|r| r.as_bytes() == nom)
            .map(|i| 1 << i)
    }

    /// Note un fichier : son bit est ajouté s'il est un repère.
    pub fn noter(&mut self, nom: &[u8]) {
        if let Some(bit) = Self::bit(nom) {
            self.0 |= bit;
        }
    }

    /// Le dossier contient-il ce repère ?
    pub fn contient(self, nom: &str) -> bool {
        Self::bit(nom.as_bytes()).is_some_and(|bit| self.0 & bit != 0)
    }

    /// Un repère de projet est-il présent ?
    pub fn est_un_projet(self) -> bool {
        self.0 & MASQUE_PROJETS != 0
    }

    /// Les repères présents, dans l'ordre de [`REPERES`].
    pub fn noms(self) -> impl Iterator<Item = &'static str> {
        REPERES
            .iter()
            .enumerate()
            .filter(move |(i, _)| self.0 & (1 << i) != 0)
            .map(|(_, nom)| *nom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_fichier_repere_est_note_et_un_autre_ignore() {
        // Préparer
        let mut r = Reperes::default();

        // Agir
        r.noter(b"package.json");
        r.noter(b"README.md");
        r.noter(b"Package.json");

        // Vérifier
        assert!(r.contient("package.json"));
        assert_eq!(
            r.noms().collect::<Vec<_>>(),
            ["package.json"],
            "casse exacte"
        );
    }

    #[test]
    fn seuls_les_reperes_de_projet_font_un_projet() {
        // Préparer
        let mut venv = Reperes::default();
        venv.noter(b"pyvenv.cfg");
        let mut site = Reperes::default();
        site.noter(b"wp-settings.php");

        // Agir / vérifier
        assert!(!venv.est_un_projet(), "un venv n'est pas un projet");
        assert!(site.est_un_projet());
    }

    #[test]
    fn la_liste_tient_dans_le_masque_et_n_a_pas_de_doublon() {
        // Vérifier
        assert!(REPERES.len() <= 63);
        let mut tries = REPERES.to_vec();
        tries.sort();
        tries.dedup();
        assert_eq!(tries.len(), REPERES.len());
        assert_eq!(
            REPERES[PROJETS], "pyvenv.cfg",
            "frontière projets / indices"
        );
    }
}

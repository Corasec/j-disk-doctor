//! Le journal des actions (principe 4 de docs/SCOPE.md : tout est tracé).
//!
//! Chaque élément traité, réussi ou refusé, y laisse une ligne : quand, quoi,
//! combien, où il est parti, ou pourquoi il est resté. Le journal est à part
//! de l'index (`journal.sqlite`) : un nouveau scan remplace l'index, jamais
//! l'historique. Comme l'index, il est privé (`0600`, dossier `0700`).

use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::Context;
use rusqlite::{Connection, params};

pub const NOM_JOURNAL: &str = "journal.sqlite";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS actions (
    id          INTEGER PRIMARY KEY,
    date        INTEGER NOT NULL,   -- secondes depuis 1970
    action      TEXT NOT NULL,      -- « corbeille », « suppression », « restauration »
    chemin      BLOB NOT NULL,      -- octets bruts du chemin
    taille      INTEGER NOT NULL,
    resultat    TEXT NOT NULL,      -- « fait » ou « refuse »
    destination BLOB,               -- où l'élément est parti
    detail      TEXT NOT NULL,      -- raison d'un refus
    reinstaller TEXT,               -- la commande qui le recrée (E5-12)
    commande    TEXT                -- la commande lancée, s'il y en a une (E3-11)
);";

/// Un journal plus ancien n'a pas toutes les colonnes (`reinstaller` avant
/// E5-12, `commande` avant E3-11) : on les ajoute, vides pour ses anciennes
/// lignes ; rien n'est perdu.
fn mettre_a_jour(connexion: &Connection) -> rusqlite::Result<()> {
    for colonne in ["reinstaller", "commande"] {
        let present = connexion
            .prepare("SELECT 1 FROM pragma_table_info('actions') WHERE name = ?1")?
            .exists([colonne])?;
        if !present {
            // Le nom vient de la liste ci-dessus, jamais de l'extérieur.
            connexion.execute_batch(&format!("ALTER TABLE actions ADD COLUMN {colonne} TEXT"))?;
        }
    }
    Ok(())
}

/// Ce qu'est devenue une action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultat {
    /// Faite. `destination` : où est l'élément maintenant (aucune pour une
    /// suppression définitive).
    Fait { destination: Option<PathBuf> },
    /// Pas faite, pour cette raison. Rien n'a bougé.
    Refuse { raison: String },
}

/// Une ligne du journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entree {
    pub date: i64,
    pub action: String,
    pub chemin: PathBuf,
    pub taille: u64,
    pub resultat: Resultat,
    /// La commande qui recrée l'élément ou réinstalle la version (E5-12).
    pub reinstaller: Option<String>,
    /// La commande lancée (outil officiel, Docker), telle qu'on la
    /// taperait (E3-11) ; `None` pour une mise à la corbeille.
    pub commande: Option<String>,
}

impl Entree {
    /// Une ligne datée de maintenant, sans commande. `resultat` : la
    /// destination de l'élément, ou la raison du refus.
    pub fn maintenant(
        action: &str,
        chemin: PathBuf,
        taille: u64,
        resultat: Result<Option<PathBuf>, String>,
    ) -> Self {
        Self {
            date: crate::format::maintenant(),
            action: action.into(),
            chemin,
            taille,
            resultat: match resultat {
                Ok(destination) => Resultat::Fait { destination },
                Err(raison) => Resultat::Refuse { raison },
            },
            reinstaller: None,
            commande: None,
        }
    }
}

pub struct Journal {
    connexion: Connection,
}

impl Journal {
    /// Ouvre le journal du dossier de données (déjà créé et privé), en le
    /// créant au besoin en `0600`, sans suivre de lien symbolique.
    pub fn ouvrir(dossier: &Path) -> anyhow::Result<Self> {
        let chemin = dossier.join(NOM_JOURNAL);
        // Créer le fichier nous-mêmes fixe ses droits avant que SQLite l'ouvre.
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(&chemin)
            .with_context(|| {
                crate::textes::t().ouverture_journal_impossible(&chemin.display().to_string())
            })?;
        let connexion = Connection::open(&chemin)?;
        connexion.execute_batch(SCHEMA)?;
        mettre_a_jour(&connexion)?;
        Ok(Self { connexion })
    }

    pub fn noter(&self, entree: &Entree) -> anyhow::Result<()> {
        let (resultat, destination, detail) = match &entree.resultat {
            Resultat::Fait { destination } => (
                "fait",
                destination.as_ref().map(|d| d.as_os_str().as_bytes()),
                "",
            ),
            Resultat::Refuse { raison } => ("refuse", None, raison.as_str()),
        };
        self.connexion.execute(
            "INSERT INTO actions (date, action, chemin, taille, resultat, destination, detail,
                                  reinstaller, commande)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                entree.date,
                entree.action,
                entree.chemin.as_os_str().as_bytes(),
                i64::try_from(entree.taille).unwrap_or(i64::MAX),
                resultat,
                destination,
                detail,
                entree.reinstaller,
                entree.commande,
            ],
        )?;
        Ok(())
    }

    /// Les `nombre` dernières entrées, de la plus récente à la plus ancienne.
    pub fn dernieres(&self, nombre: usize) -> anyhow::Result<Vec<Entree>> {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let chemin = |octets: Vec<u8>| PathBuf::from(OsString::from_vec(octets));
        let mut requete = self.connexion.prepare(
            "SELECT date, action, chemin, taille, resultat, destination, detail, reinstaller,
                    commande
             FROM actions ORDER BY id DESC LIMIT ?1",
        )?;
        let lignes = requete.query_map([i64::try_from(nombre).unwrap_or(i64::MAX)], |r| {
            let resultat: String = r.get(4)?;
            let destination: Option<Vec<u8>> = r.get(5)?;
            Ok(Entree {
                date: r.get(0)?,
                action: r.get(1)?,
                chemin: chemin(r.get(2)?),
                taille: u64::try_from(r.get::<_, i64>(3)?).unwrap_or(0),
                resultat: if resultat == "fait" {
                    Resultat::Fait {
                        destination: destination.map(chemin),
                    }
                } else {
                    Resultat::Refuse { raison: r.get(6)? }
                },
                reinstaller: r.get(7)?,
                commande: r.get(8)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    /// Les corbeilles où jdd a mis des éléments (AUDIT P-8) : le dossier de
    /// chaque destination notée (`<corbeille>/files/<nom>` sous Linux,
    /// `<corbeille>/<nom>` sur macOS), sans doublon. La vue Corbeille y
    /// retrouve celles qui ne sont pas à un point de montage, comme la
    /// corbeille d'un sous-volume btrfs non monté à part.
    pub fn corbeilles_utilisees(&self) -> anyhow::Result<Vec<PathBuf>> {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let mut requete = self.connexion.prepare(
            "SELECT DISTINCT destination FROM actions
             WHERE action = 'corbeille' AND resultat = 'fait' AND destination IS NOT NULL",
        )?;
        let mut corbeilles = std::collections::BTreeSet::new();
        for destination in requete.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            let destination = PathBuf::from(OsString::from_vec(destination?));
            if let Some(dossier) = crate::corbeille::emplacement::dossier_de_ici(&destination) {
                corbeilles.insert(dossier.to_path_buf());
            }
        }
        Ok(corbeilles.into_iter().collect())
    }

    /// L'espace rendu au disque par jdd entre deux dates (E1-8) : les actions
    /// faites, sauf la mise à la corbeille et la restauration, qui ne font
    /// que déplacer (la corbeille est sur le même disque).
    pub fn libere_entre(&self, debut: i64, fin: i64) -> anyhow::Result<u64> {
        let total: i64 = self.connexion.query_row(
            "SELECT COALESCE(SUM(taille), 0) FROM actions
             WHERE resultat = 'fait' AND action NOT IN ('corbeille', 'restauration')
               AND date > ?1 AND date <= ?2",
            params![debut, fin],
            |r| r.get(0),
        )?;
        Ok(u64::try_from(total).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn noter_puis_relire() {
        let tmp = TempDir::new().unwrap();
        let journal = Journal::ouvrir(tmp.path()).unwrap();
        let fait = Entree {
            date: 100,
            action: "corbeille".into(),
            chemin: "/h/.cache/pip".into(),
            taille: 42,
            resultat: Resultat::Fait {
                destination: Some("/h/.local/share/Trash/files/pip".into()),
            },
            reinstaller: Some("cd /h/projet && npm ci".into()),
            commande: None,
        };
        let refuse = Entree {
            date: 101,
            chemin: "/h/projet".into(),
            resultat: Resultat::Refuse {
                raison: "fichiers ouverts".into(),
            },
            ..fait.clone()
        };

        let supprime = Entree {
            date: 102,
            action: "suppression".into(),
            resultat: Resultat::Fait { destination: None },
            ..fait.clone()
        };

        journal.noter(&fait).unwrap();
        journal.noter(&refuse).unwrap();
        journal.noter(&supprime).unwrap();

        assert_eq!(journal.dernieres(10).unwrap(), vec![supprime, refuse, fait]);
    }

    #[test]
    fn seul_ce_qui_quitte_le_disque_compte_comme_libere() {
        // Préparer : une mise à la corbeille (rien de libéré), une
        // suppression et une commande faites, une suppression refusée, et
        // une suppression hors de la période.
        let tmp = TempDir::new().unwrap();
        let journal = Journal::ouvrir(tmp.path()).unwrap();
        let base = Entree {
            date: 150,
            action: "corbeille".into(),
            chemin: "/h/a".into(),
            taille: 1_000,
            resultat: Resultat::Fait { destination: None },
            reinstaller: None,
            commande: None,
        };
        journal.noter(&base).unwrap();
        journal
            .noter(&Entree {
                action: "suppression".into(),
                taille: 200,
                ..base.clone()
            })
            .unwrap();
        journal
            .noter(&Entree {
                action: "docker image rm".into(),
                taille: 30,
                ..base.clone()
            })
            .unwrap();
        journal
            .noter(&Entree {
                action: "suppression".into(),
                resultat: Resultat::Refuse { raison: "x".into() },
                ..base.clone()
            })
            .unwrap();
        journal
            .noter(&Entree {
                action: "suppression".into(),
                date: 300,
                ..base.clone()
            })
            .unwrap();

        assert_eq!(journal.libere_entre(100, 200).unwrap(), 230);
        assert_eq!(journal.libere_entre(200, 400).unwrap(), 1_000);
    }

    #[test]
    fn le_journal_est_prive_et_conserve_entre_deux_ouvertures() {
        let tmp = TempDir::new().unwrap();
        let entree = Entree {
            date: 1,
            action: "corbeille".into(),
            chemin: "/x".into(),
            taille: 1,
            resultat: Resultat::Refuse { raison: "r".into() },
            reinstaller: None,
            commande: None,
        };
        Journal::ouvrir(tmp.path()).unwrap().noter(&entree).unwrap();

        let journal = Journal::ouvrir(tmp.path()).unwrap();

        assert_eq!(journal.dernieres(10).unwrap().len(), 1);
        let mode = std::fs::metadata(tmp.path().join(NOM_JOURNAL))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn un_journal_remplace_par_un_lien_est_refuse() {
        let tmp = TempDir::new().unwrap();
        let ailleurs = tmp.path().join("ailleurs");
        std::fs::write(&ailleurs, "").unwrap();
        std::os::unix::fs::symlink(&ailleurs, tmp.path().join(NOM_JOURNAL)).unwrap();

        assert!(Journal::ouvrir(tmp.path()).is_err());
    }

    #[test]
    fn un_ancien_journal_recoit_les_nouvelles_colonnes_sans_rien_perdre() {
        // Préparer : un journal au schéma d'avant E5-12 et E3-11, avec une ligne
        let tmp = TempDir::new().unwrap();
        let ancien = Connection::open(tmp.path().join(NOM_JOURNAL)).unwrap();
        ancien
            .execute_batch(
                "CREATE TABLE actions (id INTEGER PRIMARY KEY, date INTEGER NOT NULL,
                 action TEXT NOT NULL, chemin BLOB NOT NULL, taille INTEGER NOT NULL,
                 resultat TEXT NOT NULL, destination BLOB, detail TEXT NOT NULL);
                 INSERT INTO actions (date, action, chemin, taille, resultat, detail)
                 VALUES (5, 'corbeille', CAST('/h/a' AS BLOB), 3, 'fait', '');",
            )
            .unwrap();
        drop(ancien);

        // Agir : l'ouvrir, y noter une ligne avec une commande
        let journal = Journal::ouvrir(tmp.path()).unwrap();
        let nouvelle = Entree {
            date: 6,
            action: "corbeille".into(),
            chemin: "/h/projet-a/node_modules".into(),
            taille: 9,
            resultat: Resultat::Fait { destination: None },
            reinstaller: Some("cd /h/projet-a && npm ci".into()),
            commande: Some("outil-a nettoyer --tout".into()),
        };
        journal.noter(&nouvelle).unwrap();

        // Vérifier : l'ancienne ligne est là, sans commandes
        let lignes = journal.dernieres(10).unwrap();
        assert_eq!(lignes.len(), 2);
        assert_eq!(lignes[0], nouvelle);
        assert_eq!(lignes[1].chemin, PathBuf::from("/h/a"));
        assert_eq!(lignes[1].reinstaller, None);
        assert_eq!(lignes[1].commande, None);
    }

    #[test]
    fn les_corbeilles_utilisees_viennent_des_mises_a_la_corbeille_faites() {
        // Préparer : deux éléments dans la même corbeille, un dans une
        // autre, un refus et une suppression (sans corbeille).
        let tmp = TempDir::new().unwrap();
        let journal = Journal::ouvrir(tmp.path()).unwrap();
        let noter = |action: &str, destination: Result<Option<PathBuf>, String>| {
            let entree = Entree::maintenant(action, "/h/ana/x".into(), 1, destination);
            journal.noter(&entree).unwrap();
        };
        noter(
            "corbeille",
            Ok(Some("/mnt/d/projets/.Trash-1000/files/a".into())),
        );
        noter(
            "corbeille",
            Ok(Some("/mnt/d/projets/.Trash-1000/files/b".into())),
        );
        noter(
            "corbeille",
            Ok(Some("/h/ana/.local/share/Trash/files/c".into())),
        );
        noter("corbeille", Err("refusé".into()));
        noter(
            "suppression",
            Ok(Some("/ailleurs/.Trash-1000/files/d".into())),
        );

        // Agir
        let corbeilles = journal.corbeilles_utilisees().unwrap();

        // Vérifier : chaque corbeille une fois, rien d'autre.
        let attendues: Vec<PathBuf> = if crate::plateforme::ICI == crate::plateforme::Systeme::Linux
        {
            vec![
                "/h/ana/.local/share/Trash".into(),
                "/mnt/d/projets/.Trash-1000".into(),
            ]
        } else {
            vec![
                "/h/ana/.local/share/Trash/files".into(),
                "/mnt/d/projets/.Trash-1000/files".into(),
            ]
        };
        assert_eq!(corbeilles, attendues);
    }
}

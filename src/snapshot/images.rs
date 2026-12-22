//! Les images de conteneurs à retélécharger (E8-3), demandées au moteur
//! (`docker` ou `podman`, comme l'onglet Docker) : seules celles qui
//! viennent d'un registre. Une image construite sur la machine ne se
//! retélécharge pas : elle est signalée, à reconstruire.

use std::process::Command;
use std::time::Duration;

use super::{ImageDocker, Manifeste, Raison, Signale};
use crate::docker::Moteur;

const DELAI: Duration = Duration::from_secs(60);

/// Remplit `manifeste.images`. Un moteur qui ne répond pas (démon arrêté,
/// droits) est signalé, et l'inventaire continue.
pub fn lire(moteur: &Moteur, manifeste: &mut Manifeste) {
    let mut commande = Command::new(&moteur.programme);
    commande.args(["image", "ls", "--digests", "--format", "{{json .}}"]);
    let t = crate::textes::t();
    let explication = match crate::externe::interroger(&mut commande, DELAI) {
        Ok(s) if s.statut.success() => {
            let (images, locales) = analyser(&moteur.nom, &String::from_utf8_lossy(&s.sortie));
            manifeste.images = images;
            manifeste
                .signales
                .extend(locales.into_iter().map(|nom| Signale {
                    quoi: nom,
                    raison: Raison::ImageLocale,
                }));
            return;
        }
        Ok(s) => crate::docker::expliquer_echec(&moteur.nom, &String::from_utf8_lossy(&s.erreurs)),
        Err(crate::externe::Echec::Lancement(e)) => {
            t.moteur_non_lance(&moteur.nom, &crate::erreur::io(&e))
        }
        Err(crate::externe::Echec::Delai) => t.moteur_muet(&moteur.nom, DELAI.as_secs()),
    };
    manifeste.signales.push(Signale {
        quoi: moteur.nom.clone(),
        raison: Raison::MoteurMuet(explication),
    });
}

/// Une ligne JSON par image. Renvoie les images d'un registre, et les noms
/// de celles construites sur place. Une image sans nom ni étiquette
/// (`<none>`) n'est ni l'un ni l'autre : une couche intermédiaire.
pub fn analyser(moteur: &str, sortie: &str) -> (Vec<ImageDocker>, Vec<String>) {
    let mut images = Vec::new();
    let mut locales = Vec::new();
    for ligne in sortie.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(ligne) else {
            continue;
        };
        // Podman écrit `repository` et `tag` en minuscules (AUDIT P-18).
        let champ = |nom: &str| {
            json.get(nom)
                .or_else(|| json.get(nom.to_lowercase()))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let (depot, tag, empreinte) = (champ("Repository"), champ("Tag"), champ("Digest"));
        let sans = |v: &str| v.is_empty() || v == "<none>";
        if sans(&depot) || sans(&tag) {
            continue;
        }
        let nom = format!("{depot}:{tag}");
        // Docker : pas d'empreinte de registre pour une image construite ici.
        // Podman nomme `localhost/…` les images construites ici.
        if sans(&empreinte) || depot.starts_with("localhost/") {
            locales.push(nom);
        } else {
            images.push(ImageDocker {
                moteur: moteur.to_string(),
                nom,
            });
        }
    }
    images.sort();
    images.dedup();
    locales.sort();
    locales.dedup();
    (images, locales)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_champs_en_minuscules_de_podman_sont_lus() {
        // Sortie réelle de `podman image ls --digests --format '{{json .}}'`
        // (Podman 6.2), réduite aux champs lus.
        let sortie = r#"{"repository":"docker.io/library/alpine","tag":"latest","Id":"8464","Digest":"sha256:f167"}
{"repository":"localhost/appli","tag":"1","Id":"a7f1","Digest":"sha256:a04b"}
"#;
        let (images, locales) = analyser("podman", sortie);
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].nom, "docker.io/library/alpine:latest");
        assert_eq!(locales, vec!["localhost/appli:1".to_string()]);
    }

    #[test]
    fn seules_les_images_d_un_registre_sont_notees() {
        let sortie = r#"{"Repository":"postgres","Tag":"16","Digest":"sha256:aaaa","ID":"1"}
{"Repository":"ana/appli-web","Tag":"dev","Digest":"<none>","ID":"2"}
{"Repository":"<none>","Tag":"<none>","Digest":"<none>","ID":"3"}
{"Repository":"localhost/outil-a","Tag":"latest","Digest":"sha256:bbbb","ID":"4"}
{"Repository":"example.invalid/equipe/service","Tag":"1.2","Digest":"sha256:cccc","ID":"5"}
pas du json
"#;
        let (images, locales) = analyser("docker", sortie);
        let noms: Vec<&str> = images.iter().map(|i| i.nom.as_str()).collect();
        assert_eq!(
            noms,
            vec!["example.invalid/equipe/service:1.2", "postgres:16"]
        );
        assert!(images.iter().all(|i| i.moteur == "docker"));
        assert_eq!(
            locales,
            vec!["ana/appli-web:dev", "localhost/outil-a:latest"]
        );
    }

    #[test]
    fn une_image_presente_sous_deux_empreintes_n_est_notee_qu_une_fois() {
        let sortie = "{\"Repository\":\"redis\",\"Tag\":\"7\",\"Digest\":\"sha256:a\"}\n\
                      {\"Repository\":\"redis\",\"Tag\":\"7\",\"Digest\":\"sha256:b\"}\n";
        assert_eq!(analyser("podman", sortie).0.len(), 1);
    }
}

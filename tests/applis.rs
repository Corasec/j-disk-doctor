//! Onglet Applications (E10) : paquets, jeux, installations à la main,
//! traces et méthodes. Tout est lu dans un faux système jetable.

mod commun;

use std::fs;

use commun::systeme_factice::{construire, ecrire, executable};
use j_disk_doctor::applis::{self, Appli, Desinstallation, Inventaire, Methode, Origine};
use j_disk_doctor::risque::Risque;

fn trouver<'a>(liste: &'a [Appli], id: &str) -> &'a Appli {
    liste.iter().find(|a| a.id == id).unwrap_or_else(|| {
        panic!(
            "{id} absent de {:?}",
            liste.iter().map(|a| &a.id).collect::<Vec<_>>()
        )
    })
}

fn ids(liste: &[Appli]) -> Vec<&str> {
    let mut ids: Vec<&str> = liste.iter().map(|a| a.id.as_str()).collect();
    ids.sort();
    ids
}

fn inventaire() -> (commun::systeme_factice::Systeme, Inventaire) {
    let systeme = construire();
    let inventaire = applis::inventorier(&systeme.sources());
    (systeme, inventaire)
}

#[test]
fn seuls_les_paquets_demandes_et_installes_sont_listes_avec_leur_lanceur() {
    // Agir
    let (_s, inv) = inventaire();

    // Vérifier : libfoo (dépendance), ancien (désinstallé) et core (base
    // snap) n'y sont pas.
    assert_eq!(ids(&inv.paquets), ["discord", "gimp", "vlc"]);
    let gimp = trouver(&inv.paquets, "gimp");
    assert_eq!(gimp.nom, "GIMP");
    assert_eq!(gimp.lanceur.as_deref(), Some("GIMP"));
    assert_eq!(gimp.taille, 2048 * 1024);
    assert!(gimp.raison.contains("à la demande"), "{}", gimp.raison);
    // Le lanceur de VLC est caché (NoDisplay) : pas de lanceur visible.
    assert_eq!(trouver(&inv.paquets, "vlc").lanceur, None);
    assert_eq!(inv.gestionnaires, ["dpkg", "snap"]);
}

#[test]
fn un_snap_compte_ses_anciennes_revisions() {
    // Agir
    let (_s, inv) = inventaire();

    // Vérifier
    let discord = trouver(&inv.paquets, "discord");
    assert_eq!(discord.nom, "Discord");
    assert_eq!(discord.version.as_deref(), Some("1.0.168"));
    assert_eq!(discord.taille, 3000);
    assert!(discord.note.as_deref().unwrap().contains("1 ancienne"));
    assert!(
        discord.raison.contains("révision 321"),
        "{}",
        discord.raison
    );
}

#[test]
fn les_traces_sont_trouvees_par_nom_et_par_nom_suivi_d_une_version() {
    // Agir
    let (s, inv) = inventaire();
    let h = s.home();

    // Vérifier
    let chemins = |a: &Appli| {
        a.traces
            .iter()
            .map(|t| t.chemin.clone())
            .collect::<Vec<_>>()
    };
    let gimp = trouver(&inv.paquets, "gimp");
    assert_eq!(
        chemins(gimp),
        [h.join(".config/GIMP"), h.join(".cache/gimp")]
    );
    assert_eq!(
        gimp.traces[1].risque,
        Risque::Regenerable,
        "un cache se regénère"
    );
    let studio = trouver(&inv.manuelles, "android-studio");
    assert!(
        chemins(studio).contains(&h.join(".config/Google/AndroidStudio2024.2")),
        "{:?}",
        chemins(studio)
    );
    assert!(chemins(studio).contains(&h.join(".local/share/applications/studio.desktop")));
    let discord = trouver(&inv.paquets, "discord");
    assert_eq!(chemins(discord), [h.join("snap/discord")]);
}

#[test]
fn une_installation_a_la_main_est_reconnue_avec_sa_raison() {
    // Agir
    let (s, inv) = inventaire();

    // Vérifier : /opt/vide (aucun programme) et /opt/vlc-greffons (au
    // paquet vlc) ne sont pas des installations à la main.
    assert_eq!(ids(&inv.manuelles), ["android-studio", "outil"]);
    let studio = trouver(&inv.manuelles, "android-studio");
    assert_eq!(studio.nom, "Android Studio");
    assert!(
        studio.raison.contains("rangé dans /opt"),
        "{}",
        studio.raison
    );
    assert!(
        studio
            .raison
            .contains("le lanceur « Android Studio » pointe dessus")
    );
    assert!(studio.raison.contains("n'appartient à aucun paquet"));
    let outil = trouver(&inv.manuelles, "outil");
    assert_eq!(
        outil.chemin.as_deref(),
        Some(s.home().join("Applications/outil").as_path())
    );
    assert!(outil.note.as_deref().unwrap().contains("AppImage"));
}

#[test]
fn les_jeux_steam_de_toutes_les_bibliotheques_sont_lus() {
    // Agir
    let (_s, inv) = inventaire();

    // Vérifier
    let jeu = trouver(&inv.jeux, "10");
    assert_eq!(jeu.nom, "Jeu Test");
    assert_eq!(jeu.taille, 5_000_000);
    assert_eq!(jeu.derniere_partie, Some(1_765_000_000));
    assert!(
        jeu.chemin
            .as_ref()
            .unwrap()
            .ends_with("steamapps/common/JeuTest")
    );
    assert!(
        trouver(&inv.jeux, "20")
            .note
            .as_deref()
            .unwrap()
            .contains("outil de Steam")
    );
    // Deuxième bibliothèque ; un dossier qui sortirait de « common » est refusé.
    let autre = trouver(&inv.jeux, "30");
    assert_eq!(autre.nom, "Autre Jeu");
    assert_eq!(autre.chemin, None);
    assert!(
        jeu.traces.is_empty(),
        "un jeu n'a pas de traces par son nom"
    );
}

#[test]
fn minecraft_signale_les_mondes_et_wine_ses_prefixes() {
    // Agir
    let (_s, inv) = inventaire();

    // Vérifier
    let minecraft = inv
        .jeux
        .iter()
        .find(|j| j.origine == Origine::Minecraft)
        .unwrap();
    assert!(minecraft.note.as_deref().unwrap().contains("mondes"));
    let wine = inv
        .jeux
        .iter()
        .find(|j| j.origine == Origine::Wine)
        .unwrap();
    assert_eq!(wine.nom, "Préfixe Wine .wine");
}

#[test]
fn chaque_origine_a_sa_methode() {
    // Préparer : apt présent dans le PATH.
    let (s, inv) = inventaire();
    let path = s.sources().path;
    let sans_apt = applis::methode(trouver(&inv.paquets, "gimp"), &path);
    executable(&s.racine().join("bin/apt"), "#!/bin/sh\n");

    // Agir et vérifier
    let texte = |a: &Appli| applis::methode(a, &path).texte();
    assert_eq!(sans_apt.texte(), "sudo dpkg --remove gimp");
    assert_eq!(texte(trouver(&inv.paquets, "gimp")), "sudo apt remove gimp");
    assert_eq!(
        texte(trouver(&inv.paquets, "discord")),
        "sudo snap remove discord"
    );
    assert!(texte(trouver(&inv.jeux, "10")).contains("steam://uninstall/10"));
    assert_eq!(
        applis::methode(trouver(&inv.manuelles, "outil"), &path),
        Methode::Corbeille
    );
}

#[test]
fn pacman_et_apk_sont_lus_avec_leurs_paquets_explicites() {
    // Préparer : un système Arch et Alpine à la fois (pour tester les deux).
    let s = construire();
    let r = s.racine();
    ecrire(
        &r.join("var/lib/pacman/local/firefox-150-1/desc"),
        b"%NAME%\nfirefox\n\n%VERSION%\n150-1\n\n%SIZE%\n250000000\n",
    );
    ecrire(
        &r.join("var/lib/pacman/local/firefox-150-1/files"),
        b"%FILES%\nusr/\nusr/share/applications/firefox.desktop\n",
    );
    ecrire(
        &r.join("var/lib/pacman/local/nss-3-1/desc"),
        b"%NAME%\nnss\n\n%VERSION%\n3-1\n\n%SIZE%\n9\n\n%REASON%\n1\n",
    );
    ecrire(
        &r.join("usr/share/applications/firefox.desktop"),
        b"[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox\n",
    );
    ecrire(
        &r.join("lib/apk/db/installed"),
        b"P:htop\nV:3.3\nI:400000\nF:opt/htop-extra\nR:x\n\nP:musl\nV:1\nI:10\n",
    );
    ecrire(&r.join("etc/apk/world"), b"htop>=3\nalpine-base\n");
    executable(&r.join("opt/htop-extra/x"), "#!/bin/sh\n");

    // Agir
    let inv = applis::inventorier(&s.sources());

    // Vérifier
    let firefox = trouver(&inv.paquets, "firefox");
    assert_eq!(firefox.origine, Origine::Pacman);
    assert_eq!(firefox.lanceur.as_deref(), Some("Firefox"));
    assert_eq!(firefox.taille, 250_000_000);
    assert!(!inv.paquets.iter().any(|p| p.id == "nss"), "dépendance");
    let htop = trouver(&inv.paquets, "htop");
    assert_eq!(htop.origine, Origine::Apk);
    assert!(!inv.paquets.iter().any(|p| p.id == "musl"));
    assert!(
        !inv.manuelles.iter().any(|m| m.id == "htop-extra"),
        "au paquet htop"
    );
}

#[test]
fn lutris_et_heroic_sont_lus_par_leurs_fichiers() {
    // Préparer
    let s = construire();
    let h = s.home();
    let jeu = h.join("Games/celeste");
    ecrire(&jeu.join("celeste.bin"), &[0; 8192]);
    fs::create_dir_all(h.join(".local/share/lutris")).unwrap();
    let base = rusqlite::Connection::open(h.join(".local/share/lutris/pga.db")).unwrap();
    base.execute_batch(&format!(
        "CREATE TABLE games (name TEXT, slug TEXT, runner TEXT, directory TEXT, lastplayed INTEGER, installed INTEGER);
         INSERT INTO games VALUES ('Celeste', 'celeste', 'linux', '{}', 1760000000, 1);
         INSERT INTO games VALUES ('Retiré', 'retire', 'wine', '', 0, 0);",
        jeu.display()
    ))
    .unwrap();
    drop(base);
    ecrire(
        &h.join(".config/heroic/legendaryConfig/legendary/installed.json"),
        br#"{"Fortnite": {"title": "Fortnite", "install_path": "/jeux/Fortnite", "install_size": 30000000000}}"#,
    );

    // Agir
    let inv = applis::inventorier(&s.sources());

    // Vérifier
    let celeste = trouver(&inv.jeux, "celeste");
    assert_eq!(celeste.origine, Origine::Lutris);
    assert!(celeste.taille >= 8192);
    assert_eq!(celeste.derniere_partie, Some(1_760_000_000));
    assert!(
        !inv.jeux.iter().any(|j| j.id == "retire"),
        "désinstallé dans Lutris"
    );
    let fortnite = trouver(&inv.jeux, "Fortnite");
    assert_eq!(fortnite.taille, 30_000_000_000);
    assert!(
        applis::methode(fortnite, &s.sources().path)
            .texte()
            .contains("Heroic")
    );
}

#[test]
fn les_restes_des_jeux_steam_desinstalles_sont_reconnus() {
    // Agir
    let (_s, inv) = inventaire();

    // Vérifier : 99 (préfixe Proton + shaders) et 77 (shaders seuls).
    let restes: Vec<&Appli> = inv
        .jeux
        .iter()
        .filter(|j| j.origine == Origine::RestesSteam)
        .collect();
    let mut numeros: Vec<&str> = restes.iter().map(|r| r.id.as_str()).collect();
    numeros.sort();
    assert_eq!(
        numeros,
        ["77", "99"],
        "ni le jeu installé (10), ni le disque débranché (55), ni le raccourci hors Steam, ni « abc »"
    );
    let r99 = trouver(&inv.jeux, "99");
    assert!(r99.chemin.as_ref().unwrap().ends_with("compatdata/99"));
    assert!(r99.raison.contains("sans manifeste appmanifest_99.acf"));
    assert!(r99.note.as_deref().unwrap().contains("sauvegardes"));
    assert_eq!(r99.traces.len(), 1);
    assert!(r99.traces[0].chemin.ends_with("shadercache/99"));
    assert_eq!(r99.traces[0].risque, Risque::Regenerable);
    let r77 = trouver(&inv.jeux, "77");
    assert!(r77.chemin.as_ref().unwrap().ends_with("shadercache/77"));
    assert_eq!(
        applis::methode(r77, std::ffi::OsStr::new("")),
        Methode::Corbeille
    );
}

#[test]
fn d_office_le_dossier_le_lanceur_et_les_caches_jamais_la_configuration() {
    // Préparer
    let (_s, inv) = inventaire();
    let studio = trouver(&inv.manuelles, "android-studio");
    assert!(
        studio.traces.iter().any(|t| t.risque == Risque::AVerifier),
        "Android Studio a une trace de configuration : {:?}",
        studio.traces
    );

    // Agir
    let pieces = applis::d_office(studio);

    // Vérifier : le dossier ▲ d'abord, puis son lanceur du menu et le
    // cache ● ; pas la configuration.
    let chemins: Vec<String> = pieces
        .iter()
        .map(|p| p.chemin.display().to_string())
        .collect();
    assert_eq!(pieces.len(), 3, "{chemins:?}");
    assert!(pieces[0].chemin.ends_with("opt/android-studio"));
    assert_eq!(pieces[0].risque, Risque::AVerifier);
    assert!(
        chemins
            .iter()
            .any(|c| c.ends_with("applications/studio.desktop"))
    );
    assert!(
        chemins
            .iter()
            .any(|c| c.ends_with(".cache/Google/AndroidStudio2024.2"))
    );
    assert!(
        !chemins.iter().any(|c| c.contains(".config")),
        "{chemins:?}"
    );
    // Un reste fait des seuls shaders se régénère ; un préfixe Proton non.
    assert_eq!(
        applis::d_office(trouver(&inv.jeux, "77"))[0].risque,
        Risque::Regenerable
    );
    let r99 = applis::d_office(trouver(&inv.jeux, "99"));
    assert_eq!(r99[0].risque, Risque::AVerifier);
    assert_eq!(r99.len(), 2, "préfixe et shaders");
    // Un paquet a son gestionnaire : rien d'office.
    assert!(applis::d_office(trouver(&inv.paquets, "gimp")).is_empty());
}

#[test]
fn la_desinstallation_d_un_paquet_prepare_sa_commande_officielle() {
    // Préparer : sudo et apt dans le faux PATH.
    let (s, inv) = inventaire();
    let path = s.sources().path;
    let donnees = s.home().join(".local/share");
    let gimp = trouver(&inv.paquets, "gimp");
    let sans_sudo = applis::desinstallation(gimp, &path, &donnees, false);
    executable(&s.racine().join("bin/apt"), "#!/bin/sh\nexit 0\n");
    executable(&s.racine().join("bin/sudo"), "#!/bin/sh\nexit 0\n");

    // Agir
    let avec_sudo = applis::desinstallation(gimp, &path, &donnees, false);

    // Vérifier
    assert!(sans_sudo.unwrap_err().contains("sudo"));
    let Ok(Desinstallation::Commande(demande)) = avec_sudo else {
        panic!("commande attendue : {avec_sudo:?}");
    };
    assert_eq!(demande.arguments, ["sudo", "apt", "remove", "gimp"]);
    assert_eq!(demande.programme, s.racine().join("bin/sudo"));
    assert!(demande.on_perd.contains("non cochées"));
}

#[test]
fn un_identifiant_qui_ressemble_a_une_option_n_est_jamais_lance() {
    // Préparer
    let (s, inv) = inventaire();
    executable(&s.racine().join("bin/apt"), "#!/bin/sh\nexit 0\n");
    executable(&s.racine().join("bin/sudo"), "#!/bin/sh\nexit 0\n");
    let mut piege = trouver(&inv.paquets, "gimp").clone();
    piege.id = "--purge".into();

    // Agir
    let resultat = applis::desinstallation(&piege, &s.sources().path, &s.home(), false);

    // Vérifier
    assert!(resultat.unwrap_err().contains("inhabituel"));
}

#[test]
fn steam_s_ouvre_sur_sa_page_de_desinstallation_seulement_pour_un_numero() {
    // Préparer : un xdg-open dans le faux PATH.
    let (s, inv) = inventaire();
    let path = s.sources().path;
    executable(&s.racine().join("bin/xdg-open"), "#!/bin/sh\nexit 0\n");
    let jeu = trouver(&inv.jeux, "10");
    let mut piege = jeu.clone();
    piege.id = "10/../../x".into();

    // Agir
    let ouverture = applis::desinstallation(jeu, &path, &s.home(), true);
    let sans_ecran = applis::desinstallation(jeu, &path, &s.home(), false);
    let refuse = applis::desinstallation(&piege, &path, &s.home(), true);

    // Vérifier
    let Ok(Desinstallation::Steam(o)) = ouverture else {
        panic!("ouverture de Steam attendue : {ouverture:?}");
    };
    assert_eq!(o.programme, s.racine().join("bin/xdg-open"));
    assert_eq!(o.arguments, ["steam://uninstall/10"]);
    assert!(sans_ecran.unwrap_err().contains("session graphique"));
    assert!(refuse.unwrap_err().contains("pas un numéro"));
}

#[test]
fn les_autres_lanceurs_et_les_installations_a_la_main_ne_lancent_rien() {
    // Préparer
    let (s, inv) = inventaire();
    let path = s.sources().path;
    let mut lutris = Appli::nouvelle("Jeu", "jeu", Origine::Lutris, String::new());
    lutris.chemin = None;

    // Agir et vérifier
    assert!(matches!(
        applis::desinstallation(&lutris, &path, &s.home(), true),
        Ok(Desinstallation::Indication(t)) if t.contains("Lutris")
    ));
    assert_eq!(
        applis::desinstallation(
            trouver(&inv.manuelles, "android-studio"),
            &path,
            &s.home(),
            true
        ),
        Ok(Desinstallation::Panier)
    );
}

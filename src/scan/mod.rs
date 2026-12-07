//! Scanner du disque (à venir : tâches E1-1 et suivantes).

/// Lance un scan sans interface.
pub fn lancer(privilegie: bool) -> anyhow::Result<()> {
    let mode = if privilegie {
        "privilégié (lecture seule)"
    } else {
        "utilisateur"
    };
    println!("Scan en mode {mode} : pas encore implémenté.");
    Ok(())
}

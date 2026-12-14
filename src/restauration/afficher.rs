//! Ce que montre `jdd restore <archive>` : le plan, étape par étape, et ce
//! qui reste à faire à la main. Aussi l'en-tête et la fin du script.

use std::fmt::Write as _;

use super::Plan;
use crate::snapshot::Systeme;

/// `Debian GNU/Linux 12 (x86_64)`.
fn systeme(s: &Systeme) -> String {
    format!("{} ({})", s.nom.as_deref().unwrap_or(&s.id), s.architecture)
}

/// D'où vient le snapshot, et où il est restauré.
pub fn entete(plan: &Plan) -> String {
    let t = crate::textes::t();
    t.restauration_entete(
        &plan.machine_origine,
        &systeme(&plan.origine),
        &crate::date::ecrire(plan.cree, "%Y-%m-%d"),
        &systeme(&plan.ici),
        plan.famille,
    )
}

/// Ce qui reste à faire à la main, une ligne par groupe (vide s'il n'y a
/// rien).
pub fn a_la_main(plan: &Plan) -> String {
    let t = crate::textes::t();
    let mut texte = String::new();
    if plan.a_la_main.is_empty() {
        return texte;
    }
    let _ = writeln!(texte, "{}", t.restauration_a_la_main());
    for a in &plan.a_la_main {
        let _ = writeln!(
            texte,
            "  {}{}{}",
            t.restauration_pourquoi(&a.pourquoi),
            t.deux_points(),
            a.quoi.join(" ")
        );
    }
    texte
}

/// Le plan entier.
pub fn plan(plan: &Plan) -> String {
    let t = crate::textes::t();
    let mut texte = String::new();
    let _ = writeln!(texte, "{}", entete(plan));
    for a in &plan.avertissements {
        let _ = writeln!(texte, "{}", t.restauration_avertissement(a));
    }
    if plan.etapes.is_empty() {
        let _ = writeln!(texte, "\n{}", t.restauration_rien_a_faire());
    }
    for (i, etape) in plan.etapes.iter().enumerate() {
        let mut titre = t.restauration_titre(&etape.sorte).to_string();
        if etape.sudo {
            titre.push_str(" (sudo)");
        }
        let _ = writeln!(texte, "\n{}. {titre}", i + 1);
        for ligne in &etape.montre {
            let _ = writeln!(texte, "   {ligne}");
        }
    }
    let main = a_la_main(plan);
    if !main.is_empty() {
        let _ = write!(texte, "\n{main}");
    }
    texte
}

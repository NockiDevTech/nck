//! Fil d'exécution à **grande pile** — condition de la récursion profonde.
//!
//! Le moteur Python traduisait chaque nœud en fermeture ; le portage Rust
//! descend l'arbre par appels récursifs, et chaque appel NCK traverse une
//! dizaine de fonctions (instruction → expression → appel → corps → …). Mesuré
//! sur ce moteur : environ 20 Kio de pile par appel NCK en profil `debug`.
//!
//! La pile principale d'un processus vaut 8 Mio : `LIMITE_RECURSION` (2000,
//! fidèle à `Interpreteur(limite_recursion=2000)`) n'y tient pas — le
//! programme meurt par débordement **avant** de lever l'erreur attrapable
//! « récursion trop profonde ». Un fil à pile explicite corrige cela sans
//! changer la sémantique : 64 Mio tiennent 2000 appels comptés.
//!
//! C'est un **détail du portage**, pas un écart visible : le programme NCK
//! produit la même sortie et la même erreur qu'en Python.

/// Taille de pile du fil d'exécution, en octets (64 Mio).
///
/// Le moteur Python n'a pas cette contrainte : sa limite de 2000 est
/// vérifiée avant tout débordement. 64 Mio laissent une marge confortable
/// (2000 × 20 Kio ≈ 40 Mio en `debug`, bien moins en `release`).
pub const PILE_MOTEUR: usize = 64 * 1024 * 1024;

/// Exécute `travail` dans un fil à grande pile et rend son résultat.
///
/// Si le fil panique, le résultat de `join` porte la panique : l'appelant
/// décide (la CLI rend une erreur interne, les tests échouent normalement).
pub fn avec_grande_pile<T, F>(travail: F) -> std::thread::Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    std::thread::Builder::new()
        .name("nck-moteur".to_string())
        .stack_size(PILE_MOTEUR)
        .spawn(travail)
        .expect("fil du moteur : création impossible")
        .join()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La profondeur promise par `LIMITE_RECURSION` est réellement atteignable.
    #[test]
    fn la_limite_de_recursion_tient_dans_la_pile() {
        let etat = avec_grande_pile(|| {
            // Récursion infinie : le moteur doit **lever** l'erreur attrapable
            // au 2001e appel, pas déborder.
            let source = "fonction f(n: entier) -> entier:\n    retourner f(n + 1)\nfin\nf(0)";
            match crate::interpreteur::executer_source(source, "<test>") {
                Ok(_) => "réussi".to_string(),
                Err(erreur) => erreur.message,
            }
        })
        .expect("pas de débordement de pile");
        assert!(
            etat.contains("récursion trop profonde"),
            "erreur obtenue : {etat}"
        );
    }
}

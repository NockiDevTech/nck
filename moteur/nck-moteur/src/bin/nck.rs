//! Binaire `nck` : la commande en ligne de commande du moteur natif.
//!
//! Toute la logique vit dans [`nck_moteur::cli`] (contrat gelé du paquet P4 :
//! `principal(argv) -> i32`) ; ce fichier ne fait que passer les arguments et
//! rendre le code de sortie.
//!
//! Une **panique** est un bogue du moteur, pas du programme : elle devient le
//! message d'`cli.erreur_interne` (« Ceci est un bogue de NCK… ») et le code 2.
//! Sa trace n'apparaît que sous `NCK_DEBUG=1`, comme côté Python.
//!
//! ```bash
//! cargo build --bin nck          # puis : target/debug/nck fichier.nck
//! ```

fn main() {
    // `cli._sortie_utf8()` : Rust écrit déjà en UTF-8, rien à reconfigurer.
    if std::env::var_os("NCK_DEBUG").is_none() {
        // Sans trace : le message propre ci-dessous suffit (et remplace le
        // `traceback.print_exc()` conditionnel du Python).
        std::panic::set_hook(Box::new(|_| {}));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        nck_moteur::cli::principal(&args)
    })) {
        Ok(code) => code,
        Err(_) => nck_moteur::cli::erreur_interne("panique"),
    };
    std::process::exit(code);
}

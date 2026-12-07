//! Utilitaire de développement : dédump les jetons d'un fichier `.nck` en JSON.
//!
//! Format produit à l'identique par le dumper Python de ``outils/parity_lexeur.py` (supprimé en P8)`,
//! pour comparer les deux lexers en live :
//!
//! ```text
//! {"jetons": [{"g": "entier", "v": "20", "l": 2, "c": 19}, ...]}
//! {"err": {"type": "ErreurLexicale", "message": "...", "l": 1, "c": 14, "f": "<entrée>"}}
//! ```
//!
//! Usage : `nck-jetons <fichier.nck>`

use nck_moteur::lexeur::{Genre, Jeton, PartieFTexte};

fn main() {
    let chemin = match std::env::args().nth(1) {
        Some(c) => c,
        None => {
            eprintln!("usage : nck-jetons <fichier.nck>");
            std::process::exit(2);
        }
    };
    let source = match std::fs::read_to_string(&chemin) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("lecture impossible de {} : {}", chemin, e);
            std::process::exit(2);
        }
    };
    match nck_moteur::lexer_dans(&source, "<entrée>") {
        Ok(jetons) => println!("{}", json_jetons(&jetons)),
        Err(e) => println!(
            "{{\"err\": {{\"type\": \"{}\", \"message\": {}, \"l\": {}, \"c\": {}, \"f\": {}}}}}",
            e.espece.nom_classe_python(),
            json_chaine(&e.message),
            e.ligne,
            e.colonne,
            json_chaine(&e.fichier),
        ),
    }
}

fn json_jetons(jetons: &[Jeton]) -> String {
    let parties: Vec<String> = jetons
        .iter()
        .map(|j| {
            let (g, v) = match &j.genre {
                Genre::Entier(s) => ("entier", json_chaine(s)),
                Genre::Reel(f) => ("reel", json_reel(*f)),
                Genre::Texte(s) => ("texte", json_chaine(s)),
                Genre::TexteFormate(p) => {
                    ("ftexte", json_tableau(&p.iter().map(json_partie).collect::<Vec<_>>()))
                }
                Genre::Ident(s) => ("ident", json_chaine(s)),
                Genre::MotCle(m) => ("motcle", json_chaine(m.texte())),
                Genre::Op(o) => ("op", json_chaine(o)),
                Genre::Nl => ("nl", json_chaine("\n")),
                Genre::FinDeFichier => ("fin_fichier", "null".to_string()),
            };
            format!(
                "{{\"g\": {}, \"v\": {}, \"l\": {}, \"c\": {}}}",
                json_chaine(g),
                v,
                j.ligne,
                j.colonne
            )
        })
        .collect();
    format!("{{\"jetons\": {}}}", json_tableau(&parties))
}

fn json_partie(p: &PartieFTexte) -> String {
    match p {
        PartieFTexte::Texte(s) => json_chaine(s),
        PartieFTexte::Code {
            code,
            ligne,
            colonne,
        } => format!("[{}, {}, {}]", json_chaine(code), ligne, colonne),
    }
}

fn json_tableau(elements: &[String]) -> String {
    format!("[{}]", elements.join(", "))
}

/// Échappe une chaîne comme `json.dumps(..., ensure_ascii=False)` de Python.
fn json_chaine(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Un réel en JSON : numérique, avec un `.0` garanti pour rester float côté
/// Python ; inf/nan deviennent des chaînes (JSON n'a pas de littéral pour).
fn json_reel(f: f64) -> String {
    if f.is_nan() {
        return "\"nan\"".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "\"inf\"" } else { "\"-inf\"" }.to_string();
    }
    let s = format!("{}", f);
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{}.0", s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaines_echappees_comme_python() {
        assert_eq!(json_chaine("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(json_chaine("a\nb"), "\"a\\nb\"");
        assert_eq!(json_chaine("héllo — é"), "\"héllo — é\"");
        assert_eq!(json_chaine("\u{1}"), "\"\\u0001\"");
    }

    #[test]
    fn reels_avec_point_decimal() {
        assert_eq!(json_reel(1050.0), "1050.0");
        assert_eq!(json_reel(0.1), "0.1");
        assert_eq!(json_reel(f64::INFINITY), "\"inf\"");
    }
}

//! Erreurs du langage NCK, toutes avec position (ligne, colonne).
//!
//! Portage fidèle de `nck/erreurs.py`. La hiérarchie Python
//! (`ErreurNck` → `ErreurSyntaxe` → `ErreurLexicale`, plus `ErreurType` et
//! `ErreurExecution`) est aplatie en un énumérateur [`EspeceErreur`] : seules
//! diffèrent l'espèce et le `nom` affiché.

use std::fmt;

/// Nom du fichier utilisé quand aucun n'est fourni (comme le défaut Python).
pub const FICHIER_DEFAUT: &str = "<entrée>";

/// Espèce d'une erreur NCK (l'équivalent des classes Python).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EspeceErreur {
    /// `Erreur` — classe de base.
    Erreur,
    /// `Erreur de syntaxe` — sous-classe de `Erreur`.
    Syntaxe,
    /// `Erreur lexicale` — sous-classe de `ErreurSyntaxe`.
    Lexicale,
    /// `Erreur de type` — sous-classe de `Erreur`.
    Type,
    /// `Erreur d'exécution` — sous-classe de `Erreur`.
    Execution,
}

impl EspeceErreur {
    /// Le `nom` affiché en tête de message (attribut de classe `nom` en Python).
    pub fn nom(self) -> &'static str {
        match self {
            EspeceErreur::Erreur => "Erreur",
            EspeceErreur::Syntaxe => "Erreur de syntaxe",
            EspeceErreur::Lexicale => "Erreur lexicale",
            EspeceErreur::Type => "Erreur de type",
            EspeceErreur::Execution => "Erreur d'exécution",
        }
    }

    /// Le nom de la classe Python correspondante (utilisé par les outils de
    /// parité, qui comparent les types d'exceptions côté Python).
    pub fn nom_classe_python(self) -> &'static str {
        match self {
            EspeceErreur::Erreur => "ErreurNck",
            EspeceErreur::Syntaxe => "ErreurSyntaxe",
            EspeceErreur::Lexicale => "ErreurLexicale",
            EspeceErreur::Type => "ErreurType",
            EspeceErreur::Execution => "ErreurExecution",
        }
    }
}

/// Une erreur NCK : espèce, message, position (1-based) et fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurNck {
    pub espece: EspeceErreur,
    pub message: String,
    pub ligne: usize,
    pub colonne: usize,
    pub fichier: String,
}

impl ErreurNck {
    /// Construit une erreur (équivalent de `ErreurNck(message, ligne, colonne, fichier)`).
    pub fn nouvelle(
        espece: EspeceErreur,
        message: impl Into<String>,
        ligne: usize,
        colonne: usize,
        fichier: impl Into<String>,
    ) -> Self {
        Self {
            espece,
            message: message.into(),
            ligne,
            colonne,
            fichier: fichier.into(),
        }
    }

    /// Erreur lexicale (`ErreurLexicale` en Python).
    pub fn lexicale(
        message: impl Into<String>,
        ligne: usize,
        colonne: usize,
        fichier: impl Into<String>,
    ) -> Self {
        Self::nouvelle(EspeceErreur::Lexicale, message, ligne, colonne, fichier)
    }

    /// Erreur de syntaxe (`ErreurSyntaxe` en Python).
    pub fn syntaxe(
        message: impl Into<String>,
        ligne: usize,
        colonne: usize,
        fichier: impl Into<String>,
    ) -> Self {
        Self::nouvelle(EspeceErreur::Syntaxe, message, ligne, colonne, fichier)
    }

    /// Erreur de type (`ErreurType` en Python).
    pub fn de_type(
        message: impl Into<String>,
        ligne: usize,
        colonne: usize,
        fichier: impl Into<String>,
    ) -> Self {
        Self::nouvelle(EspeceErreur::Type, message, ligne, colonne, fichier)
    }

    /// Erreur d'exécution (`ErreurExecution` en Python).
    pub fn execution(
        message: impl Into<String>,
        ligne: usize,
        colonne: usize,
        fichier: impl Into<String>,
    ) -> Self {
        Self::nouvelle(EspeceErreur::Execution, message, ligne, colonne, fichier)
    }

    /// Formate l'erreur comme [`ErreurNck.formater`][py] en Python.
    ///
    /// ```text
    /// Erreur lexicale : message
    ///   --> programme.nck:2:7
    ///      |
    ///    2| age = "vingt-cinq"
    ///      |       ^
    /// ```
    ///
    /// [py]: nck/erreurs.py
    pub fn formater(&self, source: Option<&str>) -> String {
        let tete = format!("{} : {}", self.espece.nom(), self.message);
        let pos = format!("  --> {}:{}:{}", self.fichier, self.ligne, self.colonne);
        let mut lignes = vec![tete, pos];
        if let Some(source) = source {
            if self.ligne > 0 {
                let lignes_src = splitlines(source);
                if self.ligne - 1 < lignes_src.len() {
                    let texte = lignes_src[self.ligne - 1];
                    lignes.push("   |".to_string());
                    lignes.push(format!("{:>3}| {}", self.ligne, texte));
                    lignes.push(format!(
                        "   | {}^",
                        " ".repeat(self.colonne.saturating_sub(1))
                    ));
                }
            }
        }
        lignes.join("\n")
    }
}

impl fmt::Display for ErreurNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formater(None))
    }
}

impl std::error::Error for ErreurNck {}

/// Équivalent de [`str.splitlines`][py] : termine les lignes sur `\n`, `\r\n`,
/// `\r`, `\v`, `\f`, `\x1c`–`\x1e`, `\x85`, `\u2028` et `\u2029`, sans produit
/// de segment vide terminal.
///
/// [py]: https://docs.python.org/fr/3/library/stdtypes.html#str.splitlines
fn splitlines(texte: &str) -> Vec<&str> {
    const FINALEURS: &[char] = &[
        '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ];
    let mut resultats: Vec<&str> = Vec::new();
    let mut debut = 0usize;
    let mut iter = texte.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        if FINALEURS.contains(&c) {
            let mut fin_ligne = i + 1; // le terminateur est consommé
            if c == '\r' {
                if let Some(&(j, '\n')) = iter.peek() {
                    iter.next();
                    fin_ligne = j + 1; // \r\n consommé ensemble
                }
            }
            resultats.push(&texte[debut..i]);
            debut = fin_ligne;
        }
    }
    if debut < texte.len() {
        resultats.push(&texte[debut..]);
    }
    resultats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_des_especes() {
        assert_eq!(EspeceErreur::Erreur.nom(), "Erreur");
        assert_eq!(EspeceErreur::Syntaxe.nom(), "Erreur de syntaxe");
        assert_eq!(EspeceErreur::Lexicale.nom(), "Erreur lexicale");
        assert_eq!(EspeceErreur::Type.nom(), "Erreur de type");
        assert_eq!(EspeceErreur::Execution.nom(), "Erreur d'exécution");
    }

    #[test]
    fn formater_sans_source() {
        let e = ErreurNck::lexicale("caractère inattendu '$'", 2, 7, "programme.nck");
        assert_eq!(
            e.formater(None),
            "Erreur lexicale : caractère inattendu '$'\n  --> programme.nck:2:7"
        );
    }

    #[test]
    fn formater_avec_source_comme_le_python() {
        let source = "variable age = 25\nage = \"vingt-cinq\"\n";
        let e = ErreurNck::de_type(
            "impossible d'affecter un texte à une cible de type entier",
            2,
            7,
            "programme.nck",
        );
        let attendu = concat!(
            "Erreur de type : impossible d'affecter un texte à une cible de type entier\n",
            "  --> programme.nck:2:7\n",
            "   |\n",
            "  2| age = \"vingt-cinq\"\n",
            "   |       ^",
        );
        assert_eq!(e.formater(Some(source)), attendu);
    }

    #[test]
    fn formater_ligne_hors_de_la_source() {
        // Python : pas d'extrait si ligne - 1 >= nombre de lignes.
        let e = ErreurNck::lexicale("non fermé", 9, 1, "x.nck");
        assert_eq!(e.formater(Some("a\nb\n")), "Erreur lexicale : non fermé\n  --> x.nck:9:1");
    }

    #[test]
    fn splitlines_comme_python() {
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("a"), vec!["a"]);
        assert_eq!(splitlines("a\n"), vec!["a"]);
        assert_eq!(splitlines("a\n\n"), vec!["a", ""]);
        assert_eq!(splitlines("a\r\nb"), vec!["a", "b"]);
        assert_eq!(splitlines("a\rb"), vec!["a", "b"]);
    }

    #[test]
    fn display_sans_position_de_fichier() {
        let e = ErreurNck::nouvelle(EspeceErreur::Erreur, "pb", 0, 0, FICHIER_DEFAUT);
        assert_eq!(e.to_string(), "Erreur : pb\n  --> <entrée>:0:0");
    }
}

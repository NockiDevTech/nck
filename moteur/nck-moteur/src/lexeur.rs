//! Analyseur lexical : transforme le texte source en liste de jetons.
//!
//! Portage fidèle de `nck/lexeur.py` — étape 1 du portage Rust (voir
//! `moteur/README.md`). Garanties de parité avec le lexer Python : mêmes
//! jetons, mêmes valeurs, mêmes positions (ligne, colonne comptées en
//! **caractères**) et mêmes messages d'erreur. La parité est vérifiée en live
//! par ``outils/parity_lexeur.py` (supprimé en P8)` (Python contre Rust) et verrouillée par les
//! tests unitaires ci-dessous et `tests/port_lexeur.rs`.

use crate::erreurs::ErreurNck;

/// Les mots-clés du langage NCK (comme `MOTS_CLES` dans `nck/lexeur.py`).
pub const MOTS_CLES: &[&str] = &[
    "variable", "constante", "fonction", "retourner",
    "si", "sinon", "tantque", "pour", "dans", "fin",
    "arreter", "continuer", "classe", "herite", "essayer", "attraper", "enfin", "lever",
    "importer", "depuis", "comme", "selon", "cas", "statique", "abstraite", "parent", "alors",
    "enumeration",
    "et", "ou", "non",
    "vrai", "faux", "nul",
];

/// Les opérateurs, classés du plus long au plus court pour l'analyse gloutonne
/// (l'ordre compte : `...` avant `..` avant `.`).
pub const OPERATEURS: &[&str] = &[
    "...", "..", "??", "->", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=",
    "+", "-", "*", "/", "%", "=", "<", ">",
    "(", ")", "[", "]", "{", "}", ",", ":", ";", ".", "@", "?",
];

/// Un mot-clé NCK (l'équivalent Rust de l'ensemble Python `MOTS_CLES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MotCle {
    Variable,
    Constante,
    Fonction,
    Retourner,
    Si,
    Sinon,
    TantQue,
    Pour,
    Dans,
    Fin,
    Arreter,
    Continuer,
    Classe,
    Herite,
    Essayer,
    Attraper,
    Enfin,
    Lever,
    Importer,
    Depuis,
    Comme,
    Selon,
    Cas,
    Statique,
    Abstraite,
    Parent,
    Alors,
    Enumeration,
    Et,
    Ou,
    Non,
    Vrai,
    Faux,
    Nul,
}

const TOUS_MOTS_CLES: &[MotCle] = &[
    MotCle::Variable, MotCle::Constante, MotCle::Fonction, MotCle::Retourner,
    MotCle::Si, MotCle::Sinon, MotCle::TantQue, MotCle::Pour, MotCle::Dans, MotCle::Fin,
    MotCle::Arreter, MotCle::Continuer, MotCle::Classe, MotCle::Herite, MotCle::Essayer,
    MotCle::Attraper, MotCle::Enfin, MotCle::Lever, MotCle::Importer, MotCle::Depuis,
    MotCle::Comme, MotCle::Selon, MotCle::Cas, MotCle::Statique, MotCle::Abstraite,
    MotCle::Parent, MotCle::Alors, MotCle::Enumeration,
    MotCle::Et, MotCle::Ou, MotCle::Non,
    MotCle::Vrai, MotCle::Faux, MotCle::Nul,
];

impl MotCle {
    /// Le mot-clé tel qu'il est écrit dans le source.
    pub fn texte(self) -> &'static str {
        match self {
            MotCle::Variable => "variable",
            MotCle::Constante => "constante",
            MotCle::Fonction => "fonction",
            MotCle::Retourner => "retourner",
            MotCle::Si => "si",
            MotCle::Sinon => "sinon",
            MotCle::TantQue => "tantque",
            MotCle::Pour => "pour",
            MotCle::Dans => "dans",
            MotCle::Fin => "fin",
            MotCle::Arreter => "arreter",
            MotCle::Continuer => "continuer",
            MotCle::Classe => "classe",
            MotCle::Herite => "herite",
            MotCle::Essayer => "essayer",
            MotCle::Attraper => "attraper",
            MotCle::Enfin => "enfin",
            MotCle::Lever => "lever",
            MotCle::Importer => "importer",
            MotCle::Depuis => "depuis",
            MotCle::Comme => "comme",
            MotCle::Selon => "selon",
            MotCle::Cas => "cas",
            MotCle::Statique => "statique",
            MotCle::Abstraite => "abstraite",
            MotCle::Parent => "parent",
            MotCle::Alors => "alors",
            MotCle::Enumeration => "enumeration",
            MotCle::Et => "et",
            MotCle::Ou => "ou",
            MotCle::Non => "non",
            MotCle::Vrai => "vrai",
            MotCle::Faux => "faux",
            MotCle::Nul => "nul",
        }
    }

    /// Reconnaît un mot-clé ; [`None`][std::option] si le mot n'en est pas un.
    pub fn depuis(mot: &str) -> Option<MotCle> {
        // 34 mots-clés : une recherche linéaire suffit à cette étape ;
        // une table de hachage viendra avec le parseur si le besoin se fait sentir.
        TOUS_MOTS_CLES.iter().copied().find(|m| m.texte() == mot)
    }
}

/// Une partie d'un texte formaté `f"…"` : texte brut ou code d'expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartieFTexte {
    /// Texte brut (échappements décodés, `{{`/`}}` résolus).
    Texte(String),
    /// Code entre `{` et `}`, avec la position (ligne, colonne) du **premier
    /// caractère de l'expression** — comme le tuple `(code, ligne, colonne)`
    /// du lexer Python.
    Code {
        code: String,
        ligne: usize,
        colonne: usize,
    },
}

/// Le genre d'un jeton : l'équivalent du couple (`genre`, `valeur`) de Python,
/// représenté par un énumérateur à charge utile.
#[derive(Debug, Clone, PartialEq)]
pub enum Genre {
    /// Literal entier. Les entiers NCK sont **illimités** : la valeur Python est
    /// un `int` arbitrairement grand, stockée ici sous forme décimale normalisée
    /// (sans zéros non significatifs, tirets bas retirés). L'arithmétique
    /// arbitrairement grande viendra à l'étape interpréteur.
    Entier(String),
    /// Literal réel (le `float(brut)` de Python).
    Reel(f64),
    /// Texte : chaîne simple ou multi-lignes `"""…"""` (déindenté).
    Texte(String),
    /// Texte formaté `f"…"` : parties alternées texte brut / code.
    TexteFormate(Vec<PartieFTexte>),
    /// Identifiant.
    Ident(String),
    /// Mot-clé.
    MotCle(MotCle),
    /// Opérateur ou ponctuation.
    Op(&'static str),
    /// Retour à la ligne.
    Nl,
    /// Fin du fichier — toujours le dernier jeton.
    FinDeFichier,
}

/// Un jeton lexical, avec sa position (1-based, en caractères).
#[derive(Debug, Clone, PartialEq)]
pub struct Jeton {
    pub genre: Genre,
    pub ligne: usize,
    pub colonne: usize,
}

/// Les échappements reconnus dans les textes (comme `ECHAPPEMENTS` en Python).
fn echappement_simple(e: char) -> Option<char> {
    match e {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        '\\' => Some('\\'),
        '"' => Some('"'),
        '\'' => Some('\''),
        '0' => Some('\0'),
        '{' => Some('{'),
        '}' => Some('}'),
        _ => None,
    }
}

/// Le lexer travaille sur [`Vec<char`] : les colonnes sont comptées en
/// caractères (comme les indices de Python sur `str`), jamais en octets UTF-8.
struct Lexer {
    s: Vec<char>,
    n: usize,
    i: usize,
    ligne: usize,
    debut_ligne: usize,
    fichier: String,
}

impl Lexer {
    fn nouveau(source: &str, fichier: &str) -> Self {
        let s: Vec<char> = source.chars().collect();
        let n = s.len();
        Self {
            s,
            n,
            i: 0,
            ligne: 1,
            debut_ligne: 0,
            fichier: fichier.to_string(),
        }
    }

    /// Colonne (1-based) de la position courante, en caractères.
    fn col(&self) -> usize {
        self.i - self.debut_ligne + 1
    }

    /// Le source continue-t-il par `prefixe` à la position courante ?
    fn commence_ici(&self, prefixe: &str) -> bool {
        for (k, pc) in prefixe.chars().enumerate() {
            match self.s.get(self.i + k) {
                Some(sc) if *sc == pc => {}
                _ => return false,
            }
        }
        true
    }

    fn erreur(&self, message: impl Into<String>, ligne: usize, colonne: usize) -> ErreurNck {
        ErreurNck::lexicale(message, ligne, colonne, self.fichier.clone())
    }

    /// `self.i` désigne le caractère **après** la barre oblique. Retourne le
    /// texte décodé et avance `self.i`. Erreurs : `\uXXXX` invalide,
    /// échappement inconnu — messages identiques au Python.
    ///
    /// Divergence assumée : `\ud800`–`\udfff` (surrogats) font planter le
    /// Python (`chr()` lève `ValueError`) ; ici ils produisent une erreur
    /// lexicale propre.
    fn echapper(&mut self, ligne: usize, colonne: usize) -> Result<String, ErreurNck> {
        debug_assert!(self.i < self.n);
        let e = self.s[self.i];
        if let Some(c) = echappement_simple(e) {
            self.i += 1;
            return Ok(c.to_string());
        }
        if e == 'u' {
            if self.i + 5 <= self.n {
                let hexa: String = self.s[self.i + 1..self.i + 5].iter().collect();
                if hexa.chars().all(|h| h.is_ascii_hexdigit()) {
                    if let Some(c) = u32::from_str_radix(&hexa, 16).ok().and_then(char::from_u32) {
                        self.i += 5;
                        return Ok(c.to_string());
                    }
                }
            }
            return Err(self.erreur(
                "'\\u' doit être suivi de 4 chiffres hexadécimaux (ex : \\u00e9 pour é)",
                ligne,
                colonne,
            ));
        }
        Err(self.erreur(
            format!(
                "échappement inconnu '\\{}' (connus : \\n \\t \\r \\\\ \\\" \\' \\0 \\uXXXX ; pour un '\\' seul écrivez '\\\\')",
                e
            ),
            ligne,
            colonne,
        ))
    }

    fn parcourir(&mut self) -> Result<Vec<Jeton>, ErreurNck> {
        let mut jetons: Vec<Jeton> = Vec::new();
        while self.i < self.n {
            let c = self.s[self.i];

            // Espaces
            if c == ' ' || c == '\t' || c == '\r' {
                self.i += 1;
                continue;
            }

            // Fin de ligne
            if c == '\n' {
                jetons.push(Jeton {
                    genre: Genre::Nl,
                    ligne: self.ligne,
                    colonne: self.col(),
                });
                self.i += 1;
                self.ligne += 1;
                self.debut_ligne = self.i;
                continue;
            }

            // Commentaires `#…`, `//…` et `/* … */`
            if c == '#' || self.commence_ici("//") {
                while self.i < self.n && self.s[self.i] != '\n' {
                    self.i += 1;
                }
                continue;
            }
            if self.commence_ici("/*") {
                let (l0, c0) = (self.ligne, self.col());
                self.i += 2;
                while self.i < self.n && !self.commence_ici("*/") {
                    if self.s[self.i] == '\n' {
                        self.ligne += 1;
                        self.debut_ligne = self.i + 1;
                    }
                    self.i += 1;
                }
                if self.i >= self.n {
                    return Err(self.erreur("commentaire /* non fermé", l0, c0));
                }
                self.i += 2;
                continue;
            }

            // Nombres (les seuls chiffres ASCII 0-9 comptent, comme `in "0123456789"`)
            if c.is_ascii_digit() {
                let (l0, c0) = (self.ligne, self.col());
                let mut j = self.i;
                while j < self.n && (self.s[j].is_ascii_digit() || self.s[j] == '_') {
                    j += 1;
                }
                let mut est_reel = false;
                if j < self.n
                    && self.s[j] == '.'
                    && j + 1 < self.n
                    && self.s[j + 1].is_ascii_digit()
                {
                    est_reel = true;
                    j += 1;
                    while j < self.n && (self.s[j].is_ascii_digit() || self.s[j] == '_') {
                        j += 1;
                    }
                }
                if j < self.n && (self.s[j] == 'e' || self.s[j] == 'E') {
                    let mut k = j + 1;
                    if k < self.n && (self.s[k] == '+' || self.s[k] == '-') {
                        k += 1;
                    }
                    if k < self.n && self.s[k].is_ascii_digit() {
                        est_reel = true;
                        j = k;
                        while j < self.n && self.s[j].is_ascii_digit() {
                            j += 1;
                        }
                    }
                }
                let brut: String = self.s[self.i..j].iter().filter(|&&ch| ch != '_').collect();
                let genre = if est_reel {
                    // `float(brut)` de Python ; un dépassement devient ±inf.
                    Genre::Reel(brut.parse::<f64>().unwrap_or(f64::INFINITY))
                } else {
                    Genre::Entier(normaliser_entier(&brut))
                };
                jetons.push(Jeton {
                    genre,
                    ligne: l0,
                    colonne: c0,
                });
                self.i = j;
                continue;
            }

            // Textes formatés : f"Bonjour {nom}"
            if c == 'f'
                && self.i + 1 < self.n
                && (self.s[self.i + 1] == '"' || self.s[self.i + 1] == '\'')
            {
                let (l0, c0) = (self.ligne, self.col());
                let quote = self.s[self.i + 1];
                self.i += 2;
                let mut parties: Vec<PartieFTexte> = Vec::new();
                let mut courant = String::new();
                loop {
                    if self.i >= self.n || self.s[self.i] == '\n' {
                        return Err(self.erreur("texte formaté non fermé", l0, c0));
                    }
                    let ch = self.s[self.i];
                    if ch == quote {
                        self.i += 1;
                        break;
                    }
                    if ch == '\\' {
                        self.i += 1;
                        if self.i >= self.n {
                            return Err(self.erreur("texte formaté non fermé", l0, c0));
                        }
                        let colonne = self.col() - 1; // colonne de la barre oblique
                        let texte_e = self.echapper(self.ligne, colonne)?;
                        courant.push_str(&texte_e);
                        continue;
                    }
                    if ch == '{' {
                        if self.commence_ici("{{") {
                            courant.push('{');
                            self.i += 2;
                            continue;
                        }
                        if !courant.is_empty() {
                            parties.push(PartieFTexte::Texte(std::mem::take(&mut courant)));
                        }
                        let lc = self.ligne;
                        let cc = self.col() + 1; // colonne du 1er caractère de l'expression
                        self.i += 1;
                        let debut = self.i;
                        let mut prof = 1usize;
                        while self.i < self.n && self.s[self.i] != '\n' {
                            let ch = self.s[self.i];
                            if ch == '"' || ch == '\'' {
                                // saute les textes imbriqués
                                let q = ch;
                                self.i += 1;
                                while self.i < self.n
                                    && self.s[self.i] != q
                                    && self.s[self.i] != '\n'
                                {
                                    self.i += 1;
                                }
                            } else if ch == '{' {
                                prof += 1;
                            } else if ch == '}' {
                                prof -= 1;
                                if prof == 0 {
                                    break;
                                }
                            }
                            self.i += 1;
                        }
                        if self.i >= self.n || self.s[self.i] != '}' {
                            return Err(
                                self.erreur("'}' manquant dans le texte formaté", lc, cc - 1)
                            );
                        }
                        let code: String = self.s[debut..self.i].iter().collect();
                        if code.trim().is_empty() {
                            return Err(self.erreur(
                                "expression vide entre { } dans le texte formaté",
                                lc,
                                cc - 1,
                            ));
                        }
                        parties.push(PartieFTexte::Code {
                            code,
                            ligne: lc,
                            colonne: cc,
                        });
                        self.i += 1;
                        continue;
                    }
                    if ch == '}' {
                        if self.commence_ici("}}") {
                            courant.push('}');
                            self.i += 2;
                            continue;
                        }
                        return Err(self.erreur(
                            "'}' seul dans un texte formaté : écrivez '}}' pour un '}' littéral",
                            self.ligne,
                            self.col(),
                        ));
                    }
                    courant.push(ch);
                    self.i += 1;
                }
                if !courant.is_empty() {
                    parties.push(PartieFTexte::Texte(courant));
                }
                jetons.push(Jeton {
                    genre: Genre::TexteFormate(parties),
                    ligne: l0,
                    colonne: c0,
                });
                continue;
            }

            // Identifiants et mots-clés.
            // `is_alphabetic`/`is_alphanumeric` (propriété Unicode Alphabetic/Numeric)
            // correspondent à `isalpha()`/`isalnum()` de Python pour les usages
            // réels ; de rares caractères exotiques peuvent diverger.
            if c.is_alphabetic() || c == '_' {
                let (l0, c0) = (self.ligne, self.col());
                let mut j = self.i;
                while j < self.n && (self.s[j].is_alphanumeric() || self.s[j] == '_') {
                    j += 1;
                }
                let mot: String = self.s[self.i..j].iter().collect();
                let genre = match MotCle::depuis(&mot) {
                    Some(mc) => Genre::MotCle(mc),
                    None => Genre::Ident(mot),
                };
                jetons.push(Jeton {
                    genre,
                    ligne: l0,
                    colonne: c0,
                });
                self.i = j;
                continue;
            }

            // Textes multi-lignes """ … """ (ou ''')
            if self.commence_ici("\"\"\"") || self.commence_ici("'''") {
                let (l0, c0) = (self.ligne, self.col());
                let triple: &str = if self.s[self.i] == '"' { "\"\"\"" } else { "'''" };
                self.i += 3;
                if self.i < self.n && self.s[self.i] == '\n' {
                    // le retour à la ligne juste après l'ouverture est ignoré
                    self.i += 1;
                    self.ligne += 1;
                    self.debut_ligne = self.i;
                }
                let mut texte = String::new();
                loop {
                    if self.i >= self.n {
                        return Err(self.erreur(
                            "texte multi-lignes non fermé (il manque \"\"\")",
                            l0,
                            c0,
                        ));
                    }
                    if self.commence_ici(triple) {
                        self.i += 3;
                        break;
                    }
                    let ch = self.s[self.i];
                    if ch == '\\' && self.i + 1 < self.n {
                        let colonne = self.col(); // colonne de la barre oblique
                        self.i += 1;
                        let texte_e = self.echapper(self.ligne, colonne)?;
                        texte.push_str(&texte_e);
                        continue;
                    }
                    if ch == '\n' {
                        self.ligne += 1;
                        self.debut_ligne = self.i + 1;
                    }
                    texte.push(ch);
                    self.i += 1;
                }
                jetons.push(Jeton {
                    genre: Genre::Texte(deindent(&texte)),
                    ligne: l0,
                    colonne: c0,
                });
                continue;
            }

            // Chaînes de caractères
            if c == '"' || c == '\'' {
                let (l0, c0) = (self.ligne, self.col());
                let quote = c;
                self.i += 1;
                let mut texte = String::new();
                loop {
                    if self.i >= self.n || self.s[self.i] == '\n' {
                        return Err(self.erreur("chaîne de caractères non fermée", l0, c0));
                    }
                    let ch = self.s[self.i];
                    if ch == quote {
                        self.i += 1;
                        break;
                    }
                    if ch == '\\' {
                        self.i += 1;
                        if self.i >= self.n {
                            return Err(self.erreur("chaîne de caractères non fermée", l0, c0));
                        }
                        let colonne = self.col() - 1; // colonne de la barre oblique
                        let texte_e = self.echapper(self.ligne, colonne)?;
                        texte.push_str(&texte_e);
                        continue;
                    }
                    texte.push(ch);
                    self.i += 1;
                }
                jetons.push(Jeton {
                    genre: Genre::Texte(texte),
                    ligne: l0,
                    colonne: c0,
                });
                continue;
            }

            // Opérateurs et ponctuation (analyse gloutonne, plus long d'abord)
            let mut trouve = false;
            for op in OPERATEURS {
                if self.commence_ici(op) {
                    jetons.push(Jeton {
                        genre: Genre::Op(op),
                        ligne: self.ligne,
                        colonne: self.col(),
                    });
                    self.i += op.len(); // opérateurs 100 % ASCII : len() = nombre de caractères
                    trouve = true;
                    break;
                }
            }
            if !trouve {
                return Err(self.erreur(
                    format!("caractère inattendu {}", repr_caractere(c)),
                    self.ligne,
                    self.col(),
                ));
            }
        }
        jetons.push(Jeton {
            genre: Genre::FinDeFichier,
            ligne: self.ligne,
            colonne: self.col(),
        });
        Ok(jetons)
    }
}

/// `int(brut)` de Python : retire les zéros non significatifs (`"007"` → `"7"`).
fn normaliser_entier(brut: &str) -> String {
    let sans = brut.trim_start_matches('0');
    if sans.is_empty() {
        "0".to_string()
    } else {
        sans.to_string()
    }
}

/// Retire l'indentation commune d'un texte multi-lignes (comme le lexer Python) :
/// chaque ligne non vide perd `indent` espaces ; les lignes vides sont réduites à
/// leur contenu sans espaces (les tabulations sont conservées, comme `strip(" ")`).
fn deindent(texte: &str) -> String {
    // split("\n") de Python : les segments vides (y compris terminal) sont conservés.
    let lignes: Vec<&str> = texte.split('\n').collect();
    let mut indent: Option<usize> = None;
    for l in lignes.iter().copied() {
        if !l.trim().is_empty() {
            // l.strip() de Python
            let nb = l.chars().take_while(|&ch| ch == ' ').count();
            indent = Some(match indent {
                Some(m) => m.min(nb),
                None => nb,
            });
        }
    }
    let indent = indent.unwrap_or(0);
    lignes
        .iter()
        .map(|l| {
            if !l.trim().is_empty() {
                l.chars().skip(indent).collect()
            } else {
                l.trim_matches(' ').to_string() // l.strip(" ") : espaces des deux côtés
            }
        })
        .collect::<Vec<String>>()
        .join("\n")
}

/// Simule `repr(c)` de Python pour un caractère unique (utilisé dans
/// « caractère inattendu … »). Couvre les cas réalistes : apostrophe, guillemet,
/// barre oblique, contrôles ASCII/C1, fins de ligne Unicode ; le reste passe tel
/// quel (Python 3 n'échappe pas les caractères Unicode imprimables).
fn repr_caractere(c: char) -> String {
    let corps: String = match c {
        '\'' => "'".to_string(),
        '\\' => "\\\\".to_string(),
        '"' => "\"".to_string(),
        '\n' => "\\n".to_string(),
        '\t' => "\\t".to_string(),
        '\r' => "\\r".to_string(),
        '\u{2028}' => "\\u2028".to_string(),
        '\u{2029}' => "\\u2029".to_string(),
        _ if (c as u32) < 0x20 || c == '\u{7f}' || (0x80..=0x9f).contains(&(c as u32)) => {
            format!("\\x{:02x}", c as u32)
        }
        _ => c.to_string(),
    };
    if corps.contains('\'') {
        format!("\"{}\"", corps)
    } else {
        format!("'{}'", corps)
    }
}

/// Analyse le source NCK et retourne la liste des jetons (le dernier est
/// toujours [`Genre::FinDeFichier`]). `fichier` nomme le fichier dans les
/// messages d'erreur.
pub fn lexer_dans(source: &str, fichier: &str) -> Result<Vec<Jeton>, ErreurNck> {
    Lexer::nouveau(source, fichier).parcourir()
}

/// Comme [`lexer_dans`] avec le nom de fichier par défaut `<entrée>`
/// (le défaut de `lexer(source, fichier="<entrée>")` en Python).
pub fn lexer(source: &str) -> Result<Vec<Jeton>, ErreurNck> {
    lexer_dans(source, crate::erreurs::FICHIER_DEFAUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jetons(source: &str) -> Vec<Jeton> {
        lexer(source).expect("lexique attendu valide")
    }

    fn erreur(source: &str) -> ErreurNck {
        lexer(source).expect_err("lexique attendu invalide")
    }

    /// Aperçu compact (genre, valeur, ligne, colonne) pour comparer des flux.
    fn apercu(jetons: &[Jeton]) -> Vec<(String, String, usize, usize)> {
        jetons
            .iter()
            .map(|j| {
                let (nom, val) = match &j.genre {
                    Genre::Entier(s) => ("entier", s.clone()),
                    Genre::Reel(f) => ("reel", format!("{:?}", f)),
                    Genre::Texte(s) => ("texte", s.clone()),
                    Genre::TexteFormate(p) => ("ftexte", format!("{:?}", p)),
                    Genre::Ident(s) => ("ident", s.clone()),
                    Genre::MotCle(m) => ("motcle", m.texte().to_string()),
                    Genre::Op(o) => ("op", o.to_string()),
                    Genre::Nl => ("nl", "\\n".to_string()),
                    Genre::FinDeFichier => ("fin_fichier", String::new()),
                };
                (nom.to_string(), val, j.ligne, j.colonne)
            })
            .collect()
    }

    #[test]
    fn entree_vide() {
        assert_eq!(
            apercu(&jetons("")),
            vec![("fin_fichier".to_string(), String::new(), 1, 1)]
        );
    }

    #[test]
    fn mots_cles_et_identifiants() {
        let j = jetons("si sinon variable vrai faux nul et ou non");
        let attendus = [
            Genre::MotCle(MotCle::Si),
            Genre::MotCle(MotCle::Sinon),
            Genre::MotCle(MotCle::Variable),
            Genre::MotCle(MotCle::Vrai),
            Genre::MotCle(MotCle::Faux),
            Genre::MotCle(MotCle::Nul),
            Genre::MotCle(MotCle::Et),
            Genre::MotCle(MotCle::Ou),
            Genre::MotCle(MotCle::Non),
        ];
        for (jeton, attendu) in j.iter().zip(attendus.iter()) {
            assert_eq!(&jeton.genre, attendu);
        }
        // Proches mais pas mots-clés.
        let j = jetons("sisi _x y2 si2");
        assert!(matches!(&j[0].genre, Genre::Ident(s) if s == "sisi"));
        assert!(matches!(&j[1].genre, Genre::Ident(s) if s == "_x"));
        assert!(matches!(&j[2].genre, Genre::Ident(s) if s == "y2"));
        assert!(matches!(&j[3].genre, Genre::Ident(s) if s == "si2"));
        // Tous les MOTS_CLES sont reconnus.
        for mot in MOTS_CLES {
            let j = jetons(mot);
            assert!(
                matches!(&j[0].genre, Genre::MotCle(_)),
                "« {} » devrait être un mot-clé",
                mot
            );
            assert_eq!(MotCle::depuis(mot).unwrap().texte(), *mot);
        }
        assert_eq!(MOTS_CLES.len(), 34);
    }

    #[test]
    fn identifiants_accentues() {
        // Or extrait du lexer Python.
        let j = jetons("variable élan = 5\nélément = élan");
        assert_eq!(
            apercu(&j),
            vec![
                ("motcle".to_string(), "variable".into(), 1, 1),
                ("ident".to_string(), "élan".into(), 1, 10),
                ("op".to_string(), "=".into(), 1, 15),
                ("entier".to_string(), "5".into(), 1, 17),
                ("nl".to_string(), "\\n".into(), 1, 18),
                ("ident".to_string(), "élément".into(), 2, 1),
                ("op".to_string(), "=".into(), 2, 9),
                ("ident".to_string(), "élan".into(), 2, 11),
                ("fin_fichier".to_string(), String::new(), 2, 15),
            ]
        );
    }

    #[test]
    fn nombres() {
        let j = jetons("007");
        assert_eq!(j[0].genre, Genre::Entier("7".into())); // int("007") == 7
        let j = jetons("1_000");
        assert_eq!(j[0].genre, Genre::Entier("1000".into()));
        let j = jetons("0");
        assert_eq!(j[0].genre, Genre::Entier("0".into()));
        let j = jetons("000");
        assert_eq!(j[0].genre, Genre::Entier("0".into()));
        let j = jetons("1_0.5e2");
        assert_eq!(j[0].genre, Genre::Reel(1050.0));
        let j = jetons("3.5");
        assert_eq!(j[0].genre, Genre::Reel(3.5));
        let j = jetons("1e5");
        assert_eq!(j[0].genre, Genre::Reel(100000.0));
        let j = jetons("1e+5");
        assert_eq!(j[0].genre, Genre::Reel(100000.0));
        let j = jetons("1e-2");
        assert_eq!(j[0].genre, Genre::Reel(0.01));
        // "3." : le point seul n'est pas une fraction → entier puis opérateur.
        let j = jetons("3.");
        assert_eq!(j[0].genre, Genre::Entier("3".into()));
        assert_eq!(j[1].genre, Genre::Op("."));
        // "1e" : exponent sans chiffre → entier puis identifiant.
        let j = jetons("1e");
        assert_eq!(j[0].genre, Genre::Entier("1".into()));
        assert!(matches!(&j[1].genre, Genre::Ident(s) if s == "e"));
        // Grand entier arbitraire (préserve la textualité).
        let j = jetons("123456789012345678901234567890");
        assert_eq!(
            j[0].genre,
            Genre::Entier("123456789012345678901234567890".into())
        );
    }

    #[test]
    fn operateurs_gloutons() {
        for (source, attendu) in [
            ("...", "..."),
            ("..", ".."),
            (".", "."),
            ("??", "??"),
            ("->", "->"),
            ("==", "=="),
            ("!=", "!="),
            ("<=", "<="),
            (">=", ">="),
            ("+=", "+="),
            ("-=", "-="),
            ("*=", "*="),
            ("/=", "/="),
            ("%", "%"),
            ("@", "@"),
            (":", ":"),
            (";", ";"),
        ] {
            let j = jetons(source);
            assert_eq!(j[0].genre, Genre::Op(attendu), "pour {:?}", source);
        }
        // Gloutonnie : "1..5" puis "1...5".
        let j = jetons("1..5");
        assert_eq!(j[1].genre, Genre::Op(".."));
        let j = jetons("1...5");
        assert_eq!(j[1].genre, Genre::Op("..."));
        let j = jetons("x = 1..5 ?? y");
        assert_eq!(
            apercu(&j),
            vec![
                ("ident".to_string(), "x".into(), 1, 1),
                ("op".to_string(), "=".into(), 1, 3),
                ("entier".to_string(), "1".into(), 1, 5),
                ("op".to_string(), "..".into(), 1, 6),
                ("entier".to_string(), "5".into(), 1, 8),
                ("op".to_string(), "??".into(), 1, 10),
                ("ident".to_string(), "y".into(), 1, 13),
                ("fin_fichier".to_string(), String::new(), 1, 14),
            ]
        );
    }

    #[test]
    fn chaines() {
        let j = jetons("\"\"");
        assert_eq!(j[0].genre, Genre::Texte(String::new()));
        let j = jetons("''");
        assert_eq!(j[0].genre, Genre::Texte(String::new()));
        let j = jetons("'it\\'s'");
        assert_eq!(j[0].genre, Genre::Texte("it's".into()));
        let j = jetons("\"\\n\\t\"");
        assert_eq!(j[0].genre, Genre::Texte("\n\t".into()));
        let j = jetons("\"\\\\\"");
        assert_eq!(j[0].genre, Genre::Texte("\\".into()));
        let j = jetons("\"\\\"\"");
        assert_eq!(j[0].genre, Genre::Texte("\"".into()));
        let j = jetons("\"\\u00e9\"");
        assert_eq!(j[0].genre, Genre::Texte("é".into()));
        let j = jetons("\"\\{\\}\"");
        assert_eq!(j[0].genre, Genre::Texte("{}".into()));
        let j = jetons("\"\\0\"");
        assert_eq!(j[0].genre, Genre::Texte("\0".into()));
        let j = jetons("\"déjà là — Ouagadougou !\"");
        assert_eq!(j[0].genre, Genre::Texte("déjà là — Ouagadougou !".into()));
    }

    #[test]
    fn chaine_non_fermee() {
        // Or Python : message et position (colonne du guillemet d'ouverture).
        let e = erreur("variable x = \"abc");
        assert_eq!(e.message, "chaîne de caractères non fermée");
        assert_eq!((e.ligne, e.colonne), (1, 14));
        assert_eq!(e.espece.nom(), "Erreur lexicale");
        assert_eq!(e.fichier, "<entrée>");

        // Retour à la ligne dans la chaîne → même erreur.
        let e = erreur("variable x = \"a\nb\"");
        assert_eq!(e.message, "chaîne de caractères non fermée");
        assert_eq!((e.ligne, e.colonne), (1, 14));

        // Barre oblique en fin de fichier → même erreur.
        let e = erreur("variable x = \"a\\");
        assert_eq!(e.message, "chaîne de caractères non fermée");
        assert_eq!((e.ligne, e.colonne), (1, 14));
    }

    #[test]
    fn echappement_inconnu() {
        // Or exact du Python (messages et colonnes).
        let e = erreur("variable x = \"a\\q\"");
        assert_eq!(
            e.message,
            "échappement inconnu '\\q' (connus : \\n \\t \\r \\\\ \\\" \\' \\0 \\uXXXX ; pour un '\\' seul écrivez '\\\\')"
        );
        assert_eq!((e.ligne, e.colonne), (1, 16)); // colonne de la barre oblique

        let e = erreur("variable x = \"a\\b\"");
        assert!(e.message.starts_with("échappement inconnu '\\b'"));
        assert_eq!((e.ligne, e.colonne), (1, 16));
    }

    #[test]
    fn unicode_invalide() {
        let e = erreur("variable x = \"abc\\u12\"");
        assert_eq!(
            e.message,
            "'\\u' doit être suivi de 4 chiffres hexadécimaux (ex : \\u00e9 pour é)"
        );
        assert_eq!((e.ligne, e.colonne), (1, 18));

        // Divergence assumée : les surrogats font planter le Python (chr()),
        // ici c'est une erreur lexicale propre.
        let e = erreur("\"\\ud800\"");
        assert!(e.message.starts_with("'\\u' doit être suivi"));
    }

    #[test]
    fn characteres_inattendus() {
        let e = erreur("variable x = $");
        assert_eq!(e.message, "caractère inattendu '$'");
        assert_eq!((e.ligne, e.colonne), (1, 14));

        assert_eq!(repr_caractere('$'), "'$'");
        assert_eq!(repr_caractere('é'), "'é'");
        assert_eq!(repr_caractere('`'), "'`'");
        assert_eq!(repr_caractere('\n'), "'\\n'");
        assert_eq!(repr_caractere('\t'), "'\\t'");
        assert_eq!(repr_caractere('\''), "\"'\"");
        assert_eq!(repr_caractere('"'), "'\"'");
        assert_eq!(repr_caractere('\\'), "'\\\\'");
        assert_eq!(repr_caractere('\u{1}'), "'\\x01'");
        assert_eq!(repr_caractere('\u{7f}'), "'\\x7f'");
    }

    #[test]
    fn multi_lignes_deindente() {
        // Or Python : déindentation + position du jeton + positions suivantes.
        let source = "variable t = \"\"\"\n    ligne1\n      ligne2\n  \"\"\"\necrire(t)";
        let j = jetons(source);
        assert_eq!(j[3].genre, Genre::Texte("ligne1\n  ligne2\n".into()));
        assert_eq!(
            apercu(&j),
            vec![
                ("motcle".to_string(), "variable".into(), 1, 1),
                ("ident".to_string(), "t".into(), 1, 10),
                ("op".to_string(), "=".into(), 1, 12),
                ("texte".to_string(), "ligne1\n  ligne2\n".into(), 1, 14),
                ("nl".to_string(), "\\n".into(), 4, 6),
                ("ident".to_string(), "ecrire".into(), 5, 1),
                ("op".to_string(), "(".into(), 5, 7),
                ("ident".to_string(), "t".into(), 5, 8),
                ("op".to_string(), ")".into(), 5, 9),
                ("fin_fichier".to_string(), String::new(), 5, 10),
            ]
        );
        // Retour à la ligne juste après l'ouverture ignoré.
        let j = jetons("\"\"\"\nabc\"\"\"");
        assert_eq!(j[0].genre, Genre::Texte("abc".into()));
        // Lignes vides et indentation minimale.
        let j = jetons("\"\"\"\n  a\n\n    b\n  \"\"\"");
        assert_eq!(j[0].genre, Genre::Texte("a\n\n  b\n".into()));
        // Variante à apostrophes.
        let j = jetons("'''\n  x\n  '''");
        assert_eq!(j[0].genre, Genre::Texte("x\n".into()));
        // Échappements dans un multi-lignes.
        let j = jetons("\"\"\"a\\u00e9\\nb\"\"\"");
        assert_eq!(j[0].genre, Genre::Texte("aé\nb".into()));
    }

    #[test]
    fn multi_lignes_non_ferme() {
        let e = erreur("variable t = \"\"\"abc");
        assert_eq!(e.message, "texte multi-lignes non fermé (il manque \"\"\")");
        assert_eq!((e.ligne, e.colonne), (1, 14));
    }

    #[test]
    fn commentaires() {
        // Or Python : commentaire bloc multi-lignes.
        let j = jetons("/* com\nmentaire */ ecrire(1)");
        assert_eq!(
            apercu(&j),
            vec![
                ("ident".to_string(), "ecrire".into(), 2, 13),
                ("op".to_string(), "(".into(), 2, 19),
                ("entier".to_string(), "1".into(), 2, 20),
                ("op".to_string(), ")".into(), 2, 21),
                ("fin_fichier".to_string(), String::new(), 2, 22),
            ]
        );
        // # et // jusqu'en fin de ligne.
        let j = jetons("# x\necrire(1) // y");
        assert!(matches!(&j[0].genre, Genre::Nl));
        assert!(matches!(&j[1].genre, Genre::Ident(_)));
        // Commentaire non fermé.
        let e = erreur("x = 1 /* pas fermé");
        assert_eq!(e.message, "commentaire /* non fermé");
        assert_eq!((e.ligne, e.colonne), (1, 7));
    }

    #[test]
    fn textes_formates() {
        // Or Python (quotes imbriquées + {} dans l'expression).
        let j = jetons("ecrire(f\"{dico['cle']} et {a{b}c}\")");
        assert_eq!(
            apercu(&j),
            vec![
                ("ident".to_string(), "ecrire".into(), 1, 1),
                ("op".to_string(), "(".into(), 1, 7),
                (
                    "ftexte".to_string(),
                    format!(
                        "{:?}",
                        vec![
                            PartieFTexte::Code {
                                code: "dico['cle']".into(),
                                ligne: 1,
                                colonne: 11
                            },
                            PartieFTexte::Texte(" et ".into()),
                            PartieFTexte::Code {
                                code: "a{b}c".into(),
                                ligne: 1,
                                colonne: 28
                            },
                        ]
                    ),
                    1,
                    8
                ),
                ("op".to_string(), ")".into(), 1, 35),
                ("fin_fichier".to_string(), String::new(), 1, 36),
            ]
        );
        // {{ }} littéraux + \u00e9.
        let j = jetons("variable t = f\"salut {nom} ! {{littéral}} \\u00e9\"");
        match &j[3].genre {
            Genre::TexteFormate(parties) => assert_eq!(
                parties,
                &vec![
                    PartieFTexte::Texte("salut ".into()),
                    PartieFTexte::Code {
                        code: "nom".into(),
                        ligne: 1,
                        colonne: 23
                    },
                    PartieFTexte::Texte(" ! {littéral} é".into()),
                ]
            ),
            autre => panic!("ftexte attendu, reçu {:?}", autre),
        }
        // f avec apostrophes.
        let j = jetons("f'a{b}c'");
        assert!(matches!(&j[0].genre, Genre::TexteFormate(_)));
    }

    #[test]
    fn textes_formates_erreurs() {
        // Ors Python.
        let e = erreur("ecrire(f\"bon");
        assert_eq!(e.message, "texte formaté non fermé");
        assert_eq!((e.ligne, e.colonne), (1, 8)); // colonne du f

        let e = erreur("ecrire(f\"bon\nx\")");
        assert_eq!(e.message, "texte formaté non fermé");
        assert_eq!((e.ligne, e.colonne), (1, 8));

        let e = erreur("ecrire(f\"bon { }\")");
        assert_eq!(e.message, "expression vide entre { } dans le texte formaté");
        assert_eq!((e.ligne, e.colonne), (1, 14));

        let e = erreur("ecrire(f\"bon }\")");
        assert_eq!(
            e.message,
            "'}' seul dans un texte formaté : écrivez '}}' pour un '}' littéral"
        );
        assert_eq!((e.ligne, e.colonne), (1, 14));

        let e = erreur("ecrire(f\"bon {x\n\")");
        assert_eq!(e.message, "'}' manquant dans le texte formaté");
        assert_eq!((e.ligne, e.colonne), (1, 14));

        let e = erreur("ecrire(f\"{{pas}} une {expr}}\")");
        assert_eq!(
            e.message,
            "'}' seul dans un texte formaté : écrivez '}}' pour un '}' littéral"
        );
        assert_eq!((e.ligne, e.colonne), (1, 28));

        // Échappement inconnu dans un ftexte.
        let e = erreur("ecrire(f\"a\\q\")");
        assert!(e.message.starts_with("échappement inconnu '\\q'"));
        assert_eq!((e.ligne, e.colonne), (1, 11));
    }

    #[test]
    fn positions_et_fin_de_fichier() {
        let j = jetons("a\n  b  \n");
        // nl en fin de ligne 2 : colonne = position du \n (3 après les 2 espaces… non : «   b  » → \n en colonne 6)
        let nls: Vec<_> = j.iter().filter(|x| x.genre == Genre::Nl).collect();
        assert_eq!((nls[0].ligne, nls[0].colonne), (1, 2));
        assert_eq!((nls[1].ligne, nls[1].colonne), (2, 6));
        let dernier = j.last().unwrap();
        assert_eq!(dernier.genre, Genre::FinDeFichier);
        assert_eq!((dernier.ligne, dernier.colonne), (3, 1));
    }

    #[test]
    fn fichier_dans_les_erreurs() {
        let e = lexer_dans("x = $", "programme.nck").unwrap_err();
        assert_eq!(e.fichier, "programme.nck");
    }
}

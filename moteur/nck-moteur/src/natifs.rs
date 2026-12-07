//! Modèle d'exécution et fonctions natives — **paquet P3, voir `moteur/PLAN.md`**.
//!
//! Portage de `nck/natifs.py` : représentation des valeurs ([`Valeur`]), classes
//! et objets ([`ClasseNck`], [`ObjetNck`]), énumérations, modules, égalité NCK
//! ([`egal_nck`]), affichage ([`vers_texte`]) et, plus loin dans ce fichier, les
//! 80 fonctions natives.
//!
//! Deux pièges signalés par le plan (§ P3) sont résolus ici, sans crate externe :
//!
//! 1. **Entiers illimités.** L'`int` de Python est arbitrairement grand ;
//!    [`BigInt`] est un entier en signe et magnitude (limbes `u32`, du poids
//!    faible au poids fort) avec addition, soustraction, multiplication,
//!    division et modulo — sémantique de Python, pas celle de Rust :
//!    `-7 // 2` vaut `-4` et `-7 % 2` vaut `1`.
//! 2. **Dictionnaires ordonnés.** Le `dict` conserve l'ordre d'insertion ;
//!    [`OrdMap`] est un vecteur de paires plus un index de hachage.
//!
//! La partie *vérification* des natives (table `NATIFS`, vérificateurs `_v_*`)
//! vit dans [`crate::verificateur`] : le vérificateur de P2 en dépend. Ce module
//! apporte la partie *exécution*.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::arbre::{DeclFonction, FonctionAnonyme};
use crate::erreurs::ErreurNck;
use crate::interpreteur::Env;
use crate::types_nck::Type;

/// Limbe de 2^32 : la plus grande unité manipulable sans `u128`.
const LIMBE_MAX: u64 = u32::MAX as u64;

// ===================================================================== entiers

/// Entier arbitrairement grand, en signe et magnitude.
///
/// `chiffres` est la grandeur en limbres `u32`, **du poids faible au poids
/// fort**, sans zéro de tête : la liste vide vaut `0` (et `positif` est alors
/// `true`). Le signe est séparé pour que la comparaison et l'arithmétique
/// restent simples.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigInt {
    positif: bool,
    chiffres: Vec<u32>,
}

impl BigInt {
    /// `0`.
    pub fn nul() -> BigInt {
        BigInt { positif: true, chiffres: Vec::new() }
    }

    /// Normalise : retire les zéros de tête et interdit le signe négatif pour 0.
    fn brut(chiffres: Vec<u32>, positif: bool) -> BigInt {
        let mut chiffres = chiffres;
        while chiffres.last() == Some(&0) {
            chiffres.pop();
        }
        if chiffres.is_empty() {
            return BigInt::nul();
        }
        BigInt { positif, chiffres }
    }

    /// `BigInt::de_i64(valeur)`.
    pub fn de_i64(valeur: i64) -> BigInt {
        // `unsigned_abs` tient dans un `u64` (y compris pour `i64::MIN`).
        BigInt::de_u64(valeur.unsigned_abs()).avec_signe(valeur >= 0)
    }

    /// Même grandeur, avec le signe demandé (0 reste positif).
    fn avec_signe(self, positif: bool) -> BigInt {
        if self.est_nul() {
            return BigInt::nul();
        }
        BigInt { positif, chiffres: self.chiffres }
    }

    /// `BigInt::de_u64(valeur)`.
    pub fn de_u64(valeur: u64) -> BigInt {
        let mut chiffres = Vec::new();
        let mut reste = valeur;
        while reste > 0 {
            chiffres.push((reste & LIMBE_MAX) as u32);
            reste >>= 32;
        }
        BigInt::brut(chiffres, true)
    }

    /// Décode un décimal signé. `None` si le texte n'est pas un entier
    /// (le lexer NCK a déjà filtré, mais `entier("…")` passe par ici).
    pub fn de_texte(texte: &str) -> Option<BigInt> {
        let (positif, corps) = match texte.strip_prefix('-') {
            Some(reste) => (false, reste),
            None => (true, texte.strip_prefix('+').unwrap_or(texte)),
        };
        if corps.is_empty() || !corps.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        // On parcourt le texte de la droite vers la gauche, bloc de 9 chiffres
        // après l'autre : chaque bloc est déjà plus significatif que les
        // précédents, donc on l'ajoute pondéré par 10^(9 × rang).
        const DIX_PUISSANCE_NEUF: u64 = 1_000_000_000;
        let mut valeur = BigInt::nul();
        let mut facteur = BigInt::de_u64(1);
        let octets = corps.as_bytes();
        let mut fin = octets.len();
        while fin > 0 {
            let debut = fin.saturating_sub(9);
            let bloc: u64 = std::str::from_utf8(&octets[debut..fin])
                .expect("ASCII vérifié")
                .parse()
                .expect("chiffres vérifiés");
            valeur = valeur.additioner(&BigInt::de_u64(bloc).multiplier(&facteur));
            facteur = facteur.multiplier(&BigInt::de_u64(DIX_PUISSANCE_NEUF));
            fin = debut;
        }
        Some(BigInt::brut(valeur.chiffres, positif))
    }

    pub fn est_nul(&self) -> bool {
        self.chiffres.is_empty()
    }

    /// `-1`, `0` ou `1`.
    pub fn signe(&self) -> i32 {
        if self.est_nul() {
            0
        } else if self.positif {
            1
        } else {
            -1
        }
    }

    /// Comparaison signée.
    ///
    /// Les six cas (signe de gauche × signe de droite) sont écrits séparément :
    /// partager les bras « zéro » faisait passer `-5` contre `0` pour supérieur,
    /// et `0` contre `-5` pour inférieur.
    pub fn compare(&self, autre: &BigInt) -> Ordering {
        match (self.signe(), autre.signe()) {
            (0, 0) => Ordering::Equal,
            // Zéro : inférieur aux positifs, supérieur aux négatifs.
            (0, 1) => Ordering::Less,
            (0, -1) => Ordering::Greater,
            (1, 0) => Ordering::Greater,
            (-1, 0) => Ordering::Less,
            // Même signe : la grandeur suffit, en inversant pour les négatifs.
            (1, 1) => cmp_grandeurs(&self.chiffres, &autre.chiffres),
            (-1, -1) => cmp_grandeurs(&autre.chiffres, &self.chiffres),
            (1, _) => Ordering::Greater,
            _ => Ordering::Less,
        }
    }

    pub fn additioner(&self, autre: &BigInt) -> BigInt {
        if self.est_nul() {
            return autre.clone();
        }
        if autre.est_nul() {
            return self.clone();
        }
        if self.positif == autre.positif {
            return BigInt::brut(ajouter(&self.chiffres, &autre.chiffres), self.positif);
        }
        match cmp_grandeurs(&self.chiffres, &autre.chiffres) {
            Ordering::Equal => BigInt::nul(),
            Ordering::Greater => {
                BigInt::brut(soustraire(&self.chiffres, &autre.chiffres), self.positif)
            }
            Ordering::Less => {
                BigInt::brut(soustraire(&autre.chiffres, &self.chiffres), !self.positif)
            }
        }
    }

    pub fn soustraire(&self, autre: &BigInt) -> BigInt {
        self.additioner(&autre.negatif())
    }

    pub fn negatif(&self) -> BigInt {
        if self.est_nul() {
            return BigInt::nul();
        }
        BigInt { positif: !self.positif, chiffres: self.chiffres.clone() }
    }

    pub fn multiplier(&self, autre: &BigInt) -> BigInt {
        if self.est_nul() || autre.est_nul() {
            return BigInt::nul();
        }
        BigInt::brut(multiplier(&self.chiffres, &autre.chiffres), self.positif == autre.positif)
    }

    /// Division **euclidienne** (`//` de Python) : le quotient tend vers moins
    /// l'infini, donc `-7 // 2` vaut `-4` et `7 // -2` vaut aussi `-4`.
    pub fn diviser(&self, autre: &BigInt) -> BigInt {
        let (quotient, _) = self.divmod(autre);
        quotient
    }

    /// Modulo de Python (`%`) : le signe suit celui du **diviseur**, donc
    /// `-7 % 2` vaut `1` et `7 % -2` vaut `-1`.
    pub fn modulo(&self, autre: &BigInt) -> BigInt {
        let (_, reste) = self.divmod(autre);
        reste
    }

    /// `(quotient euclidien, reste au signe du diviseur)`.
    ///
    /// Panique si `autre` est nul : la division par zéro est une erreur NCK,
    /// décidée par l'appelant (message et position), pas ici.
    fn divmod(&self, autre: &BigInt) -> (BigInt, BigInt) {
        assert!(!autre.est_nul(), "divmod : diviseur nul");
        if self.est_nul() {
            return (BigInt::nul(), BigInt::nul());
        }
        let (tronque, reste) = division_binaire(&self.chiffres, &autre.chiffres);
        let memes_signes = self.positif == autre.positif;
        // Quotient exact négatif et reste non nul : le plancher est un cran
        // sous la division tronquée.
        let quotient = if memes_signes || reste.is_empty() {
            tronque
        } else {
            ajouter(&tronque, &[1])
        };
        let quotient = BigInt::brut(quotient, memes_signes);
        // reste = self - quotient × autre : signe du diviseur, par Euclideanité.
        let produit = quotient.multiplier(autre);
        (quotient, self.soustraire(&produit))
    }

    /// Décalage binaire à gauche (`× 2^places`).
    pub fn decaler(&self, places: usize) -> BigInt {
        if self.est_nul() || places == 0 {
            return self.clone();
        }
        let limbres = places / 32;
        let reste = places % 32;
        let mut chiffres = vec![0u32; limbres];
        if reste == 0 {
            chiffres.extend_from_slice(&self.chiffres);
        } else {
            let haut = reste as u64;
            let bas = 64 - haut;
            let mut portés = Vec::with_capacity(self.chiffres.len() + 1);
            for (i, limbre) in self.chiffres.iter().enumerate() {
                let valeur = (*limbre as u64) << haut;
                let bas_courant = if i + 1 < self.chiffres.len() {
                    (self.chiffres[i + 1] as u64) >> bas
                } else {
                    0
                };
                portés.push((valeur | bas_courant) as u32);
            }
            chiffres.extend(portés);
        }
        BigInt::brut(chiffres, self.positif)
    }

    /// Décimal signé, sans séparateur de milliers.
    pub fn vers_texte(&self) -> String {
        if self.est_nul() {
            return "0".to_string();
        }
        let mut blocs: Vec<u32> = Vec::new();
        let mut courant = self.chiffres.clone();
        while !courant.is_empty() {
            let (quotient, reste) = diviser_par_limbe(&courant, 1_000_000_000);
            blocs.push(reste);
            courant = quotient;
        }
        let mut corps = blocs.pop().expect("au moins un bloc").to_string();
        while let Some(bloc) = blocs.pop() {
            corps.push_str(&format!("{bloc:09}"));
        }
        if self.positif {
            corps
        } else {
            format!("-{corps}")
        }
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.vers_texte())
    }
}

impl From<i64> for BigInt {
    fn from(valeur: i64) -> BigInt {
        BigInt::de_i64(valeur)
    }
}

impl From<u32> for BigInt {
    fn from(valeur: u32) -> BigInt {
        BigInt::de_u64(valeur as u64)
    }
}

/// Comparaison de deux grandeurs (sans signe).
fn cmp_grandeurs(a: &[u32], b: &[u32]) -> Ordering {
    match a.len().cmp(&b.len()) {
        Ordering::Equal => {}
        autre => return autre,
    }
    for (x, y) in a.iter().rev().zip(b.iter().rev()) {
        match x.cmp(y) {
            Ordering::Equal => {}
            autre => return autre,
        }
    }
    Ordering::Equal
}

/// `a + b` sur des grandeurs.
fn ajouter(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, court) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut sortie = Vec::with_capacity(long.len() + 1);
    let mut retenue = 0u64;
    for (i, limbre) in long.iter().enumerate() {
        let autre = court.get(i).copied().unwrap_or(0);
        let total = *limbre as u64 + autre as u64 + retenue;
        sortie.push((total & LIMBE_MAX) as u32);
        retenue = total >> 32;
    }
    if retenue > 0 {
        sortie.push(retenue as u32);
    }
    sortie
}

/// `a - b` sur des grandeurs, avec `|a| >= |b|`.
fn soustraire(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut sortie = Vec::with_capacity(a.len());
    let mut emprunt = 0u64;
    for (i, limbre) in a.iter().enumerate() {
        let autre = b.get(i).copied().unwrap_or(0);
        let mut difference = (*limbre as u64).wrapping_sub(autre as u64).wrapping_sub(emprunt);
        emprunt = if difference >> 32 != 0 { 1 } else { 0 };
        difference &= LIMBE_MAX;
        sortie.push(difference as u32);
    }
    while sortie.last() == Some(&0) {
        sortie.pop();
    }
    sortie
}

/// `a × b` sur des grandeurs.
fn multiplier(a: &[u32], b: &[u32]) -> Vec<u32> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut accumulateur = vec![0u64; a.len() + b.len()];
    for (i, x) in a.iter().enumerate() {
        let mut retenue = 0u64;
        for (j, y) in b.iter().enumerate() {
            let total = accumulateur[i + j] + (*x as u64) * (*y as u64) + retenue;
            accumulateur[i + j] = total & LIMBE_MAX;
            retenue = total >> 32;
        }
        let mut k = i + b.len();
        while retenue > 0 {
            let total = accumulateur[k] + retenue;
            accumulateur[k] = total & LIMBE_MAX;
            retenue = total >> 32;
            k += 1;
        }
    }
    let mut chiffres: Vec<u32> = accumulateur.iter().map(|v| *v as u32).collect();
    while chiffres.last() == Some(&0) {
        chiffres.pop();
    }
    chiffres
}

/// Division par un diviseur tenant sur un limbe : `(quotient, reste)`.
fn diviser_par_limbe(a: &[u32], diviseur: u32) -> (Vec<u32>, u32) {
    let diviseur = diviseur as u64;
    let mut quotient = vec![0u32; a.len()];
    let mut reste = 0u64;
    for i in (0..a.len()).rev() {
        let courant = (reste << 32) | a[i] as u64;
        quotient[i] = (courant / diviseur) as u32;
        reste = courant % diviseur;
    }
    while quotient.last() == Some(&0) {
        quotient.pop();
    }
    (quotient, reste as u32)
}

/// Division binaire posée de deux grandeurs (`diviseur` non nul).
///
/// Décalage et soustraction, bit à bit : simple, exact, et largement suffisant
/// pour les entiers qu'un programme NCK manipule.
fn division_binaire(a: &[u32], diviseur: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if cmp_grandeurs(a, diviseur) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    let mut quotient = vec![0u32; a.len()];
    let mut reste: Vec<u32> = Vec::new();
    for position in (0..a.len() * 32).rev() {
        // reste = reste × 2 + bit de `a`.
        let mut retenue = 0u32;
        for limbre in reste.iter_mut() {
            let portee = *limbre >> 31;
            *limbre = (*limbre << 1) | retenue;
            retenue = portee;
        }
        if retenue > 0 {
            reste.push(retenue);
        }
        if reste.is_empty() {
            reste.push(0);
        }
        let bit = (a[position / 32] >> (position % 32)) & 1;
        reste[0] |= bit;
        if cmp_grandeurs(&reste, diviseur) != Ordering::Less {
            reste = soustraire(&reste, diviseur);
            quotient[position / 32] |= 1u32 << (position % 32);
        }
    }
    while quotient.last() == Some(&0) {
        quotient.pop();
    }
    while reste.last() == Some(&0) {
        reste.pop();
    }
    (quotient, reste)
}

/// Égalité exacte entre un entier et un réel.
///
/// Python compare sans perte de précision : `1 == 1.0` est vrai, mais
/// `2^53 + 1 == float(2^53 + 1)` est **faux**. On reproduit la comparaison en
/// décomposant le `f64` en mantisse et exposant, puis en décalant l'entier :
/// aucune approximation.
fn egal_entier_reel(entier: &BigInt, reel: f64) -> bool {
    if !reel.is_finite() {
        return false;
    }
    let bits = reel.to_bits();
    let mantisse_bits = bits & ((1u64 << 52) - 1);
    let expose = ((bits >> 52) & 0x7FF) as i64;
    let (mantisse, exposant) = if expose == 0 {
        (mantisse_bits, -1074i64) // dénormalisé (jamais produit par NCK, mais exact)
    } else {
        (mantisse_bits | (1u64 << 52), expose - 1075)
    };
    let mantisse = BigInt::de_u64(mantisse);
    if exposant >= 0 {
        // Le réel est un entier : mantisse × 2^exposant.
        entier.compare(&mantisse.decaler(exposant as usize)) == Ordering::Equal
    } else {
        // Le réel est mantisse / 2^|exposant| : entier × 2^|exposant| = mantisse.
        entier
            .decaler((-exposant) as usize)
            .compare(&mantisse)
            == Ordering::Equal
    }
}

// ===================================================================== réels

/// `repr(valeur)` de Python pour un `float`.
///
/// Rust écrit `2` là où Python écrit `2.0`, et `100000000000000000000` là où
/// Python écrit `1e+20`. On reprend la règle de CPython : notation exponentielle
/// dès que le point décimal tombe à la position `-4` ou avant, ou après la
/// position `16` ; sinon notation positionnelle, avec au moins un chiffre après
/// la virgule.
pub fn repr_reel(valeur: f64) -> String {
    if valeur.is_nan() {
        return "NaN".to_string();
    }
    if valeur.is_infinite() {
        return if valeur > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    if valeur == 0.0 {
        return if valeur.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() };
    }
    let signe = if valeur.is_sign_negative() { "-" } else { "" };
    // `{:e}` donne la plus courte forme qui repasse à la même valeur.
    let court = format!("{:e}", valeur.abs());
    let (mantisse, exposant) = court.split_once('e').expect("`{:e}` produit un exposant");
    let exponent: i32 = exposant.parse().expect("exposant numérique");
    let chiffres: String = mantisse.chars().filter(|c| *c != '.').collect();
    // Position du point décimal, comme dans CPython : valeur = 0.chiffres × 10^decpt.
    let decpt = exponent + 1;
    if decpt <= -4 || decpt > 16 {
        let premier = chiffres.chars().next().expect("mantisse non vide");
        let mut corps = premier.to_string();
        if chiffres.len() > 1 {
            corps.push('.');
            corps.push_str(&chiffres[1..]);
        }
        let exposition = decpt - 1;
        let (signe_exp, valeur_exp) = if exposition < 0 { ('-', -exposition) } else { ('+', exposition) };
        return format!("{signe}{corps}e{signe_exp}{valeur_exp:02}");
    }
    if decpt <= 0 {
        return format!("{signe}0.{}{chiffres}", "0".repeat((-decpt) as usize));
    }
    if decpt as usize >= chiffres.len() {
        let zeros = "0".repeat(decpt as usize - chiffres.len());
        return format!("{signe}{chiffres}{zeros}.0");
    }
    format!("{signe}{}.{}", &chiffres[..decpt as usize], &chiffres[decpt as usize..])
}

// ======================================================= dictionnaires

/// Dictionnaire ordonné : le `dict` de Python conserve l'ordre d'insertion.
///
/// Un index (`clé canonique` → position) sert à la recherche, le vecteur fait
/// foi pour l'ordre. Remplacer une clé existante garde sa position, comme en
/// Python.
#[derive(Clone, Debug, Default)]
pub struct OrdMap {
    entrees: Vec<(Valeur, Valeur)>,
    index: HashMap<String, usize>,
}

impl OrdMap {
    pub fn nouveau() -> OrdMap {
        OrdMap::default()
    }

    pub fn est_vide(&self) -> bool {
        self.entrees.is_empty()
    }

    pub fn longueur(&self) -> usize {
        self.entrees.len()
    }

    /// `dico[cle]` — `None` si la clé est absente **ou non hachable**.
    pub fn obtenir(&self, cle: &Valeur) -> Option<&Valeur> {
        let position = self.index.get(&cle_canonique(cle)?)?;
        self.entrees.get(*position).map(|(_, valeur)| valeur)
    }

    /// `dico.get(cle, defaut)`.
    pub fn obtenir_ou(&self, cle: &Valeur, defaut: Valeur) -> Valeur {
        self.obtenir(cle).cloned().unwrap_or(defaut)
    }

    pub fn contient(&self, cle: &Valeur) -> bool {
        self.obtenir(cle).is_some()
    }

    /// `dico[cle] = valeur`.
    pub fn mettre(&mut self, cle: Valeur, valeur: Valeur) {
        let Some(cle_cle) = cle_canonique(&cle) else { return };
        match self.index.get(&cle_cle).copied() {
            Some(position) => self.entrees[position].1 = valeur,
            None => {
                self.index.insert(cle_cle, self.entrees.len());
                self.entrees.push((cle, valeur));
            }
        }
    }

    /// `del dico[cle]` — `None` si la clé est absente (Python lève `KeyError`).
    pub fn retirer(&mut self, cle: &Valeur) -> Option<Valeur> {
        let cle_cle = cle_canonique(cle)?;
        let position = self.index.remove(&cle_cle)?;
        let (_, valeur) = self.entrees.remove(position);
        for index in self.index.values_mut() {
            if *index > position {
                *index -= 1;
            }
        }
        Some(valeur)
    }

    /// Itération en ordre d'insertion.
    pub fn iter(&self) -> std::slice::Iter<'_, (Valeur, Valeur)> {
        self.entrees.iter()
    }

    pub fn cles(&self) -> Vec<Valeur> {
        self.entrees.iter().map(|(cle, _)| cle.clone()).collect()
    }

    pub fn valeurs(&self) -> Vec<Valeur> {
        self.entrees.iter().map(|(_, valeur)| valeur.clone()).collect()
    }

    /// `dict(a)` puis `a.update(b)` — le `fusionner` de natifs.py.
    pub fn fusionner(&self, autre: &OrdMap) -> OrdMap {
        let mut sortie = self.clone();
        for (cle, valeur) in autre.iter() {
            sortie.mettre(cle.clone(), valeur.clone());
        }
        sortie
    }
}

/// Clé de hachage d'une valeur utilisée comme clé de dictionnaire.
///
/// Seules les formes hachables en Python ont une clé : `nul`, `booleen`,
/// `entier`, `reel`, `texte` et valeurs d'énumération. Le préfixe sépare les
/// types, sinon `1` et `"1"` se confondraient.
pub fn cle_canonique(valeur: &Valeur) -> Option<String> {
    let corps = match valeur {
        Valeur::Nul => "n".to_string(),
        Valeur::Booleen(b) => format!("b{}", *b as u8),
        Valeur::Entier(n) => format!("i{n}"),
        Valeur::Reel(r) => format!("r{}", repr_reel(*r)),
        Valeur::Texte(t) => format!("s{t}"),
        Valeur::ValeurEnum(v) => format!("e{}.{},", v.nom_enum, v.nom),
        _ => return None,
    };
    Some(corps)
}

// ================================================================== valeurs

/// Une valeur NCK à l'exécution.
///
/// Les formes mutables (listes, dicos, objets) sont derrière `Rc<RefCell<…>>` :
/// `ajouter(l, x)` modifie la liste en place, comme en Python.
#[derive(Clone, Debug)]
pub enum Valeur {
    Nul,
    Booleen(bool),
    Entier(BigInt),
    Reel(f64),
    Texte(String),
    Liste(Rc<RefCell<Vec<Valeur>>>),
    Dico(Rc<RefCell<OrdMap>>),
    Objet(Rc<ObjetNck>),
    Classe(Rc<ClasseNck>),
    ValeurEnum(Rc<ValeurEnum>),
    Enumeration(Rc<EnumNck>),
    Parent(Rc<ParentNck>),
    Module(Rc<ModuleNck>),
    Fonction(Rc<FonctionNck>),
}

impl Valeur {
    pub fn liste(elements: Vec<Valeur>) -> Valeur {
        Valeur::Liste(Rc::new(RefCell::new(elements)))
    }

    pub fn dico(entrees: Vec<(Valeur, Valeur)>) -> Valeur {
        let mut map = OrdMap::nouveau();
        for (cle, valeur) in entrees {
            map.mettre(cle, valeur);
        }
        Valeur::Dico(Rc::new(RefCell::new(map)))
    }

    pub fn texte(valeur: impl Into<String>) -> Valeur {
        Valeur::Texte(valeur.into())
    }

    pub fn entier(valeur: i64) -> Valeur {
        Valeur::Entier(BigInt::de_i64(valeur))
    }

    pub fn booleen(valeur: bool) -> Valeur {
        Valeur::Booleen(valeur)
    }

    /// `nom_type_valeur(v)`.
    pub fn nom_type(&self) -> String {
        nom_type_valeur(self)
    }

    /// Vrai pour `entier` et `reel`, **pas** pour `booleen`.
    pub fn est_numerique(&self) -> bool {
        matches!(self, Valeur::Entier(_) | Valeur::Reel(_))
    }

    pub fn est_liste(&self) -> bool {
        matches!(self, Valeur::Liste(_))
    }

    pub fn est_dico(&self) -> bool {
        matches!(self, Valeur::Dico(_))
    }

    /// Vérité d'une valeur dans un `si` ou après une méthode `egal`.
    ///
    /// Le vérificateur de P2 impose un `booleen` dans les conditions : une autre
    /// forme ne peut donc pas arrive ici, et `false` est le repli sûr.
    pub fn est_vraie(&self) -> bool {
        matches!(self, Valeur::Booleen(true))
    }
}

/// `nom_type_valeur(v)` (natifs.py).
pub fn nom_type_valeur(valeur: &Valeur) -> String {
    match valeur {
        Valeur::Nul => "nul".to_string(),
        Valeur::Booleen(_) => "booleen".to_string(),
        Valeur::Entier(_) => "entier".to_string(),
        Valeur::Reel(_) => "reel".to_string(),
        Valeur::Texte(_) => "texte".to_string(),
        Valeur::Liste(_) => "liste".to_string(),
        Valeur::Dico(_) => "dico".to_string(),
        Valeur::Fonction(_) => "fonction".to_string(),
        Valeur::Objet(o) => o.classe.nom.clone(),
        Valeur::Classe(_) => "classe".to_string(),
        Valeur::ValeurEnum(v) => v.nom_enum.clone(),
        Valeur::Enumeration(_) => "enumeration".to_string(),
        Valeur::Module(_) => "module".to_string(),
        // Python tombe ici sur `type(v).__name__` : le proxy `parent` n'a pas de
        // nom de type NCK.
        Valeur::Parent(_) => "ParentNck".to_string(),
    }
}

// ================================================================= runtime

/// Corps d'une fonction : ce que l'interpréteur sait invoquer.
#[derive(Clone)]
pub enum Corps {
    /// Fonction native de la table `NATIFS`.
    Native(&'static str),
    /// Fonction ou méthode déclarée par l'utilisateur.
    Decl(Rc<DeclFonction>),
    /// Fonction anonyme (`fonction(x): x * 2`).
    Anonyme(Rc<FonctionAnonyme>),
    /// Méthode liée à un objet (`o.decrire`) : la recherche se fait dans la
    /// classe de l'objet (dispatch dynamique).
    Liee { objet: Rc<ObjetNck>, nom: String },
    /// **P3** — méthode du **parent** liée à l'objet (`parent.decrire()` dans
    /// une méthode redéfinie) : Python capture la fonction du parent
    /// (`lambda *args: meth(obj, *args)`), d'où ce variant — chercher dans la
    /// classe de l'objet relancerait la méthode dérivée à l'infini.
    Heritee { methode: Rc<FonctionNck>, objet: Rc<ObjetNck> },
    /// Pas de corps : méthode abstraite, ou emplacement vide.
    Vide,
    /// **P3** — fonction ou méthode *utilisée* par l'interpréteur : la
    /// déclaration AST **et** la portée de définition (Python : la fermeture
    /// `appeler` capturée par `fabrique_fonction`).
    User(Rc<crate::interpreteur::FonctionUser>),
}

impl fmt::Debug for Corps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Corps::Native(nom) => write!(f, "Native({nom})"),
            Corps::Decl(d) => write!(f, "Decl({})", d.nom),
            Corps::Anonyme(_) => write!(f, "Anonyme"),
            Corps::Liee { objet, .. } => write!(f, "Liee({})", objet.classe.nom),
            Corps::Heritee { objet, methode } => {
                write!(f, "Heritee({}.{})", objet.classe.nom, methode.nom)
            }
            Corps::Vide => write!(f, "Vide"),
            Corps::User(fu) => write!(f, "User({})", fu.decl.nom),
        }
    }
}

/// `FonctionNck` (natifs.py) : fonction ou méthode appelable.
pub struct FonctionNck {
    pub nom: String,
    /// Nombre maximum d'arguments (`-1` : nombre variable).
    pub arite: i32,
    /// Nombre minimum d'arguments.
    pub arite_min: i32,
    pub corps: Corps,
}

impl fmt::Debug for FonctionNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FonctionNck({})",
            if self.arite < 0 { format!("{}(…)", self.nom) } else { format!("{}({})", self.nom, self.arite) }
        )
    }
}

/// **P3** — Valeur par défaut d'un champ de classe, évaluée **à la création**
/// (Python : `classe.defauts[nom]` est une fermeture `() -> valeur` capturée
/// dans l'environnement où la classe est déclarée).
pub struct DefautChamp {
    /// Expression du défaut (`= valeur`), évaluée à chaque construction.
    pub expr: crate::arbre::Expr,
    /// Portée de déclaration de la classe (la fermeture Python capture `env`).
    pub env: Rc<RefCell<Env>>,
}

impl fmt::Debug for DefautChamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DefautChamp(…)")
    }
}

/// `ClasseNck` (natifs.py) : classe définie par l'utilisateur.
pub struct ClasseNck {
    pub nom: String,
    /// Noms des classes parentes (ordre de `TypeClasse::ancetres`).
    pub ancetres: Vec<String>,
    /// Noms des champs, dans l'ordre de déclaration.
    pub champs: Vec<String>,
    pub types_champs: HashMap<String, Type>,
    /// Valeur par défaut des champs écrits avec `= valeur` — **fermetures**
    /// évaluées à la construction (voir [`DefautChamp`]).
    pub defauts: HashMap<String, Rc<DefautChamp>>,
    pub methodes: HashMap<String, Rc<FonctionNck>>,
    pub statiques: HashMap<String, Rc<FonctionNck>>,
    pub constantes: HashMap<String, Valeur>,
    pub abstraites: Vec<String>,
    pub parent: Option<Rc<ClasseNck>>,
}

impl fmt::Debug for ClasseNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClasseNck({})", self.nom)
    }
}

impl ClasseNck {
    /// `classe.est(nom)` : la classe porte ce nom, ou en hérite.
    pub fn est(&self, nom: &str) -> bool {
        self.nom == nom || self.ancetres.iter().any(|a| a == nom)
    }
}

/// `ObjetNck` (natifs.py) : instance d'une classe.
///
/// Les champs vivent dans un [`OrdMap`] **partagé** : en NCK, un objet est une
/// référence mutable (`soi.age += annees` modifie l'objet vu partout), comme le
/// `dict` Python — d'où le `RefCell`.
pub struct ObjetNck {
    pub classe: Rc<ClasseNck>,
    /// Champs, dans l'ordre d'insertion — l'affichage en dépend.
    pub champs: Rc<RefCell<OrdMap>>,
}

impl ObjetNck {
    /// Un objet neuf et vide.
    pub fn nouveau(classe: Rc<ClasseNck>) -> Rc<ObjetNck> {
        Rc::new(ObjetNck {
            classe,
            champs: Rc::new(RefCell::new(OrdMap::nouveau())),
        })
    }
}

impl fmt::Debug for ObjetNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjetNck({})", self.classe.nom)
    }
}

/// `ValeurEnum` (natifs.py) : une valeur d'énumération, unique par valeur.
pub struct ValeurEnum {
    pub nom_enum: String,
    pub nom: String,
    pub indice: usize,
}

impl fmt::Debug for ValeurEnum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ValeurEnum({}.{})", self.nom_enum, self.nom)
    }
}

/// `EnumNck` (natifs.py) : l'énumération elle-même (`Couleur`).
pub struct EnumNck {
    pub nom: String,
    pub valeurs: Vec<Rc<ValeurEnum>>,
}

impl fmt::Debug for EnumNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EnumNck({})", self.nom)
    }
}

impl EnumNck {
    pub fn nouvelle(nom: &str, noms: &[String]) -> EnumNck {
        // `nom_enum` porte le nom de **l'énumération** (Python : `ValeurEnum.enum`),
        // pas celui de la valeur : `nom_type_valeur`, `vers_texte` et la
        // comparaison des énumérations en dépendent.
        let enumeration = nom.to_string();
        EnumNck {
            nom: nom.to_string(),
            valeurs: noms
                .iter()
                .enumerate()
                .map(|(indice, valeur)| {
                    Rc::new(ValeurEnum {
                        nom_enum: enumeration.clone(),
                        nom: valeur.clone(),
                        indice,
                    })
                })
                .collect(),
        }
    }
}

/// `ParentNck` (natifs.py) : proxy `parent` dans une méthode.
pub struct ParentNck {
    pub objet: Rc<ObjetNck>,
    pub classe: Rc<ClasseNck>,
}

impl fmt::Debug for ParentNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ParentNck({})", self.classe.nom)
    }
}

/// `ModuleNck` (natifs.py) : module importé.
pub struct ModuleNck {
    pub nom: String,
    pub env: Rc<RefCell<Env>>,
}

impl fmt::Debug for ModuleNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ModuleNck({})", self.nom)
    }
}

/// Opérations qu'un objet délègue à une méthode spéciale.
///
/// Miroir de `OPERATEURS_CLASSE` (natifs.py) : les comparaisons d'objets passent
/// par `inferieur` et `egal`.
pub const OPERATEURS_CLASSE: [(&str, &str); 11] = [
    ("+", "plus"),
    ("-", "moins"),
    ("*", "fois"),
    ("/", "divise"),
    ("%", "modulo"),
    ("==", "egal"),
    ("!=", "egal"),
    ("<", "inferieur"),
    (">", "inferieur"),
    ("<=", "inferieur"),
    (">=", "inferieur"),
];

/// Ce dont le modèle d'exécution a besoin pour invoquer du code NCK.
///
/// `vers_texte`, `egal_nck` et les natives d'ordre supérieur (`appliquer`,
/// `trouver`…) appellent des méthodes ou des fonctions passées en argument.
/// Plutôt que de dépendre de l'interpréteur, on passe par ce trait, dont
/// [`crate::interpreteur::Interpreteur`] est le seul implémenteur.
pub trait ExecutionNck {
    /// `methode(objet, …args)` : la méthode reçoit l'objet en premier argument.
    ///
    /// L'objet passe par `Rc` : l'interpréteur a besoin du comptage partagé
    /// pour lier `soi` et vérifier l'appartenance à la classe (un objet d'une
    /// sous-classe hérite des méthodes, mais l'objet reste lui-même).
    fn appeler_methode(
        &self,
        objet: &Rc<ObjetNck>,
        methode: &str,
        args: &[Valeur],
    ) -> Result<Valeur, ErreurNck>;

    /// `_appeler(fonction, …args)` : appel d'une valeur-fonction (déclarée,
    /// anonyme, native ou liée à un objet).
    fn appeler_valeur(
        &self,
        fonction: &Valeur,
        args: &[Valeur],
    ) -> Result<Valeur, ErreurNck>;
}

/// `egal_nck(a, b)` : `vrai == 1` est **faux** (contrairement à Python), le
/// reste suit Python.
pub fn egal_nck(a: &Valeur, b: &Valeur, ex: &dyn ExecutionNck) -> Result<bool, ErreurNck> {
    // Un booléen n'est égal qu'à un booléen : `vrai == 1` est faux en NCK.
    if matches!(a, Valeur::Booleen(_)) != matches!(b, Valeur::Booleen(_)) {
        return Ok(false);
    }
    match (a, b) {
        (Valeur::Booleen(x), Valeur::Booleen(y)) => Ok(x == y),
        (Valeur::Objet(x), _) | (_, Valeur::Objet(x)) => {
            let (gauche, droite) = if matches!(a, Valeur::Objet(_)) { (x, b) } else { (x, a) };
            match gauche.classe.methodes.get("egal") {
                Some(_) => {
                    let resultat = ex.appeler_methode(gauche, "egal", &[droite.clone()])?;
                    Ok(match resultat {
                        Valeur::Booleen(b) => b,
                        autre => autre.est_vraie(),
                    })
                }
                // Sans méthode `egal` : identité (Python : `self is autre`).
                None => Ok(matches!((a, b), (Valeur::Objet(x), Valeur::Objet(y)) if Rc::ptr_eq(x, y))),
            }
        }
        (Valeur::Entier(x), Valeur::Entier(y)) => Ok(x == y),
        (Valeur::Reel(x), Valeur::Reel(y)) => Ok(x == y),
        (Valeur::Entier(x), Valeur::Reel(y)) => Ok(egal_entier_reel(x, *y)),
        (Valeur::Reel(x), Valeur::Entier(y)) => Ok(egal_entier_reel(y, *x)),
        (Valeur::Texte(x), Valeur::Texte(y)) => Ok(x == y),
        (Valeur::Nul, Valeur::Nul) => Ok(true),
        (Valeur::ValeurEnum(x), Valeur::ValeurEnum(y)) => Ok(x.nom_enum == y.nom_enum && x.nom == y.nom),
        (Valeur::Liste(x), Valeur::Liste(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            if x.len() != y.len() {
                return Ok(false);
            }
            for (a, b) in x.iter().zip(y.iter()) {
                if !egal_nck(a, b, ex)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Valeur::Dico(x), Valeur::Dico(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            if x.longueur() != y.longueur() {
                return Ok(false);
            }
            for (cle, valeur) in x.iter() {
                match y.obtenir(cle) {
                    Some(autre) if egal_nck(valeur, autre, ex)? => {}
                    _ => return Ok(false),
                }
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `vers_texte(v)` (natifs.py) : représentation d'une valeur.
pub fn vers_texte(valeur: &Valeur, ex: &dyn ExecutionNck) -> Result<String, ErreurNck> {
    match valeur {
        Valeur::Nul => Ok("nul".to_string()),
        Valeur::Booleen(true) => Ok("vrai".to_string()),
        Valeur::Booleen(false) => Ok("faux".to_string()),
        Valeur::Entier(n) => Ok(n.vers_texte()),
        Valeur::Reel(r) => Ok(repr_reel(*r)),
        Valeur::Texte(t) => Ok(t.clone()),
        Valeur::Liste(l) => {
            let elements = l.borrow();
            let mut parties = Vec::with_capacity(elements.len());
            for element in elements.iter() {
                parties.push(repr_elem(element, ex)?);
            }
            Ok(format!("[{}]", parties.join(", ")))
        }
        Valeur::Dico(d) => {
            let entrees = d.borrow();
            let mut parties = Vec::with_capacity(entrees.longueur());
            for (cle, valeur) in entrees.iter() {
                parties.push(format!(
                    "{}: {}",
                    repr_elem(cle, ex)?,
                    repr_elem(valeur, ex)?
                ));
            }
            Ok(format!("{{{}}}", parties.join(", ")))
        }
        Valeur::Objet(o) => {
            // Une méthode `texte` prend la priorité sur l'affichage brut.
            if o.classe.methodes.contains_key("texte") {
                let resultat = ex.appeler_methode(o, "texte", &[])?;
                return match resultat {
                    Valeur::Texte(t) => Ok(t),
                    autre => vers_texte(&autre, ex),
                };
            }
            if o.classe.nom == "Erreur" || o.classe.ancetres.iter().any(|a| a == "Erreur") {
                let message = match o.champs.borrow().obtenir(&Valeur::texte("message")) {
                    Some(Valeur::Texte(t)) => t.clone(),
                    Some(autre) => vers_texte(autre, ex)?,
                    None => String::new(),
                };
                return Ok(format!("{} : {message}", o.classe.nom));
            }
            let champs = o.champs.borrow();
            let mut parties = Vec::with_capacity(champs.longueur());
            for (cle, valeur) in champs.iter() {
                let nom = match cle {
                    Valeur::Texte(t) => t.clone(),
                    autre => vers_texte(autre, ex)?,
                };
                parties.push(format!("{}={}", nom, repr_elem(valeur, ex)?));
            }
            Ok(format!("{}({})", o.classe.nom, parties.join(", ")))
        }
        Valeur::Classe(c) => Ok(format!("<classe {}>", c.nom)),
        Valeur::ValeurEnum(v) => Ok(format!("{}.{}", v.nom_enum, v.nom)),
        Valeur::Enumeration(e) => Ok(format!("<enumeration {}>", e.nom)),
        Valeur::Parent(p) => Ok(format!("<parent {}>", p.classe.nom)),
        Valeur::Module(m) => Ok(format!("<module {}>", m.nom)),
        Valeur::Fonction(f) => match &f.corps {
            Corps::Native(nom) => Ok(format!("<fonction native {nom}>")),
            _ => Ok(format!("<fonction {}>", f.nom)),
        },
    }
}

/// `_repr_elem(v)` : les textes sont entourés de guillemets échappés.
pub fn repr_elem(valeur: &Valeur, ex: &dyn ExecutionNck) -> Result<String, ErreurNck> {
    if let Valeur::Texte(t) = valeur {
        return Ok(format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")));
    }
    vers_texte(valeur, ex)
}

/// `_repr_cle(k)` (interpreteur.py) : clé telle qu'elle apparaît dans les
/// messages d'erreur sur les index.
pub fn repr_cle(cle: &Valeur, ex: &dyn ExecutionNck) -> String {
    match cle {
        Valeur::Texte(t) => format!("\"{t}\""),
        autre => vers_texte(autre, ex).unwrap_or_else(|_| "<erreur>".to_string()),
    }
}

/// `repr()` d'un texte de Python : guillemets simples, sauf s'il en contient,
/// et échappements des caractères non imprimables.
pub fn repr_python(texte: &str) -> String {
    let apostrophe = texte.contains('\'');
    let guillemet = texte.contains('"');
    let ouverture = if apostrophe && !guillemet { '"' } else { '\'' };
    let mut sortie = String::with_capacity(texte.len() + 2);
    sortie.push(ouverture);
    for c in texte.chars() {
        match c {
            '\\' => sortie.push_str("\\"),
            c if c == ouverture => {
                sortie.push('\\');
                sortie.push(c);
            }
            '\n' => sortie.push_str("\\n"),
            '\r' => sortie.push_str("\\r"),
            '\t' => sortie.push_str("\\t"),
            autre if (autre as u32) < 0x20 || autre as u32 == 0x7F => {
                sortie.push_str(&format!("\\u{:04x}", autre as u32))
            }
            autre => sortie.push(autre),
        }
    }
    sortie.push(ouverture);
    sortie
}

/// Erreur NCK « méthode absente », message de [`ObjetNck`] côté Python.
pub fn erreur_methode_absente(classe: &str, methode: &str) -> String {
    format!("la classe '{classe}' ne définit pas la méthode '{methode}'")
}
// ==================================================================== tests

#[cfg(test)]
mod tests {
    use super::*;

    /// Exécuteur factice : les cas testés ici n'invoquent aucune méthode.
    struct SansMethode;

    impl ExecutionNck for SansMethode {
        fn appeler_methode(
            &self,
            _objet: &Rc<ObjetNck>,
            methode: &str,
            _args: &[Valeur],
        ) -> Result<Valeur, ErreurNck> {
            Err(ErreurNck::execution(
                erreur_methode_absente("<test>", methode),
                0,
                0,
                "<test>",
            ))
        }

        fn appeler_valeur(
            &self,
            _fonction: &Valeur,
            _args: &[Valeur],
        ) -> Result<Valeur, ErreurNck> {
            Err(ErreurNck::execution("appel impossible dans les tests", 0, 0, "<test>"))
        }
    }

    fn entier(texte: &str) -> BigInt {
        BigInt::de_texte(texte).unwrap_or_else(|| panic!("entier invalide : {texte}"))
    }

    /// Rend une valeur (ou son absence) en texte : `Valeur` n'a pas de
    /// `PartialEq`, l'égalité NCK passant par [`egal_nck`].
    fn rendu(valeur: &Option<Valeur>) -> String {
        match valeur {
            Some(valeur) => vers_texte(valeur, &SansMethode).expect("affichage"),
            None => "<absent>".to_string(),
        }
    }

    #[test]
    fn entiers_au_dela_de_2_64() {
        // 2^64 ne tient pas dans un `u64` : c'est tout l'intérêt du type.
        assert_eq!(entier("18446744073709551616"), BigInt::de_u64(u64::MAX).additioner(&entier("1")));
        let mille = entier("1000");
        let au_cube = mille.multiplier(&mille).multiplier(&mille);
        assert_eq!(au_cube.vers_texte(), "1000000000");
        // 100 ! fait 158 chiffres.
        let mut factorielle = BigInt::de_u64(1);
        for n in 2..=100u64 {
            factorielle = factorielle.multiplier(&BigInt::de_u64(n));
        }
        assert_eq!(
            factorielle.vers_texte(),
            "93326215443944152681699238856266700490715968264381621468592963895217599993229915608941463976156518286253697920827223758251185210916864000000000000000000000000"
        );
    }

    #[test]
    fn division_euclidienne_comme_python() {
        // `//` tend vers moins l'infini, `%` suit le signe du diviseur.
        let cas = [
            (-7i64, 2i64, -4i64, 1i64),
            (7, -2, -4, -1),
            (-7, -2, 3, -1),
            (7, 2, 3, 1),
            (-10, 3, -4, 2),
            (10, -3, -4, -2),
            (0, 5, 0, 0),
            (-1, 2, -1, 1),
        ];
        for (a, b, quotient, reste) in cas {
            let (x, y) = (BigInt::de_i64(a), BigInt::de_i64(b));
            assert_eq!(x.diviser(&y), BigInt::de_i64(quotient), "{a} // {b}");
            assert_eq!(x.modulo(&y), BigInt::de_i64(reste), "{a} % {b}");
        }
    }

    #[test]
    fn grandes_divisions() {
        let dix_puissance_trente = {
            let mut valeur = BigInt::de_u64(1);
            for _ in 0..30 {
                valeur = valeur.multiplier(&BigInt::de_u64(10));
            }
            valeur
        };
        let sept = BigInt::de_u64(7);
        assert_eq!(
            dix_puissance_trente.diviser(&sept).vers_texte(),
            "142857142857142857142857142857"
        );
        assert_eq!(dix_puissance_trente.modulo(&sept).vers_texte(), "1");

        // (2^128 + 1) // (2^64 + 1) et son reste.
        let deux_puissance_128 = BigInt::de_u64(1).decaler(128);
        let deux_puissance_64 = BigInt::de_u64(1).decaler(64);
        let un = BigInt::de_u64(1);
        let dividende = deux_puissance_128.additioner(&un);
        let diviseur = deux_puissance_64.additioner(&un);
        assert_eq!(dividende.diviser(&diviseur).vers_texte(), "18446744073709551615");
        assert_eq!(dividende.modulo(&diviseur).vers_texte(), "2");
    }

    #[test]
    fn comparaisons_et_signes() {
        assert_eq!(entier("-5").compare(&entier("3")), Ordering::Less);
        assert_eq!(entier("3").compare(&entier("-5")), Ordering::Greater);
        assert_eq!(entier("-0").signe(), 0);
        assert_eq!(entier("0").soustraire(&entier("0")), BigInt::nul());
        assert_eq!(
            entier("123456789012345678901234567890").additioner(&entier("1")).vers_texte(),
            "123456789012345678901234567891"
        );
        assert_eq!(entier("-12").vers_texte(), "-12");
        assert_eq!(BigInt::de_texte(" 12"), None);
        assert_eq!(BigInt::de_texte("1.5"), None);
    }

    #[test]
    fn comparaisons_avec_le_zero() {
        // Piège trouvé par la calibration : un négatif face à zéro était classé
        // comme « supérieur », ce qui faisait boucler `intervalle(5, 0, -2)`.
        assert_eq!(entier("-5").compare(&entier("0")), Ordering::Less);
        assert_eq!(entier("0").compare(&entier("-5")), Ordering::Greater);
        assert_eq!(entier("5").compare(&entier("0")), Ordering::Greater);
        assert_eq!(entier("0").compare(&entier("5")), Ordering::Less);
        assert_eq!(entier("0").compare(&entier("0")), Ordering::Equal);
        assert_eq!(entier("-5").compare(&entier("-3")), Ordering::Less);
        assert_eq!(entier("-3").compare(&entier("-5")), Ordering::Greater);
        assert_eq!(entier("-1").additioner(&entier("1")), BigInt::nul());
        assert_eq!(entier("-1").additioner(&entier("2")).vers_texte(), "1");
    }

    #[test]
    fn la_table_couvre_les_natifs_du_verificateur() {
        // Les 80 natives du portage Python. `verificateur::natifs()` en
        // contient davantage depuis l'ajout des natives SQLite, qui sont
        // volontairement **hors** de cette table : la parité avec le moteur
        // de référence reste donc vérifiable telle quelle.
        let ajouts = crate::natifs_sqlite::NOMS_NATIFS_SQLITE;
        let mut attendus: Vec<&str> = crate::verificateur::natifs()
            .keys()
            .copied()
            .filter(|nom| !ajouts.contains(nom))
            .collect();
        attendus.sort();
        let mut fournis = NOMS_NATIFS.to_vec();
        fournis.sort();
        assert_eq!(fournis, attendus, "la table des natives a changé");
        assert_eq!(NOMS_NATIFS.len(), 80);
        // Et les ajouts sont bien tous présents dans le vérificateur.
        for nom in ajouts {
            assert!(
                crate::verificateur::natifs().contains_key(nom),
                "native ajoutée non déclarée dans le vérificateur : {nom}"
            );
        }
    }

    #[test]
    fn intervalles_aux_deux_sens() {
        let texte = |args: &[&str]| -> String {
            let valeurs: Vec<Valeur> = args
                .iter()
                .map(|a| Valeur::Entier(BigInt::de_texte(a).expect("entier")))
                .collect();
            let ctx = Contexte {
                fichier: "<test>",
                arguments: &[],
                sortie: Rc::new(std::cell::Cell::new(None)),
            };
            let ex = SansMethode;
            match appeler_native("intervalle", &ex, &ctx, &valeurs) {
                Ok(valeur) => vers_texte(&valeur, &ex).unwrap_or_default(),
                Err(erreur) => format!("!! {}", erreur.message),
            }
        };
        assert_eq!(texte(&["5"]), "[0, 1, 2, 3, 4]");
        assert_eq!(texte(&["1", "5"]), "[1, 2, 3, 4]");
        assert_eq!(texte(&["0", "10", "3"]), "[0, 3, 6, 9]");
        assert_eq!(texte(&["5", "0", "-2"]), "[5, 3, 1]");
        assert_eq!(texte(&["-2", "3"]), "[-2, -1, 0, 1, 2]");
        assert_eq!(texte(&["3", "3"]), "[]");
        assert_eq!(texte(&["0", "5", "0"]), "!! le pas d'un intervalle ne peut pas être 0");
    }

    #[test]
    fn repr_des_reels_comme_python() {
        let cas = [
            (2.0f64, "2.0"),
            (0.1, "0.1"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (1e-5, "1e-05"),
            (0.0001, "0.0001"),
            (1e100, "1e+100"),
            (12345678901234567890.0, "1.2345678901234567e+19"),
            (1.0 / 3.0, "0.3333333333333333"),
            (1e-323, "1e-323"),
            (1.5e-7, "1.5e-07"),
            (100.0, "100.0"),
            (1e6, "1000000.0"),
            (123456.789, "123456.789"),
            (-2.5, "-2.5"),
        ];
        for (valeur, attendu) in cas {
            assert_eq!(repr_reel(valeur), attendu, "repr({valeur})");
        }
        assert_eq!(repr_reel(-0.0), "-0.0");
        assert_eq!(repr_reel(f64::NAN), "NaN");
        assert_eq!(repr_reel(f64::INFINITY), "inf");
        assert_eq!(repr_reel(f64::NEG_INFINITY), "-inf");
    }

    #[test]
    fn dictionnaires_conservent_l_ordre() {
        let mut dico = OrdMap::nouveau();
        for cle in ["c", "a", "b"] {
            dico.mettre(Valeur::texte(cle), Valeur::entier(cle.len() as i64));
        }
        let ordre: Vec<String> = dico
            .cles()
            .iter()
            .map(|v| match v {
                Valeur::Texte(t) => t.clone(),
                autre => autre.nom_type(),
            })
            .collect();
        assert_eq!(ordre, vec!["c", "a", "b"]);
        // Remplacer une clé existante garde sa position.
        dico.mettre(Valeur::texte("a"), Valeur::entier(99));
        assert_eq!(rendu(&dico.obtenir(&Valeur::texte("a")).cloned()), "99");
        assert_eq!(
            dico.cles().len(),
            3,
            "une réaffectation n'ajoute pas d'entrée"
        );
        // Retirer décale les positions suivantes.
        dico.retirer(&Valeur::texte("c"));
        assert_eq!(dico.longueur(), 2);
        assert_eq!(dico.obtenir(&Valeur::texte("b")).is_some(), true);
        assert_eq!(rendu(&dico.obtenir(&Valeur::texte("c")).cloned()), "<absent>");
    }

    #[test]
    fn cles_de_dictionnaire_distinctes_par_type() {
        let mut dico = OrdMap::nouveau();
        dico.mettre(Valeur::entier(1), Valeur::texte("entier"));
        dico.mettre(Valeur::texte("1"), Valeur::texte("texte"));
        dico.mettre(Valeur::booleen(true), Valeur::texte("booleen"));
        assert_eq!(dico.longueur(), 3, "1, \"1\" et vrai sont trois clés distinctes");
        assert_eq!(rendu(&dico.obtenir(&Valeur::entier(1)).cloned()), "entier");
    }

    #[test]
    fn egalite_nck() {
        let ex = SansMethode;
        // `vrai == 1` est faux en NCK, contrairement à Python.
        assert_eq!(egal_nck(&Valeur::booleen(true), &Valeur::entier(1), &ex).unwrap(), false);
        assert_eq!(egal_nck(&Valeur::booleen(true), &Valeur::booleen(true), &ex).unwrap(), true);
        // Les nombres se comparrent sans perte : 1 == 1.0, mais pas 2^53+1.
        assert_eq!(egal_nck(&Valeur::entier(1), &Valeur::Reel(1.0), &ex).unwrap(), true);
        assert_eq!(egal_nck(&Valeur::entier(1), &Valeur::Reel(1.5), &ex).unwrap(), false);
        let trop_grand = BigInt::de_u64(1).decaler(53).additioner(&BigInt::de_u64(1));
        assert_eq!(
            egal_nck(&Valeur::Entier(trop_grand), &Valeur::Reel(9007199254740992.0), &ex).unwrap(),
            false
        );
        assert_eq!(egal_nck(&Valeur::Reel(f64::NAN), &Valeur::Reel(f64::NAN), &ex).unwrap(), false);
        assert_eq!(egal_nck(&Valeur::Nul, &Valeur::Nul, &ex).unwrap(), true);
        assert_eq!(egal_nck(&Valeur::liste(vec![]), &Valeur::liste(vec![]), &ex).unwrap(), true);
    }

    #[test]
    fn affichage_des_valeurs() {
        let ex = SansMethode;
        assert_eq!(vers_texte(&Valeur::Nul, &ex).unwrap(), "nul");
        assert_eq!(vers_texte(&Valeur::booleen(false), &ex).unwrap(), "faux");
        assert_eq!(vers_texte(&Valeur::entier(-42), &ex).unwrap(), "-42");
        assert_eq!(vers_texte(&Valeur::Reel(2.0), &ex).unwrap(), "2.0");
        assert_eq!(
            vers_texte(&Valeur::liste(vec![Valeur::entier(1), Valeur::texte("a")]), &ex).unwrap(),
            "[1, \"a\"]"
        );
        assert_eq!(
            vers_texte(&Valeur::dico(vec![(Valeur::texte("k"), Valeur::entier(2))]), &ex).unwrap(),
            "{\"k\": 2}"
        );
        assert_eq!(Valeur::entier(7).nom_type(), "entier");
        assert_eq!(Valeur::booleen(true).nom_type(), "booleen");
        assert_eq!(Valeur::liste(vec![]).nom_type(), "liste");
    }

    #[test]
    fn portees_en_chaine() {
        let racine = Env::racine();
        Env::declarer(&racine, "x", Valeur::entier(1));
        assert_eq!(rendu(&Env::chercher(&racine, "x")), "1");
        // Une portée enfant voit les variables parentes…
        let enfant = Env::enfant(&racine);
        assert_eq!(rendu(&Env::chercher(&enfant, "x")), "1");
        // …mais `affecter` écrit dans la portée qui possède déjà le nom.
        assert!(Env::affecter(&enfant, "x", Valeur::entier(2)));
        assert_eq!(rendu(&Env::chercher(&racine, "x")), "2");
        // Un nom inconnu n'est pas créé par `affecter` (Python lève `KeyError`).
        assert!(!Env::affecter(&enfant, "inconnu", Valeur::entier(0)));
        assert_eq!(rendu(&Env::chercher(&enfant, "inconnu")), "<absent>");
    }

    /// Comparaison avec Python sur des entiers dépassant 2^64.
    ///
    /// Les attendus viennent de `python3` (`x + y`, `x - y`, `x * y`, `x // y`,
    /// `x % y`) : c'est la protection durable contre une régression de
    /// [`BigInt`], sans dépendre d'un outil externe au test.
    #[test]
    fn comparaisons_avec_python() {
        let cas = [
            ("12345678901234567890", "987654321",
             "12345678902222222211", "12345678900246913569", "12193263112482853211126352690",
             "12499999887", "339506163"),
            ("18446744073709551616", "7",
             "18446744073709551623", "18446744073709551609", "129127208515966861312",
             "2635249153387078802", "2"),
            ("340282366920938463463374607431768211456", "340282366920938463463374607431768211455",
             "680564733841876926926749214863536422911", "1",
             "115792089237316195423570985008687907852929702298719625575994209400481361428480",
             "1", "1"),
            ("-987654321987654321", "7",
             "-987654321987654314", "-987654321987654328", "-6913580253913580247",
             "-141093474569664903", "0"),
            ("57896044618658097711785492504343953926634992332820282019728792003956564819968",
             "1000000007",
             "57896044618658097711785492504343953926634992332820282019728792003957564819975",
             "57896044618658097711785492504343953926634992332820282019728792003955564819961",
             "57896045023930410042392176486842401457042669819265228349470766142058108847663953739776",
             "57896044213385788218084974977749129082391088756082660727150166913905",
             "396422633"),
        ];
        for (a, b, addition, soustraction, produit, quotient, modulo) in cas {
            let (x, y) = (entier(a), entier(b));
            assert_eq!(x.additioner(&y).vers_texte(), addition, "{a} + {b}");
            assert_eq!(x.soustraire(&y).vers_texte(), soustraction, "{a} - {b}");
            assert_eq!(x.multiplier(&y).vers_texte(), produit, "{a} × {b}");
            assert_eq!(x.diviser(&y).vers_texte(), quotient, "{a} // {b}");
            assert_eq!(x.modulo(&y).vers_texte(), modulo, "{a} % {b}");
        }
    }
}

// ================================================================= natives
//
// Port des 80 fonctions natives de `nck/natifs.py`. Le *typage* est déjà
// garanti par le vérificateur (`verificateur::natifs()`) : à l'exécution, chaque
// fonction se contente donc de son comportement, et reproduit au caractère près
// les messages d'erreur de la version Python, y compris les messages d'`OSError`
// traduits par `_erreur_fichier`.

/// Ce que les natives savent du contexte d'exécution.
pub struct Contexte<'a> {
    /// Programme en cours : sert aux messages d'erreur, qui n'ont pas de
    /// position (comme `raise ErreurExecution(…)` côté Python).
    pub fichier: &'a str,
    /// `ARGUMENTS` de natifs.py : les arguments passés après le fichier.
    pub arguments: &'a [String],
    /// Code de `quitter(code)`, posé par la native et **relu par
    /// l'interpréteur** juste après l'appel : en Python, `SystemExit` traverse
    /// la pile ; ici on signe la sortie. Partagé (`Rc`) entre l'interpréteur
    /// et ses sous-interpréteurs de modules, comme `ARGUMENTS`.
    pub sortie: Rc<std::cell::Cell<Option<i64>>>,
}

impl Contexte<'_> {
    /// Erreur d'exécution sans position (Python : ligne et colonne à 0).
    pub fn erreur(&self, message: impl Into<String>) -> ErreurNck {
        ErreurNck::execution(message.into(), 0, 0, self.fichier)
    }
}

/// Une fonction native : (`exécution`, `contexte`, `arguments`).
pub type Native = fn(&dyn ExecutionNck, &Contexte, &[Valeur]) -> Result<Valeur, ErreurNck>;

/// `vrai` au sens de Python (`bool(v)`).
///
/// Faux : `nul`, `faux`, `0`, `0.0`, `""`, liste et dico vides. Le vérificateur
/// interdit ces formes dans les *conditions*, mais `booleen(v)` les accepte.
pub fn verite(valeur: &Valeur) -> bool {
    match valeur {
        Valeur::Nul => false,
        Valeur::Booleen(b) => *b,
        Valeur::Entier(n) => !n.est_nul(),
        Valeur::Reel(r) => *r != 0.0,
        Valeur::Texte(t) => !t.is_empty(),
        Valeur::Liste(l) => !l.borrow().is_empty(),
        Valeur::Dico(d) => !d.borrow().est_vide(),
        _ => true,
    }
}

/// `_appeler(f, *args)` : appels des natives d'ordre supérieur.
fn appeler(ex: &dyn ExecutionNck, fonction: &Valeur, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    ex.appeler_valeur(fonction, args)
}

/// Résolution d'un indice à la Python : les négatifs comptent depuis la fin.
fn indice_python(indice: i64, longueur: usize) -> Option<usize> {
    let position = if indice < 0 {
        longueur as i64 + indice
    } else {
        indice
    };
    if position < 0 || position >= longueur as i64 {
        None
    } else {
        Some(position as usize)
    }
}

/// Bornes d'une slice à la Python (`c[debut:fin]`, indices négatifs compris).
fn bornes_tranche(debut: i64, fin: i64, longueur: usize) -> (usize, usize) {
    let n = longueur as i64;
    let borner = |v: i64| {
        if v < 0 {
            (n + v).max(0)
        } else {
            v.min(n)
        }
    };
    let d = borner(debut);
    let f = borner(fin).max(d);
    (d as usize, f as usize)
}

/// Message d'erreur d'un échec de fichier : `_erreur_fichier` de natifs.py.
fn erreur_fichier(exc: &std::io::Error, chemin: &str) -> String {
    const DOSSIER: i32 = 21; // `EISDIR`, pour `IsADirectoryError`.
    if exc.raw_os_error() == Some(DOSSIER) {
        return format!("\"{chemin}\" est un dossier, pas un fichier");
    }
    match exc.kind() {
        std::io::ErrorKind::NotFound => format!("fichier introuvable : \"{chemin}\""),
        std::io::ErrorKind::PermissionDenied => format!("accès refusé : \"{chemin}\""),
        std::io::ErrorKind::AlreadyExists => format!("\"{chemin}\" existe déjà"),
        _ => match exc.raw_os_error() {
            Some(code) => format!("erreur sur \"{chemin}\" : code {code}"),
            None => format!("erreur sur \"{chemin}\" : {exc}"),
        },
    }
}

/// Valeur numérique en `f64` (comparaisons et calculs mélangés).
fn verser_reel(valeur: &Valeur) -> Result<f64, ErreurNck> {
    match valeur {
        Valeur::Reel(r) => Ok(*r),
        Valeur::Entier(n) => Ok(n.vers_texte().parse().unwrap_or(f64::NAN)),
        autre => Err(ErreurNck::execution(
            format!(
                "opération impossible entre {} et un nombre",
                nom_type_valeur(autre)
            ),
            0,
            0,
            "<entrée>",
        )),
    }
}

/// Comparaison used par `trier`, `minimum` et `maximum` (`sorted`, `min`, `max`).
///
/// Les booléens se comparent comme des entiers (Python), les nombres entre eux,
/// les textes entre eux, les énumérations d'une même énumération par indice et
/// les objets via leur méthode `inferieur`. Tout le reste lève une erreur, que
/// `trier` traduit en « types différents » comme le fait Python.
pub fn comparer(
    a: &Valeur,
    b: &Valeur,
    ex: &dyn ExecutionNck,
) -> Result<std::cmp::Ordering, ErreurNck> {
    use std::cmp::Ordering;
    let numérique = |v: &Valeur| {
        matches!(
            v,
            Valeur::Entier(_) | Valeur::Reel(_) | Valeur::Booleen(_)
        )
    };
    match (a, b) {
        (Valeur::ValeurEnum(x), Valeur::ValeurEnum(y)) if x.nom_enum == y.nom_enum => {
            Ok(x.indice.cmp(&y.indice))
        }
        (Valeur::Texte(x), Valeur::Texte(y)) => Ok(x.cmp(y)),
        _ if numérique(a) && numérique(b) => {
            let (x, y) = (nombre(a)?, nombre(b)?);
            Ok(x.partial_cmp(&y).unwrap_or(Ordering::Equal))
        }
        (Valeur::Objet(x), _) => {
            if !x.classe.methodes.contains_key("inferieur") {
                return Err(ErreurNck::execution(
                    format!(
                        "la classe '{}' ne définit pas 'inferieur' : comparaison impossible",
                        x.classe.nom
                    ),
                    0,
                    0,
                    "<entrée>",
                ));
            }
            let resultat = ex.appeler_methode(x, "inferieur", &[b.clone()])?;
            Ok(if verite(&resultat) {
                Ordering::Less
            } else {
                Ordering::Greater
            })
        }
        _ => Err(ErreurNck::execution(
            "impossible de trier une liste contenant des types différents",
            0,
            0,
            "<entrée>",
        )),
    }
}

/// Valeur d'un nombre, booléen compris, en `f64`.
fn nombre(valeur: &Valeur) -> Result<f64, ErreurNck> {
    match valeur {
        Valeur::Booleen(b) => Ok(if *b { 1.0 } else { 0.0 }),
        _ => verser_reel(valeur),
    }
}

/// Arrondi de Python : la moitié va au pair (`round(2.5)` vaut `2`).
fn arrondi_bancaire(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let entier = x.floor();
    let fraction = x - entier;
    if fraction > 0.5 {
        return entier + 1.0;
    }
    if fraction < 0.5 {
        return entier;
    }
    if entier % 2.0 == 0.0 {
        entier
    } else {
        entier + 1.0
    }
}

/// `str.splitlines()` : tous les sauts de ligne que connaît Python.
pub fn splitlines_py(texte: &str) -> Vec<String> {
    const SAUTS: [char; 10] = [
        '\n', '\r', '\u{0b}', '\u{0c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ];
    let caractere: Vec<char> = texte.chars().collect();
    let mut lignes = Vec::new();
    let mut courant = String::new();
    let mut i = 0usize;
    while i < caractere.len() {
        let c = caractere[i];
        if SAUTS.contains(&c) {
            // `\r\n` ne vaut qu'une seule coupure.
            if c == '\r' && caractere.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            lignes.push(std::mem::take(&mut courant));
        } else {
            courant.push(c);
        }
        i += 1;
    }
    if !courant.is_empty() {
        lignes.push(courant);
    }
    lignes
}

// ---------- 1 à 8 : entrées/sorties et conversions ----------

/// `ecrire(*args)` : les arguments sont séparés par une espace, puis un retour.
fn ecrire_sur(
    ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
    erreur: bool,
) -> Result<Valeur, ErreurNck> {
    use std::io::Write;
    let mut morceaux = Vec::with_capacity(args.len());
    for valeur in args {
        morceaux.push(vers_texte(valeur, ex)?);
    }
    let ligne = format!("{}\n", morceaux.join(" "));
    let resultat = if erreur {
        let mut sortie = std::io::stderr();
        sortie.write_all(ligne.as_bytes())
    } else {
        let mut sortie = std::io::stdout();
        sortie.write_all(ligne.as_bytes()).and_then(|()| sortie.flush())
    };
    resultat.map_err(|exc| ctx.erreur(exc.to_string()))?;
    Ok(Valeur::Nul)
}

/// 1. `ecrire`
fn n_ecrire(
    ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    ecrire_sur(ex, ctx, args, false)
}

/// 2. `lire(invite = "")` : une ligne lue sur l'entrée standard, `""` à la fin.
fn n_lire(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    use std::io::Write;
    let invite = texte_de(args, 0);
    let mut sortie = std::io::stdout();
    let _ = sortie.write_all(invite.as_bytes());
    let _ = sortie.flush();
    let mut brut = String::new();
    if std::io::stdin().read_line(&mut brut).unwrap_or(0) == 0 {
        return Ok(Valeur::texte(String::new())); // `EOFError` -> `""`
    }
    while brut.ends_with('\n') || brut.ends_with('\r') {
        brut.pop();
    }
    Ok(Valeur::texte(brut))
}

/// 3. `texte(v)`
fn n_texte(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::texte(vers_texte(&args[0], ex)?))
}

/// 4. `entier(v)`
fn n_entier(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Booleen(b) => Ok(Valeur::entier(if *b { 1 } else { 0 })),
        Valeur::Entier(n) => Ok(Valeur::Entier(n.clone())),
        Valeur::Reel(r) => {
            if !r.is_finite() {
                return Err(ctx.erreur(format!(
                    "impossible de convertir {} en entier",
                    vers_texte(&args[0], ex)?
                )));
            }
            Ok(Valeur::Entier(BigInt::de_i64(*r as i64))) // `int(x)` tronque
        }
        Valeur::Texte(t) => {
            let brut = t.trim();
            if let Some(n) = BigInt::de_texte(brut) {
                return Ok(Valeur::Entier(n));
            }
            if let Ok(r) = nombre_texte(brut) {
                if r.is_finite() {
                    return Ok(Valeur::Entier(BigInt::de_i64(r as i64)));
                }
            }
            Err(ctx.erreur(format!(
                "impossible de convertir le texte {} en entier",
                repr_python(&texte_de(args, 0))
            )))
        }
        autre => Err(ctx.erreur(format!(
            "impossible de convertir une valeur de type {} en entier",
            nom_type_valeur(autre)
        ))),
    }
}

/// 5. `reel(v)`
fn n_reel(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Booleen(b) => Ok(Valeur::Reel(if *b { 1.0 } else { 0.0 })),
        Valeur::Entier(n) => Ok(Valeur::Reel(n.vers_texte().parse().unwrap_or(0.0))),
        Valeur::Reel(r) => Ok(Valeur::Reel(*r)),
        Valeur::Texte(t) => match nombre_texte(t.trim()) {
            Ok(r) => Ok(Valeur::Reel(r)),
            Err(_) => Err(ctx.erreur(format!(
                "impossible de convertir le texte {} en reel",
                repr_python(&texte_de(args, 0))
            ))),
        },
        autre => Err(ctx.erreur(format!(
            "impossible de convertir une valeur de type {} en reel",
            nom_type_valeur(autre)
        ))),
    }
}

/// 6. `booleen(v)`
fn n_booleen(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Texte(t) => {
            let brut = t.trim().to_lowercase();
            if matches!(brut.as_str(), "vrai" | "true" | "1" | "oui") {
                return Ok(Valeur::booleen(true));
            }
            if matches!(brut.as_str(), "faux" | "false" | "0" | "non" | "") {
                return Ok(Valeur::booleen(false));
            }
            Err(ctx.erreur(format!(
                "impossible de convertir le texte {} en booleen",
                repr_python(&texte_de(args, 0))
            )))
        }
        _ => Ok(Valeur::booleen(verite(&args[0]))),
    }
}

/// 7. `type_de(v)`
fn n_type_de(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::texte(args[0].nom_type()))
}

/// 8. `est_un(v, classe)`
fn n_est_un(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[1] {
        Valeur::Classe(classe) => Ok(Valeur::booleen(match &args[0] {
            Valeur::Objet(objet) => objet.classe.est(&classe.nom),
            _ => false,
        })),
        autre => Err(ctx.erreur(format!(
            "'est_un' attend une classe en 2e argument, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// Texte d'un argument, ou `""` s'il n'est pas texte.
fn texte_de(args: &[Valeur], index: usize) -> String {
    match args.get(index) {
        Some(Valeur::Texte(t)) => t.clone(),
        _ => String::new(),
    }
}

/// `float(texte)` à la Python : virgule acceptée, séparateurs de milliers et
/// `inf`/`nan` also admis.
fn nombre_texte(brut: &str) -> Result<f64, ()> {
    if brut.is_empty() {
        return Err(());
    }
    let normalise: String = brut.chars().map(|c| if c == ',' { '.' } else { c }).collect();
    let sans_separateur: String = normalise.chars().filter(|&c| c != '_').collect();
    if normalise.contains('_') && !sans_separateur.chars().all(|c| c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-') {
        return Err(());
    }
    sans_separateur
        .parse::<f64>()
        .or_else(|_| match sans_separateur.to_lowercase().as_str() {
            "inf" | "infinity" | "+inf" | "+infinity" => Ok(f64::INFINITY),
            "-inf" | "-infinity" => Ok(f64::NEG_INFINITY),
            "nan" => Ok(f64::NAN),
            _ => Err(()),
        })
}

// ---------- 9 à 19 : listes et dictionnaires ----------

/// 9. `longueur(v)`
fn n_longueur(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Texte(t) => Ok(Valeur::entier(t.chars().count() as i64)),
        Valeur::Liste(l) => Ok(Valeur::entier(l.borrow().len() as i64)),
        Valeur::Dico(d) => Ok(Valeur::entier(d.borrow().longueur() as i64)),
        autre => Err(ctx.erreur(format!(
            "'longueur' attend une liste, un dico ou un texte, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 10. `intervalle(debut, fin, pas)` : `list(range(…))`, sur des entiers exacts.
fn n_intervalle(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let mut nombres = Vec::with_capacity(args.len());
    for (i, valeur) in args.iter().enumerate() {
        match valeur {
            Valeur::Entier(n) => nombres.push(n.clone()),
            _ => {
                return Err(ctx.erreur(format!(
                    "argument {} de 'intervalle' : entier attendu, mais {} fourni",
                    i + 1,
                    valeur.nom_type()
                )))
            }
        }
    }
    let (debut, fin, pas) = match nombres.as_slice() {
        [un] => (BigInt::nul(), un.clone(), BigInt::de_i64(1)),
        [debut, fin] => (debut.clone(), fin.clone(), BigInt::de_i64(1)),
        [debut, fin, pas] => (debut.clone(), fin.clone(), pas.clone()),
        _ => {
            return Err(ctx.erreur(format!(
                "'intervalle' attend entre 1 et 3 arguments, mais {} fourni(s)",
                nombres.len()
            )))
        }
    };
    if pas.est_nul() {
        return Err(ctx.erreur("le pas d'un intervalle ne peut pas être 0"));
    }
    let mut elements = Vec::new();
    let mut courant = debut.clone();
    if pas.signe() > 0 {
        while courant.compare(&fin) == std::cmp::Ordering::Less {
            elements.push(Valeur::Entier(courant.clone()));
            courant = courant.additioner(&pas);
        }
    } else {
        while courant.compare(&fin) == std::cmp::Ordering::Greater {
            elements.push(Valeur::Entier(courant.clone()));
            courant = courant.additioner(&pas);
        }
    }
    Ok(Valeur::liste(elements))
}

/// 11. `ajouter(liste, valeur)`
fn n_ajouter(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Liste(l) => {
            l.borrow_mut().push(args[1].clone());
            Ok(Valeur::Nul)
        }
        autre => Err(ctx.erreur(format!(
            "'ajouter' attend une liste, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 12. `retirer(dico, cle)` ou `retirer(liste, index = -1)`
fn n_retirer(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Dico(d) => match d.borrow_mut().retirer(&args[1]) {
            Some(valeur) => Ok(valeur),
            None => Err(ctx.erreur(format!(
                "clé {} introuvable dans le dictionnaire",
                repr_elem(&args[1], ex)?
            ))),
        },
        Valeur::Liste(l) => {
            let position = match args.get(1) {
                Some(Valeur::Entier(n)) => n.vers_texte().parse::<i64>().unwrap_or(-1),
                _ => -1,
            };
            if l.borrow().is_empty() {
                return Err(ctx.erreur("impossible de retirer un élément d'une liste vide"));
            }
            let longueur = l.borrow().len();
            match indice_python(position, longueur) {
                Some(index) => Ok(l.borrow_mut().remove(index)),
                None => Err(ctx.erreur(format!(
                    "index {} hors limites (taille {})",
                    position, longueur
                ))),
            }
        }
        autre => Err(ctx.erreur(format!(
            "'retirer' attend une liste, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 13. `inserer(liste, index, valeur)`
fn n_inserer(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    if let Valeur::Liste(l) = &args[0] {
        let position = match &args[1] {
            Valeur::Entier(n) => n.vers_texte().parse::<i64>().unwrap_or(0),
            _ => 0,
        };
        let longueur = l.borrow().len() as i64;
        // `list.insert` : négatif depuis la fin, au-delà de la taille à la fin.
        let index = if position < 0 {
            (longueur + position).max(0) as usize
        } else {
            (position as usize).min(l.borrow().len())
        };
        l.borrow_mut().insert(index, args[2].clone());
    }
    Ok(Valeur::Nul)
}

/// 14. `contient(collection, valeur)` : un type non comparable vaut `faux`,
/// comme le `TypeError` que traduit le Python.
fn n_contient(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let trouve = match (&args[0], &args[1]) {
        (Valeur::Texte(t), Valeur::Texte(a)) => t.contains(a.as_str()),
        (Valeur::Texte(_), _) => false,
        (Valeur::Liste(l), _) => {
            let elements = l.borrow();
            let mut trouve = false;
            for element in elements.iter() {
                if egal_nck(element, &args[1], ex)? {
                    trouve = true;
                    break;
                }
            }
            trouve
        }
        (Valeur::Dico(d), _) => d.borrow().contient(&args[1]),
        _ => false,
    };
    Ok(Valeur::booleen(trouve))
}

/// 15. `cles(dico)`
fn n_cles(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Dico(d) => Ok(Valeur::liste(d.borrow().cles())),
        autre => Err(ctx.erreur(format!(
            "'cles' attend un dico, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 16. `valeurs(dico)`
fn n_valeurs(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Dico(d) => Ok(Valeur::liste(d.borrow().valeurs())),
        autre => Err(ctx.erreur(format!(
            "'valeurs' attend un dico, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 17. `obtenir(dico, cle, defaut = nul)`
fn n_obtenir(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Dico(d) => {
            let defaut = if args.len() > 2 { args[2].clone() } else { Valeur::Nul };
            Ok(d.borrow().obtenir_ou(&args[1], defaut))
        }
        autre => Err(ctx.erreur(format!(
            "'obtenir' attend un dico, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 18. `fusionner(a, b)` : l'ordre de `a` d'abord, `b` remplace les clés communes.
fn n_fusionner(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match (&args[0], &args[1]) {
        (Valeur::Dico(a), Valeur::Dico(b)) => {
            Ok(Valeur::Dico(Rc::new(RefCell::new(
                a.borrow().fusionner(&b.borrow()),
            ))))
        }
        _ => Err(ctx.erreur("'fusionner' attend deux dicos".to_string())),
    }
}

/// 19. `position(collection, valeur)` : `-1` quand absent.
fn n_position(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Texte(t) => {
            let cherche = texte_de(args, 1);
            Ok(Valeur::entier(match t.find(cherche.as_str()) {
                Some(octets) => t[..octets].chars().count() as i64,
                None => -1,
            }))
        }
        Valeur::Liste(l) => {
            let elements = l.borrow();
            for (i, element) in elements.iter().enumerate() {
                if egal_nck(element, &args[1], ex)? {
                    return Ok(Valeur::entier(i as i64));
                }
            }
            Ok(Valeur::entier(-1))
        }
        autre => Err(ctx.erreur(format!(
            "'position' attend une liste ou un texte, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

// ---------- 20 à 26 : fonctions d'ordre supérieur ----------

/// 20. `appliquer(liste, fonction)`
fn n_appliquer(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let elements = elements_de(args, 0);
    let mut sortie = Vec::with_capacity(elements.len());
    for element in &elements {
        sortie.push(appeler(ex, &args[1], &[element.clone()])?);
    }
    Ok(Valeur::liste(sortie))
}

/// 21. `filtrer(liste, fonction)`
fn n_filtrer(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let elements = elements_de(args, 0);
    let mut sortie = Vec::new();
    for element in &elements {
        if verite(&appeler(ex, &args[1], &[element.clone()])?) {
            sortie.push(element.clone());
        }
    }
    Ok(Valeur::liste(sortie))
}

/// 22. `chaque(liste, fonction)`
fn n_chaque(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    for element in elements_de(args, 0) {
        appeler(ex, &args[1], &[element])?;
    }
    Ok(Valeur::Nul)
}

/// 23. `trouver(liste, fonction)` : le premier élément vérifié, sinon `nul`.
fn n_trouver(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    for element in elements_de(args, 0) {
        if verite(&appeler(ex, &args[1], &[element.clone()])?) {
            return Ok(element);
        }
    }
    Ok(Valeur::Nul)
}

/// 24. `tous(liste, fonction)`
fn n_tous(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    for element in elements_de(args, 0) {
        if !verite(&appeler(ex, &args[1], &[element])?) {
            return Ok(Valeur::booleen(false));
        }
    }
    Ok(Valeur::booleen(true))
}

/// 25. `au_moins_un(liste, fonction)`
fn n_au_moins_un(
    ex: &dyn ExecutionNck,
    _ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    for element in elements_de(args, 0) {
        if verite(&appeler(ex, &args[1], &[element])?) {
            return Ok(Valeur::booleen(true));
        }
    }
    Ok(Valeur::booleen(false))
}

/// 26. `reduire(liste, fonction, init)`
fn n_reduire(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let mut accumulateur = args[2].clone();
    for element in elements_de(args, 0) {
        accumulateur = appeler(ex, &args[1], &[accumulateur, element])?;
    }
    Ok(accumulateur)
}

/// Copies des éléments d'un argument-liste (les natives d'ordre supérieur
/// n'écrivent jamais dans la liste d'origine).
fn elements_de(args: &[Valeur], index: usize) -> Vec<Valeur> {
    match args.get(index) {
        Some(Valeur::Liste(l)) => l.borrow().clone(),
        _ => Vec::new(),
    }
}

// ---------- 27 à 33 : listes ----------

/// 27. `trier(liste)` : tri stable, comme `sorted`.
fn n_trier(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let mut elements = elements_de(args, 0);
    let premiere_erreur: RefCell<Option<ErreurNck>> = RefCell::new(None);
    elements.sort_by(|a, b| match comparer(a, b, ex) {
        Ok(ordre) => ordre,
        Err(erreur) => {
            if premiere_erreur.borrow().is_none() {
                *premiere_erreur.borrow_mut() = Some(erreur);
            }
            std::cmp::Ordering::Equal
        }
    });
    if let Some(erreur) = premiere_erreur.into_inner() {
        return Err(erreur);
    }
    Ok(Valeur::liste(elements))
}

/// 28. `inverser(liste)`
fn n_inverser(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let mut elements = elements_de(args, 0);
    elements.reverse();
    Ok(Valeur::liste(elements))
}

/// 29. `copier(liste ou dico)`
fn n_copier(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Liste(l) => Ok(Valeur::liste(l.borrow().clone())),
        Valeur::Dico(d) => Ok(Valeur::Dico(Rc::new(RefCell::new(d.borrow().clone())))),
        autre => Ok(autre.clone()),
    }
}

/// 30. `tranche(collection, debut, fin = longueur)`
fn n_tranche(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let entier = |v: &Valeur| -> i64 {
        match v {
            Valeur::Entier(n) => n.vers_texte().parse().unwrap_or(0),
            _ => 0,
        }
    };
    match &args[0] {
        Valeur::Liste(l) => {
            let elements = l.borrow().clone();
            let (d, f) = bornes_tranche(
                entier(&args[1]),
                if args.len() > 2 { entier(&args[2]) } else { elements.len() as i64 },
                elements.len(),
            );
            Ok(Valeur::liste(elements[d..f].to_vec()))
        }
        Valeur::Texte(t) => {
            let caractere: Vec<char> = t.chars().collect();
            let (d, f) = bornes_tranche(
                entier(&args[1]),
                if args.len() > 2 {
                    entier(&args[2])
                } else {
                    caractere.len() as i64
                },
                caractere.len(),
            );
            Ok(Valeur::texte(caractere[d..f].iter().collect::<String>()))
        }
        autre => Err(ctx.erreur(format!(
            "'tranche' attend une liste ou un texte, mais {} fourni",
            nom_type_valeur(autre)
        ))),
    }
}

/// 31. `somme(liste)` : la somme démarre à `0`, donc les entiers restent entiers.
fn n_somme(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    // `sum(l)` démarre à `0` et additionne dans l'ordre : l'accumulateur devient
    // réel dès qu'un élément l'est, et les entiers déjà ajoutés passent en réel.
    let mut entier = BigInt::nul();
    let mut reel: Option<f64> = None;
    for element in elements_de(args, 0) {
        match &element {
            Valeur::Entier(n) => match reel.as_mut() {
                Some(total) => *total += en_reel(n),
                None => entier = entier.additioner(n),
            },
            Valeur::Booleen(b) => {
                let un = BigInt::de_i64(if *b { 1 } else { 0 });
                match reel.as_mut() {
                    Some(total) => *total += en_reel(&un),
                    None => entier = entier.additioner(&un),
                }
            }
            Valeur::Reel(r) => {
                let deja = match reel {
                    Some(total) => total,
                    None => en_reel(&entier),
                };
                reel = Some(deja + r);
            }
            autre => {
                return Err(ctx.erreur(format!(
                    "'somme' attend une liste de nombres, mais {} trouvé",
                    nom_type_valeur(autre)
                )))
            }
        }
    }
    Ok(match reel {
        Some(total) => Valeur::Reel(total),
        None => Valeur::Entier(entier),
    })
}

/// Un entier exact en `f64`, comme le ferait Python en l'additionnant à un réel.
fn en_reel(entier: &BigInt) -> f64 {
    entier.vers_texte().parse().unwrap_or(f64::NAN)
}

/// 32 et 33. `minimum(...)` et `maximum(...)`
fn extremum(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
    minimum: bool,
) -> Result<Valeur, ErreurNck> {
    let nom = if minimum { "minimum" } else { "maximum" };
    let valeurs: Vec<Valeur> = if args.len() == 1 {
        match &args[0] {
            Valeur::Liste(l) => l.borrow().clone(),
            autre => {
                return Err(ctx.erreur(format!(
                    "argument 1 de '{nom}' : liste attendue, mais {} fourni",
                    nom_type_valeur(autre)
                )))
            }
        }
    } else {
        args.to_vec()
    };
    if valeurs.is_empty() {
        return Err(ctx.erreur(format!("'{nom}' d'une liste vide")));
    }
    let mut meilleur = valeurs[0].clone();
    for valeur in &valeurs[1..] {
        let ordre = comparer(valeur, &meilleur, _ex)?;
        let meilleur_absolu = if minimum {
            ordre == std::cmp::Ordering::Less
        } else {
            ordre == std::cmp::Ordering::Greater
        };
        if meilleur_absolu {
            meilleur = valeur.clone();
        }
    }
    Ok(meilleur)
}

fn n_minimum(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    extremum(ex, ctx, args, true)
}

fn n_maximum(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    extremum(ex, ctx, args, false)
}

// ---------- 34 à 43 : textes ----------

/// 34. `majuscule(texte)`
fn n_majuscule(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::texte(texte_de(args, 0).to_uppercase()))
}

/// 35. `minuscule(texte)`
fn n_minuscule(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::texte(texte_de(args, 0).to_lowercase()))
}

/// 36. `nettoyer(texte)`
fn n_nettoyer(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::texte(texte_de(args, 0).trim().to_string()))
}

/// 37. `remplacer(texte, ancien, nouveau)`
fn n_remplacer(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let (texte, ancien, nouveau) = (
        texte_de(args, 0),
        texte_de(args, 1),
        texte_de(args, 2),
    );
    // Python : `"".join(texte.split(ancien))`-like, mais `replace` avec un motif
    // vide insère le remplacement entre chaque caractère, aux bornes comprises.
    if ancien.is_empty() {
        let mut sortie = String::new();
        for c in texte.chars() {
            sortie.push_str(&nouveau); // avant chaque caractère…
            sortie.push(c);
        }
        sortie.push_str(&nouveau); // …et à la fin
        return Ok(Valeur::texte(sortie));
    }
    Ok(Valeur::texte(texte.replace(&ancien, &nouveau)))
}

/// 38. `decouper(texte, separateur = "")`
fn n_decouper(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let texte = texte_de(args, 0);
    let separateur = match args.get(1) {
        Some(Valeur::Texte(t)) => t.clone(),
        _ => String::new(),
    };
    if separateur.is_empty() {
        // `s.split("")` lève `ValueError` côté Python : NCK donne les caractères
        // quand aucun séparé n'est fourni, et `str.split()` sinon.
        return Ok(if args.len() > 1 {
            Valeur::liste(texte.chars().map(|c| Valeur::texte(c.to_string())).collect())
        } else {
            Valeur::liste(
                texte
                    .split_whitespace()
                    .map(|morceau| Valeur::texte(morceau))
                    .collect(),
            )
        });
    }
    Ok(Valeur::liste(
        texte
            .split(separateur.as_str())
            .map(|morceau| Valeur::texte(morceau))
            .collect(),
    ))
}

/// 39. `joindre(liste, separateur = "")`
fn n_joindre(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let separateur = texte_de(args, 1);
    let elements = elements_de(args, 0);
    let mut morceaux = Vec::with_capacity(elements.len());
    for element in &elements {
        morceaux.push(vers_texte(element, ex)?);
    }
    Ok(Valeur::texte(morceaux.join(&separateur)))
}

/// 40. `commence_par(texte, prefixe)`
fn n_commence_par(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::booleen(texte_de(args, 0).starts_with(texte_de(args, 1).as_str())))
}

/// 41. `termine_par(texte, suffixe)`
fn n_termine_par(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::booleen(texte_de(args, 0).ends_with(texte_de(args, 1).as_str())))
}

/// 42. `caractere(code)`
fn n_caractere(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let code = match &args[0] {
        Valeur::Entier(n) => n.vers_texte().parse::<i64>().unwrap_or(0),
        _ => 0,
    };
    let valide = (0x0..=0xD7FF).contains(&code) || (0xE000..=0x10FFFF).contains(&code);
    if !valide {
        return Err(ctx.erreur(format!(
            "chr() arg not in range(0x110000): {code}"
        )));
    }
    Ok(Valeur::texte(
        char::from_u32(code as u32).map(|c| c.to_string()).unwrap_or_default(),
    ))
}

/// 43. `code(texte)`
fn n_code(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let texte = texte_de(args, 0);
    let mut caractere = texte.chars();
    match (caractere.next(), caractere.next()) {
        (Some(c), None) => Ok(Valeur::entier(c as u32 as i64)),
        _ => Err(ctx.erreur("'code' attend un texte d'un seul caractère")),
    }
}

// ---------- 44 à 55 : mathématiques ----------

/// 44. `absolu(x)`
fn n_absolu(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match &args[0] {
        Valeur::Entier(n) => Ok(Valeur::Entier(if n.signe() < 0 { n.negatif() } else { n.clone() })),
        Valeur::Reel(r) => Ok(Valeur::Reel(r.abs())),
        autre => Ok(autre.clone()),
    }
}

/// 45. `racine(x)`
fn n_racine(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let x = verser_reel(&args[0])?;
    if x < 0.0 {
        return Err(ctx.erreur("racine carrée d'un nombre négatif"));
    }
    Ok(Valeur::Reel(x.sqrt()))
}

/// 46. `puissance(a, b)` : entier par entier exact, sinon réel.
fn n_puissance(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    match (&args[0], &args[1]) {
        (Valeur::Entier(a), Valeur::Entier(b)) if b.signe() >= 0 => {
            let exposant = b.vers_texte().parse::<u32>().unwrap_or(0);
            let mut resultat = BigInt::de_u64(1);
            for _ in 0..exposant {
                resultat = resultat.multiplier(a);
            }
            Ok(Valeur::Entier(resultat))
        }
        _ => {
            let (a, b) = (verser_reel(&args[0])?, verser_reel(&args[1])?);
            Ok(Valeur::Reel(a.powf(b)))
        }
    }
}

/// 47. `arrondir(x)` -> entier, `arrondir(x, n)` -> réel
///
/// L'arrondi se fait sur la valeur **exacte** du réel, pas sur sa forme
/// décimale : c'est la règle de `round()` de CPython (`round(2.675, 2)` vaut
/// `2.67`, et la moitié va au pair). La mise en forme de Rust applique cette
/// règle, d'où son usage.
fn n_arrondir(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let x = verser_reel(&args[0])?;
    if let Some(Valeur::Entier(n)) = args.get(1) {
        let precision = n.vers_texte().parse::<i32>().unwrap_or(0);
        if precision >= 0 {
            let texte = if precision == 0 {
                format!("{x:.0}")
            } else if precision == 1 {
                format!("{x:.1}")
            } else if precision == 2 {
                format!("{x:.2}")
            } else if precision == 3 {
                format!("{x:.3}")
            } else if precision == 4 {
                format!("{x:.4}")
            } else {
                format!("{x:.p$}", p = precision as usize)
            };
            return Ok(Valeur::Reel(texte.parse().unwrap_or(0.0)));
        }
        // Précision négative : `round(123, -1)` vaut `120.0`.
        let facteur = 10f64.powi(-precision);
        return Ok(Valeur::Reel(arrondi_bancaire(x / facteur) * facteur));
    }
    Ok(Valeur::Entier(BigInt::de_i64(arrondi_bancaire(x) as i64)))
}

/// 48. `plancher(x)`
fn n_plancher(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let x = verser_reel(&args[0])?;
    Ok(Valeur::Entier(BigInt::de_i64(x.floor() as i64)))
}

/// 49. `plafond(x)`
fn n_plafond(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let x = verser_reel(&args[0])?;
    Ok(Valeur::Entier(BigInt::de_i64(x.ceil() as i64)))
}

/// 50. `division_entiere(a, b)` : quotient **tronqué** vers zéro, signe du
/// quotient exact (`-7 // 2` vaut `-3`, contrairement à l'opérateur `//`).
fn n_division_entiere(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let (a, b) = match (&args[0], &args[1]) {
        (Valeur::Entier(a), Valeur::Entier(b)) => (a, b),
        _ => return Ok(args[0].clone()),
    };
    if b.est_nul() {
        return Err(ctx.erreur("division par zéro"));
    }
    let valeur = |n: &BigInt| -> BigInt {
        if n.signe() < 0 {
            n.negatif()
        } else {
            n.clone()
        }
    };
    let quotient = valeur(a).diviser(&valeur(b));
    Ok(Valeur::Entier(if (a.signe() >= 0) == (b.signe() >= 0) {
        quotient
    } else {
        quotient.negatif()
    }))
}

/// Source d'entropie : l'horloge du système, en nanosecondes.
fn entropie() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

/// 51. `aleatoire()`, `aleatoire(a)` (`randint(0, a)`), `aleatoire(a, b)`
fn n_aleatoire(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let brut = entropie();
    match args.len() {
        0 => {
            let fraction = (brut % 1_000_000_000) as f64 / 1_000_000_000.0;
            Ok(Valeur::Reel(fraction))
        }
        1 => {
            let borne = match &args[0] {
                Valeur::Entier(n) => n.vers_texte().parse::<i64>().unwrap_or(0),
                _ => 0,
            };
            if borne < 0 {
                return Err(ctx.erreur("aleatoire() : intervalle vide"));
            }
            // `randint(0, a)` est inclusif des deux bornes.
            Ok(Valeur::Entier(BigInt::de_i64((brut % (borne as u64 + 1)) as i64)))
        }
        _ => {
            let (basse, haute) = match (&args[0], &args[1]) {
                (Valeur::Entier(a), Valeur::Entier(b)) => (a, b),
                _ => return Ok(Valeur::Nul),
            };
            let etendue = haute.soustraire(basse);
            if etendue.signe() < 0 {
                return Err(ctx.erreur("aleatoire() : intervalle vide"));
            }
            let largeur = etendue.vers_texte().parse::<u64>().unwrap_or(0) + 1;
            Ok(Valeur::Entier(
                basse.additioner(&BigInt::de_i64((brut % largeur) as i64)),
            ))
        }
    }
}

/// Horloge monotone du processus, comme `time.perf_counter()`.
fn horloge_monotone() -> f64 {
    use std::sync::OnceLock;
    static DEPART: OnceLock<std::time::Instant> = OnceLock::new();
    let depart = DEPART.get_or_init(std::time::Instant::now);
    depart.elapsed().as_secs_f64()
}

/// 52. `horloge()`
fn n_horloge(_ex: &dyn ExecutionNck, _ctx: &Contexte, _args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::Reel(horloge_monotone()))
}

/// 53. `attendre(secondes)`
fn n_attendre(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    if let Valeur::Reel(secondes) = &args[0] {
        std::thread::sleep(std::time::Duration::from_secs_f64(secondes.max(0.0)));
    }
    Ok(Valeur::Nul)
}

/// 54. `quitter(code = 0)` : signe la sortie, l'interpréteur s'arrête après.
fn n_quitter(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let code = match args.first() {
        Some(Valeur::Entier(n)) => n.vers_texte().parse::<i64>().unwrap_or(0),
        _ => 0,
    };
    ctx.sortie.set(Some(code));
    Ok(Valeur::Nul)
}

/// 55. `verifier(condition, message = "assertion échouée")`
fn n_verifier(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    if verite(&args[0]) {
        return Ok(Valeur::Nul);
    }
    let message = if args.len() > 1 {
        vers_texte(&args[1], ex)?
    } else {
        "assertion échouée".to_string()
    };
    Err(ctx.erreur(message))
}

// ---------- 56 à 65 : fichiers ----------

/// 56. `lire_fichier(chemin)`
fn n_lire_fichier(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let chemin = texte_de(args, 0);
    match std::fs::read(&chemin) {
        Ok(brut) => match String::from_utf8(brut) {
            Ok(texte) => Ok(Valeur::texte(texte)),
            Err(_) => Err(ctx.erreur(format!(
                "\"{chemin}\" n'est pas un fichier texte UTF-8"
            ))),
        },
        Err(exc) => Err(ctx.erreur(erreur_fichier(&exc, &chemin))),
    }
}

/// 57. `lire_lignes(chemin)` : les lignes du fichier, sans leur saut de ligne.
fn n_lire_lignes(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    match n_lire_fichier(_ex, ctx, args) {
        Ok(Valeur::Texte(texte)) => Ok(Valeur::liste(
            splitlines_py(&texte).into_iter().map(Valeur::texte).collect(),
        )),
        Ok(_) => Ok(Valeur::liste(Vec::new())),
        Err(erreur) => Err(erreur),
    }
}

/// 58. `ecrire_fichier(chemin, contenu)`
fn n_ecrire_fichier(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let chemin = texte_de(args, 0);
    let contenu = texte_de(args, 1);
    if let Err(exc) = std::fs::write(&chemin, contenu) {
        return Err(ctx.erreur(erreur_fichier(&exc, &chemin)));
    }
    Ok(Valeur::Nul)
}

/// 59. `ajouter_fichier(chemin, contenu)`
fn n_ajouter_fichier(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let chemin = texte_de(args, 0);
    let contenu = texte_de(args, 1);
    let resultat = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&chemin)
        .and_then(|mut fichier| std::io::Write::write_all(&mut fichier, contenu.as_bytes()));
    if let Err(exc) = resultat {
        return Err(ctx.erreur(erreur_fichier(&exc, &chemin)));
    }
    Ok(Valeur::Nul)
}

/// 60. `fichier_existe(chemin)` : un dossier n'est pas un fichier.
fn n_fichier_existe(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::booleen(
        std::path::Path::new(&texte_de(args, 0)).is_file(),
    ))
}

/// 61. `dossier_existe(chemin)`
fn n_dossier_existe(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::booleen(
        std::path::Path::new(&texte_de(args, 0)).is_dir(),
    ))
}

/// 62. `supprimer_fichier(chemin)`
fn n_supprimer_fichier(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let chemin = texte_de(args, 0);
    if let Err(exc) = std::fs::remove_file(&chemin) {
        return Err(ctx.erreur(erreur_fichier(&exc, &chemin)));
    }
    Ok(Valeur::Nul)
}

/// 63. `creer_dossier(chemin)` : comme `os.makedirs`, donc avec les parents.
fn n_creer_dossier(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let chemin = texte_de(args, 0);
    if let Err(exc) = std::fs::create_dir_all(&chemin) {
        return Err(ctx.erreur(erreur_fichier(&exc, &chemin)));
    }
    Ok(Valeur::Nul)
}

/// 64. `lister_dossier(chemin = ".")` : trié, comme `sorted(os.listdir(…))`.
fn n_lister_dossier(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let chemin = if args.is_empty() { ".".to_string() } else { texte_de(args, 0) };
    let lu = std::fs::read_dir(&chemin);
    match lu {
        Ok(entree) => {
            let mut noms: Vec<String> = entree
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            noms.sort();
            Ok(Valeur::liste(noms.into_iter().map(Valeur::texte).collect()))
        }
        Err(exc) => Err(ctx.erreur(erreur_fichier(&exc, &chemin))),
    }
}

/// 65. `joindre_chemin(...)` : `os.path.join`, segment par segment.
fn n_joindre_chemin(
    _ex: &dyn ExecutionNck,
    _ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let morceaux: Vec<String> = args.iter().enumerate().map(|(i, _)| texte_de(args, i)).collect();
    let mut chemin = String::new();
    for (i, morceau) in morceaux.iter().enumerate() {
        if morceau.is_empty() {
            continue; // `os.path.join("a", "", "b")` vaut `"a/b"`
        }
        if i == 0 || morceau.starts_with('/') {
            chemin = morceau.clone();
        } else if chemin.ends_with('/') {
            chemin.push_str(morceau);
        } else {
            chemin.push('/');
            chemin.push_str(morceau);
        }
    }
    Ok(Valeur::texte(chemin))
}

// ---------- 66 et 67 : JSON ----------

/// Échappement d'une chaîne JSON, à l'identique de `json.dumps(ensure_ascii=False)`.
pub fn json_chaine(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len() + 2);
    sortie.push('"');
    for c in texte.chars() {
        match c {
            '"' => sortie.push_str("\\\""),
            '\\' => sortie.push_str("\\\\"),
            '\u{08}' => sortie.push_str("\\b"),
            '\u{0c}' => sortie.push_str("\\f"),
            '\n' => sortie.push_str("\\n"),
            '\r' => sortie.push_str("\\r"),
            '\t' => sortie.push_str("\\t"),
            autre if (autre as u32) < 0x20 => sortie.push_str(&format!("\\u{:04x}", autre as u32)),
            autre => sortie.push(autre),
        }
    }
    sortie.push('"');
    sortie
}

/// 66. `vers_json(valeur, joli = faux)`
fn n_vers_json(ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let joli = args.get(1).map(verite).unwrap_or(false);
    let mut sortie = String::new();
    json_ecrire(&args[0], ex, "valeur", joli, 0, &mut sortie)?;
    Ok(Valeur::texte(sortie))
}

/// Sérialisation, avec les séparateurs de `json.dumps` : `", "` et `": "` sans
/// indentation, un élément par ligne avec `indent=2`.
fn json_ecrire(
    valeur: &Valeur,
    ex: &dyn ExecutionNck,
    chemin: &str,
    joli: bool,
    niveau: usize,
    sortie: &mut String,
) -> Result<(), ErreurNck> {
    let indentation = |niveau: usize, sortie: &mut String| {
        if joli {
            sortie.push('\n');
            for _ in 0..niveau * 2 {
                sortie.push(' ');
            }
        }
    };
    match valeur {
        Valeur::Nul => sortie.push_str("null"),
        Valeur::Booleen(b) => sortie.push_str(if *b { "true" } else { "false" }),
        Valeur::Entier(n) => sortie.push_str(&n.vers_texte()),
        Valeur::Reel(r) => sortie.push_str(&repr_reel(*r)),
        Valeur::Texte(t) => sortie.push_str(&json_chaine(t)),
        Valeur::Liste(l) => {
            let elements = l.borrow();
            if elements.is_empty() {
                sortie.push_str("[]");
            } else {
                sortie.push('[');
                for (i, element) in elements.iter().enumerate() {
                    if i > 0 {
                        sortie.push_str(if joli { "," } else { ", " });
                    }
                    indentation(niveau + 1, sortie);
                    json_ecrire(
                        element,
                        ex,
                        &format!("{chemin}[{i}]"),
                        joli,
                        niveau + 1,
                        sortie,
                    )?;
                }
                indentation(niveau, sortie);
                sortie.push(']');
            }
        }
        Valeur::Dico(d) => {
            let paires = d.borrow();
            if paires.est_vide() {
                sortie.push_str("{}");
            } else {
                sortie.push('{');
                for (i, (cle, element)) in paires.iter().enumerate() {
                    if i > 0 {
                        sortie.push_str(if joli { "," } else { ", " });
                    }
                    indentation(niveau + 1, sortie);
                    // Les clés non textes deviennent leur texte, comme `_vers_python_json`.
                    let nom = match cle {
                        Valeur::Texte(t) => t.clone(),
                        autre => vers_texte(autre, ex)?,
                    };
                    sortie.push_str(&json_chaine(&nom));
                    sortie.push_str(": ");
                    json_ecrire(
                        element,
                        ex,
                        &format!("{chemin}[{}]", repr_elem(cle, ex)?),
                        joli,
                        niveau + 1,
                        sortie,
                    )?;
                }
                indentation(niveau, sortie);
                sortie.push('}');
            }
        }
        Valeur::Objet(objet) => {
            // Un objet devient son dico de champs.
            let champs = objet.champs.borrow();
            if champs.est_vide() {
                sortie.push_str("{}");
            } else {
                sortie.push('{');
                for (i, (cle, element)) in champs.iter().enumerate() {
                    if i > 0 {
                        sortie.push_str(if joli { "," } else { ", " });
                    }
                    indentation(niveau + 1, sortie);
                    let nom = match cle {
                        Valeur::Texte(t) => t.clone(),
                        _ => String::new(),
                    };
                    sortie.push_str(&json_chaine(&nom));
                    sortie.push_str(": ");
                    json_ecrire(
                        element,
                        ex,
                        &format!("{chemin}.{nom}"),
                        joli,
                        niveau + 1,
                        sortie,
                    )?;
                }
                indentation(niveau, sortie);
                sortie.push('}');
            }
        }
        autre => {
            return Err(ErreurNck::execution(
                format!(
                    "impossible de convertir {chemin} ({}) en JSON",
                    nom_type_valeur(autre)
                ),
                0,
                0,
                "<entrée>",
            ))
        }
    }
    Ok(())
}

/// 67. `depuis_json(texte)`
fn n_depuis_json(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let brut = texte_de(args, 0);
    json_depuis_texte(&brut).map_err(|(message, position)| {
        // Message de Python, avec la ligne et la colonne du caractère fautif.
        let avant = &brut[..position.min(brut.len())];
        let ligne = avant.chars().filter(|&c| c == '\n').count() + 1;
        let colonne = match avant.rfind('\n') {
            Some(dernier) => avant[dernier + 1..].chars().count() + 1,
            None => avant.chars().count() + 1,
        };
        ctx.erreur(format!("JSON invalide : {message} (ligne {ligne}, colonne {colonne})"))
    })
}

/// Analyse d'un JSON, à la `json.loads`. Renvoie `(message, position)` en cas
/// d'échec, la position étant un indice de **caractère** (comme Python).
pub fn json_depuis_texte(brut: &str) -> Result<Valeur, (String, usize)> {
    let caractere: Vec<char> = brut.chars().collect();
    let mut curseur = 0usize;
    let valeur = json_valeur(&caractere, &mut curseur)?;
    sauter_espaces(&caractere, &mut curseur);
    if curseur != caractere.len() {
        return Err(("Extra data".to_string(), curseur));
    }
    Ok(valeur)
}

fn sauter_espaces(caracteres: &[char], curseur: &mut usize) {
    while *curseur < caracteres.len() && matches!(caracteres[*curseur], ' ' | '\t' | '\n' | '\r') {
        *curseur += 1;
    }
}

fn json_valeur(caracteres: &[char], curseur: &mut usize) -> Result<Valeur, (String, usize)> {
    sauter_espaces(caracteres, curseur);
    let Some(&c) = caracteres.get(*curseur) else {
        return Err(("Expecting value".to_string(), *curseur));
    };
    match c {
        '{' => json_dico(caracteres, curseur),
        '[' => json_liste(caracteres, curseur),
        '"' => Ok(Valeur::texte(json_chaine_lue(caracteres, curseur)?)),
        't' if caracteres[*curseur..].starts_with(&['t', 'r', 'u', 'e']) => {
            *curseur += 4;
            Ok(Valeur::booleen(true))
        }
        'f' if caracteres[*curseur..].starts_with(&['f', 'a', 'l', 's', 'e']) => {
            *curseur += 5;
            Ok(Valeur::booleen(false))
        }
        'n' if caracteres[*curseur..].starts_with(&['n', 'u', 'l', 'l']) => {
            *curseur += 4;
            Ok(Valeur::Nul)
        }
        _ if c == '-' || c.is_ascii_digit() => json_nombre(caracteres, curseur),
        _ => Err(("Expecting value".to_string(), *curseur)),
    }
}

fn json_dico(caracteres: &[char], curseur: &mut usize) -> Result<Valeur, (String, usize)> {
    *curseur += 1;
    let mut dico = OrdMap::nouveau();
    sauter_espaces(caracteres, curseur);
    if caracteres.get(*curseur) == Some(&'}') {
        *curseur += 1;
        return Ok(Valeur::Dico(Rc::new(RefCell::new(dico))));
    }
    loop {
        sauter_espaces(caracteres, curseur);
        if caracteres.get(*curseur) != Some(&'"') {
            return Err((
                "Expecting property name enclosed in double quotes".to_string(),
                *curseur,
            ));
        }
        let cle = json_chaine_lue(caracteres, curseur)?;
        sauter_espaces(caracteres, curseur);
        if caracteres.get(*curseur) != Some(&':') {
            return Err(("Expecting ':' delimiter".to_string(), *curseur));
        }
        *curseur += 1;
        let valeur = json_valeur(caracteres, curseur)?;
        dico.mettre(Valeur::texte(cle), valeur);
        sauter_espaces(caracteres, curseur);
        match caracteres.get(*curseur) {
            Some(',') => *curseur += 1,
            Some('}') => {
                *curseur += 1;
                return Ok(Valeur::Dico(Rc::new(RefCell::new(dico))));
            }
            _ => return Err(("Expecting ',' delimiter".to_string(), *curseur)),
        }
    }
}

fn json_liste(caracteres: &[char], curseur: &mut usize) -> Result<Valeur, (String, usize)> {
    *curseur += 1;
    let mut elements = Vec::new();
    sauter_espaces(caracteres, curseur);
    if caracteres.get(*curseur) == Some(&']') {
        *curseur += 1;
        return Ok(Valeur::liste(elements));
    }
    loop {
        elements.push(json_valeur(caracteres, curseur)?);
        sauter_espaces(caracteres, curseur);
        match caracteres.get(*curseur) {
            Some(',') => *curseur += 1,
            Some(']') => {
                *curseur += 1;
                return Ok(Valeur::liste(elements));
            }
            _ => return Err(("Expecting ',' delimiter".to_string(), *curseur)),
        }
    }
}

fn json_chaine_lue(caracteres: &[char], curseur: &mut usize) -> Result<String, (String, usize)> {
    let debut = *curseur;
    *curseur += 1; // le guillemet ouvrant
    let mut sortie = String::new();
    while let Some(&c) = caracteres.get(*curseur) {
        *curseur += 1;
        match c {
            '"' => return Ok(sortie),
            '\\' => {
                let Some(&suivant) = caracteres.get(*curseur) else {
                    return Err(("Unterminated string starting at".to_string(), debut));
                };
                *curseur += 1;
                match suivant {
                    '"' => sortie.push('"'),
                    '\\' => sortie.push('\\'),
                    '/' => sortie.push('/'),
                    'b' => sortie.push('\u{08}'),
                    'f' => sortie.push('\u{0c}'),
                    'n' => sortie.push('\n'),
                    'r' => sortie.push('\r'),
                    't' => sortie.push('\t'),
                    'u' => {
                        if *curseur + 4 > caracteres.len() {
                            return Err(("Invalid \\uXXXX escape".to_string(), *curseur));
                        }
                        let code = u32::from_str_radix(
                            &caracteres[*curseur..*curseur + 4].iter().collect::<String>(),
                            16,
                        )
                        .map_err(|_| ("Invalid \\uXXXX escape".to_string(), *curseur))?;
                        *curseur += 4;
                        sortie.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    _ => return Err(("Invalid \\escape".to_string(), *curseur - 1)),
                }
            }
            c if (c as u32) < 0x20 => {
                return Err((
                    "Invalid control character at".to_string(),
                    *curseur - 1,
                ))
            }
            autre => sortie.push(autre),
        }
    }
    Err(("Unterminated string starting at".to_string(), debut))
}

fn json_nombre(caracteres: &[char], curseur: &mut usize) -> Result<Valeur, (String, usize)> {
    let debut = *curseur;
    if caracteres.get(*curseur) == Some(&'-') {
        *curseur += 1;
    }
    while matches!(caracteres.get(*curseur), Some(c) if c.is_ascii_digit()) {
        *curseur += 1;
    }
    let mut flottant = false;
    if caracteres.get(*curseur) == Some(&'.') {
        flottant = true;
        *curseur += 1;
        while matches!(caracteres.get(*curseur), Some(c) if c.is_ascii_digit()) {
            *curseur += 1;
        }
    }
    if matches!(caracteres.get(*curseur), Some('e') | Some('E')) {
        flottant = true;
        *curseur += 1;
        if matches!(caracteres.get(*curseur), Some('+') | Some('-')) {
            *curseur += 1;
        }
        while matches!(caracteres.get(*curseur), Some(c) if c.is_ascii_digit()) {
            *curseur += 1;
        }
    }
    let brut: String = caracteres[debut..*curseur].iter().collect();
    if flottant {
        return brut
            .parse::<f64>()
            .map(Valeur::Reel)
            .map_err(|_| ("Expecting value".to_string(), debut));
    }
    BigInt::de_texte(&brut)
        .map(Valeur::Entier)
        .ok_or(("Expecting value".to_string(), debut))
}

// ---------- 68 à 71 : date et heure ----------
//
// Les dates NCK sont des instants Unix (des `reel`). Python lit et écrit en heure
// *locale* ; le moteur lit et écrit en UTC, ce qui coïncide avec la version Python
// là où la machine est réglée sur UTC (le cas des conteneurs d'essai).

/// 68. `maintenant()` : instant Unix courant.
fn n_maintenant(_ex: &dyn ExecutionNck, _ctx: &Contexte, _args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::Reel(maintenant_unix()))
}

/// 69. `date(horodatage = maintenant)` : le détail civil d'un instant.
fn n_date(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let instant = match args.first() {
        Some(Valeur::Reel(r)) => *r,
        Some(Valeur::Entier(n)) => n.vers_texte().parse().unwrap_or(0.0),
        Some(autre) => {
            return Err(ctx.erreur(format!(
                "argument 1 de 'date' : reel attendu, mais {} fourni",
                nom_type_valeur(autre)
            )))
        }
        None => maintenant_unix(),
    };
    let (annee, mois, jour) = calendrier(instant);
    let (heure, minute, seconde) = horloge_du_jour(instant);
    let jour_semaine = jour_de_semaine(annee, mois, jour);
    Ok(Valeur::dico(vec![
        (Valeur::texte("annee"), Valeur::entier(annee)),
        (Valeur::texte("mois"), Valeur::entier(mois)),
        (Valeur::texte("jour"), Valeur::entier(jour)),
        (Valeur::texte("heure"), Valeur::entier(heure)),
        (Valeur::texte("minute"), Valeur::entier(minute)),
        (Valeur::texte("seconde"), Valeur::entier(seconde)),
        (Valeur::texte("jour_semaine"), Valeur::entier(jour_semaine)),
    ]))
}

/// Heure, minute et seconde d'un instant (seconde entière, comme `datetime`).
pub fn horloge_du_jour(instant: f64) -> (i64, i64, i64) {
    let seconde_jour = instant.floor().rem_euclid(86400.0);
    (
        (seconde_jour / 3600.0) as i64,
        ((seconde_jour % 3600.0) / 60.0) as i64,
        (seconde_jour % 60.0) as i64,
    )
}

/// `isoweekday()` : lundi = 1, dimanche = 7. L'epoch (jeudi) donne le décalage.
pub fn jour_de_semaine(annee: i64, mois: i64, jour: i64) -> i64 {
    (jours_depuis_epoch(annee, mois, jour) + 3).rem_euclid(7) + 1
}

/// 70. `formater_date(modele = "JJ/MM/AAAA hh:mm:ss", horodatage = maintenant)`
fn n_formater_date(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    let modele = if args.is_empty() {
        "JJ/MM/AAAA hh:mm:ss".to_string()
    } else {
        texte_de(args, 0)
    };
    let instant = match args.get(1) {
        Some(Valeur::Reel(r)) => *r,
        Some(Valeur::Entier(n)) => n.vers_texte().parse().unwrap_or(0.0),
        Some(autre) => {
            return Err(ctx.erreur(format!(
                "argument 2 de 'formater_date' : reel attendu, mais {} fourni",
                nom_type_valeur(autre)
            )))
        }
        None => maintenant_unix(),
    };
    Ok(Valeur::texte(formater_modele(&modele, instant)))
}

/// Remplacement des jetons de `_FORMATS`, dans l'ordre de la table Python, puis
/// mise en forme des codes `strftime` correspondants.
pub fn formater_modele(modele: &str, instant: f64) -> String {
    let (annee, mois, jour) = calendrier(instant);
    let (heure, minute, seconde) = horloge_du_jour(instant);
    let mut resultat = modele.replace('%', "%%");
    // L'ordre de la table `_FORMATS` compte : `AAAA` avant `AA`, `MM` avant… rien.
    let jetons = [
        ("AAAA", format!("{annee:04}")),
        ("AA", format!("{:02}", annee.rem_euclid(100))),
        ("MM", format!("{mois:02}")),
        ("JJ", format!("{jour:02}")),
        ("hh", format!("{heure:02}")),
        ("mm", format!("{minute:02}")),
        ("ss", format!("{seconde:02}")),
    ];
    for (jeton, valeur) in jetons {
        resultat = resultat.replace(jeton, valeur.as_str());
    }
    resultat.replace("%%", "%")
}

/// 71. `creer_date(annee, mois, jour, heure = 0, minute = 0, seconde = 0)`
fn n_creer_date(_ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let partie = |index: usize| -> i64 {
        match args.get(index) {
            Some(Valeur::Entier(n)) => n.vers_texte().parse().unwrap_or(0),
            _ => 0,
        }
    };
    let (annee, mois, jour) = (partie(0), partie(1), partie(2));
    let (heure, minute, seconde) = (partie(3), partie(4), partie(5));
    if !(1..=12).contains(&mois) || jour < 1 || jour > jours_du_mois(annee, mois) {
        return Err(ctx.erreur(format!(
            "date invalide : day is out of range for month"
        )));
    }
    if !(0..=23).contains(&heure) || !(0..=59).contains(&minute) || !(0..=59).contains(&seconde) {
        return Err(ctx.erreur("date invalide : hour must be in 0..24"));
    }
    let jours = jours_depuis_epoch(annee, mois, jour);
    Ok(Valeur::Reel(
        (jours as f64) * 86400.0 + (heure as f64) * 3600.0 + (minute as f64) * 60.0 + seconde as f64,
    ))
}

/// Nombre de jours d'un mois, bissextile compris.
pub fn jours_du_mois(annee: i64, mois: i64) -> i64 {
    match mois {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if annee % 4 == 0 && (annee % 100 != 0 || annee % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    }
}

// ---------- 72 à 75 : système ----------

/// 72. `arguments()` : les arguments passés après le fichier.
fn n_arguments(_ex: &dyn ExecutionNck, ctx: &Contexte, _args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::liste(
        ctx.arguments.iter().map(|a| Valeur::texte(a.clone())).collect(),
    ))
}

/// 73. `variable_env(nom, defaut = "")`
fn n_variable_env(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let nom = texte_de(args, 0);
    let defaut = texte_de(args, 1);
    let valeur = std::env::var(nom).unwrap_or(defaut);
    Ok(Valeur::texte(valeur))
}

/// 74. `dossier_courant()`
fn n_dossier_courant(_ex: &dyn ExecutionNck, _ctx: &Contexte, _args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    Ok(Valeur::texte(
        std::env::current_dir().unwrap_or_default().to_string_lossy().into_owned(),
    ))
}

/// 75. `ecrire_erreur(...)`
fn n_ecrire_erreur(
    ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    ecrire_sur(ex, ctx, args, true)
}

// ---------- 76 à 80 : texte, suite ----------

/// 76. `formater(modele, ...)` : `{}` dans l'ordre, puis `{0}`, `{1}`…
fn n_formater(ex: &dyn ExecutionNck, ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let modele = texte_de(args, 0);
    let morceaux: Vec<&str> = modele.split("{}").collect();
    let emplacements = morceaux.len() - 1;
    if emplacements > args.len() - 1 {
        return Err(ctx.erreur(format!(
            "'formater' : {emplacements} emplacement(s) {{}} mais {} valeur(s)",
            args.len() - 1
        )));
    }
    let mut resultat = morceaux[0].to_string();
    for (i, morceau) in morceaux[1..].iter().enumerate() {
        resultat.push_str(&vers_texte(&args[1 + i], ex)?);
        resultat.push_str(morceau);
    }
    for i in 0..args.len() - 1 {
        let texte = vers_texte(&args[1 + i], ex)?;
        resultat = resultat.replace(&format!("{{{i}}}"), &texte);
    }
    Ok(Valeur::texte(resultat))
}

/// 77. `est_nombre(texte)`
fn n_est_nombre(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let texte = texte_de(args, 0);
    Ok(Valeur::booleen(nombre_texte(texte.trim()).is_ok()))
}

/// 78. `est_entier(texte)` : chiffres, signe optionnel, aucun séparateur.
fn n_est_entier(_ex: &dyn ExecutionNck, _ctx: &Contexte, args: &[Valeur]) -> Result<Valeur, ErreurNck> {
    let texte = texte_de(args, 0);
    let texte = texte.trim();
    let corps = match texte.chars().next() {
        Some('+') | Some('-') => &texte[1..],
        _ => texte,
    };
    Ok(Valeur::booleen(digits(corps)))
}

/// Tous les caractères sont des chiffres (Unicode, comme `str.isdigit`).
fn digits(corps: &str) -> bool {
    !corps.is_empty() && corps.chars().all(|c| c.is_numeric())
}

/// 79. `remplir_gauche(texte, largeur, caractere = " ")`
fn n_remplir_gauche(
    _ex: &dyn ExecutionNck,
    _ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    remplir(texte_de(args, 0), &args[1], &texte_de(args, 2), true)
}

/// 80. `remplir_droite(texte, largeur, caractere = " ")`
fn n_remplir_droite(
    _ex: &dyn ExecutionNck,
    _ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    remplir(texte_de(args, 0), &args[1], &texte_de(args, 2), false)
}

/// `rjust` et `ljust` : le motif ne prend que son premier caractère.
fn remplir(texte: String, largeur: &Valeur, motif: &str, gauche: bool) -> Result<Valeur, ErreurNck> {
    let nombre = match largeur {
        Valeur::Entier(n) => n.vers_texte().parse::<usize>().unwrap_or(0),
        _ => 0,
    };
    let caractere = motif.chars().next().unwrap_or(' ');
    let manque = nombre.saturating_sub(texte.chars().count());
    let remplissage: String = std::iter::repeat(caractere).take(manque).collect();
    Ok(Valeur::texte(if gauche {
        format!("{remplissage}{texte}")
    } else {
        format!("{texte}{remplissage}")
    }))
}

/// `time.time()` : secondes écoulées depuis l'epoch, fraction comprise.
pub fn maintenant_unix() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Jours entre l'epoch et une date du calendrier grégorien (algorithme de
/// Howard Hinnant, celui que reprend `datetime` pour ses conversions).
pub fn jours_depuis_epoch(annee: i64, mois: i64, jour: i64) -> i64 {
    // Janvier et février comptent pour l'année précédente : un décalage de
    // mars rend le cycle bissextile contiguous.
    let a = annee - i64::from(mois <= 2);
    let ere = if a >= 0 { a } else { a - 399 }.div_euclid(400);
    let annee_ere = a - ere * 400; // [0, 399]
    let mois_decale = if mois > 2 { mois - 3 } else { mois + 9 }; // [0, 11]
    let jour_annee = (153 * mois_decale + 2) / 5 + jour - 1; // [0, 365]
    let jour_ere =
        annee_ere * 365 + annee_ere / 4 - annee_ere / 100 + jour_annee; // [0, 146096]
    ere * 146097 + jour_ere - 719468
}

/// Une année bissextile, règle grégorienne.
pub fn est_bissextile(annee: i64) -> bool {
    annee % 4 == 0 && (annee % 100 != 0 || annee % 400 == 0)
}

/// `(année, mois, jour)` d'un instant Unix, exprimé en **secondes**.
pub fn calendrier(secondes: f64) -> (i64, i64, i64) {
    // Le calendrier compte des jours : la date d'un instant est celle de son
    // premier instant de journée (les fuseaux horaires n'interviennent pas).
    let jours = (secondes / 86400.0).floor() as i64;
    let z = jours + 719468;
    let ere = if z >= 0 { z } else { z - 146096 }.div_euclid(146097);
    let jour_ere = z - ere * 146097; // [0, 146096]
    let annee_ere = (jour_ere - jour_ere / 1460 + jour_ere / 36524 - jour_ere / 146096) / 365;
    let jour_annee = jour_ere - (365 * annee_ere + annee_ere / 4 - annee_ere / 100);
    let mois_decale = (5 * jour_annee + 2) / 153; // [0, 11]
    let jour = jour_annee - (153 * mois_decale + 2) / 5 + 1; // [1, 31]
    let mois = if mois_decale < 10 { mois_decale + 3 } else { mois_decale - 9 };
    let mut annee = annee_ere + ere * 400;
    annee += i64::from(mois <= 2);
    (annee, mois, jour)
}

// ================================================= dispatch des natives

/// Les 80 noms natifs, dans l'ordre de la table du vérificateur.
pub const NOMS_NATIFS: [&str; 80] = [
    "ecrire", "lire", "texte", "entier", "reel", "booleen", "type_de", "est_un", "longueur",
    "intervalle", "ajouter", "retirer", "inserer", "contient", "cles", "valeurs", "obtenir",
    "fusionner", "position", "appliquer", "filtrer", "chaque", "trouver", "tous", "au_moins_un",
    "reduire", "trier", "inverser", "copier", "tranche", "somme", "minimum", "maximum",
    "majuscule", "minuscule", "nettoyer", "remplacer", "decouper", "joindre", "commence_par",
    "termine_par", "caractere", "code", "absolu", "racine", "puissance", "arrondir", "plancher",
    "plafond", "division_entiere", "aleatoire", "horloge", "attendre", "quitter", "verifier",
    "lire_fichier", "lire_lignes", "ecrire_fichier", "ajouter_fichier", "fichier_existe",
    "dossier_existe", "supprimer_fichier", "creer_dossier", "lister_dossier", "joindre_chemin",
    "vers_json", "depuis_json", "maintenant", "date", "formater_date", "creer_date", "arguments",
    "variable_env", "dossier_courant", "ecrire_erreur", "formater", "est_nombre", "est_entier",
    "remplir_gauche", "remplir_droite",
];

/// Appelle une fonction native par son nom.
///
/// L'arité et les types sont déjà garantis par le vérificateur
/// (`verificateur::natifs()`) : cette fonction ne rejoue pas ces contrôles. Un
/// appel direct avec un nombre d'arguments inattendu est une erreur de
/// programme, pas une erreur NCK.
pub fn appeler_native(
    nom: &str,
    ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, ErreurNck> {
    match nom {
        "ecrire" => n_ecrire(ex, ctx, args),
        "lire" => n_lire(ex, ctx, args),
        "texte" => n_texte(ex, ctx, args),
        "entier" => n_entier(ex, ctx, args),
        "reel" => n_reel(ex, ctx, args),
        "booleen" => n_booleen(ex, ctx, args),
        "type_de" => n_type_de(ex, ctx, args),
        "est_un" => n_est_un(ex, ctx, args),
        "longueur" => n_longueur(ex, ctx, args),
        "intervalle" => n_intervalle(ex, ctx, args),
        "ajouter" => n_ajouter(ex, ctx, args),
        "retirer" => n_retirer(ex, ctx, args),
        "inserer" => n_inserer(ex, ctx, args),
        "contient" => n_contient(ex, ctx, args),
        "cles" => n_cles(ex, ctx, args),
        "valeurs" => n_valeurs(ex, ctx, args),
        "obtenir" => n_obtenir(ex, ctx, args),
        "fusionner" => n_fusionner(ex, ctx, args),
        "position" => n_position(ex, ctx, args),
        "appliquer" => n_appliquer(ex, ctx, args),
        "filtrer" => n_filtrer(ex, ctx, args),
        "chaque" => n_chaque(ex, ctx, args),
        "trouver" => n_trouver(ex, ctx, args),
        "tous" => n_tous(ex, ctx, args),
        "au_moins_un" => n_au_moins_un(ex, ctx, args),
        "reduire" => n_reduire(ex, ctx, args),
        "trier" => n_trier(ex, ctx, args),
        "inverser" => n_inverser(ex, ctx, args),
        "copier" => n_copier(ex, ctx, args),
        "tranche" => n_tranche(ex, ctx, args),
        "somme" => n_somme(ex, ctx, args),
        "minimum" => n_minimum(ex, ctx, args),
        "maximum" => n_maximum(ex, ctx, args),
        "majuscule" => n_majuscule(ex, ctx, args),
        "minuscule" => n_minuscule(ex, ctx, args),
        "nettoyer" => n_nettoyer(ex, ctx, args),
        "remplacer" => n_remplacer(ex, ctx, args),
        "decouper" => n_decouper(ex, ctx, args),
        "joindre" => n_joindre(ex, ctx, args),
        "commence_par" => n_commence_par(ex, ctx, args),
        "termine_par" => n_termine_par(ex, ctx, args),
        "caractere" => n_caractere(ex, ctx, args),
        "code" => n_code(ex, ctx, args),
        "absolu" => n_absolu(ex, ctx, args),
        "racine" => n_racine(ex, ctx, args),
        "puissance" => n_puissance(ex, ctx, args),
        "arrondir" => n_arrondir(ex, ctx, args),
        "plancher" => n_plancher(ex, ctx, args),
        "plafond" => n_plafond(ex, ctx, args),
        "division_entiere" => n_division_entiere(ex, ctx, args),
        "aleatoire" => n_aleatoire(ex, ctx, args),
        "horloge" => n_horloge(ex, ctx, args),
        "attendre" => n_attendre(ex, ctx, args),
        "quitter" => n_quitter(ex, ctx, args),
        "verifier" => n_verifier(ex, ctx, args),
        "lire_fichier" => n_lire_fichier(ex, ctx, args),
        // -- base de données (ajout post-portage, hors table figée) ---------
        "base_ouvrir" => crate::natifs_sqlite::base_ouvrir(ex, ctx, args),
        "base_fermer" => crate::natifs_sqlite::base_fermer(ex, ctx, args),
        "base_executer" => crate::natifs_sqlite::base_executer(ex, ctx, args),
        "base_lire" => crate::natifs_sqlite::base_lire(ex, ctx, args),
        "base_derniere_erreur" => crate::natifs_sqlite::base_derniere_erreur(ex, ctx, args),
        "base_dernier_identifiant" => {
            crate::natifs_sqlite::base_dernier_identifiant(ex, ctx, args)
        }
        "base_version" => crate::natifs_sqlite::base_version(ex, ctx, args),
        "lire_lignes" => n_lire_lignes(ex, ctx, args),
        "ecrire_fichier" => n_ecrire_fichier(ex, ctx, args),
        "ajouter_fichier" => n_ajouter_fichier(ex, ctx, args),
        "fichier_existe" => n_fichier_existe(ex, ctx, args),
        "dossier_existe" => n_dossier_existe(ex, ctx, args),
        "supprimer_fichier" => n_supprimer_fichier(ex, ctx, args),
        "creer_dossier" => n_creer_dossier(ex, ctx, args),
        "lister_dossier" => n_lister_dossier(ex, ctx, args),
        "joindre_chemin" => n_joindre_chemin(ex, ctx, args),
        "vers_json" => n_vers_json(ex, ctx, args),
        "depuis_json" => n_depuis_json(ex, ctx, args),
        "maintenant" => n_maintenant(ex, ctx, args),
        "date" => n_date(ex, ctx, args),
        "formater_date" => n_formater_date(ex, ctx, args),
        "creer_date" => n_creer_date(ex, ctx, args),
        "arguments" => n_arguments(ex, ctx, args),
        "variable_env" => n_variable_env(ex, ctx, args),
        "dossier_courant" => n_dossier_courant(ex, ctx, args),
        "ecrire_erreur" => n_ecrire_erreur(ex, ctx, args),
        "formater" => n_formater(ex, ctx, args),
        "est_nombre" => n_est_nombre(ex, ctx, args),
        "est_entier" => n_est_entier(ex, ctx, args),
        "remplir_gauche" => n_remplir_gauche(ex, ctx, args),
        "remplir_droite" => n_remplir_droite(ex, ctx, args),
        autre => Err(ErreurNck::execution(
            format!("fonction native inconnue : '{autre}'"),
            0,
            0,
            "<entrée>",
        )),
    }
}

#[cfg(test)]
mod calibration {
    //! Banc de parité avec `nck/natifs.py`.
    //!
    //! Lancé par ``outils/parity_execution.py` (supprimé en P8) --natifs`, qui écrit la liste des cas
    //! fichier et evaluate les mêmes cas des deux côtés. Sans `NCK_CALIBRE`, le
    //! test ne fait rien : il reste vert dans `cargo test` ordinaire.

    use super::*;

    /// Exécuteur sans méthode ni fonction : les natives d'ordre supérieur ne
    /// sont pas dans le corpus de calibration.
    struct Rien;

    impl ExecutionNck for Rien {
        fn appeler_methode(
            &self,
            objet: &Rc<ObjetNck>,
            methode: &str,
            _args: &[Valeur],
        ) -> Result<Valeur, ErreurNck> {
            Err(ErreurNck::execution(
                erreur_methode_absente(&objet.classe.nom, methode),
                0,
                0,
                "<calibre>",
            ))
        }

        fn appeler_valeur(
            &self,
            _fonction: &Valeur,
            _args: &[Valeur],
        ) -> Result<Valeur, ErreurNck> {
            Err(ErreurNck::execution("appel impossible", 0, 0, "<calibre>"))
        }
    }

    #[test]
    fn calibration() {
        let Ok(chemin) = std::env::var("NCK_CALIBRE") else {
            return; // pas de calibration demandée
        };
        // Les cas fichiers utilisent des chemins relatifs : le test travaille
        // dans un dossier temporaire fourni par le banc.
        if let Ok(dossier) = std::env::var("NCK_CALIBRE_DIR") {
            std::env::set_current_dir(dossier).expect("dossier de calibration");
        }
        let brut = std::fs::read_to_string(&chemin).expect("lisibilité du fichier de cas");
        let cas = json_depuis_texte(&brut).expect("cas.json valide");
        let ex = Rien;
        let ctx = Contexte {
            fichier: "<calibre>",
            arguments: &[],
            sortie: Rc::new(std::cell::Cell::new(None)),
        };
        let Valeur::Liste(paires) = cas else {
            panic!("le fichier de cas doit être une liste");
        };
        for paire in paires.borrow().iter() {
            let Valeur::Liste(champs) = paire else {
                panic!("chaque cas est une paire [nom, arguments]");
            };
            let champs = champs.borrow().clone();
            let Valeur::Texte(nom) = &champs[0] else {
                panic!("le nom d'un cas est un texte");
            };
            let Valeur::Liste(arguments) = &champs[1] else {
                panic!("les arguments d'un cas sont une liste");
            };
            let arguments = arguments.borrow().clone();
            let resultat = appeler_native(nom.as_str(), &ex, &ctx, &arguments);
            let texte = match resultat {
                // Les sauts de ligne sont échappés : la comparaison du banc se
                // fait ligne à ligne.
                Ok(valeur) => vers_texte(&valeur, &ex)
                    .unwrap_or_default()
                    .replace('\n', "\\n"),
                Err(erreur) => format!("!! {}", erreur.message),
            };
            println!("{nom} | {texte}");
        }
    }
}


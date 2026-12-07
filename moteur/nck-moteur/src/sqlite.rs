//! SQLite **sans dépendance ni en-tête C** — chargement dynamique de la
//! bibliothèque (`dlopen`/`dlsym`).
//!
//! # Pourquoi pas `rusqlite` ou `-lsqlite3` ?
//!
//! Le moteur n'a **aucune dépendance externe** (`Cargo.toml` : pas d'accès
//! crates.io depuis l'environnement de développement), et la CI n'installe pas
//! `libsqlite3-dev`. Lier statiquement demanderait les en-têtes et le lien
//! `libsqlite3.so`, absents des runners tels que configurés. Le chargement
//! dynamique ne demande **ni crate, ni en-tête, ni bibliothèque à la
//! compilation** : il ouvre la bibliothèque au premier usage, exactement comme
//! le fait un greffon. C'est la seule voie compatible avec la règle
//! « zéro dépendance » du dépôt.
//!
//! # Plateformes
//!
//! | Système | Bibliothèque cherchée |
//! |---|---|
//! | Linux | `libsqlite3.so.0`, `libsqlite3.so` |
//! | macOS | `libsqlite3.dylib`, `/usr/lib/libsqlite3.dylib` |
//! | Windows | `sqlite3.dll`, `winsqlite3.dll` (fournie par Windows 10+) |
//!
//! `winsqlite3.dll` est présente sur toute installation Windows 10 ou
//! ultérieure : elle expose la même ABI `sqlite3_*`. Si aucune bibliothèque
//! n'est trouvée, `ouvrir_bibliotheque` rend une erreur **claire et
//! attrapable** en NCK, jamais un plantage.
//!
//! # Sécurité
//!
//! Toute valeur passe par `sqlite3_bind_*` : le SQL fourni par l'utilisateur
//! n'est **jamais** concaténé avec des données, donc l'injection est
//! impossible par construction. Seul le texte SQL lui-même est exécuté — c'est
//! le rôle de la native.
//!
//! # Sécurité mémoire
//!
//! Ce module est du `unsafe` FFI : chaque pointeur rendu par SQLite est
//! vérifié non nul avant usage, chaque `prepare` est apparié à un `finalize`
//! (y compris en cas d'erreur de liaison, via un garde RAII), et le texte rendu
//! par `sqlite3_column_text` est **copié** avant le prochain `step`.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::OnceLock;

/// Codes de retour SQLite dont ce module a besoin.
pub const SQLITE_OK: c_int = 0;
pub const SQLITE_ROW: c_int = 100;
pub const SQLITE_DONE: c_int = 101;

/// Types de colonne (`sqlite3_column_type`).
pub const SQLITE_INTEGER: c_int = 1;
pub const SQLITE_FLOAT: c_int = 2;
pub const SQLITE_TEXT: c_int = 3;
pub const SQLITE_BLOB: c_int = 4;
#[allow(dead_code)] // présent pour la symétrie de la table des types
pub const SQLITE_NULL: c_int = 5;

/// `SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_URI`.
const OUVRIR_LECTURE_ECRITURE: c_int = 0x0000_0002;
const OUVRIR_CREER: c_int = 0x0000_0004;

// --------------------------------------------------------------- signatures
//
// On ne redéclare que les quatorze fonctions utilisées, avec leur signature
// réelle de `sqlite3.h`. `sqlite3_exec` et `sqlite3_open_v2` prennent des
// pointeurs de rappel que l'on n'utilise pas : `c_void` suffit et évite de
// dépendre de la convention d'appel des callbacks.

type Fn_libversion = unsafe extern "C" fn() -> *const c_char;
type Fn_open_v2 =
    unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type Fn_close_v2 = unsafe extern "C" fn(*mut c_void) -> c_int;
type Fn_exec = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    *mut c_void,
    *mut c_void,
    *mut *mut c_char,
) -> c_int;
type Fn_errmsg = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type Fn_prepare_v2 = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    c_int,
    *mut *mut c_void,
    *mut *const c_char,
) -> c_int;
type Fn_finalize = unsafe extern "C" fn(*mut c_void) -> c_int;
type Fn_bind_int64 = unsafe extern "C" fn(*mut c_void, c_int, i64) -> c_int;
type Fn_bind_double = unsafe extern "C" fn(*mut c_void, c_int, f64) -> c_int;
type Fn_bind_text =
    unsafe extern "C" fn(*mut c_void, c_int, *const c_char, c_int, *mut c_void) -> c_int;
type Fn_bind_null = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type Fn_step = unsafe extern "C" fn(*mut c_void) -> c_int;
type Fn_column_type = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type Fn_column_int64 = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
type Fn_column_double = unsafe extern "C" fn(*mut c_void, c_int) -> f64;
type Fn_column_text = unsafe extern "C" fn(*mut c_void, c_int) -> *const u8;
type Fn_column_name = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
type Fn_column_count = unsafe extern "C" fn(*mut c_void) -> c_int;
type Fn_bind_parameter_count = unsafe extern "C" fn(*mut c_void) -> c_int;
type Fn_changes = unsafe extern "C" fn(*mut c_void) -> c_int;
type Fn_last_insert_rowid = unsafe extern "C" fn(*mut c_void) -> i64;
type Fn_free = unsafe extern "C" fn(*mut c_void);

/// Pointeurs résolus une seule fois, au premier usage.
pub struct Bibliotheque {
    pub version: Fn_libversion,
    open_v2: Fn_open_v2,
    close_v2: Fn_close_v2,
    exec: Fn_exec,
    errmsg: Fn_errmsg,
    prepare_v2: Fn_prepare_v2,
    finalize: Fn_finalize,
    bind_int64: Fn_bind_int64,
    bind_double: Fn_bind_double,
    bind_text: Fn_bind_text,
    bind_null: Fn_bind_null,
    step: Fn_step,
    column_type: Fn_column_type,
    column_int64: Fn_column_int64,
    column_double: Fn_column_double,
    column_text: Fn_column_text,
    column_name: Fn_column_name,
    column_count: Fn_column_count,
    bind_parameter_count: Fn_bind_parameter_count,
    changes: Fn_changes,
    last_insert_rowid: Fn_last_insert_rowid,
    /// `sqlite3_free` n'est pas garantie sur `winsqlite3.dll` : résolution
    /// tolérante, `None` si le symbole manque.
    free: Option<Fn_free>,
}

// `dlsym` rend un `void *` : on le convertit vers la signature attendue. La
// conversion transite par `*mut c_void` pour rester valide sur les ABIs où les
// pointeurs de fonction ont une taille différente.
#[allow(clippy::missing_transmute_annotations)]
macro_rules! symbole {
    ($handle:expr, $nom:literal, $type:ty) => {{
        let brut = unsafe { dlsym($handle, concat!($nom, "\0").as_ptr() as *const c_char) };
        if brut.is_null() {
            return Err(format!("symbole `{}` introuvable dans la bibliothèque SQLite", $nom));
        }
        unsafe { std::mem::transmute::<*mut c_void, $type>(brut) }
    }};
}

/// Même chose que [`symbole!`], mais rend `None` au lieu d'échouer : pour les
/// fonctions dont la présence n'est pas garantie sur toutes les plateformes.
macro_rules! symbole_optionnel {
    ($handle:expr, $nom:literal, $type:ty) => {{
        let brut = unsafe { dlsym($handle, concat!($nom, "\0").as_ptr() as *const c_char) };
        if brut.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute::<*mut c_void, $type>(brut) })
        }
    }};
}

impl Bibliotheque {
    fn charger() -> Result<Bibliotheque, String> {
        let handle = ouvrir_bibliotheque()?;
        // `handle` n'est jamais refermé : la bibliothèque vit aussi longtemps
        // que le programme, comme une dépendance liée normalement.
        let bibliotheque = Bibliotheque {
            version: symbole!(handle, "sqlite3_libversion", Fn_libversion),
            open_v2: symbole!(handle, "sqlite3_open_v2", Fn_open_v2),
            close_v2: symbole!(handle, "sqlite3_close_v2", Fn_close_v2),
            exec: symbole!(handle, "sqlite3_exec", Fn_exec),
            errmsg: symbole!(handle, "sqlite3_errmsg", Fn_errmsg),
            prepare_v2: symbole!(handle, "sqlite3_prepare_v2", Fn_prepare_v2),
            finalize: symbole!(handle, "sqlite3_finalize", Fn_finalize),
            bind_int64: symbole!(handle, "sqlite3_bind_int64", Fn_bind_int64),
            bind_double: symbole!(handle, "sqlite3_bind_double", Fn_bind_double),
            bind_text: symbole!(handle, "sqlite3_bind_text", Fn_bind_text),
            bind_null: symbole!(handle, "sqlite3_bind_null", Fn_bind_null),
            step: symbole!(handle, "sqlite3_step", Fn_step),
            column_type: symbole!(handle, "sqlite3_column_type", Fn_column_type),
            column_int64: symbole!(handle, "sqlite3_column_int64", Fn_column_int64),
            column_double: symbole!(handle, "sqlite3_column_double", Fn_column_double),
            column_text: symbole!(handle, "sqlite3_column_text", Fn_column_text),
            column_name: symbole!(handle, "sqlite3_column_name", Fn_column_name),
            column_count: symbole!(handle, "sqlite3_column_count", Fn_column_count),
            bind_parameter_count: symbole!(
                handle,
                "sqlite3_bind_parameter_count",
                Fn_bind_parameter_count
            ),
            changes: symbole!(handle, "sqlite3_changes", Fn_changes),
            last_insert_rowid: symbole!(
                handle,
                "sqlite3_last_insert_rowid",
                Fn_last_insert_rowid
            ),
            // Optionnel : absence tolérée (voir le commentaire du champ).
            free: symbole_optionnel!(handle, "sqlite3_free", Fn_free),
        };
        Ok(bibliotheque)
    }

    pub fn version(&self) -> String {
        unsafe {
            let p = (self.version)();
            if p.is_null() {
                return String::new();
            }
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

/// La bibliothèque, chargée une seule fois pour tout le processus.
pub fn bibliotheque() -> Result<&'static Bibliotheque, String> {
    static INSTANCE: OnceLock<Result<Bibliotheque, String>> = OnceLock::new();
    match INSTANCE.get_or_init(Bibliotheque::charger) {
        Ok(b) => Ok(b),
        Err(message) => Err(message.clone()),
    }
}

// ------------------------------------------------------- chargement système

// Linux : `dlopen` vit dans `libdl`, bibliothèque vide depuis glibc 2.34 (les
// symboles sont passés dans la libc) mais dont l'attribut reste accepté.
// macOS : les fonctions sont dans la libc système et **aucune** bibliothèque
// `libdl` n'existe — y lier échouerait.
#[cfg(all(unix, not(target_os = "macos")))]
#[link(name = "dl")]
extern "C" {
    fn dlopen(nom: *const c_char, drapeaux: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, nom: *const c_char) -> *mut c_void;
}

#[cfg(target_os = "macos")]
extern "C" {
    fn dlopen(nom: *const c_char, drapeaux: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, nom: *const c_char) -> *mut c_void;
}

#[cfg(unix)]
const DL_OUVRIR_PAESSEUX: c_int = 0x00102; // RTLD_NOW | RTLD_GLOBAL

/// Noms candidats, dans l'ordre d'essai.
#[cfg(target_os = "linux")]
const NOMS_BIBLIOTHEQUE: &[&str] = &[
    "libsqlite3.so.0",
    "libsqlite3.so",
    "/usr/lib/x86_64-linux-gnu/libsqlite3.so.0",
    "/usr/lib/aarch64-linux-gnu/libsqlite3.so.0",
    "/usr/lib/libsqlite3.so.0",
];

#[cfg(target_os = "macos")]
const NOMS_BIBLIOTHEQUE: &[&str] = &[
    "/usr/lib/libsqlite3.dylib",
    "libsqlite3.dylib",
    "/opt/homebrew/opt/sqlite/lib/libsqlite3.dylib",
];

#[cfg(target_os = "windows")]
const NOMS_BIBLIOTHEQUE: &[&str] = &["winsqlite3.dll", "sqlite3.dll"];

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
const NOMS_BIBLIOTHEQUE: &[&str] = &[];

#[cfg(unix)]
fn ouvrir_bibliotheque() -> Result<*mut c_void, String> {
    for nom in NOMS_BIBLIOTHEQUE {
        let Ok(c_nom) = CString::new(*nom) else {
            continue;
        };
        let handle = unsafe { dlopen(c_nom.as_ptr(), DL_OUVRIR_PAESSEUX) };
        if !handle.is_null() {
            return Ok(handle);
        }
    }
    Err(format!(
        "bibliothèque SQLite introuvable (essayé : {})",
        NOMS_BIBLIOTHEQUE.join(", ")
    ))
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(nom: *const c_char) -> *mut c_void;
}

#[cfg(windows)]
fn ouvrir_bibliotheque() -> Result<*mut c_void, String> {
    for nom in NOMS_BIBLIOTHEQUE {
        let Ok(c_nom) = CString::new(*nom) else {
            continue;
        };
        let handle = unsafe { LoadLibraryA(c_nom.as_ptr()) };
        if !handle.is_null() {
            return Ok(handle);
        }
    }
    Err(format!(
        "bibliothèque SQLite introuvable (essayé : {})",
        NOMS_BIBLIOTHEQUE.join(", ")
    ))
}

#[cfg(not(any(unix, windows)))]
fn ouvrir_bibliotheque() -> Result<*mut c_void, String> {
    Err("SQLite n'est pas pris en charge sur cette plateforme".to_string())
}

// `unsafe` sur **toutes** les plateformes : les `extern` Unix le sont d'office,
// et la version Windows appelle un `extern "system"`. Une signature homogène
// évite un `unsafe` superflu d'un côté et manquant de l'autre.
#[cfg(windows)]
unsafe fn dlsym(handle: *mut c_void, nom: *const c_char) -> *mut c_void {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetProcAddress(module: *mut c_void, nom: *const c_char) -> *mut c_void;
    }
    GetProcAddress(handle, nom)
}

#[cfg(not(any(unix, windows)))]
unsafe fn dlsym(_handle: *mut c_void, _nom: *const c_char) -> *mut c_void {
    std::ptr::null_mut()
}

// -------------------------------------------------------------------- base

/// Une connexion ouverte. Le pointeur est brut : la base vit tant que
/// `fermer` n'a pas été appelé, et les natives empêchent l'usage après
/// fermeture (la connexion est retirée de l'état avant `close`).
pub struct Base {
    pub pointeur: *mut c_void,
}

// La connexion SQLite est sûre à transmettre entre threads en mode série
// (compilation par défaut) : c'est ce que déclare `rusqlite` de la même
// manière. Aucune native n'expose de concurrence aujourd'hui, mais le type
// doit rester utilisable dans une `Rc`/`Arc` si besoin.
unsafe impl Send for Base {}

impl Base {
    pub fn ouvrir(chemin: &str) -> Result<Base, String> {
        let bibliotheque = bibliotheque()?;
        let c_chemin = CString::new(chemin).map_err(|_| "chemin contient un octet nul".to_string())?;
        let mut pointeur: *mut c_void = std::ptr::null_mut();
        let code = unsafe {
            (bibliotheque.open_v2)(
                c_chemin.as_ptr(),
                &mut pointeur,
                OUVRIR_LECTURE_ECRITURE | OUVRIR_CREER,
                std::ptr::null(),
            )
        };
        if code != SQLITE_OK || pointeur.is_null() {
            let message = if pointeur.is_null() {
                format!("ouverture de « {chemin} » impossible (code {code})")
            } else {
                let m = unsafe { message_erreur(bibliotheque, pointeur) };
                unsafe { (bibliotheque.close_v2)(pointeur) };
                m
            };
            return Err(message);
        }
        Ok(Base { pointeur })
    }

    pub fn fermer(&mut self) -> Result<(), String> {
        if self.pointeur.is_null() {
            return Ok(());
        }
        let bibliotheque = bibliotheque()?;
        let code = unsafe { (bibliotheque.close_v2)(self.pointeur) };
        self.pointeur = std::ptr::null_mut();
        if code != SQLITE_OK {
            return Err(format!("fermeture de la base impossible (code {code})"));
        }
        Ok(())
    }

    pub fn message(&self) -> String {
        match bibliotheque() {
            Ok(b) => unsafe { message_erreur(b, self.pointeur) },
            Err(e) => e,
        }
    }

    /// `sqlite3_exec` : instructions sans résultat (DDL, INSERT sans
    /// paramètres, `BEGIN`/`COMMIT`).
    pub fn executer(&self, sql: &str) -> Result<(), String> {
        let bibliotheque = bibliotheque()?;
        let c_sql = CString::new(sql).map_err(|_| "requête contient un octet nul".to_string())?;
        let mut erreur: *mut c_char = std::ptr::null_mut();
        let code = unsafe {
            (bibliotheque.exec)(
                self.pointeur,
                c_sql.as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut erreur,
            )
        };
        if code != SQLITE_OK {
            let mut message = if erreur.is_null() {
                unsafe { message_erreur(bibliotheque, self.pointeur) }
            } else {
                let m = unsafe { CStr::from_ptr(erreur) }
                    .to_string_lossy()
                    .into_owned();
                liberer_message(bibliotheque, erreur);
                m
            };
            if message.is_empty() {
                message = format!("requête refusée (code {code})");
            }
            return Err(message);
        }
        Ok(())
    }

    pub fn lignes_modifiees(&self) -> i64 {
        bibliotheque()
            .map(|b| unsafe { (b.changes)(self.pointeur) } as i64)
            .unwrap_or(0)
    }

    pub fn dernier_identifiant(&self) -> i64 {
        bibliotheque()
            .map(|b| unsafe { (b.last_insert_rowid)(self.pointeur) })
            .unwrap_or(0)
    }

    /// Prépare, lie les paramètres, exécute et lit **toutes** les lignes.
    ///
    /// Rend `(colonnes, lignes)`. Le `finalize` est garanti par [`Requete`].
    pub fn interroger(
        &self,
        sql: &str,
        parametres: &[Parametre],
    ) -> Result<(Vec<String>, Vec<Vec<Cellule>>), String> {
        let mut requete = self.preparer(sql)?;
        requete.lier(parametres)?;
        let colonnes = requete.colonnes()?;
        let lignes = requete.lignes()?;
        Ok((colonnes, lignes))
    }

    pub fn preparer(&self, sql: &str) -> Result<Requete<'_>, String> {
        let bibliotheque = bibliotheque()?;
        let c_sql = CString::new(sql).map_err(|_| "requête contient un octet nul".to_string())?;
        let mut pointeur: *mut c_void = std::ptr::null_mut();
        let code = unsafe {
            (bibliotheque.prepare_v2)(
                self.pointeur,
                c_sql.as_ptr(),
                -1,
                &mut pointeur,
                std::ptr::null_mut(),
            )
        };
        if code != SQLITE_OK {
            let message = unsafe { message_erreur(bibliotheque, self.pointeur) };
            return Err(if message.is_empty() {
                format!("préparation de la requête refusée (code {code})")
            } else {
                message
            });
        }
        if pointeur.is_null() {
            return Err("préparation de la requête : instruction vide".to_string());
        }
        Ok(Requete {
            base: self,
            pointeur,
        })
    }
}

/// Une instruction préparée. Le `Drop` fait le `finalize` : aucune fuite, même
/// si une liaison ou une lecture échoue.
pub struct Requete<'a> {
    base: &'a Base,
    pointeur: *mut c_void,
}

impl Drop for Requete<'_> {
    fn drop(&mut self) {
        if let Ok(b) = bibliotheque() {
            unsafe { (b.finalize)(self.pointeur) };
        }
    }
}

/// Un paramètre lié (`?1`, `?2`…).
#[derive(Debug)]
pub enum Parametre {
    Nul,
    Entier(i64),
    Reel(f64),
    Texte(String),
}

/// Une valeur de colonne lue.
#[derive(Debug)]
pub enum Cellule {
    Nul,
    Entier(i64),
    Reel(f64),
    Texte(String),
    Blob(usize),
}

impl Requete<'_> {
    pub fn nombre_parametres(&self) -> usize {
        match bibliotheque() {
            Ok(b) => (unsafe { (b.bind_parameter_count)(self.pointeur) }) as usize,
            Err(_) => 0,
        }
    }

    pub fn lier(&mut self, parametres: &[Parametre]) -> Result<(), String> {
        let attendus = self.nombre_parametres();
        if parametres.len() != attendus {
            return Err(format!(
                "la requête attend {attendus} paramètre(s), {} fourni(s)",
                parametres.len()
            ));
        }
        let bibliotheque = bibliotheque()?;
        for (index, parametre) in parametres.iter().enumerate() {
            let position = (index + 1) as c_int;
            let code = unsafe {
                match parametre {
                    Parametre::Nul => (bibliotheque.bind_null)(self.pointeur, position),
                    Parametre::Entier(n) => (bibliotheque.bind_int64)(self.pointeur, position, *n),
                    Parametre::Reel(x) => (bibliotheque.bind_double)(self.pointeur, position, *x),
                    // SQLITE_TRANSIENT (-1) : SQLite **copie** le texte, donc
                    // la `CString` temporaire peut disparaître après l'appel.
                    Parametre::Texte(t) => {
                        let c = CString::new(t.as_str())
                            .map_err(|_| "paramètre texte contient un octet nul".to_string())?;
                        (bibliotheque.bind_text)(
                            self.pointeur,
                            position,
                            c.as_ptr(),
                            -1,
                            -1isize as *mut c_void,
                        )
                    }
                }
            };
            if code != SQLITE_OK {
                return Err(format!(
                    "liaison du paramètre {position} impossible : {}",
                    self.base.message()
                ));
            }
        }
        Ok(())
    }

    pub fn colonnes(&self) -> Result<Vec<String>, String> {
        let bibliotheque = bibliotheque()?;
        let nombre = unsafe { (bibliotheque.column_count)(self.pointeur) };
        let mut noms = Vec::with_capacity(nombre.max(0) as usize);
        for i in 0..nombre {
            let pointeur = unsafe { (bibliotheque.column_name)(self.pointeur, i) };
            noms.push(if pointeur.is_null() {
                format!("colonne{i}")
            } else {
                unsafe { CStr::from_ptr(pointeur) }
                    .to_string_lossy()
                    .into_owned()
            });
        }
        Ok(noms)
    }

    pub fn lignes(&mut self) -> Result<Vec<Vec<Cellule>>, String> {
        let bibliotheque = bibliotheque()?;
        let nombre = unsafe { (bibliotheque.column_count)(self.pointeur) };
        let mut resultat = Vec::new();
        loop {
            let code = unsafe { (bibliotheque.step)(self.pointeur) };
            if code == SQLITE_DONE {
                break;
            }
            if code != SQLITE_ROW {
                return Err(format!(
                    "lecture interrompue : {}",
                    self.base.message()
                ));
            }
            let mut ligne = Vec::with_capacity(nombre.max(0) as usize);
            for i in 0..nombre {
                let type_ = unsafe { (bibliotheque.column_type)(self.pointeur, i) };
                let cellule = match type_ {
                    SQLITE_INTEGER => Cellule::Entier(unsafe {
                        (bibliotheque.column_int64)(self.pointeur, i)
                    }),
                    SQLITE_FLOAT => Cellule::Reel(unsafe {
                        (bibliotheque.column_double)(self.pointeur, i)
                    }),
                    SQLITE_TEXT => {
                        let pointeur = unsafe { (bibliotheque.column_text)(self.pointeur, i) };
                        if pointeur.is_null() {
                            Cellule::Texte(String::new())
                        } else {
                            // Copie **immédiate** : le tampon appartient à
                            // SQLite et serait invalidé au prochain `step`.
                            Cellule::Texte(unsafe { CStr::from_ptr(pointeur as *const std::ffi::c_char) }
                                .to_string_lossy()
                                .into_owned())
                        }
                    }
                    SQLITE_BLOB => Cellule::Blob(0),
                    _ => Cellule::Nul,
                };
                ligne.push(cellule);
            }
            resultat.push(ligne);
        }
        Ok(resultat)
    }
}

unsafe fn message_erreur(bibliotheque: &Bibliotheque, pointeur: *mut c_void) -> String {
    let p = (bibliotheque.errmsg)(pointeur);
    if p.is_null() {
        return String::new();
    }
    CStr::from_ptr(p).to_string_lossy().into_owned()
}

/// `sqlite3_free` : libère le message rendu par `sqlite3_exec`.
///
/// Le symbole est **résolu dynamiquement** comme les autres : une déclaration
/// `extern "C"` statique ne fonctionnerait pas, la bibliothèque étant ouverte
/// par `dlopen`. Et il n'est **pas** garanti que `winsqlite3.dll` l'expose :
/// s'il manque, on ne libère pas (fuite de quelques octets par erreur SQL,
/// bornée et sans conséquence).
fn liberer_message(bibliotheque: &Bibliotheque, pointeur: *mut c_char) {
    if pointeur.is_null() {
        return;
    }
    if let Some(free) = bibliotheque.free {
        unsafe { free(pointeur as *mut c_void) };
    }
}

// ----------------------------------------------------------- état des bases
//
// Les connexions vivent dans un état **propre au fil d'exécution** : les
// pointeurs SQLite ne sont pas partageables entre threads, et une native n'a
// pas à modifier l'interpréteur pour tenir un registre. Une native « base_* »
// reçoit un identifiant (un entier) et retrouve la connexion ici.
//
// L'identifiant est un `i64` croissant, jamais réutilisé : une base fermée
// puis rouverte reçoit un nouvel identifiant, donc un programme ne peut pas
// utiliser par erreur une connexion morte.

use std::cell::RefCell;

thread_local! {
    static BASES: RefCell<Vec<(i64, Base)>> = const { RefCell::new(Vec::new()) };
    static PROCHAIN_ID: RefCell<i64> = const { RefCell::new(1) };
}

/// Ouvre `chemin` et rend l'identifiant de la connexion.
pub fn ouvrir(chemin: &str) -> Result<i64, String> {
    let base = Base::ouvrir(chemin)?;
    let identifiant = PROCHAIN_ID.with(|prochain| {
        let mut p = prochain.borrow_mut();
        let id = *p;
        *p += 1;
        id
    });
    BASES.with(|bases| bases.borrow_mut().push((identifiant, base)));
    Ok(identifiant)
}

/// Exécute `f` sur la connexion `identifiant`, sans la retirer du registre.
pub fn avec<T>(identifiant: i64, f: impl FnOnce(&Base) -> Result<T, String>) -> Result<T, String> {
    BASES.with(|bases| {
        let bases = bases.borrow();
        let (_, base) = bases
            .iter()
            .find(|(id, _)| *id == identifiant)
            .ok_or_else(|| fermee(identifiant))?;
        f(base)
    })
}

/// Ferme la connexion et la retire du registre.
pub fn fermer(identifiant: i64) -> Result<(), String> {
    let mut base = BASES.with(|bases| {
        let mut bases = bases.borrow_mut();
        match bases.iter().position(|(id, _)| *id == identifiant) {
            Some(position) => Ok(bases.remove(position).1),
            None => Err(fermee(identifiant)),
        }
    })?;
    base.fermer()
}

fn fermee(identifiant: i64) -> String {
    format!(
        "base {identifiant} inconnue : elle n'a jamais été ouverte ou elle est déjà fermée"
    )
}

/// Ferme toutes les connexions encore ouvertes (fin de programme).
pub fn tout_fermer() {
    BASES.with(|bases| {
        let mut bases = bases.borrow_mut();
        for (_, mut base) in bases.drain(..) {
            let _ = base.fermer();
        }
    });
}

/// Nombre de connexions ouvertes, pour les tests.
pub fn nombre_ouvertes() -> usize {
    BASES.with(|bases| bases.borrow().len())
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    /// Le chargement dynamique rend une version, ou une erreur lisible.
    ///
    /// Ce test ne suppose **pas** que SQLite soit installé : il vérifie
    /// seulement qu'on obtient l'un ou l'autre, jamais un plantage.
    #[test]
    fn chargement_ou_erreur_claire() {
        match bibliotheque() {
            Ok(bibliotheque) => {
                let version = bibliotheque.version();
                assert!(!version.is_empty(), "version vide alors que SQLite est chargé");
                assert!(
                    version.starts_with('3'),
                    "version SQLite inattendue : {version}"
                );
            }
            Err(message) => {
                assert!(
                    message.contains("introuvable") || message.contains("pas pris en charge"),
                    "un échec de chargement doit être explicite, obtenu : {message}"
                );
            }
        }
    }

    /// Le registre refuse une connexion inconnue avec un message clair.
    #[test]
    fn base_inconnue() {
        let erreur = fermer(999_999).expect_err("une base inconnue ne peut pas être fermée");
        assert!(erreur.contains("999999"), "message attendu avec l'identifiant : {erreur}");
    }

    /// Si SQLite est là, un aller-retour complet fonctionne.
    #[test]
    fn aller_retour_si_disponible() {
        if bibliotheque().is_err() {
            return;
        }
        let identifiant = ouvrir(":memory:").expect("base mémoire");
        avec(identifiant, |base| base.executer("CREATE TABLE t (a INTEGER, b TEXT)"))
            .expect("création");
        avec(identifiant, |base| {
            base.interroger(
                "INSERT INTO t (a, b) VALUES (?1, ?2)",
                &[Parametre::Entier(42), Parametre::Texte("ok".into())],
            )
            .map(|_| ())
        })
        .expect("insertion");
        let (colonnes, lignes) =
            avec(identifiant, |base| base.interroger("SELECT a, b FROM t", &[])).expect("lecture");
        assert_eq!(colonnes, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(lignes.len(), 1);
        match &lignes[0][0] {
            Cellule::Entier(42) => {}
            autre => panic!("a : entier 42 attendu, obtenu {autre:?}"),
        }
        match &lignes[0][1] {
            Cellule::Texte(t) => assert_eq!(t, "ok"),
            autre => panic!("b : texte attendu, obtenu {autre:?}"),
        }
        fermer(identifiant).expect("fermeture");
        assert!(fermer(identifiant).is_err(), "une base fermée ne se referme pas");
    }
}

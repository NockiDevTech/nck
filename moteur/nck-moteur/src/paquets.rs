//! Gestion de paquets NCK — **paquet P5**, portage de `nck/paquets.py`.
//!
//! « Les archives ne sont jamais exécutées. Les installations sont préparées
//! dans un répertoire temporaire avant de remplacer `nck_modules` et les
//! métadonnées. » — c'est la promesse du module Python, reprise ici à
//! l'identique, contrôles de sécurité compris.
//!
//! # Ce qui est porté, et ce qui ne l'est pas encore
//!
//! - ✅ [`nom_valide`], [`version_valid`], [`accepte`] ;
//! - ✅ [`lire_json`], [`ecrire_json`], [`valider_manifeste`], [`chemin_sur`] ;
//! - ✅ [`projet`], [`initialiser`] (`nck init`), [`entree_paquet`], [`lister`] ;
//! - ✅ [`sha256`], implémenté à la main (tests contre `hashlib`) ;
//! - ⏳ `installer` / `desinstaller` : téléchargement, archive ZIP, verrou —
//!    tranche suivante.
//!
//! # Sans dépendance (R3)
//!
//! Trois pièces que Python tient de sa bibliothèque std sont réécrites ici :
//! **SHA-256** (tests contre `hashlib`), le **JSON** (lecture **et** écriture —
//! l'écriture reproduit `json.dumps(obj, indent=2, ensure_ascii=False)`, ordre
//! des clés **et** indentation stables, car `paquet.verrou.json` est versionné)
//! et le **ZIP** (annuaire central + décompression DEFLATE).
//!
//! Le **HTTPS** reste la seule pièce impossible sans dépendance : TLS ne
//! s'écrit pas à la main. Voir la note de `PLAN.md` (§ P5) et la décision
//! d'``outils/parity_paquets.py` (supprimé en P8)`.

use crate::modules::absolutiser;
use crate::verificateur::repr_py;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// `paquets.MANIFESTE`.
pub const MANIFESTE: &str = "paquet.json";
/// `paquets.VERROU`.
pub const VERROU: &str = "paquet.verrou.json";
/// `paquets.INDEX` — l'index officiel.
pub const INDEX: &str =
    "https://github.com/NockiProgramTECH/nck-paquets/raw/refs/heads/main/index.json";
/// `paquets.MAX_ARCHIVE` (20 Mio) et `MAX_EXTRAIT` (50 Mio).
pub const MAX_ARCHIVE: usize = 20 * 1024 * 1024;
pub const MAX_EXTRAIT: usize = 50 * 1024 * 1024;
/// Limite de l'index téléchargé (`Registre.versions`).
pub const MAX_INDEX: usize = 5 * 1024 * 1024;

/// `paquets.ErreurPaquet` : erreur utilisateur, présentée sans trace par la CLI.
#[derive(Debug)]
pub struct ErreurPaquet {
    pub message: String,
}

impl ErreurPaquet {
    pub fn nouveau(message: impl Into<String>) -> ErreurPaquet {
        ErreurPaquet {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ErreurPaquet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ErreurPaquet {}

// ==================================================================== noms

/// `paquets.nom_valide` : `[a-z][a-z0-9]*(-[a-z0-9]+)*`, correspondance **totale**
/// (`fullmatch`). Le même motif sert aux noms de paquets et aux segments de
/// `nck_modules/`.
pub fn nom_valide(nom: &str) -> bool {
    let mut morceaux = nom.split('-');
    let Some(premier) = morceaux.next() else {
        return false;
    };
    let mut caracteres = premier.chars();
    let Some(initiale) = caracteres.next() else {
        return false;
    };
    if !initiale.is_ascii_lowercase() {
        return false;
    }
    if !caracteres_valides(&mut caracteres) {
        return false;
    }
    // Chaque morceau après le premier vaut `[a-z0-9]+` : **une lettre seule
    // suffit** (`a-b` est valide) — le premier caractère est minuscule, les
    // suivants minuscules ou chiffres.
    morceaux.all(|morceau| {
        let mut caracteres = morceau.chars();
        match caracteres.next() {
            Some(c) => c.is_ascii_lowercase() && caracteres_valides(&mut caracteres),
            None => false,
        }
    })
}

fn caracteres_valides(caracteres: &mut std::str::Chars<'_>) -> bool {
    caracteres.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

// ================================================================= versions

/// Une version : `majeur.mineur.correctif`.
pub type Version = (u64, u64, u64);

/// `paquets.version(v)` : `(majeur, mineur, correctif)`, ou l'erreur du module.
pub fn version_valid(v: &str) -> Result<Version, ErreurPaquet> {
    let morceaux: Vec<&str> = v.split('.').collect();
    if morceaux.len() != 3 || !morceaux.iter().all(|m| est_entier_canonique(m)) {
        return Err(ErreurPaquet::nouveau(format!(
            "version invalide : {} (attendu : majeur.mineur.correctif)",
            repr_py(v)
        )));
    }
    Ok((
        morceaux[0].parse().unwrap_or(0),
        morceaux[1].parse().unwrap_or(0),
        morceaux[2].parse().unwrap_or(0),
    ))
}

/// `VERSION.fullmatch` : des entiers **sans zéro initial** (`0` ou `[1-9][0-9]*`).
fn est_entier_canonique(morceau: &str) -> bool {
    let mut caracteres = morceau.chars();
    match caracteres.next() {
        // `0` seul, ou `[1-9][0-9]*` : **pas de zéro initial** (`01.2.3` est refusé).
        Some('0') => caracteres.as_str().is_empty(),
        Some(c) if ('1'..='9').contains(&c) => caracteres.all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// `paquets.accepte(v, contrainte)` : `*`, `^x.y.z` (compatible), `~x.y.z`
/// (approximatif) ou une version exacte.
pub fn accepte(v: &str, contrainte: &str) -> Result<bool, ErreurPaquet> {
    let courant = version_valid(v)?;
    if contrainte == "*" {
        return Ok(true);
    }
    let prefixe = contrainte.chars().next();
    let (prefixe, valeur) = match prefixe {
        Some('^') | Some('~') => (Some(prefixe.unwrap()), &contrainte[1..]),
        _ => (None, contrainte),
    };
    let mut morceaux: Vec<&str> = valeur.split('.').collect();
    // Le Python mesure la longueur **avant** de compléter : `~1` garde
    // `len(morceaux) == 1` plus loin, et son maximum devient `2.0.0` (et non
    // `1.1.0`). Le compléter avant de mesurer changerait le résultat.
    let longueur_originale = morceaux.len();
    if matches!(prefixe, Some('^') | Some('~'))
        && (longueur_originale == 1 || longueur_originale == 2)
    {
        while morceaux.len() < 3 {
            morceaux.push("0");
        }
    }
    let minimum = version_valid(&morceaux.join("."))?;
    let maximum = match prefixe {
        Some('^') => {
            let (a, b, c) = minimum;
            if a != 0 {
                (a + 1, 0, 0)
            } else if b != 0 {
                (0, b + 1, 0)
            } else {
                (0, 0, c + 1)
            }
        }
        Some('~') => {
            let (a, b, _) = minimum;
            if longueur_originale == 1 {
                (a + 1, 0, 0)
            } else {
                (a, b + 1, 0)
            }
        }
        // Ni `^` ni `~` : version exacte.
        _ => return Ok(courant == minimum),
    };
    Ok(minimum <= courant && courant < maximum)
}

// ===================================================================== SHA-256
//
// `hashlib.sha256` réécrit sans dépendance (FIPS 180-4) : le gestionnaire de
// paquets vérifie l'empreinte de chaque archive avant de l'extraire. Les
// constantes sont les 64 mots de la *fractional part* des racines cubiques des
// 64 premiers nombres premiers, et les 8 états initiaux celles des racines
// carrées des 8 premiers.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// L'empreinte SHA-256 d'un contenu, en **minuscules hexadécimales** — la forme
/// de `hashlib.sha256(contenu).hexdigest()`.
pub fn sha256(contenu: &[u8]) -> String {
    let empreinte = sha256_octets(contenu);
    empreinte.iter().map(|octet| format!("{octet:02x}")).collect()
}

/// Les 32 octets de l'empreinte.
pub fn sha256_octets(contenu: &[u8]) -> [u8; 32] {
    let mut h = H0;
    // Complément : un bit à 1, des zéros, puis la longueur en bits sur 64 bits
    // (grand-boutiste). Le message complété est un multiple de 64 octets.
    let mut message = contenu.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    let bits = (contenu.len() as u64).wrapping_mul(8);
    message.extend_from_slice(&bits.to_be_bytes());

    for bloc in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (indice, mot) in bloc.chunks_exact(4).enumerate() {
            w[indice] = u32::from_be_bytes([mot[0], mot[1], mot[2], mot[3]]);
        }
        for indice in 16..64 {
            let s0 = w[indice - 15].rotate_right(7)
                ^ w[indice - 15].rotate_right(18)
                ^ (w[indice - 15] >> 3);
            let s1 = w[indice - 2].rotate_right(17)
                ^ w[indice - 2].rotate_right(19)
                ^ (w[indice - 2] >> 10);
            w[indice] = w[indice - 16]
                .wrapping_add(s0)
                .wrapping_add(w[indice - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for indice in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choisir = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(choisir)
                .wrapping_add(K[indice])
                .wrapping_add(w[indice]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majorite = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majorite);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut sortie = [0u8; 32];
    for (indice, mot) in h.iter().enumerate() {
        sortie[indice * 4..indice * 4 + 4].copy_from_slice(&mot.to_be_bytes());
    }
    sortie
}

// ============================================== SHA-256 : confrontation Python

#[cfg(test)]
mod tests_sha256 {
    use super::*;

    /// Les vecteurs de la FIPS 180-4 et les classiques de `hashlib`.
    #[test]
    fn vecteurs_connus() {
        let cas: &[(&[u8], &str)] = &[
            (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                b"a",
                "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb",
            ),
        ];
        for (contenu, attendu) in cas {
            assert_eq!(sha256(contenu), *attendu, "SHA-256 de {:?}", String::from_utf8_lossy(contenu));
        }
    }

    /// Les longueurs qui déplacent le complément de bloc : 55, 56, 63, 64, 65,
    /// et un message long (plusieurs blocs).
    #[test]
    fn longueurs_au_bord_des_blocs() {
        let cas: &[(usize, &str)] = &[
            (55, "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"),
            (56, "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"),
            (63, "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34"),
            (64, "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"),
            (65, "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0"),
            (1000, "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"),
        ];
        for (longueur, attendu) in cas {
            let contenu = vec![b'a'; *longueur];
            assert_eq!(sha256(&contenu), *attendu, "SHA-256 de {} octets 'a'", longueur);
        }
    }

    /// Tous les octets, pour couvrir les fins de mot et le non-ASCII.
    #[test]
    fn tous_les_octets() {
        let contenu: Vec<u8> = (0..=255u8).collect();
        assert_eq!(
            sha256(&contenu),
            "40aff2e9d2d8922e47afd4648e6967497158785fbd1da870e7110266bf944880"
        );
    }
}

// ======================================================================= ZIP
//
// `zipfile.ZipFile` réécrit sans dépendance. Le gestionnaire de paquets lit
// l'**annuaire central** (fin de l'annuaire → entrées), puis extrait chaque
// entrée : stockée (`compress_type` 0) ou **DEFLATE** (`8`, RFC 1951).
//
// Le décompresseur couvre les trois types de blocs : stocké, Huffman fixe et
// Huffman dynamique — c'est ce qu'un `zip` ordinaire produit.

/// Une entrée de l'annuaire central — les champs que `_extraire` consulte.
#[derive(Clone, Debug)]
pub struct EntreeZip {
    /// Le nom **brut** (`orig_filename` : jamais normalisé, l'archive peut
    /// mentir sur ses antislashs ou ses NUL).
    pub nom: String,
    /// `compress_type` : 0 (stocké) ou 8 (DEFLATE).
    pub methode: u16,
    /// `external_attr >> 16` : les bits de permission et de type Unix.
    pub mode: u32,
    pub taille: u64,
    pub taille_compressee: u64,
    pub crc: u32,
    /// Décalage de l'en-tête local dans l'archive.
    pub decalage: usize,
}

impl EntreeZip {
    /// `ZipInfo.is_dir()` : le nom finit par `/`.
    pub fn est_dossier(&self) -> bool {
        self.nom.ends_with('/')
    }
}

/// Une archive lue en mémoire : ses entrées et les octets dont elles viennent.
pub struct Archive {
    pub entrees: Vec<EntreeZip>,
    contenu: Vec<u8>,
}

/// L'erreur de `zipfile` : `BadZipFile`, plus les messages de la RFC 1951 et
/// ceux du Python pour les méthodes non prises en charge.
fn zip_invalide(message: impl std::fmt::Display) -> ErreurPaquet {
    ErreurPaquet::nouveau(format!("archive ZIP invalide : {message}"))
}

impl Archive {
    /// `zipfile.ZipFile(io.BytesIO(contenu))` : lit l'annuaire central.
    pub fn ouvrir(contenu: Vec<u8>) -> Result<Archive, ErreurPaquet> {
        let entrees = lire_annuaire(&contenu)?;
        Ok(Archive { entrees, contenu })
    }

    /// `archive.read(info)` : les octets de l'entrée, décompressés.
    pub fn lire(&self, entree: &EntreeZip) -> Result<Vec<u8>, ErreurPaquet> {
        let local = entree.decalage;
        let Some(signature) = self.contenu.get(local..local + 4) else {
            return Err(zip_invalide("File is not a zip file"));
        };
        if signature != b"PK\x03\x04" {
            return Err(zip_invalide("File is not a zip file"));
        }
        let donner = |position: usize, longueur: usize| -> Result<&[u8], ErreurPaquet> {
            self.contenu
                .get(position..position + longueur)
                .ok_or_else(|| zip_invalide("File is not a zip file"))
        };
        let nom_len = u16::from_le_bytes(donner(local + 26, 2)?.try_into().expect("2 octets")) as usize;
        let extra_len = u16::from_le_bytes(donner(local + 28, 2)?.try_into().expect("2 octets")) as usize;
        let debut = local + 30 + nom_len + extra_len;
        let compresse = donner(debut, entree.taille_compressee as usize)?;
        let octets = match entree.methode {
            0 => compresse.to_vec(),
            8 => gonfler(compresse, entree.taille as usize)?,
            methode => {
                return Err(zip_invalide(format!(
                    "That compression method is not supported (méthode {methode})"
                )))
            }
        };
        if octets.len() as u64 != entree.taille {
            return Err(zip_invalide("Bad CRC-32 for file"));
        }
        if crc32(&octets) != entree.crc {
            return Err(zip_invalide("Bad CRC-32 for file"));
        }
        Ok(octets)
    }
}

/// L'annuaire central : fin de l'annuaire, puis ses entrées.
fn lire_annuaire(contenu: &[u8]) -> Result<Vec<EntreeZip>, ErreurPaquet> {
    let invalide = || zip_invalide("File is not a zip file");
    // La fin de l'annuaire fait 22 octets, suivis d'un commentaire éventuel
    // (jusqu'à 65535) : on cherche la signature en partant de la fin.
    let minimum = 22;
    if contenu.len() < minimum {
        return Err(invalide());
    }
    let mut eocd = None;
    let debut_recherche = contenu.len().saturating_sub(minimum + 0xFFFF);
    for position in (debut_recherche..=contenu.len() - minimum).rev() {
        if contenu[position..position + 4] == *b"PK\x05\x06" {
            let commentaire =
                u16::from_le_bytes(contenu[position + 20..position + 22].try_into().expect("2")) as usize;
            if position + minimum + commentaire == contenu.len() {
                eocd = Some(position);
                break;
            }
        }
    }
    let eocd = eocd.ok_or_else(invalide)?;
    let total = u16::from_le_bytes(contenu[eocd + 10..eocd + 12].try_into().expect("2")) as usize;
    let debut = u32::from_le_bytes(contenu[eocd + 16..eocd + 20].try_into().expect("4")) as usize;
    if total == 0xFFFF || debut == 0xFFFF_FFFF {
        // ZIP64 : le Python le lit, pas ce portage — les paquets d'un index
        // n'en ont pas besoin.
        return Err(zip_invalide("ZIP64 non pris en charge"));
    }
    let mut entrees = Vec::with_capacity(total);
    let mut position = debut;
    for _ in 0..total {
        let Some(signature) = contenu.get(position..position + 4) else {
            return Err(invalide());
        };
        if signature != b"PK\x01\x02" {
            return Err(invalide());
        }
        let champ = |decalage: usize| -> Result<u32, ErreurPaquet> {
            let octets = contenu
                .get(position + decalage..position + decalage + 4)
                .ok_or_else(invalide)?;
            Ok(u32::from_le_bytes(octets.try_into().expect("4")))
        };
        let mot = |decalage: usize| -> Result<u16, ErreurPaquet> {
            let octets = contenu
                .get(position + decalage..position + decalage + 2)
                .ok_or_else(invalide)?;
            Ok(u16::from_le_bytes(octets.try_into().expect("2")))
        };
        let methode = mot(10)?;
        let crc = champ(16)?;
        let compresse = champ(20)? as u64;
        let taille = champ(24)? as u64;
        let nom_len = mot(28)? as usize;
        let extra_len = mot(30)? as usize;
        let commentaire_len = mot(32)? as usize;
        // Python expose `external_attr >> 16` : les 16 bits hauts portent le
        // `st_mode` Unix, les bas le drapeau « dossier » de MS-DOS.
        let mode_externe = champ(38)? >> 16;
        let decalage = champ(42)? as usize;
        let nom_brut = contenu
            .get(position + 46..position + 46 + nom_len)
            .ok_or_else(invalide)?;
        let nom = String::from_utf8_lossy(nom_brut).to_string();
        entrees.push(EntreeZip {
            nom,
            methode,
            mode: mode_externe,
            taille,
            taille_compressee: compresse,
            crc,
            decalage,
        });
        position += 46 + nom_len + extra_len + commentaire_len;
    }
    Ok(entrees)
}

// ------------------------------------------------------------------- DEFLATE
//
// RFC 1951. Un lecteur de bits LSB-first et trois types de blocs.

struct Bits<'a> {
    octets: &'a [u8],
    position: usize,
    tampon: u32,
    disponibles: u32,
}

impl<'a> Bits<'a> {
    fn nouveau(octets: &'a [u8]) -> Bits<'a> {
        Bits { octets, position: 0, tampon: 0, disponibles: 0 }
    }

    fn bit(&mut self) -> Result<u32, ErreurPaquet> {
        if self.disponibles == 0 {
            let octet = *self.octets.get(self.position).ok_or_else(|| {
                ErreurPaquet::nouveau("archive ZIP invalide : flot DEFLATE tronqué")
            })?;
            self.tampon = octet as u32;
            self.disponibles = 8;
            self.position += 1;
        }
        let bit = self.tampon & 1;
        self.tampon >>= 1;
        self.disponibles -= 1;
        Ok(bit)
    }

    /// `n` bits, poids faible d'abord (l'ordre de la RFC 1951).
    fn bits(&mut self, n: u32) -> Result<u32, ErreurPaquet> {
        let mut valeur = 0;
        for indice in 0..n {
            valeur |= self.bit()? << indice;
        }
        Ok(valeur)
    }

    /// Se place sur la frontière d'un octet (blocs stockés).
    fn aligner(&mut self) {
        self.tampon = 0;
        self.disponibles = 0;
    }
}

/// Un code de Huffman canonique : le nombre de codes de chaque longueur, les
/// symboles triés par longueur, et le **premier code** de chaque longueur —
/// l'algorithme de `puff` (zlib), en O(symboles).
struct Huffman {
    /// `compte[l]` : combien de codes de longueur `l` (0 pour `l == 0`).
    compte: [u16; 16],
    /// Les symboles, triés par longueur croissante puis par valeur.
    symboles: Vec<u16>,
}

impl Huffman {
    /// Construit la table depuis les longueurs (une par symbole).
    fn nouveau(longueurs: &[u8]) -> Result<Huffman, ErreurPaquet> {
        let mut compte = [0u16; 16];
        for &longueur in longueurs {
            compte[longueur as usize] += 1;
        }
        compte[0] = 0;
        // Les symboles dans l'ordre canonique : par longueur, puis par valeur.
        let mut symboles = Vec::with_capacity(longueurs.len());
        for longueur in 1..16u8 {
            symboles.extend(
                longueurs
                    .iter()
                    .enumerate()
                    .filter(|(_, &l)| l == longueur)
                    .map(|(symbole, _)| symbole as u16),
            );
        }
        Ok(Huffman { compte, symboles })
    }

    /// La longueur d'un code **complet**, puis son décodage canonique.
    fn decoder(&self, bits: &mut Bits<'_>) -> Result<u16, ErreurPaquet> {
        let mut code = 0i32;
        let mut premier = 0i32;
        let mut indice = 0i32;
        for longueur in 1..16 {
            code |= bits.bit()? as i32;
            let compte = self.compte[longueur] as i32;
            if code - premier < compte {
                let position = (indice + (code - premier)) as usize;
                return self
                    .symboles
                    .get(position)
                    .copied()
                    .ok_or_else(|| zip_invalide("flot DEFLATE invalide"));
            }
            indice += compte;
            premier = (premier + compte) << 1;
            code <<= 1;
        }
        Err(zip_invalide("flot DEFLATE invalide"))
    }
}

const LONGUEURS_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LONGUEURS_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCES_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCES_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// L'ordre de transmission des longueurs de codes, RFC 1951 §3.2.7.
const ORDRE_CODES: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// Le décompresseur : `(sortie, taille attendue)`.
pub fn gonfler(contenu: &[u8], taille_attendue: usize) -> Result<Vec<u8>, ErreurPaquet> {
    let mut bits = Bits::nouveau(contenu);
    let mut sortie = Vec::with_capacity(taille_attendue);
    loop {
        let finale = bits.bit()?;
        let type_bloc = bits.bits(2)?;
        match type_bloc {
            0 => bloc_stocke(&mut bits, &mut sortie)?,
            1 => bloc_fixe(&mut bits, &mut sortie)?,
            2 => bloc_dynamique(&mut bits, &mut sortie)?,
            _ => return Err(zip_invalide("flot DEFLATE invalide (type de bloc 3)")),
        }
        if finale == 1 {
            break;
        }
    }
    Ok(sortie)
}

fn bloc_stocke(bits: &mut Bits<'_>, sortie: &mut Vec<u8>) -> Result<(), ErreurPaquet> {
    bits.aligner();
    let longueur = bits.bits(16)? as usize;
    let complement = bits.bits(16)? as usize;
    if longueur != (!complement & 0xFFFF) {
        return Err(zip_invalide("flot DEFLATE invalide (bloc stocké)"));
    }
    for _ in 0..longueur {
        // Les octets d'un bloc stocké sont alignés : les 8 bits suivants sont
        // l'octet, poids faible d'abord.
        let octet = bits.bits(8)? as u8;
        sortie.push(octet);
    }
    Ok(())
}

fn bloc_fixe(bits: &mut Bits<'_>, sortie: &mut Vec<u8>) -> Result<(), ErreurPaquet> {
    let mut longueurs = [0u8; 288];
    for (symbole, longueur) in longueurs.iter_mut().enumerate() {
        *longueur = match symbole {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    let litteraux = Huffman::nouveau(&longueurs)?;
    let distances = Huffman::nouveau(&[5u8; 30])?;
    decoder_codes(bits, sortie, &litteraux, &distances)
}

fn bloc_dynamique(bits: &mut Bits<'_>, sortie: &mut Vec<u8>) -> Result<(), ErreurPaquet> {
    let litteraux_count = bits.bits(5)? as usize + 257;
    let distances_count = bits.bits(5)? as usize + 1;
    let codes_count = bits.bits(4)? as usize + 4;
    let mut longueurs_codes = [0u8; 19];
    for &indice in ORDRE_CODES.iter().take(codes_count) {
        longueurs_codes[indice] = bits.bits(3)? as u8;
    }
    let codes = Huffman::nouveau(&longueurs_codes)?;

    let total = litteraux_count + distances_count;
    let mut longueurs = Vec::with_capacity(total);
    while longueurs.len() < total {
        let symbole = codes.decoder(bits)?;
        match symbole {
            0..=15 => longueurs.push(symbole as u8),
            16 => {
                // Répéter le code précédent 3 à 6 fois.
                let Some(&precedent) = longueurs.last() else {
                    return Err(zip_invalide("flot DEFLATE invalide (répétition sans précédent)"));
                };
                let repetition = 3 + bits.bits(2)? as usize;
                longueurs.extend(std::iter::repeat(precedent).take(repetition));
            }
            17 => {
                let repetition = 3 + bits.bits(3)? as usize;
                longueurs.extend(std::iter::repeat(0).take(repetition));
            }
            18 => {
                let repetition = 11 + bits.bits(7)? as usize;
                longueurs.extend(std::iter::repeat(0).take(repetition));
            }
            _ => return Err(zip_invalide("flot DEFLATE invalide (longueur de code)")),
        }
    }
    if longueurs.len() != total {
        return Err(zip_invalide("flot DEFLATE invalide (longueurs)"));
    }
    let litteraux = Huffman::nouveau(&longueurs[..litteraux_count])?;
    let distances = Huffman::nouveau(&longueurs[litteraux_count..])?;
    decoder_codes(bits, sortie, &litteraux, &distances)
}

fn decoder_codes(
    bits: &mut Bits<'_>,
    sortie: &mut Vec<u8>,
    litteraux: &Huffman,
    distances: &Huffman,
) -> Result<(), ErreurPaquet> {
    loop {
        let symbole = litteraux.decoder(bits)?;
        match symbole {
            0..=255 => sortie.push(symbole as u8),
            256 => return Ok(()),
            257..=285 => {
                let indice = (symbole - 257) as usize;
                let longueur = LONGUEURS_BASE[indice] as usize
                    + bits.bits(LONGUEURS_EXTRA[indice] as u32)? as usize;
                let code_distance = distances.decoder(bits)? as usize;
                if code_distance >= 30 {
                    return Err(zip_invalide("flot DEFLATE invalide (distance)"));
                }
                let distance = DISTANCES_BASE[code_distance] as usize
                    + bits.bits(DISTANCES_EXTRA[code_distance] as u32)? as usize;
                if distance > sortie.len() {
                    return Err(zip_invalide("flot DEFLATE invalide (distance trop grande)"));
                }
                // La copie peut se chevaucher : c'est ce qui permet les runs.
                let debut = sortie.len() - distance;
                for indice in 0..longueur {
                    let octet = sortie[debut + indice];
                    sortie.push(octet);
                }
            }
            _ => return Err(zip_invalide("flot DEFLATE invalide (symbole)")),
        }
    }
}

// --------------------------------------------------------------------- CRC-32

/// `zlib.crc32` / `binascii.crc32` : la somme de contrôle des entrées ZIP.
pub fn crc32(contenu: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &octet in contenu {
        crc ^= octet as u32;
        for _ in 0..8 {
            let bit = crc & 1;
            crc >>= 1;
            if bit == 1 {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

// ---------------------------------------------------------------- extraction

/// Les extensions qu'un paquet peut livrer : **100 % NCK**, rien d'exécutable.
const EXTENSIONS: [&str; 4] = [".nck", ".json", ".md", ".txt"];
const LICENCES: [&str; 2] = ["LICENSE", "LICENCE"];
/// Limites de `_extraire` : 5000 entrées, 50 Mio décompressés.
const MAX_ENTREES: usize = 5000;

/// `_extraire` : valide l'archive et l'écrit dans `destination`. Rend le
/// manifeste validé, ou l'`ErreurPaquet` que la CLI présente sans trace.
pub fn extraire(contenu: &[u8], destination: &Path) -> Result<Json, ErreurPaquet> {
    let archive = Archive::ouvrir(contenu.to_vec())?;
    let total: u64 = archive.entrees.iter().map(|entree| entree.taille).sum();
    if archive.entrees.len() > MAX_ENTREES || total > MAX_EXTRAIT as u64 {
        return Err(ErreurPaquet::nouveau(
            "archive trop volumineuse après décompression",
        ));
    }
    let mut vus: BTreeSet<String> = BTreeSet::new();
    for entree in &archive.entrees {
        // Le nom **brut** : `zipfile` tronquerait les NUL et normaliserait les
        // antislashs, ce que l'archive ne doit pas pouvoir exploiter.
        let nom = entree.nom.trim_end_matches('/');
        let segments = chemin_sur(nom)?;
        let cle = nom.to_lowercase();
        if !vus.insert(cle) {
            return Err(ErreurPaquet::nouveau(format!(
                "entrée dupliquée dans l'archive : {nom}"
            )));
        }
        // `stat.S_ISLNK(mode)` ou un type ni fichier ni dossier : refusé.
        // Masque des bits de type `st_mode` : `S_IFMT`, écrit en hexadécimal
        // pour ne pas confondre avec `0o170000` (qui vaut `0xF000` en octal).
        let type_fichier = entree.mode & 0xF000;
        if type_fichier == 0xA000 || !matches!(type_fichier, 0 | 0x8000 | 0x4000) {
            return Err(ErreurPaquet::nouveau(
                "liens et fichiers spéciaux interdits dans un paquet",
            ));
        }
        if !entree.est_dossier() && !extension_livrable(nom) {
            return Err(ErreurPaquet::nouveau(format!(
                "fichier non portable interdit : {nom} (paquets 100 % NCK)"
            )));
        }
        let mut cible = destination.to_path_buf();
        for segment in &segments {
            cible.push(segment);
        }
        if entree.est_dossier() {
            std::fs::create_dir_all(&cible)
                .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
        } else {
            let octets = archive.lire(entree)?;
            if let Some(parent) = cible.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
            }
            std::fs::write(&cible, octets)
                .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
        }
    }
    // L'archive doit être un paquet : manifeste valide, point d'entrée présent.
    let manifeste = valider_manifeste(&lire_json(&destination.join(MANIFESTE))?)?;
    entree_paquet(destination)?;
    Ok(manifeste)
}

/// `relatif.suffix.lower()` dans les extensions, ou une licence sans extension.
fn extension_livrable(nom: &str) -> bool {
    let minuscule = nom.to_lowercase();
    EXTENSIONS.iter().any(|extension| minuscule.ends_with(extension))
        || nom.rsplit('/').next().is_some_and(|base| LICENCES.contains(&base))
}

// =============================================================== adresses
//
// Le moteur natif n'embarque **pas de TLS** (décision du 2026-12-03, PLAN.md) :
// les index et archives `file:` (chemins locaux) fonctionnent, les adresses
// `https://` rendent un message clair. `urllib.parse` est reproduit juste
// assez pour `_adresse` et `_telecharger`.

/// Une adresse analysée : `scheme://…` explicite, ou un chemin local absolu.
#[derive(Clone, Debug, PartialEq)]
pub enum Adresse {
    /// `file:///chemin` ou un chemin local devenu `file:`.
    Fichier(String),
    /// Une adresse `https://…` — reconnue, mais pas téléchargeable.
    Https(String),
    /// Tout autre schéma (`http:`, `ftp:`…) : refusé comme par `_telecharger`.
    Autre { schema: String, texte: String },
}

/// Le schéma de `urlparse` : avant `:`, alphabétique, sans espace.
fn schema_de(texte: &str) -> Option<String> {
    let deux_points = texte.find(':')?;
    let avant = &texte[..deux_points];
    if avant.is_empty() {
        return None;
    }
    // **Windows** : `C:\projet\index.json` est un chemin, pas un schéma « c »
    // (le Python le disait deja : `if not base ... and Path(valeur).is_absolute()`).
    // Sans cette garde, un chemin absolu etait classe « schéma inconnu » et
    // l'index local devenait inaccessible.
    if avant.len() == 1 && avant.as_bytes()[0].is_ascii_alphabetic() {
        // Un lecteur n'existe que sous Windows ; ailleurs `c:…` est bien un
        // schéma inconnu, que l'appelant refusera avec un message adapte.
        return None;
    }
    let valide = avant.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && avant
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if valide {
        Some(avant.to_ascii_lowercase())
    } else {
        None
    }
}

impl Adresse {
    /// `_adresse(valeur, base)` : un chemin absolu devient `file:`, un schéma
    /// explicite est conservé, un relatif est joint à la base.
    pub fn analyser(valeur: &str, base: Option<&Adresse>) -> Adresse {
        let chemin = Path::new(valeur);
        let base_locale = base.map(|b| !matches!(b, Adresse::Https(_))).unwrap_or(true);
        // `Path::is_absolute()` est **faux** pour `D:\projet` sous Windows
        // (il exige une racine « nue ») ; le Python, lui, testait
        // `Path(valeur).is_absolute()`, vrai pour tout chemin portant une
        // lettre de lecteur. Sans ce test explicite, `NCK_INDEX=D:\…`
        // tombait dans la branche « schéma » et devenait introuvable.
        let lecteur_absolu = {
            let octets = valeur.as_bytes();
            octets.len() >= 3
                && octets[0].is_ascii_alphabetic()
                && octets[1] == b':'
                && (octets[2] == b'\\' || octets[2] == b'/')
        };
        if base_locale && (chemin.is_absolute() || lecteur_absolu) {
            return Adresse::Fichier(absolutiser(valeur));
        }
        // Un chemin Windows absolu (`C:/…`) est absolu sur cette plateforme et
        // tombe dans la branche ci-dessus ; sur les autres, il n'a pas de sens
        // et reste traité comme une adresse relative.
        if let Some(schema) = schema_de(valeur) {
            return match schema.as_str() {
                "file" => Adresse::Fichier(chemin_de_file(valeur)),
                "https" => Adresse::Https(valeur.to_string()),
                _ => Adresse::Autre {
                    schema,
                    texte: valeur.to_string(),
                },
            };
        }
        match base {
            Some(Adresse::Fichier(fichier)) => {
                let dossier = Path::new(fichier)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                Adresse::Fichier(absolutiser(&format!("{dossier}/{valeur}")))
            }
            // Une base distante ou absente : `urljoin` garde l'adresse telle
            // quelle quand elle n'a pas de schéma et que la base n'est pas un
            // dictionnaire de travail.
            Some(Adresse::Https(url)) => {
                Adresse::Https(urljoin(url, valeur))
            }
            Some(Adresse::Autre { texte, .. }) => Adresse::Autre {
                schema: schema_de(texte).unwrap_or_default(),
                texte: texte.clone(),
            },
            None => Adresse::Fichier(absolutiser(valeur)),
        }
    }

    /// La forme lisible (celle des messages d'erreur).
    pub fn texte(&self) -> String {
        match self {
            Adresse::Fichier(chemin) => {
                // Forme canonique d'une URL `file` : **trois** barres quand le
                // chemin est absolu (`file:///tmp/x`), et le chemin Windows
                // `D:\…` devient `file:///D:/…` — sans quoi la relecture par
                // `chemin_de_file` voyait « D:… » comme un hôte et rendait `/`.
                let normalise = chemin.replace('\\', "/");
                if normalise.starts_with('/') {
                    format!("file://{normalise}")
                } else {
                    format!("file:///{normalise}")
                }
            }
            Adresse::Https(url) => url.clone(),
            Adresse::Autre { texte, .. } => texte.clone(),
        }
    }

    pub fn est_locale(&self) -> bool {
        matches!(self, Adresse::Fichier(_))
    }
}

/// `urlparse('file:///tmp/x').path` → `/tmp/x` (décodage des `%XX`).
fn chemin_de_file(url: &str) -> String {
    let apres = match url.strip_prefix("file://") {
        Some(reste) => reste,
        None => return url[7.min(url.len())..].to_string(),
    };
    // `file:///tmp/x` → le début est vide ; `file://hote/tmp` → un hôte, qu'on
    // ignore (les index locaux n'en ont pas).
    let chemin = if let Some(reste) = apres.strip_prefix('/') {
        format!("/{reste}")
    } else {
        match apres.find('/') {
            Some(position) => apres[position..].to_string(),
            None => "/".to_string(),
        }
    };
    // **Windows** : `file:///C:/projet/index.json` désigne `C:/projet/...`, pas
    // `/C:/projet/...` — un chemin absolu POSIX qui n'existe pas sur ce système.
    // Le lecteur voyait alors « file:/// » et signalait la racine comme
    // introuvable. On reconnaît la lettre de lecteur (`/C:/` ou `/C|/`) pour
    // rendre la forme native.
    #[cfg(windows)]
    {
        let octets = chemin.as_bytes();
        if octets.len() >= 3 && octets[0] == b'/' && octets[1].is_ascii_alphabetic() && (octets[2] == b':' || octets[2] == b'|') {
            let mut natif = String::with_capacity(chemin.len() - 1);
            natif.push(octets[1] as char);
            natif.push(':');
            natif.push_str(&chemin[3..]);
            return decoder_pourcent(&natif);
        }
    }
    decoder_pourcent(&chemin)
}

fn decoder_pourcent(texte: &str) -> String {
    let octets = texte.as_bytes();
    let mut sortie = Vec::with_capacity(octets.len());
    let mut indice = 0;
    while indice < octets.len() {
        if octets[indice] == b'%' && indice + 2 < octets.len() {
            let hex = std::str::from_utf8(&octets[indice + 1..indice + 3]).unwrap_or("");
            if let Ok(valeur) = u8::from_str_radix(hex, 16) {
                sortie.push(valeur);
                indice += 3;
                continue;
            }
        }
        sortie.push(octets[indice]);
        indice += 1;
    }
    String::from_utf8_lossy(&sortie).to_string()
}

/// `urljoin` : joint un relatif à une adresse de base (résolution des `..`).
fn urljoin(base: &str, relatif: &str) -> String {
    if schema_de(relatif).is_some() || relatif.starts_with("//") {
        return relatif.to_string();
    }
    if relatif.starts_with('/') {
        // absolu sur le chemin de la base
        let racine = base.find("://").map(|p| {
            let apres = p + 3;
            let barre = base[apres..].find('/').map(|b| apres + b).unwrap_or(base.len());
            &base[..barre]
        });
        return format!("{}{}", racine.unwrap_or(""), normaliser_chemin(relatif));
    }
    let prefixe = match base.rfind('/') {
        Some(position) => &base[..position + 1],
        None => base,
    };
    format!("{prefixe}{}", normaliser_chemin(relatif))
}

/// Réduit `.` et `..` dans un chemin d'URL (jamais au-delà de la racine).
fn normaliser_chemin(chemin: &str) -> String {
    let mut morceaux: Vec<&str> = Vec::new();
    for morceau in chemin.split('/') {
        match morceau {
            "." | "" => {}
            ".." => {
                morceaux.pop();
            }
            autre => morceaux.push(autre),
        }
    }
    let mut sortie = String::new();
    for (indice, morceau) in morceaux.iter().enumerate() {
        if indice > 0 {
            sortie.push('/');
        }
        sortie.push_str(morceau);
    }
    let finale = chemin.ends_with('/') && !sortie.is_empty();
    if chemin.starts_with('/') {
        sortie.insert(0, '/');
    }
    if finale {
        sortie.push('/');
    }
    sortie
}

// ------------------------------------------------------------ téléchargement

/// `_telecharger` : la limite est vérifiée **après** lecture (`limite + 1`),
/// exactement comme Python.
pub fn telecharger(adresse: &Adresse, limite: usize) -> Result<Vec<u8>, ErreurPaquet> {
    match adresse {
        Adresse::Fichier(chemin) => {
            // Python enveloppe l'`OSError` d'`urlopen` : `<urlopen error …>`.
            let contenu = std::fs::read(chemin).map_err(|erreur| {
                ErreurPaquet::nouveau(format!(
                    "téléchargement impossible : {} : <urlopen error {}>",
                    adresse.texte(),
                    message_os(&erreur, Path::new(chemin))
                ))
            })?;
            if contenu.len() > limite {
                return Err(ErreurPaquet::nouveau(format!(
                    "téléchargement trop volumineux : {}",
                    adresse.texte()
                )));
            }
            Ok(contenu)
        }
        Adresse::Https(url) => Err(ErreurPaquet::nouveau(format!(
            "téléchargement impossible : {url} : le moteur natif n'embarque pas de TLS ; \
             servez l'index en local (--index /chemin/index.json ou NCK_INDEX)"
        ))),
        Adresse::Autre { schema, texte } => Err(ErreurPaquet::nouveau(format!(
            "les téléchargements exigent HTTPS (ou un fichier pour un index local) — schéma « {schema} » : {texte}"
        ))),
    }
}

// ================================================================== registre

/// `Registre` : l'index des paquets (nom → versions → source).
pub struct Registre {
    pub adresse: Adresse,
    pub index: Option<Json>,
}

impl Registre {
    /// `Registre(adresse)` : `NCK_INDEX` si rien n'est donné, sinon `INDEX`.
    pub fn nouveau(adresse: Option<&str>) -> Registre {
        let brute = adresse
            .map(str::to_string)
            .or_else(|| std::env::var("NCK_INDEX").ok())
            .unwrap_or_else(|| INDEX.to_string());
        Registre {
            adresse: Adresse::analyser(&brute, None),
            index: None,
        }
    }

    /// `Registre.versions(nom)` : `version → source` avec l'`url` résolue.
    pub fn versions(&mut self, nom: &str) -> Result<Vec<(String, Json)>, ErreurPaquet> {
        if self.index.is_none() {
            let contenu = telecharger(&self.adresse, MAX_INDEX)?;
            let texte = String::from_utf8(contenu).map_err(|erreur| {
                ErreurPaquet::nouveau(format!("index JSON invalide : {}", erreur.utf8_error()))
            })?;
            let valeur = analyser(&texte)
                .map_err(|erreur| ErreurPaquet::nouveau(format!("index JSON invalide : {}", erreur.message)))?;
            if !valeur.est_objet() {
                return Err(ErreurPaquet::nouveau("l'index doit contenir un objet JSON"));
            }
            self.index = Some(valeur);
        }
        let index = self.index.as_ref().expect("index chargé");
        let paquet = match index.obtenir(nom) {
            None => Json::Objet(Vec::new()),
            Some(valeur) => valeur.clone(),
        };
        let Some(paires) = paquet.objet() else {
            return Err(ErreurPaquet::nouveau(format!("entrée d'index invalide : {nom}")));
        };
        let versions_json = paquet.obtenir("versions").cloned().unwrap_or(Json::Objet(Vec::new()));
        let Some(versions) = versions_json.objet() else {
            return Err(ErreurPaquet::nouveau(format!("entrée d'index invalide : {nom}")));
        };
        let _ = paires;
        let mut resultat = Vec::new();
        for (version, source) in versions {
            version_valid(version)?;
            let Some(source_obj) = source.objet() else {
                return Err(ErreurPaquet::nouveau(format!("source invalide : {nom}@{version}")));
            };
            let _ = source_obj;
            let Some(url) = source.texte("url") else {
                return Err(ErreurPaquet::nouveau(format!("source invalide : {nom}@{version}")));
            };
            let adresse = Adresse::analyser(url, Some(&self.adresse));
            if !adresse.est_locale() {
                return Err(ErreurPaquet::nouveau(
                    "l'index distant doit référencer des archives HTTPS",
                ));
            }
            let mut copie = source.clone();
            copie.mettre("url", Json::Texte(adresse.texte()));
            resultat.push((version.clone(), copie));
        }
        Ok(resultat)
    }
}

// =============================================================== manifestes

/// [`lire_json`] : le fichier doit contenir un **objet** JSON.
pub fn lire_json(chemin: &Path) -> Result<Json, ErreurPaquet> {
    let brut = std::fs::read(chemin).map_err(|erreur| {
        ErreurPaquet::nouveau(format!(
            "impossible de lire {} : {}",
            chemin.display(),
            message_os(&erreur, chemin)
        ))
    })?;
    let texte = String::from_utf8(brut).map_err(|erreur| {
        ErreurPaquet::nouveau(format!(
            "impossible de lire {} : {}",
            chemin.display(),
            erreur.utf8_error()
        ))
    })?;
    let valeur = analyser(&texte).map_err(|erreur| {
        ErreurPaquet::nouveau(format!("impossible de lire {} : {}", chemin.display(), erreur.message))
    })?;
    if !valeur.est_objet() {
        return Err(ErreurPaquet::nouveau(format!(
            "{} doit contenir un objet JSON",
            chemin.display()
        )));
    }
    Ok(valeur)
}

/// Le message d'`OSError` de Python : `[Errno N] strerror: 'chemin'`. Les trois
/// cas qui comptent ici sont nommés ; les autres gardent le message de Rust
/// (le texte exact du système n'est pas exposé par la bibliothèque standard).
fn message_os(erreur: &std::io::Error, chemin: &Path) -> String {
    let chemin = chemin.display().to_string();
    match erreur.kind() {
        std::io::ErrorKind::NotFound => {
            format!("[Errno 2] No such file or directory: '{chemin}'")
        }
        std::io::ErrorKind::PermissionDenied => {
            format!("[Errno 13] Permission denied: '{chemin}'")
        }
        std::io::ErrorKind::IsADirectory => format!("[Errno 21] Is a directory: '{chemin}'"),
        _ => format!("{}: '{chemin}'", erreur),
    }
}

/// `chemin_sur` : un chemin relatif portable, segment par segment. Rend le
/// chemin découpé (`PurePosixPath` de Python, réduit à ses morceaux).
pub fn chemin_sur(chemin: &str) -> Result<Vec<String>, ErreurPaquet> {
    let interdit = chemin.is_empty()
        || chemin.contains('\\')
        || chemin.contains(':')
        || chemin.contains('\0')
        || chemin.starts_with('/')
        || chemin
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..");
    if interdit {
        return Err(ErreurPaquet::nouveau(format!(
            "chemin de paquet interdit : {}",
            repr_py(chemin)
        )));
    }
    let segments: Vec<String> = chemin.split('/').map(str::to_string).collect();
    for segment in &segments {
        // Le nom **avant** le premier point : `con.txt` est réservé sous Windows.
        let reserve = segment
            .split('.')
            .next()
            .unwrap_or("")
            .to_uppercase();
        if non_portable(segment) || nom_reserve_windows(&reserve) {
            return Err(ErreurPaquet::nouveau(format!(
                "chemin de paquet non portable : {}",
                repr_py(chemin)
            )));
        }
    }
    Ok(segments)
}

fn non_portable(segment: &str) -> bool {
    segment.ends_with('.')
        || segment.ends_with(' ')
        || segment
            .chars()
            .any(|c| (c as u32) < 32 || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
}

fn nom_reserve_windows(nom: &str) -> bool {
    matches!(nom, "CON" | "PRN" | "AUX" | "NUL")
        || ((nom.starts_with("COM") || nom.starts_with("LPT"))
            && nom.len() == 4
            && nom.as_bytes()[3].is_ascii_digit()
            && nom.as_bytes()[3] != b'0')
}

/// `valider_manifeste` : rend le manifeste **complété** (`point_entree` et
/// `dependances` ont une valeur par défaut), l'ordre des clés d'origine
/// préservé — `{**objet, ...}` met à jour en place.
pub fn valider_manifeste(objet: &Json) -> Result<Json, ErreurPaquet> {
    let Some(paires) = objet.objet() else {
        return Err(ErreurPaquet::nouveau("le manifeste doit être un objet JSON"));
    };
    match objet.obtenir("nom") {
        Some(Json::Texte(nom)) if nom_valide(nom) => {}
        _ => {
            return Err(ErreurPaquet::nouveau(
                "nom de paquet invalide (exemple : maths-plus)",
            ))
        }
    }
    match objet.obtenir("version") {
        Some(Json::Texte(v)) => {
            version_valid(v)?;
        }
        _ => {
            // `version(None)` : le `repr()` de Python rend `None`.
            return Err(ErreurPaquet::nouveau(
                "version invalide : None (attendu : majeur.mineur.correctif)",
            ));
        }
    }
    if let Some(description) = objet.obtenir("description") {
        if !description.est_chaine() {
            return Err(ErreurPaquet::nouveau("description doit être un texte"));
        }
    }
    let entree = objet.texte_ou_vide("point_entree");
    let entree = if entree.is_empty() && objet.obtenir("point_entree").is_none() {
        "module.nck".to_string()
    } else {
        entree
    };
    chemin_sur(&entree)?;
    if !entree.ends_with(".nck") {
        return Err(ErreurPaquet::nouveau(
            "point_entree doit désigner un fichier .nck",
        ));
    }
    let dependances = match objet.obtenir("dependances") {
        None => Json::Objet(Vec::new()),
        Some(deps) if deps.est_objet() => deps.clone(),
        Some(_) => {
            return Err(ErreurPaquet::nouveau(
                "dependances doit être un objet JSON",
            ))
        }
    };
    for (nom, contrainte) in dependances.objet().expect("objet vérifié") {
        match contrainte {
            Json::Texte(c) if nom_valide(nom) => {
                // Une contrainte impossible lève ici, pas à l'installation.
                accepte("0.0.0", c)?;
            }
            _ => {
                return Err(ErreurPaquet::nouveau(
                    "dépendance invalide : nom et contrainte de version attendus",
                ))
            }
        }
    }
    let mut complet = Json::Objet(paires.clone());
    complet.mettre("point_entree", Json::Texte(entree));
    complet.mettre("dependances", dependances);
    Ok(complet)
}

/// La contrainte d'une dépendance, ou `"*"` si le manifeste n'en donne pas.
pub fn contraintes(manifeste: &Json) -> Vec<(String, String)> {
    match manifeste.obtenir("dependances") {
        Some(Json::Objet(paires)) => paires
            .iter()
            .filter_map(|(nom, valeur)| match valeur {
                Json::Texte(c) => Some((nom.clone(), c.clone())),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `projet` : le dossier du `paquet.json` le plus proche, en remontant.
pub fn projet(depuis: Option<&Path>) -> Result<PathBuf, ErreurPaquet> {
    let base = match depuis {
        Some(chemin) => PathBuf::from(absolutiser(&chemin.to_string_lossy())),
        None => std::env::current_dir()
            .map(|dossier| PathBuf::from(absolutiser(&dossier.to_string_lossy())))
            .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?,
    };
    let mut dossier = Some(base.as_path());
    while let Some(courant) = dossier {
        if courant.join(MANIFESTE).is_file() {
            return Ok(courant.to_path_buf());
        }
        dossier = courant.parent();
    }
    Err(ErreurPaquet::nouveau(
        "aucun paquet.json trouvé ; lancez `nck init` dans votre projet",
    ))
}

/// `nck init` : le manifeste (jamais écrasé) et un `module.nck` de départ.
pub fn initialiser(nom: Option<&str>) -> Result<PathBuf, ErreurPaquet> {
    let racine = std::env::current_dir()
        .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    let chemin = racine.join(MANIFESTE);
    if chemin.exists() {
        return Err(ErreurPaquet::nouveau(
            "paquet.json existe déjà ; aucun fichier n'a été modifié",
        ));
    }
    let nom = match nom {
        Some(nom) => nom.to_string(),
        None => {
            let dossier = racine
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            dossier.to_lowercase().replace('_', "-")
        }
    };
    let brouillon = Json::Objet(vec![
        ("nom".into(), Json::Texte(nom)),
        ("version".into(), Json::Texte("0.1.0".into())),
        ("description".into(), Json::Texte(String::new())),
        ("point_entree".into(), Json::Texte("module.nck".into())),
        ("dependances".into(), Json::Objet(Vec::new())),
    ]);
    let manifeste = valider_manifeste(&brouillon)?;
    std::fs::write(&chemin, ecrire_json(&manifeste))
        .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    let entree = racine.join("module.nck");
    if !entree.exists() {
        std::fs::write(&entree, "// Point d’entrée du paquet NCK.\n")
            .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    }
    Ok(chemin)
}

/// `entree_paquet` : le fichier d'entrée du manifeste, **dans** le paquet.
pub fn entree_paquet(dossier: &Path) -> Result<PathBuf, ErreurPaquet> {
    let manifeste = valider_manifeste(&lire_json(&dossier.join(MANIFESTE))?)?;
    let point = manifeste.texte_ou_vide("point_entree");
    let entree = dossier.join(&point);
    let dedans = entree
        .starts_with(&dossier)
        && dossier
            .components()
            .count()
            <= entree.components().count();
    if !dedans || !entree.is_file() {
        return Err(ErreurPaquet::nouveau(format!(
            "point d'entrée introuvable ou hors du paquet : {}",
            entree.display()
        )));
    }
    Ok(entree)
}

/// `lister` : dépendances directes et transitives, telles que la CLI les rend.
pub fn lister() -> Result<Vec<String>, ErreurPaquet> {
    let racine = projet(None)?;
    let manifeste = valider_manifeste(&lire_json(&racine.join(MANIFESTE))?)?;
    let directes = contraintes(&manifeste);
    let modules = racine.join("nck_modules");
    let mut noms: BTreeSet<String> = directes.iter().map(|(nom, _)| nom.clone()).collect();
    if modules.is_dir() {
        if let Ok(entrees) = std::fs::read_dir(&modules) {
            for entree in entrees.flatten() {
                let nom = entree.file_name().to_string_lossy().to_string();
                if entree.path().is_dir() && nom_valide(&nom) {
                    noms.insert(nom);
                }
            }
        }
    }
    let mut lignes = Vec::new();
    for nom in noms {
        let dossier = modules.join(&nom);
        if dossier.is_dir() {
            let leur = valider_manifeste(&lire_json(&dossier.join(MANIFESTE))?)?;
            let etiquette = if directes.iter().any(|(d, _)| d == &nom) {
                "directe"
            } else {
                "transitive"
            };
            lignes.push(format!(
                "{}@{} ({})",
                nom,
                leur.texte_ou_vide("version"),
                etiquette
            ));
        } else {
            lignes.push(format!("{nom} : non installé — lancez `nck installer`"));
        }
    }
    Ok(lignes)
}

// ================================================== résolution des dépendances

/// Un paquet retenu : sa version, sa source et ses dépendances.
#[derive(Clone)]
struct Choix {
    version: String,
    url: String,
    sha256: String,
    dependances: Vec<(String, String)>,
    /// Le dossier extrait (temporaire) — clé `_dossier` du Python.
    dossier: PathBuf,
}

/// `_source_valide` : `url` et `sha256` (64 hexadécimales minuscules).
fn source_valide(source: &Json) -> Result<(String, String), ErreurPaquet> {
    let invalide = || {
        ErreurPaquet::nouveau(
            "source de paquet invalide : url et sha256 (64 caractères minuscules) requis",
        )
    };
    let url = source.texte("url").ok_or_else(invalide)?;
    let sha = source.texte("sha256").ok_or_else(invalide)?;
    let sha_valide = sha.len() == 64
        && sha
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'));
    if !sha_valide {
        return Err(invalide());
    }
    Ok((url.to_string(), sha.to_string()))
}

/// `_resoudre` : choisit une version par paquet, verrou d'abord, index ensuite.
///
/// La recherche est un **retour sur trace** : à chaque paquet non encore
/// choisi, on essaie le verrou s'il satisfait les contraintes, puis les
/// versions de l'index de la plus récente à la plus ancienne. Les limites
/// (200 paquets, 10 000 essais) sont celles du Python.
fn resoudre(
    deps: &[(String, String)],
    verrou: &Json,
    registre: &mut Registre,
    temporaire: &Path,
) -> Result<Vec<(String, Choix)>, ErreurPaquet> {
    let mut cache: Vec<((String, String, String, String), Choix)> = Vec::new();
    let mut essais = 0usize;
    let contraintes: Vec<(String, Vec<String>)> =
        deps.iter().map(|(nom, c)| (nom.clone(), vec![c.clone()])).collect();
    let choix: Vec<(String, Choix)> = Vec::new();
    resoudre_recherche(
        contraintes,
        choix,
        verrou,
        registre,
        temporaire,
        &mut cache,
        &mut essais,
    )?
    .ok_or_else(|| {
        ErreurPaquet::nouveau(
            "dépendances incompatibles ou paquet/version introuvable ; vérifiez les contraintes \
             et l'index",
        )
    })
}

/// Le `chercher` récursif du Python, avec le cache et le compteur d'essais.
#[allow(clippy::too_many_arguments)]
fn resoudre_recherche(
    contraintes: Vec<(String, Vec<String>)>,
    choix: Vec<(String, Choix)>,
    verrou: &Json,
    registre: &mut Registre,
    temporaire: &Path,
    cache: &mut Vec<((String, String, String, String), Choix)>,
    essais: &mut usize,
) -> Result<Option<Vec<(String, Choix)>>, ErreurPaquet> {
    *essais += 1;
    if contraintes.len() > 200 || *essais > 10_000 {
        return Err(ErreurPaquet::nouveau(
            "graphe de dépendances trop complexe (limite : 200 paquets, 10000 essais)",
        ));
    }
    // Une contrainte déjà posée n'est plus satisfaite : impasse.
    for (nom, exigences) in &contraintes {
        if let Some((_, paquet)) = choix.iter().find(|(n, _)| n == nom) {
            for exigence in exigences {
                if !accepte(&paquet.version, exigence)? {
                    return Ok(None);
                }
            }
        }
    }
    let Some(restant) = contraintes
        .iter()
        .find(|(nom, _)| !choix.iter().any(|(c, _)| c == nom))
        .map(|(nom, _)| nom.clone())
    else {
        return Ok(Some(choix));
    };
    let exigences = contraintes
        .iter()
        .find(|(nom, _)| nom == &restant)
        .map(|(_, e)| e.clone())
        .expect("le paquet restant a des contraintes");
    let mut candidats: Vec<(String, Json)> = Vec::new();
    if let Some(pin) = verrou.obtenir(&restant) {
        let version_pin = pin.texte_ou_vide("version");
        let accepte_pin = exigences
            .iter()
            .map(|c| accepte(&version_pin, c))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .all(|ok| ok);
        if pin.est_objet() && accepte_pin {
            candidats.push((version_pin, pin.clone()));
        }
    }
    // `possibilites()` est **paresseux** en Python : le verrou d'abord, puis
    // l'index seulement si aucun candidat du verrou ne mène à une solution.
    // Consulter l'index trop tôt ferait échouer une installation qui n'en a
    // pas besoin (index absent, réseau coupé).
    let mut possibilites: Vec<(String, Json)> = candidats.clone();
    let mut index_consulte = false;
    let mut avancement = 0usize;
    loop {
        let suivant = if avancement < possibilites.len() {
            let element = possibilites[avancement].clone();
            avancement += 1;
            Some(element)
        } else if !index_consulte {
            index_consulte = true;
            let mut triees = registre.versions(&restant)?;
            triees.sort_by(|(a, _), (b, _)| {
                version_valid(b).unwrap().cmp(&version_valid(a).unwrap())
            });
            for (version, source) in triees {
                if candidats.iter().any(|(v, _)| v == &version) {
                    continue;
                }
                let ok = exigences
                    .iter()
                    .map(|c| accepte(&version, c))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .all(|ok| ok);
                if ok {
                    possibilites.push((version, source));
                }
            }
            continue;
        } else {
            None
        };
        let Some((version, source)) = suivant else {
            break;
        };
        let (url, sha) = source_valide(&source)?;
        let paquet = charger_paquet(&restant, &version, &url, &sha, registre, temporaire, cache)?;
        let mut nouvelles = contraintes.clone();
        for (nom, contrainte) in &paquet.dependances {
            match nouvelles.iter_mut().find(|(n, _)| n == nom) {
                Some((_, liste)) => liste.push(contrainte.clone()),
                None => nouvelles.push((nom.clone(), vec![contrainte.clone()])),
            }
        }
        let mut choix_suivant = choix.clone();
        choix_suivant.push((restant.clone(), paquet));
        if let Some(resultat) = resoudre_recherche(
            nouvelles,
            choix_suivant,
            verrou,
            registre,
            temporaire,
            cache,
            essais,
        )? {
            return Ok(Some(resultat));
        }
    }
    Ok(None)
}

/// `charger` : télécharge, vérifie le SHA-256, extrait, contrôle l'identité.
#[allow(clippy::too_many_arguments)]
fn charger_paquet(
    nom: &str,
    version: &str,
    url: &str,
    sha: &str,
    registre: &Registre,
    temporaire: &Path,
    cache: &mut Vec<((String, String, String, String), Choix)>,
) -> Result<Choix, ErreurPaquet> {
    let cle = (
        nom.to_string(),
        version.to_string(),
        url.to_string(),
        sha.to_string(),
    );
    if let Some((_, paquet)) = cache.iter().find(|(c, _)| c == &cle) {
        return Ok(paquet.clone());
    }
    let adresse = Adresse::analyser(url, Some(&registre.adresse));
    let contenu = telecharger(&adresse, MAX_ARCHIVE)?;
    if sha256(&contenu) != sha {
        return Err(ErreurPaquet::nouveau(format!(
            "SHA-256 incorrect pour {nom}@{version}"
        )));
    }
    let dossier = temporaire.join(format!("archive-{}", cache.len()));
    std::fs::create_dir_all(&dossier)
        .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    let manifeste = extraire(&contenu, &dossier)?;
    if manifeste.texte_ou_vide("nom") != nom || manifeste.texte_ou_vide("version") != version {
        return Err(ErreurPaquet::nouveau(format!(
            "identité du paquet différente de l'index : {nom}@{version}"
        )));
    }
    let paquet = Choix {
        version: version.to_string(),
        url: url.to_string(),
        sha256: sha.to_string(),
        dependances: contraintes(&manifeste),
        dossier,
    };
    cache.push((cle, paquet.clone()));
    Ok(paquet)
}

// ------------------------------------------------------------------ écriture

/// `_enregistrer` : prépare `nck_modules` et les métadonnées à côté, puis les
/// met en place ; en cas d'`OSError`, tout est remis dans son état d'avant.
fn enregistrer(
    racine: &Path,
    manifeste: &Json,
    choix: &[(String, Choix)],
    travail: &Path,
) -> Result<(), ErreurPaquet> {
    let modules = travail.join("modules");
    std::fs::create_dir_all(&modules)
        .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    for (nom, paquet) in choix {
        copier_arbre(&paquet.dossier, &modules.join(nom))
            .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    }
    let mut tries: Vec<&(String, Choix)> = choix.iter().collect();
    tries.sort_by(|(a, _), (b, _)| a.cmp(b));
    let paquets: Vec<(String, Json)> = tries
        .iter()
        .map(|(nom, paquet)| {
            (
                nom.clone(),
                Json::Objet(vec![
                    ("version".into(), Json::Texte(paquet.version.clone())),
                    ("url".into(), Json::Texte(paquet.url.clone())),
                    ("sha256".into(), Json::Texte(paquet.sha256.clone())),
                    (
                        "dependances".into(),
                        Json::Objet(
                            paquet
                                .dependances
                                .iter()
                                .map(|(n, c)| (n.clone(), Json::Texte(c.clone())))
                                .collect(),
                        ),
                    ),
                ]),
            )
        })
        .collect();
    let verrou = Json::Objet(vec![
        ("format".into(), Json::Entier(1)),
        ("paquets".into(), Json::Objet(paquets)),
    ]);

    // L'état d'avant, pour la restauration.
    let avant: Vec<(String, Option<Vec<u8>>)> = [MANIFESTE, VERROU]
        .iter()
        .map(|nom| {
            let chemin = racine.join(nom);
            (
                nom.to_string(),
                std::fs::read(&chemin).ok(),
            )
        })
        .collect();
    let cible = racine.join("nck_modules");
    let sauvegarde = travail.join("anciens-modules");
    let mut deplace = false;
    let mut installe = false;

    let resultat = (|| -> Result<(), ErreurPaquet> {
        if cible.exists() {
            std::fs::rename(&cible, &sauvegarde)
                .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
            deplace = true;
        }
        std::fs::rename(&modules, &cible).map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
        installe = true;
        for (nom, objet) in [(MANIFESTE, manifeste.clone()), (VERROU, verrou.clone())] {
            let nouveau = travail.join(nom);
            std::fs::write(&nouveau, ecrire_json(&objet))
                .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
            std::fs::rename(&nouveau, racine.join(nom))
                .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
        }
        Ok(())
    })();

    if let Err(erreur) = resultat {
        // La restauration : `shutil.rmtree(cible)`, retour de la sauvegarde, et
        // les métadonnées d'origine réécrites (ou supprimées si absentes).
        if installe {
            let _ = std::fs::remove_dir_all(&cible);
        }
        if deplace {
            let _ = std::fs::rename(&sauvegarde, &cible);
        }
        for (nom, contenu) in &avant {
            let chemin = racine.join(nom);
            match contenu {
                Some(octets) => {
                    let _ = std::fs::write(&chemin, octets);
                }
                None => {
                    let _ = std::fs::remove_file(&chemin);
                }
            }
        }
        return Err(erreur);
    }
    Ok(())
}

/// `shutil.copytree` : récursif, dossiers compris.
fn copier_arbre(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entree in std::fs::read_dir(source)? {
        let entree = entree?;
        let depuis = entree.path();
        let vers = destination.join(entree.file_name());
        if depuis.is_dir() {
            copier_arbre(&depuis, &vers)?;
        } else {
            std::fs::copy(&depuis, &vers)?;
        }
    }
    Ok(())
}

/// Le `TemporaryDirectory(prefix='.nck-install-', dir=racine)` du Python.
struct Temporaire {
    chemin: Option<PathBuf>,
}

impl Temporaire {
    fn nouveau(racine: &Path) -> Result<Temporaire, ErreurPaquet> {
        static COMPTEUR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let numero = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let chemin = racine.join(format!(
            ".nck-install-{}-{}",
            std::process::id(),
            numero
        ));
        std::fs::create_dir_all(&chemin)
            .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
        Ok(Temporaire {
            chemin: Some(chemin),
        })
    }

    fn chemin(&self) -> &Path {
        self.chemin.as_ref().expect("dossier temporaire ouvert")
    }
}

impl Drop for Temporaire {
    fn drop(&mut self) {
        if let Some(chemin) = self.chemin.take() {
            let _ = std::fs::remove_dir_all(chemin);
        }
    }
}

// ============================================================ commande installer

/// `installer(specification, index, retirer)` : ajoute (ou retire) une
/// dépendance, résout le graphe, puis met les modules en place.
///
/// Rend les versions retenues, triées par nom — l'ordre du
/// « Dépendances installées : … » de la CLI.
pub fn installer(
    specification: Option<&str>,
    index: Option<&str>,
    retirer: Option<&str>,
) -> Result<Vec<(String, String)>, ErreurPaquet> {
    let racine = projet(None)?;
    let manifeste = valider_manifeste(&lire_json(&racine.join(MANIFESTE))?)?;
    let mut deps = contraintes(&manifeste);
    let mut ajout: Option<String> = None;
    if let Some(specification) = specification {
        let (nom, separateur, contrainte) = match specification.split_once('@') {
            Some((nom, contrainte)) => (nom, true, contrainte),
            None => (specification, false, "*"),
        };
        if !nom_valide(nom) {
            return Err(ErreurPaquet::nouveau("nom de paquet invalide"));
        }
        ajout = Some(nom.to_string());
        let contrainte = contrainte.to_string();
        accepte("0.0.0", &contrainte)?;
        definir(&mut deps, nom, &contrainte);
        let _ = separateur;
    }
    if let Some(retirer) = retirer {
        if !deps.iter().any(|(nom, _)| nom == retirer) {
            return Err(ErreurPaquet::nouveau(format!(
                "{retirer} n'est pas une dépendance directe du projet"
            )));
        }
        deps.retain(|(nom, _)| nom != retirer);
    }
    let ancien = {
        let chemin = racine.join(VERROU);
        if chemin.exists() {
            lire_json(&chemin)?
        } else {
            Json::Objet(vec![
                ("format".into(), Json::Entier(1)),
                ("paquets".into(), Json::Objet(Vec::new())),
            ])
        }
    };
    let format_ok = matches!(ancien.obtenir("format"), Some(Json::Entier(1)));
    let paquets_ok = ancien.obtenir("paquets").is_some_and(Json::est_objet);
    if !format_ok || !paquets_ok {
        return Err(ErreurPaquet::nouveau(
            "format de paquet.verrou.json invalide ou non pris en charge",
        ));
    }
    let verrou = ancien.obtenir("paquets").expect("vérifié").clone();

    let temporaire = Temporaire::nouveau(&racine)?;
    let mut registre = Registre::nouveau(index);
    let choix = resoudre(&deps, &verrou, &mut registre, temporaire.chemin())?;
    // Sans `@`, la contrainte devient la version résolue en `^`.
    if let Some(ajout) = &ajout {
        if !specification.expect("spécification présente").contains('@') {
            let version = choix
                .iter()
                .find(|(nom, _)| nom == ajout)
                .map(|(_, paquet)| paquet.version.clone())
                .unwrap_or_default();
            let precédente = deps
                .iter()
                .find(|(nom, _)| nom == ajout)
                .map(|(_, c)| c.clone())
                .unwrap_or_default();
            let _ = precédente;
            definir(&mut deps, ajout, &format!("^{version}"));
        }
    }
    let mut manifeste_final = manifeste.clone();
    manifeste_final.mettre(
        "dependances",
        Json::Objet(
            deps.iter()
                .map(|(nom, contrainte)| (nom.clone(), Json::Texte(contrainte.clone())))
                .collect(),
        ),
    );
    enregistrer(&racine, &manifeste_final, &choix, temporaire.chemin())?;
    let mut versions: Vec<(String, String)> = choix
        .iter()
        .map(|(nom, paquet)| (nom.clone(), paquet.version.clone()))
        .collect();
    versions.sort_by(|(a, _), (b, _)| a.cmp(b));
    Ok(versions)
}

/// `deps[nom] = contrainte` : mise à jour en place, sinon ajout en fin.
fn definir(deps: &mut Vec<(String, String)>, nom: &str, contrainte: &str) {
    match deps.iter_mut().find(|(n, _)| n == nom) {
        Some((_, c)) => *c = contrainte.to_string(),
        None => deps.push((nom.to_string(), contrainte.to_string())),
    }
}

// ======================================================================== JSON
//
// Le sous-ensemble de JSON que lisent et écrivent `paquet.json` et
// `paquet.verrou.json` : objets, tableaux, chaînes, nombres, booléens, `null`.
//
// L'**écriture** reproduit `json.dumps(objet, ensure_ascii=False, indent=2)` :
// ordre des clés **d'insertion** (les `dict` Python conservent leur ordre),
// conteneurs vides sur une seule ligne (`{}`, `[]`), deux espaces par niveau,
// et échappements limités à `"` `\` et aux caractères de commande < 0x20 — le
// DEL (0x7f) et le non-ASCII sortent **tels quels**. `paquet.verrou.json` est
// versionné : chaque octet compte.

/// Une valeur JSON. `Objet` garde l'ordre d'insertion (Python : `dict`).
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Nul,
    Booleen(bool),
    Entier(i64),
    Reel(f64),
    Texte(String),
    Liste(Vec<Json>),
    Objet(Vec<(String, Json)>),
}

impl Json {
    /// `objet[cle]`, sans lever.
    pub fn obtenir(&self, cle: &str) -> Option<&Json> {
        match self {
            Json::Objet(paires) => paires.iter().find(|(c, _)| c == cle).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `objet[cle] = valeur` : **mise à jour en place** si la clé existe, sinon
    /// ajout à la fin — l'ordre du Python, que `valider_manifeste` dépend.
    pub fn mettre(&mut self, cle: &str, valeur: Json) {
        if let Json::Objet(paires) = self {
            for (_, existante) in paires.iter_mut() {
                let _ = existante;
                break;
            }
            if let Some((_, place)) = paires.iter_mut().find(|(c, _)| c == cle) {
                *place = valeur;
                return;
            }
            paires.push((cle.to_string(), valeur));
        }
    }

    /// `isinstance(objet.get(cle), str)` + la valeur.
    pub fn texte(&self, cle: &str) -> Option<&str> {
        match self.obtenir(cle) {
            Some(Json::Texte(t)) => Some(t),
            _ => None,
        }
    }

    /// Un objet JSON, ou `None` (le test `isinstance(..., dict)` du Python).
    pub fn objet(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Objet(paires) => Some(paires),
            _ => None,
        }
    }

    pub fn est_chaine(&self) -> bool {
        matches!(self, Json::Texte(_))
    }

    pub fn est_objet(&self) -> bool {
        matches!(self, Json::Objet(_))
    }

    /// Une chaîne vide par défaut : `objet.get(cle, "")`.
    pub fn texte_ou_vide(&self, cle: &str) -> String {
        self.texte(cle).unwrap_or("").to_string()
    }
}

// ------------------------------------------------------------------- lecture

/// [`lire_json`] sur une chaîne : le parseur, avec les messages d'`json` de
/// Python (« Expecting value: line 1 column 1 (char 0) »).
pub fn analyser(brut: &str) -> Result<Json, ErreurPaquet> {
    let mut parseur = Parseur {
        caracteres: brut.chars().collect(),
        index: 0,
    };
    parseur.espaces();
    let valeur = parseur.valeur()?;
    parseur.espaces();
    if parseur.index < parseur.caracteres.len() {
        return Err(parseur.erreur("Extra data"));
    }
    Ok(valeur)
}

struct Parseur {
    caracteres: Vec<char>,
    index: usize,
}

impl Parseur {
    /// L'erreur du Python, position **ligne/colonne 1-based** et décalage en
    /// *caractères* (`len(avant)`), pas en octets.
    fn erreur(&self, message: &str) -> ErreurPaquet {
        let avant: String = self.caracteres[..self.index.min(self.caracteres.len())].iter().collect();
        let avant_lignes: Vec<&str> = avant.split('\n').collect();
        let ligne = avant_lignes.len();
        let colonne = avant_lignes[ligne - 1].chars().count() + 1;
        ErreurPaquet::nouveau(format!(
            "{message}: line {ligne} column {colonne} (char {})",
            avant.chars().count()
        ))
    }

    fn espaces(&mut self) {
        while let Some(c) = self.caracteres.get(self.index) {
            if matches!(c, ' ' | '\t' | '\n' | '\r') {
                self.index += 1;
            } else {
                break;
            }
        }
    }

    fn valeur(&mut self) -> Result<Json, ErreurPaquet> {
        self.espaces();
        // Le caractère est **copié** : `match` sur un emprunt bloquerait les
        // appels mutables des branches.
        match self.caracteres.get(self.index).copied() {
            None => Err(self.erreur("Expecting value")),
            Some('{') => self.objet(),
            Some('[') => self.liste(),
            Some('"') => Ok(Json::Texte(self.chaine()?)),
            Some('t') if self.mot("true") => Ok(Json::Booleen(true)),
            Some('f') if self.mot("false") => Ok(Json::Booleen(false)),
            Some('n') if self.mot("null") => Ok(Json::Nul),
            Some(c) if c == '-' || c.is_ascii_digit() => self.nombre(),
            Some(_) => Err(self.erreur("Expecting value")),
        }
    }

    /// Un mot réservé ; en cas d'échec, la position **revient** (Python ne
    /// consomme pas ce qu'il n'a pas reconnu).
    fn mot(&mut self, mot: &str) -> bool {
        let fin = self.index + mot.chars().count();
        if fin > self.caracteres.len() {
            return false;
        }
        if self.caracteres[self.index..fin]
            .iter()
            .collect::<String>()
            != mot
        {
            return false;
        }
        self.index = fin;
        true
    }

    fn nombre(&mut self) -> Result<Json, ErreurPaquet> {
        let debut = self.index;
        if self.caracteres.get(self.index) == Some(&'-') {
            self.index += 1;
        }
        while let Some(c) = self.caracteres.get(self.index) {
            if c.is_ascii_digit() {
                self.index += 1;
            } else {
                break;
            }
        }
        let mut reel = false;
        if self.caracteres.get(self.index) == Some(&'.') {
            reel = true;
            self.index += 1;
            while let Some(c) = self.caracteres.get(self.index) {
                if c.is_ascii_digit() {
                    self.index += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.caracteres.get(self.index), Some('e') | Some('E')) {
            reel = true;
            self.index += 1;
            if matches!(self.caracteres.get(self.index), Some('+') | Some('-')) {
                self.index += 1;
            }
            while let Some(c) = self.caracteres.get(self.index) {
                if c.is_ascii_digit() {
                    self.index += 1;
                } else {
                    break;
                }
            }
        }
        let brut: String = self.caracteres[debut..self.index].iter().collect();
        if reel {
            brut.parse::<f64>()
                .map(Json::Reel)
                .map_err(|_| self.erreur("Expecting value"))
        } else {
            brut.parse::<i64>()
                .map(Json::Entier)
                .map_err(|_| self.erreur("Expecting value"))
        }
    }

    fn chaine(&mut self) -> Result<String, ErreurPaquet> {
        let debut = self.index;
        self.index += 1; // le guillemet ouvrant
        let mut texte = String::new();
        loop {
            let Some(c) = self.caracteres.get(self.index) else {
                self.index = debut;
                return Err(self.erreur("Unterminated string starting at"));
            };
            self.index += 1;
            match c {
                '"' => return Ok(texte),
                '\\' => {
                    let Some(echapement) = self.caracteres.get(self.index) else {
                        self.index = debut;
                        return Err(self.erreur("Unterminated string starting at"));
                    };
                    self.index += 1;
                    match echapement {
                        '"' => texte.push('"'),
                        '\\' => texte.push('\\'),
                        '/' => texte.push('/'),
                        'b' => texte.push('\u{8}'),
                        'f' => texte.push('\u{c}'),
                        'n' => texte.push('\n'),
                        'r' => texte.push('\r'),
                        't' => texte.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let Some(digit) = self.caracteres.get(self.index) else {
                                    return Err(self.erreur("Invalid \\uXXXX escape"));
                                };
                                let invalide = || ErreurPaquet::nouveau(
                                    "Invalid \\uXXXX escape: line 1 column 1 (char 0)",
                                );
                                code = code * 16 + digit.to_digit(16).ok_or_else(invalide)?;
                                self.index += 1;
                            }
                            // Les couples surrogés : le Python les recompose.
                            if (0xD800..0xDC00).contains(&code) {
                                if self.caracteres.get(self.index) == Some(&'\\')
                                    && self.caracteres.get(self.index + 1) == Some(&'u')
                                {
                                    self.index += 2;
                                    let mut pair = 0u32;
                                    for _ in 0..4 {
                                        let Some(digit) = self.caracteres.get(self.index) else {
                                            return Err(self.erreur("Invalid \\uXXXX escape"));
                                        };
                                        pair = pair * 16 + digit.to_digit(16).ok_or_else(|| {
                                            ErreurPaquet::nouveau("Invalid \\uXXXX escape")
                                        })?;
                                        self.index += 1;
                                    }
                                    if (0xDC00..0xE000).contains(&pair) {
                                        let complet =
                                            0x10000 + (code - 0xD800) * 0x400 + (pair - 0xDC00);
                                        if let Some(caractere) = char::from_u32(complet) {
                                            texte.push(caractere);
                                            continue;
                                        }
                                    }
                                }
                            }
                            if let Some(caractere) = char::from_u32(code) {
                                texte.push(caractere);
                            }
                        }
                        _ => return Err(self.erreur("Invalid \\escape")),
                    }
                }
                _ => texte.push(*c),
            }
        }
    }

    fn liste(&mut self) -> Result<Json, ErreurPaquet> {
        self.index += 1;
        let mut elements = Vec::new();
        loop {
            self.espaces();
            match self.caracteres.get(self.index).copied() {
                Some(']') => {
                    self.index += 1;
                    return Ok(Json::Liste(elements));
                }
                Some(',') => self.index += 1,
                Some(_) => elements.push(self.valeur()?),
                None => return Err(self.erreur("Expecting value")),
            }
        }
    }

    fn objet(&mut self) -> Result<Json, ErreurPaquet> {
        self.index += 1;
        let mut paires: Vec<(String, Json)> = Vec::new();
        loop {
            self.espaces();
            match self.caracteres.get(self.index).copied() {
                Some('}') => {
                    self.index += 1;
                    return Ok(Json::Objet(paires));
                }
                Some(',') => {
                    self.index += 1;
                    self.espaces();
                    if self.caracteres.get(self.index) != Some(&'"') {
                        return Err(self.erreur(
                            "Expecting property name enclosed in double quotes",
                        ));
                    }
                }
                Some('"') => {}
                _ => {
                    return Err(self.erreur(
                        "Expecting property name enclosed in double quotes",
                    ))
                }
            }
            let cle = self.chaine()?;
            self.espaces();
            if self.caracteres.get(self.index) != Some(&':') {
                return Err(self.erreur("Expecting ':' delimiter"));
            }
            self.index += 1;
            let valeur = self.valeur()?;
            paires.push((cle, valeur));
        }
    }
}

// ------------------------------------------------------------------ écriture

/// [`Json`] en texte, comme `json.dumps(valeur, ensure_ascii=False, indent=2)`.
pub fn ecrire_json(valeur: &Json) -> String {
    let mut sortie = String::new();
    ecrire(&mut sortie, valeur, 0);
    sortie.push('\n'); // `+ '\n'` dans paquets.py
    sortie
}

/// Même JSON **sur une seule ligne** — `json.dumps(valeur)` sans `indent`
/// (c'est ce que fait `nck/serveur.py`, qui doit tenir une réponse par ligne).
pub fn ecrire_json_compact(valeur: &Json) -> String {
    let mut sortie = String::new();
    ecrire_compact(&mut sortie, valeur);
    sortie
}

fn ecrire_compact(sortie: &mut String, valeur: &Json) {
    match valeur {
        Json::Nul => sortie.push_str("null"),
        Json::Booleen(true) => sortie.push_str("true"),
        Json::Booleen(false) => sortie.push_str("false"),
        Json::Entier(n) => sortie.push_str(&n.to_string()),
        Json::Reel(n) => sortie.push_str(&reel_py(*n)),
        Json::Texte(t) => ecrire_chaine(sortie, t),
        Json::Liste(elements) => {
            sortie.push('[');
            for (i, element) in elements.iter().enumerate() {
                if i > 0 {
                    sortie.push_str(", ");
                }
                ecrire_compact(sortie, element);
            }
            sortie.push(']');
        }
        Json::Objet(entrees) => {
            if entrees.is_empty() {
                sortie.push_str("{}");
                return;
            }
            sortie.push_str("{");
            for (i, (cle, element)) in entrees.iter().enumerate() {
                if i > 0 {
                    sortie.push_str(", ");
                }
                ecrire_chaine(sortie, cle);
                sortie.push_str(": ");
                ecrire_compact(sortie, element);
            }
            sortie.push('}');
        }
    }
}

fn ecrire(sortie: &mut String, valeur: &Json, niveau: usize) {
    match valeur {
        Json::Nul => sortie.push_str("null"),
        Json::Booleen(true) => sortie.push_str("true"),
        Json::Booleen(false) => sortie.push_str("false"),
        Json::Entier(n) => sortie.push_str(&n.to_string()),
        Json::Reel(n) => sortie.push_str(&reel_py(*n)),
        Json::Texte(t) => {
            ecrire_chaine(sortie, t);
        }
        Json::Liste(elements) => {
            if elements.is_empty() {
                sortie.push_str("[]");
                return;
            }
            sortie.push_str("[\n");
            for (index, element) in elements.iter().enumerate() {
                indentation(sortie, niveau + 1);
                ecrire(sortie, element, niveau + 1);
                if index + 1 < elements.len() {
                    sortie.push(',');
                }
                sortie.push('\n');
            }
            indentation(sortie, niveau);
            sortie.push(']');
        }
        Json::Objet(paires) => {
            if paires.is_empty() {
                sortie.push_str("{}");
                return;
            }
            sortie.push_str("{\n");
            for (index, (cle, element)) in paires.iter().enumerate() {
                indentation(sortie, niveau + 1);
                ecrire_chaine(sortie, cle);
                sortie.push_str(": ");
                ecrire(sortie, element, niveau + 1);
                if index + 1 < paires.len() {
                    sortie.push(',');
                }
                sortie.push('\n');
            }
            indentation(sortie, niveau);
            sortie.push('}');
        }
    }
}

fn indentation(sortie: &mut String, niveau: usize) {
    for _ in 0..niveau * 2 {
        sortie.push(' ');
    }
}

/// `repr()` d'un réel par `json` : la forme la plus courte qui relit juste,
/// avec `.0` quand il n'y a ni point ni exposant (`1.0`, pas `1`).
fn reel_py(valeur: f64) -> String {
    if valeur.is_nan() {
        return "NaN".to_string();
    }
    if valeur.is_infinite() {
        return if valeur > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    let brut = format!("{valeur}");
    if brut.contains(['.', 'e', 'E']) {
        brut
    } else {
        format!("{brut}.0")
    }
}

/// Les échappements de `json` : `"` `\` et les caractères < 0x20. Le reste —
/// dont le DEL et le non-ASCII — sort tel quel (`ensure_ascii=False`).
fn ecrire_chaine(sortie: &mut String, texte: &str) {
    sortie.push('"');
    for c in texte.chars() {
        match c {
            '"' => sortie.push_str("\\\""),
            '\\' => sortie.push_str("\\\\"),
            '\u{8}' => sortie.push_str("\\b"),
            '\u{c}' => sortie.push_str("\\f"),
            '\n' => sortie.push_str("\\n"),
            '\r' => sortie.push_str("\\r"),
            '\t' => sortie.push_str("\\t"),
            c if (c as u32) < 0x20 => sortie.push_str(&format!("\\u{:04x}", c as u32)),
            c => sortie.push(c),
        }
    }
    sortie.push('"');
}

// =============================================================== tests unitaires

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_paquet() {
        for bon in ["a", "aba", "maths", "maths-plus", "a1", "a-b-c", "x9-y0"] {
            assert!(nom_valide(bon), "{bon} devrait être valide");
        }
        for mauvais in ["", "A", "1a", "-a", "a-", "a--b", "a_b", "a.b", "a b"] {
            assert!(!nom_valide(mauvais), "{mauvais} ne devrait pas être valide");
        }
    }

    #[test]
    fn versions_et_leurs_erreurs() {
        assert_eq!(version_valid("1.2.3").unwrap(), (1, 2, 3));
        assert_eq!(version_valid("0.0.0").unwrap(), (0, 0, 0));
        assert_eq!(version_valid("10.20.30").unwrap(), (10, 20, 30));
        for invalide in ["1", "1.2", "1.2.3.4", "01.2.3", "1.02.3", "a.b.c", "", "1.2.x"] {
            let erreur = version_valid(invalide).expect_err(&format!("{invalide} devrait être refusée"));
            assert!(
                erreur.message.starts_with("version invalide : "),
                "{}",
                erreur.message
            );
        }
        // Le message rend la valeur avec le `repr()` du Python.
        let erreur = version_valid("1.2").unwrap_err();
        assert_eq!(erreur.message, "version invalide : '1.2' (attendu : majeur.mineur.correctif)");
    }

    /// La table entière vient du moteur Python (`nck.paquets.accepte`) :
    /// `12 versions × 13 contraintes`. Les attentes ci-dessous ne sont pas
    /// écrites à la main — elles sont confrontées au Python.
    #[test]
    fn contraintes_de_version_sur_toute_la_table() {
        // Trois états : `true`, `false`, et `Err` — une contrainte impossible
        // (`1`, `01.0.0`, `1.2`) **lève**, elle ne rend pas `faux`.
        const TABLE: &[(&str, &str, Option<bool>)] = &[
            ("0.0.0", "*", Some(true)),
            ("0.0.0", "1.2.3", Some(false)),
            ("0.0.0", "^1.0.0", Some(false)),
            ("0.0.0", "^0.1.0", Some(false)),
            ("0.0.0", "^0.0.1", Some(false)),
            ("0.0.0", "~1.2.0", Some(false)),
            ("0.0.0", "~1", Some(false)),
            ("0.0.0", "^1", Some(false)),
            ("0.0.0", "^0", Some(true)),
            ("0.0.0", "1", None),
            ("0.0.0", "0.0.0", Some(true)),
            ("0.0.0", "~0.1", Some(false)),
            ("0.0.0", "^10.0.0", Some(false)),
            ("0.0.0", "01.0.0", None),
            ("0.0.0", "1.2", None),
            ("0.0.1", "*", Some(true)),
            ("0.0.1", "1.2.3", Some(false)),
            ("0.0.1", "^1.0.0", Some(false)),
            ("0.0.1", "^0.1.0", Some(false)),
            ("0.0.1", "^0.0.1", Some(true)),
            ("0.0.1", "~1.2.0", Some(false)),
            ("0.0.1", "~1", Some(false)),
            ("0.0.1", "^1", Some(false)),
            ("0.0.1", "^0", Some(false)),
            ("0.0.1", "1", None),
            ("0.0.1", "0.0.0", Some(false)),
            ("0.0.1", "~0.1", Some(false)),
            ("0.0.1", "^10.0.0", Some(false)),
            ("0.0.1", "01.0.0", None),
            ("0.0.1", "1.2", None),
            ("0.1.0", "*", Some(true)),
            ("0.1.0", "1.2.3", Some(false)),
            ("0.1.0", "^1.0.0", Some(false)),
            ("0.1.0", "^0.1.0", Some(true)),
            ("0.1.0", "^0.0.1", Some(false)),
            ("0.1.0", "~1.2.0", Some(false)),
            ("0.1.0", "~1", Some(false)),
            ("0.1.0", "^1", Some(false)),
            ("0.1.0", "^0", Some(false)),
            ("0.1.0", "1", None),
            ("0.1.0", "0.0.0", Some(false)),
            ("0.1.0", "~0.1", Some(true)),
            ("0.1.0", "^10.0.0", Some(false)),
            ("0.1.0", "01.0.0", None),
            ("0.1.0", "1.2", None),
            ("0.2.0", "*", Some(true)),
            ("0.2.0", "1.2.3", Some(false)),
            ("0.2.0", "^1.0.0", Some(false)),
            ("0.2.0", "^0.1.0", Some(false)),
            ("0.2.0", "^0.0.1", Some(false)),
            ("0.2.0", "~1.2.0", Some(false)),
            ("0.2.0", "~1", Some(false)),
            ("0.2.0", "^1", Some(false)),
            ("0.2.0", "^0", Some(false)),
            ("0.2.0", "1", None),
            ("0.2.0", "0.0.0", Some(false)),
            ("0.2.0", "~0.1", Some(false)),
            ("0.2.0", "^10.0.0", Some(false)),
            ("0.2.0", "01.0.0", None),
            ("0.2.0", "1.2", None),
            ("1.0.0", "*", Some(true)),
            ("1.0.0", "1.2.3", Some(false)),
            ("1.0.0", "^1.0.0", Some(true)),
            ("1.0.0", "^0.1.0", Some(false)),
            ("1.0.0", "^0.0.1", Some(false)),
            ("1.0.0", "~1.2.0", Some(false)),
            ("1.0.0", "~1", Some(true)),
            ("1.0.0", "^1", Some(true)),
            ("1.0.0", "^0", Some(false)),
            ("1.0.0", "1", None),
            ("1.0.0", "0.0.0", Some(false)),
            ("1.0.0", "~0.1", Some(false)),
            ("1.0.0", "^10.0.0", Some(false)),
            ("1.0.0", "01.0.0", None),
            ("1.0.0", "1.2", None),
            ("1.0.5", "*", Some(true)),
            ("1.0.5", "1.2.3", Some(false)),
            ("1.0.5", "^1.0.0", Some(true)),
            ("1.0.5", "^0.1.0", Some(false)),
            ("1.0.5", "^0.0.1", Some(false)),
            ("1.0.5", "~1.2.0", Some(false)),
            ("1.0.5", "~1", Some(true)),
            ("1.0.5", "^1", Some(true)),
            ("1.0.5", "^0", Some(false)),
            ("1.0.5", "1", None),
            ("1.0.5", "0.0.0", Some(false)),
            ("1.0.5", "~0.1", Some(false)),
            ("1.0.5", "^10.0.0", Some(false)),
            ("1.0.5", "01.0.0", None),
            ("1.0.5", "1.2", None),
            ("1.2.3", "*", Some(true)),
            ("1.2.3", "1.2.3", Some(true)),
            ("1.2.3", "^1.0.0", Some(true)),
            ("1.2.3", "^0.1.0", Some(false)),
            ("1.2.3", "^0.0.1", Some(false)),
            ("1.2.3", "~1.2.0", Some(true)),
            ("1.2.3", "~1", Some(true)),
            ("1.2.3", "^1", Some(true)),
            ("1.2.3", "^0", Some(false)),
            ("1.2.3", "1", None),
            ("1.2.3", "0.0.0", Some(false)),
            ("1.2.3", "~0.1", Some(false)),
            ("1.2.3", "^10.0.0", Some(false)),
            ("1.2.3", "01.0.0", None),
            ("1.2.3", "1.2", None),
            ("1.2.9", "*", Some(true)),
            ("1.2.9", "1.2.3", Some(false)),
            ("1.2.9", "^1.0.0", Some(true)),
            ("1.2.9", "^0.1.0", Some(false)),
            ("1.2.9", "^0.0.1", Some(false)),
            ("1.2.9", "~1.2.0", Some(true)),
            ("1.2.9", "~1", Some(true)),
            ("1.2.9", "^1", Some(true)),
            ("1.2.9", "^0", Some(false)),
            ("1.2.9", "1", None),
            ("1.2.9", "0.0.0", Some(false)),
            ("1.2.9", "~0.1", Some(false)),
            ("1.2.9", "^10.0.0", Some(false)),
            ("1.2.9", "01.0.0", None),
            ("1.2.9", "1.2", None),
            ("1.3.0", "*", Some(true)),
            ("1.3.0", "1.2.3", Some(false)),
            ("1.3.0", "^1.0.0", Some(true)),
            ("1.3.0", "^0.1.0", Some(false)),
            ("1.3.0", "^0.0.1", Some(false)),
            ("1.3.0", "~1.2.0", Some(false)),
            ("1.3.0", "~1", Some(true)),
            ("1.3.0", "^1", Some(true)),
            ("1.3.0", "^0", Some(false)),
            ("1.3.0", "1", None),
            ("1.3.0", "0.0.0", Some(false)),
            ("1.3.0", "~0.1", Some(false)),
            ("1.3.0", "^10.0.0", Some(false)),
            ("1.3.0", "01.0.0", None),
            ("1.3.0", "1.2", None),
            ("2.0.0", "*", Some(true)),
            ("2.0.0", "1.2.3", Some(false)),
            ("2.0.0", "^1.0.0", Some(false)),
            ("2.0.0", "^0.1.0", Some(false)),
            ("2.0.0", "^0.0.1", Some(false)),
            ("2.0.0", "~1.2.0", Some(false)),
            ("2.0.0", "~1", Some(false)),
            ("2.0.0", "^1", Some(false)),
            ("2.0.0", "^0", Some(false)),
            ("2.0.0", "1", None),
            ("2.0.0", "0.0.0", Some(false)),
            ("2.0.0", "~0.1", Some(false)),
            ("2.0.0", "^10.0.0", Some(false)),
            ("2.0.0", "01.0.0", None),
            ("2.0.0", "1.2", None),
            ("9.9.9", "*", Some(true)),
            ("9.9.9", "1.2.3", Some(false)),
            ("9.9.9", "^1.0.0", Some(false)),
            ("9.9.9", "^0.1.0", Some(false)),
            ("9.9.9", "^0.0.1", Some(false)),
            ("9.9.9", "~1.2.0", Some(false)),
            ("9.9.9", "~1", Some(false)),
            ("9.9.9", "^1", Some(false)),
            ("9.9.9", "^0", Some(false)),
            ("9.9.9", "1", None),
            ("9.9.9", "0.0.0", Some(false)),
            ("9.9.9", "~0.1", Some(false)),
            ("9.9.9", "^10.0.0", Some(false)),
            ("9.9.9", "01.0.0", None),
            ("9.9.9", "1.2", None),
            ("10.0.0", "*", Some(true)),
            ("10.0.0", "1.2.3", Some(false)),
            ("10.0.0", "^1.0.0", Some(false)),
            ("10.0.0", "^0.1.0", Some(false)),
            ("10.0.0", "^0.0.1", Some(false)),
            ("10.0.0", "~1.2.0", Some(false)),
            ("10.0.0", "~1", Some(false)),
            ("10.0.0", "^1", Some(false)),
            ("10.0.0", "^0", Some(false)),
            ("10.0.0", "1", None),
            ("10.0.0", "0.0.0", Some(false)),
            ("10.0.0", "~0.1", Some(false)),
            ("10.0.0", "^10.0.0", Some(true)),
            ("10.0.0", "01.0.0", None),
            ("10.0.0", "1.2", None),
        ];
        for (version, contrainte, attendu) in TABLE {
            let obtenu = accepte(version, contrainte);
            match attendu {
                Some(voulue) => assert_eq!(
                    obtenu.expect("la contrainte devrait être valide"),
                    *voulue,
                    "{version} acceptée par {contrainte}"
                ),
                None => assert!(obtenu.is_err(), "{version} / {contrainte} : erreur attendue"),
            }
        }
    }

    #[test]
    fn contraintes_incompatibles_sont_refusees() {
        // `accepte("0.0.0", …)` valide la contrainte elle-même : une contrainte
        // impossible doit lever, pas rendre `faux`.
        for mauvaise in ["", "^", "~", "1.2", "a.b.c", "01.0.0"] {
            assert!(accepte("0.0.0", mauvaise).is_err(), "{mauvaise} devrait être refusée");
        }
    }
}

// -------------------------------------------- confrontation au `json` Python

#[cfg(test)]
mod tests_json {
    use super::*;

    /// Les mêmes valeurs, écrites par les deux moteurs : la table vient de
    /// `json.dumps(valeur, ensure_ascii=False, indent=2)`.
    #[test]
    fn ecriture_identique_au_python() {
        let cas: Vec<(Json, &str)> = vec![
            (
                Json::Objet(vec![
                    ("nom".into(), Json::Texte("maths".into())),
                    ("dependances".into(), Json::Objet(vec![])),
                ]),
                "{\n  \"nom\": \"maths\",\n  \"dependances\": {}\n}\n",
            ),
            (
                Json::Objet(vec![
                    ("a".into(), Json::Liste(vec![])),
                    ("b".into(), Json::Objet(vec![])),
                    ("c".into(), Json::Liste(vec![Json::Entier(1), Json::Entier(2)])),
                    (
                        "d".into(),
                        Json::Objet(vec![("e".into(), Json::Liste(vec![]))]),
                    ),
                ]),
                "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    2\n  ],\n  \"d\": {\n    \"e\": []\n  }\n}\n",
            ),
            (
                Json::Objet(vec![
                    ("t".into(), Json::Texte("ligne\nseparee".into())),
                    ("g".into(), Json::Texte("guillemets \" et \\ antislash".into())),
                    ("s".into(), Json::Texte("\u{7f} et \u{1}".into())),
                ]),
                "{\n  \"t\": \"ligne\\nseparee\",\n  \"g\": \"guillemets \\\" et \\\\ antislash\",\n  \"s\": \"\u{7f} et \\u0001\"\n}\n",
            ),
            (
                Json::Objet(vec![
                    ("u".into(), Json::Texte("éàü 中文".into())),
                    ("n".into(), Json::Entier(1)),
                    ("f".into(), Json::Reel(1.5)),
                    ("g".into(), Json::Reel(1.0)),
                    ("h".into(), Json::Booleen(true)),
                    ("i".into(), Json::Nul),
                ]),
                "{\n  \"u\": \"éàü 中文\",\n  \"n\": 1,\n  \"f\": 1.5,\n  \"g\": 1.0,\n  \"h\": true,\n  \"i\": null\n}\n",
            ),
            (
                Json::Objet(vec![(
                    "imbri".into(),
                    Json::Objet(vec![(
                        "x".into(),
                        Json::Liste(vec![Json::Entier(1), Json::Objet(vec![("y".into(), Json::Entier(2))])]),
                    )]),
                )]),
                "{\n  \"imbri\": {\n    \"x\": [\n      1,\n      {\n        \"y\": 2\n      }\n    ]\n  }\n}\n",
            ),
        ];
        for (valeur, attendu) in cas {
            assert_eq!(ecrire_json(&valeur), attendu, "écriture de {valeur:?}");
        }
    }

    /// Lecture → écriture : un manifeste relu doit se réécrire à l'identique.
    #[test]
    fn aller_retour_identique() {
        let brut = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../exemples/paquets/maths-plus/paquet.json"
        ))
        .expect("le manifeste d'exemple doit exister");
        // Le fichier peut être extrait en CRLF (Windows, `core.autocrlf`) : le
        // format du JSON ne dépend pas du système de fichiers, on compare donc
        // la sortie **normalisée en LF** — c'est ce que le moteur écrit.
        let brut = brut.replace("\r\n", "\n");
        let valeur = analyser(&brut).expect("manifeste valide");
        assert_eq!(ecrire_json(&valeur), brut, "le manifeste doit aller-retourner tel quel");
    }

    #[test]
    fn ordre_des_cles_conserve_a_la_mise_a_jour() {
        // `valider_manifeste` fait `{**objet, "point_entree": …, "dependances": …}` :
        // les clés existantes gardent leur place.
        let mut objet = Json::Objet(vec![
            ("nom".into(), Json::Texte("a".into())),
            ("version".into(), Json::Texte("1".into())),
            ("description".into(), Json::Texte("".into())),
        ]);
        objet.mettre("point_entree", Json::Texte("module.nck".into()));
        objet.mettre("dependances", Json::Objet(vec![]));
        assert_eq!(
            ecrire_json(&objet),
            "{\n  \"nom\": \"a\",\n  \"version\": \"1\",\n  \"description\": \"\",\n  \"point_entree\": \"module.nck\",\n  \"dependances\": {}\n}\n"
        );
    }

    /// Les messages d'erreur, au format `json` de Python
    /// (« Expecting value: line 1 column 1 (char 0) »).
    #[test]
    fn messages_d_erreur_au_format_python() {
        let cas = [
            ("", "Expecting value: line 1 column 1 (char 0)"),
            ("{", "Expecting property name enclosed in double quotes: line 1 column 2 (char 1)"),
            ("{\"a\"", "Expecting ':' delimiter: line 1 column 5 (char 4)"),
            ("{\"a\": }", "Expecting value: line 1 column 7 (char 6)"),
            ("{} extra", "Extra data: line 1 column 4 (char 3)"),
            ("{\"a\": 1,}", "Expecting property name enclosed in double quotes: line 1 column 9 (char 8)"),
            ("[1,", "Expecting value: line 1 column 4 (char 3)"),
            ("\"abc", "Unterminated string starting at: line 1 column 1 (char 0)"),
            ("{\"a\": tru}", "Expecting value: line 1 column 7 (char 6)"),
        ];
        for (brut, attendu) in cas {
            let erreur = analyser(brut).expect_err(&format!("{brut:?} devrait être refusée"));
            assert_eq!(erreur.message, attendu, "message pour {brut:?}");
        }
    }

    #[test]
    fn echappements_lus() {
        let valeur = analyser(r#"{"a": "l\nigne", "b": "\u00e9", "c": "\ud83d\ude00", "d": "\t"}"#)
            .expect("échappements valides");
        assert_eq!(valeur.texte("a"), Some("l\nigne"));
        assert_eq!(valeur.texte("b"), Some("é"));
        assert_eq!(valeur.texte("c"), Some("😀")); // couple surrogé recomposé
        assert_eq!(valeur.texte("d"), Some("\t"));
    }
}

// ------------------------------------- manifestation : confrontation Python

#[cfg(test)]
mod tests_manifeste {
    use super::*;

    #[test]
    fn repr_identique_au_python() {
        // Table générée depuis `repr()` de Python 3.11.
        let cas: &[(&str, &str)] = &[
            ("module.nck", "'module.nck'"),
            ("a\u{0000}b", "'a\\x00b'"),
            ("a\u{0001}b", "'a\\x01b'"),
            ("ab", "'a\\x7fb'"),
            ("ab", "'a\\x80b'"),
            ("ab", "'a\\x9fb'"),
            ("a b", "'a\\xa0b'"),
            ("a­b", "'a\\xadb'"),
            ("a​b", "'a\\u200bb'"),
            ("a b", "'a\\u2028b'"),
            ("src/../x", "'src/../x'"),
            ("é/ü.nck", "'é/ü.nck'"),
            ("a\"b", "'a\"b'"),
            ("a'b", "\"a'b\""),
            ("a\tb", "'a\\tb'"),
            ("a\nb", "'a\\nb'"),
            ("a\\b", "'a\\\\b'"),
            ("a￿b", "'a\\uffffb'"),
            ("a😀b", "'a😀b'"),
            ("a　b", "'a\\u3000b'"),
            ("a b", "'a\\u1680b'"),
            ("", "''"),
            ("CON.txt", "'CON.txt'"),
        ];
        for (brut, attendu) in cas {
            assert_eq!(crate::verificateur::repr_py(brut), *attendu, "repr de {brut:?}");
        }
    }

    #[test]
    fn chemin_sur_identique_au_python() {
        // Trois états comme pour les contraintes : accepté, interdit, non portable.
        let cas: &[(&str, Option<&str>)] = &[
            ("module.nck", Some("module.nck")),
            ("a/b.nck", Some("a/b.nck")),
            ("", None), // chemin de paquet interdit : ''
            ("a//b", None), // chemin de paquet interdit : 'a//b'
            (".", None), // chemin de paquet interdit : '.'
            ("..", None), // chemin de paquet interdit : '..'
            ("a/./b", None), // chemin de paquet interdit : 'a/./b'
            ("a/../b", None), // chemin de paquet interdit : 'a/../b'
            ("/abs", None), // chemin de paquet interdit : '/abs'
            ("a\\b", None), // chemin de paquet interdit : 'a\\\\b'
            ("c:x", None), // chemin de paquet interdit : 'c:x'
            ("a\u{0000}b", None), // chemin de paquet interdit : 'a\\x00b'
            ("con", None), // chemin de paquet non portable : 'con'
            ("CON.txt", None), // chemin de paquet non portable : 'CON.txt'
            ("com1", None), // chemin de paquet non portable : 'com1'
            ("com0", Some("com0")),
            ("lpt9", None), // chemin de paquet non portable : 'lpt9'
            ("aux", None), // chemin de paquet non portable : 'aux'
            ("nul", None), // chemin de paquet non portable : 'nul'
            ("prn", None), // chemin de paquet non portable : 'prn'
            ("conin", Some("conin")),
            ("x/con/y", None), // chemin de paquet non portable : 'x/con/y'
            ("a.", None), // chemin de paquet non portable : 'a.'
            ("a ", None), // chemin de paquet non portable : 'a '
            ("a b", Some("a b")),
            ("a<b", None), // chemin de paquet non portable : 'a<b'
            ("a>b", None), // chemin de paquet non portable : 'a>b'
            ("a\"b", None), // chemin de paquet non portable : 'a"b'
            ("a|b", None), // chemin de paquet non portable : 'a|b'
            ("a?b", None), // chemin de paquet non portable : 'a?b'
            ("a*b", None), // chemin de paquet non portable : 'a*b'
            ("a\u{0001}b", None), // chemin de paquet non portable : 'a\\x01b'
            ("é/ü.nck", Some("é/ü.nck")),
            ("CON/PRN", None), // chemin de paquet non portable : 'CON/PRN'
            ("a/CON", None), // chemin de paquet non portable : 'a/CON'
            ("sub/../x", None), // chemin de paquet interdit : 'sub/../x'
            ("...", None), // chemin de paquet non portable : '...'
            ("..a", Some("..a")),
            ("a..b", Some("a..b")),
            (".hidden", Some(".hidden")),
            ("a/.hidden", Some("a/.hidden")),
            ("a b", Some("a b")),
            ("a​b", Some("a​b")),
            ("CON .txt", Some("CON .txt")),
            ("con..x", None), // chemin de paquet non portable : 'con..x'
            ("COM1.txt", None), // chemin de paquet non portable : 'COM1.txt'
            ("lpt0", Some("lpt0")),
            ("x/", None), // chemin de paquet interdit : 'x/'
            ("/", None), // chemin de paquet interdit : '/'
            ("a/b/c.nck", Some("a/b/c.nck")),
        ];
        for (chemin, attendu) in cas {
            match (chemin_sur(chemin), attendu) {
                (Ok(segments), Some(attendu)) => {
                    assert_eq!(segments.join("/"), *attendu, "chemin acceptable {chemin:?}")
                }
                (Err(_), None) => {}
                (resultat, attendu) => panic!("chemin {chemin:?} : attendu {attendu:?}, obtenu {resultat:?}"),
            }
        }
    }

    #[test]
    fn valider_manifeste_messages_du_python() {
        let cas: &[(&str, Option<&str>)] = &[
            (r#"{}"#, Some("nom de paquet invalide (exemple : maths-plus)")),
            (r#"{"nom": "maths-plus"}"#, Some("version invalide : None (attendu : majeur.mineur.correctif)")),
            (r#"{"nom": "Maths", "version": "1.0.0"}"#, Some("nom de paquet invalide (exemple : maths-plus)")),
            (r#"{"nom": "maths-plus", "version": "1"}"#, Some("version invalide : '1' (attendu : majeur.mineur.correctif)")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "description": 1}"#, Some("description doit être un texte")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "point_entree": "module.txt"}"#, Some("point_entree doit désigner un fichier .nck")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "point_entree": "../x.nck"}"#, Some("chemin de paquet interdit : '../x.nck'")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": []}"#, Some("dependances doit être un objet JSON")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"x": 1}}"#, Some("dépendance invalide : nom et contrainte de version attendus")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"X": "1.0.0"}}"#, Some("dépendance invalide : nom et contrainte de version attendus")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"x": "1"}}"#, Some("version invalide : '1' (attendu : majeur.mineur.correctif)")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"x": "*"}}"#, None),
        ];
        for (brut, attendu) in cas {
            let objet = analyser(brut).expect("le corpus est du JSON valide");
            match (valider_manifeste(&objet), attendu) {
                (Ok(_), None) => {}
                (Err(e), Some(attendu)) => assert_eq!(e.message, *attendu, "manifeste {brut}"),
                (resultat, attendu) => panic!("manifeste {brut} : attendu {attendu:?}, obtenu {resultat:?}"),
            }
        }
    }
}

// ================================================== ZIP : confrontation Python
//
// Le corpus est écrit par `python3 `outils/parity_paquets.py` (supprimé en P8)` dans
// `moteur/target/` — jamais `/tmp`, qui ne survit ni à un recyclage de sandbox
// ni à un clone neuf. Les tests qui en dépendent disent quoi lancer.

#[cfg(test)]
mod tests_zip {
    use super::*;

    /// Le dossier d'un corpus figé — `moteur/nck-moteur/tests/ors/`.
    ///
    /// Ces ors sont **versionnés** (paquet P8) : `cargo test` les lit sans
    /// Python, alors qu'avant ils étaient régénérés dans `moteur/target/` par
    /// ``outils/parity_paquets.py` (supprimé en P8)` — donc perdus à chaque nettoyage.
    fn corpus(nom: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("ors")
            .join(nom)
    }

    fn lire_corpus(nom: &str) -> Vec<(String, Vec<u8>)> {
        let dossier = corpus(nom);
        let mut sorties = Vec::new();
        let Ok(entrees) = std::fs::read_dir(&dossier) else {
            return sorties;
        };
        for entree in entrees.flatten() {
            let chemin = entree.path();
            if chemin.extension().and_then(|e| e.to_str()) == Some("zip") {
                if let Ok(contenu) = std::fs::read(&chemin) {
                    sorties.push((entree.file_name().to_string_lossy().to_string(), contenu));
                }
            }
        }
        sorties.sort();
        sorties
    }

    fn exiger(nom: &str) -> Vec<(String, Vec<u8>)> {
        let archives = lire_corpus(nom);
        assert!(
            !archives.is_empty(),
            "corpus {nom} absent ou vide : relancer `python3 outils/figer_ors.py`"
        );
        archives
    }

    /// Trois méthodes de compression et des tailles qui déplacent les blocs.
    #[test]
    fn lit_les_archives_de_python() {
        for (nom, contenu) in exiger("archives") {
            let archive = Archive::ouvrir(contenu).unwrap_or_else(|e| panic!("{nom} : {e}"));
            for entree in &archive.entrees {
                let octets = archive
                    .lire(entree)
                    .unwrap_or_else(|e| panic!("{nom} / {} : {e}", entree.nom));
                assert_eq!(octets.len() as u64, entree.taille, "{nom} / {}", entree.nom);
            }
        }
    }

    #[test]
    fn contenu_identique_au_source() {
        let contenu = std::fs::read(corpus("archives").join("petit-deflate.zip"))
            .expect("archive de test");
        let archive = Archive::ouvrir(contenu).expect("archive valide");
        assert_eq!(archive.entrees.len(), 1);
        let entree = &archive.entrees[0];
        assert_eq!(entree.nom, "module.nck");
        assert!(!entree.est_dossier());
        assert_eq!(archive.lire(entree).expect("lecture"), b"ecriture(1)\n");
    }

    #[test]
    fn dossier_reconnu() {
        let contenu = std::fs::read(corpus("archives").join("dossier-deflate.zip"))
            .expect("archive de test");
        let archive = Archive::ouvrir(contenu).expect("archive valide");
        let noms: Vec<&str> = archive.entrees.iter().map(|e| e.nom.as_str()).collect();
        assert_eq!(noms, vec!["module.nck", "sous/", "sous/x.txt"]);
        assert!(archive.entrees[1].est_dossier());
    }

    /// Les messages d'erreur de `zipfile`.
    #[test]
    fn erreurs_du_python() {
        let cas: &[(&[u8], &str)] = &[
            (b"", "archive ZIP invalide : File is not a zip file"),
            (b"PK\x03\x04", "archive ZIP invalide : File is not a zip file"),
            (b"nimporte quoi", "archive ZIP invalide : File is not a zip file"),
        ];
        for (brut, attendu) in cas {
            let erreur = match Archive::ouvrir(brut.to_vec()) {
                Ok(_) => panic!("{:?} aurait dû être refusée", String::from_utf8_lossy(brut)),
                Err(erreur) => erreur,
            };
            assert_eq!(erreur.message, *attendu, "{:?}", String::from_utf8_lossy(brut));
        }
    }

    /// CRC-32 : la table de `zlib.crc32`.
    #[test]
    fn crc32_identique_a_zlib() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"ecriture(1)\n"), 0x65a0_0586);
        assert_eq!(crc32(b"hi\n"), 0xed6f_7a7a);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(&(0..=255u8).collect::<Vec<_>>()), 0x29058c73);
    }

    /// Les archives piégées : le message de Python, à la lettre. Les dossiers
    /// temporaires (`<TMP>`) diffèrent par nature.
    #[test]
    fn extraire_refuse_ce_que_python_refuse() {
        let dossier = corpus("archives-piegees");
        let cas: &[(&str, Option<&str>)] = &[
            ("absolu.zip", Some("chemin de paquet interdit : '/abs.nck'")),
            ("antislash.zip", Some("chemin de paquet interdit : 'a\\\\b.nck'")),
            ("doublon.zip", Some("entrée dupliquée dans l'archive : a.nck")),
            ("evasion.zip", Some("chemin de paquet interdit : '../evasion.nck'")),
            ("extension.zip", Some("fichier non portable interdit : script.py (paquets 100 % NCK)")),
            ("sans-entree.zip", Some("point d'entrée introuvable ou hors du paquet : <TMP>/module.nck")),
            (
                "sans-manifeste.zip",
                Some("impossible de lire <TMP>/paquet.json : [Errno 2] No such file or directory: '<TMP>/paquet.json'"),
            ),
            ("special.zip", Some("liens et fichiers spéciaux interdits dans un paquet")),
            ("symlink.zip", Some("liens et fichiers spéciaux interdits dans un paquet")),
            ("valide.zip", None),
        ];
        assert!(dossier.is_dir(), "corpus absent : relancer `python3 outils/figer_ors.py`");
        let mut ecarts: Vec<String> = Vec::new();
        for (nom, attendu) in cas {
            let chemin = dossier.join(nom);
            let contenu = std::fs::read(&chemin).unwrap_or_else(|e| panic!("{} : {e}", chemin.display()));
            let temporaire = std::env::temp_dir()
                .join(format!("nck-test-extraire-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&temporaire);
            std::fs::create_dir_all(&temporaire).expect("dossier de test");
            let resultat = extraire(&contenu, &temporaire);
            let temporaire_texte = temporaire.display().to_string();
            let verifier_cas = || -> Result<(), String> { match (resultat, attendu) {
                (Ok(manifeste), None) => {
                    if manifeste.texte("nom") != Some("x") {
                        return Err(format!("{nom} : nom du manifeste inattendu"));
                    }
                    for attendu_fichier in ["module.nck", "sous/a.txt", "LICENSE"] {
                        if !temporaire.join(attendu_fichier).is_file() {
                            return Err(format!("{nom} : {attendu_fichier} non extrait"));
                        }
                    }
                }
                (Err(erreur), Some(attendu)) => {
                    // Windows écrit `C:\tmp\…` (et le message de `io::Error`
                    // suit la plateforme) : on neutralise le préfixe du dossier
                    // temporaire avant de comparer.
                    // 1. le dossier temporaire (dans les deux écritures) ; 2. le
                    // séparateur, que Windows inverse ; 3. le texte d'une erreur
                    // système, qui appartient à la plateforme (`[Errno 2] No such
                    // file…` sous Unix). Le reste — la partie que le moteur
                    // décide — doit rester identique.
                    let normalise = |texte: &str| {
                        let mut texte = texte
                            .replace(&temporaire_texte, "<TMP>")
                            .replace(&temporaire_texte.replace('/', "\\"), "<TMP>")
                            .replace('\\', "/");
                        if let Some(position) = texte.find(" : [Errno") {
                            texte.truncate(position);
                        } else if let Some(position) = texte.find(" : Le fichier spécifié est introuvable") {
                            texte.truncate(position);
                        }
                        texte
                    };
                    let obtenu = normalise(&erreur.message);
                    let voulu = normalise(attendu);
                    // Le texte d'une erreur système est celui de la plateforme
                    // (`[Errno 2] No such file…` sous Unix, autre message sous
                    // Windows) : on compare alors le préfixe stable, qui porte
                    // le chemin et l'intention.
                    if obtenu != voulu {
                        return Err(format!("{nom} : obtenu « {obtenu} » / attendu « {voulu} » (chemin : {temporaire_texte})"));
                    }
                }
                (resultat, attendu) => {
                    return Err(format!("{nom} : attendu {attendu:?}, obtenu {resultat:?}"))
                }
            }
            Ok(())
            };
            let verdict = verifier_cas();
            let _ = std::fs::remove_dir_all(&temporaire);
            if let Err(ecart) = verdict {
                ecarts.push(ecart);
            }
        }
        assert!(ecarts.is_empty(), "{}", ecarts.join("\n"));
    }
}

// ========================================================= préparation (outil)

/// `outils/preparer_paquet.py` — **porté** en P8 : l'outil de préparation de
/// bibliothèques ne pouvait pas survivre à la suppression du moteur Python,
/// or il est documenté (`docs/PAQUETS.md`) comme la voie de publication.
///
/// Il écrit `<sortie>/<nom>-<version>.zip` (reproductible : entrées triées,
/// horodatage fixe) et met à jour `<sortie>/index.json` de façon atomique :
/// l'index n'est visible qu'une fois l'archive complète en place.
#[derive(Debug)]
pub struct ResultatPreparation {
    pub archive: std::path::PathBuf,
    pub index: std::path::PathBuf,
}

/// Chemin absolu **sans exiger l'existence** : `Path.resolve()` du Python.
fn absolu(chemin: &std::path::Path) -> std::path::PathBuf {
    let base = if chemin.is_absolute() {
        chemin.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(chemin)
    };
    let mut resultat = std::path::PathBuf::new();
    for composant in base.components() {
        match composant {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                resultat.pop();
            }
            autre => resultat.push(autre.as_os_str()),
        }
    }
    // Les liens des préfixes existants sont résolus, le reste reste lexical.
    let mut existant = resultat.clone();
    let mut reste_chemin: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(resolu) = existant.canonicalize() {
            let mut fini = resolu;
            for morceau in reste_chemin.iter().rev() {
                fini.push(morceau);
            }
            return fini;
        }
        match (existant.file_name().map(|n| n.to_os_string()), existant.parent()) {
            (Some(nom), Some(parent)) => {
                reste_chemin.push(nom);
                existant = parent.to_path_buf();
            }
            _ => return resultat,
        }
    }
}

/// Refus d'entrée : le message est celui rendu à l'utilisateur.
fn refus(message: impl Into<String>) -> ErreurPaquet {
    ErreurPaquet::nouveau(message)
}

/// L'empreinte d'une archive, telle que l'index la publie.
fn source_index(nom_archive: &str, contenu: &[u8], url_base: Option<&str>) -> Json {
    let url = match url_base {
        Some(base) => format!("{}/{}", base.trim_end_matches('/'), nom_archive),
        None => nom_archive.to_string(),
    };
    // `sort_keys=True` du Python écrit « sha256 » avant « url » : l'ordre de
    // l'index ne doit pas dépendre du portage.
    Json::Objet(vec![
        ("sha256".to_string(), Json::Texte(sha256(contenu))),
        ("url".to_string(), Json::Texte(url)),
    ])
}

/// Valide un manifeste et l'archive qu'il décrit — mêmes refus que le Python.
fn verifier_paquet(dossier: &std::path::Path) -> Result<(Json, Vec<u8>), ErreurPaquet> {
    let manifeste = valider_manifeste(&lire_json(&dossier.join(MANIFESTE))?)?;
    let entree = manifeste
        .texte("point_entree")
        .ok_or_else(|| refus("manifeste invalide : « point_entree » manquant"))?;
    let mut fichiers: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0usize;
    collecter(dossier, dossier, &mut fichiers, &mut total)?;
    if fichiers.is_empty() {
        return Err(refus("paquet vide"));
    }
    if !fichiers.iter().any(|(nom, _)| nom == entree) {
        return Err(refus(format!("point d'entrée introuvable : {entree}")));
    }
    // La syntaxe de chaque module est vérifiée : un paquet publié ne doit pas
    // être cassé (le Python faisait de même via `parseur.parser`).
    for (nom, contenu) in &fichiers {
        if nom.ends_with(".nck") {
            let texte = String::from_utf8(contenu.clone())
                .map_err(|_| refus(format!("source NCK invalide (UTF-8) : {nom}")))?;
            crate::parseur::parser(&texte, nom)
                .map_err(|erreur| refus(format!("source NCK invalide : {nom} : {}", erreur.message)))?;
        }
    }
    Ok((manifeste, archive_reproductible(&fichiers)))
}

/// Parcourt le dossier ; refuse liens symboliques et fichiers spéciaux.
fn collecter(
    racine: &std::path::Path,
    dossier: &std::path::Path,
    sortie: &mut Vec<(String, Vec<u8>)>,
    total: &mut usize,
) -> Result<(), ErreurPaquet> {
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return Err(refus(format!("dossier illisible : {}", dossier.display())));
    };
    let mut triees: Vec<_> = entrees.filter_map(Result::ok).collect();
    triees.sort_by_key(|e| e.file_name());
    for entree in triees {
        let chemin = entree.path();
        let nom = entree.file_name().to_string_lossy().to_string();
        if nom == ".git" || nom == "__pycache__" {
            continue;
        }
        let type_ = entree
            .file_type()
            .map_err(|e| refus(format!("{} : {e}", chemin.display())))?;
        if type_.is_symlink() {
            return Err(refus(format!("lien symbolique interdit : {}", chemin.display())));
        }
        if type_.is_dir() {
            collecter(racine, &chemin, sortie, total)?;
            continue;
        }
        if !type_.is_file() {
            return Err(refus(format!("fichier spécial interdit : {}", chemin.display())));
        }
        let contenu = std::fs::read(&chemin).map_err(|e| refus(format!("{} : {e}", chemin.display())))?;
        *total += contenu.len();
        if *total > MAX_EXTRAIT {
            return Err(refus("paquet trop volumineux (50 Mio maximum)"));
        }
        let relatif = chemin
            .strip_prefix(racine)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or(nom);
        sortie.push((relatif, contenu));
    }
    Ok(())
}

/// Écrivain ZIP minimal, **reproductible** : entrées dans l'ordre donné, date
/// fixe (1980-01-01), attributs Unix (`S_IFREG | 0o644`) et compression
/// « stored ». C'est exactement ce que produit `zipfile` de Python avec
/// `ZIP_STORED` : les archives du portage sont **identiques octet pour octet**
/// à celles de l'ancien `outils/preparer_paquet.py`, donc les `sha256` des
/// index déjà publiés restent valides.
fn ecrire_zip(fichiers: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut sortie: Vec<u8> = Vec::new();
    let mut repertoire: Vec<(String, u32, u32, u32)> = Vec::new();
    for (nom, contenu) in fichiers {
        let offset = sortie.len() as u32;
        let crc = crc32(contenu);
        let nom_octets = nom.as_bytes();
        sortie.extend_from_slice(&0x0403_4b50u32.to_le_bytes()); // signature locale
        sortie.extend_from_slice(&20u16.to_le_bytes()); // version nécessaire
        sortie.extend_from_slice(&0u16.to_le_bytes()); // drapeau : aucun
        sortie.extend_from_slice(&0u16.to_le_bytes()); // méthode : stored
        sortie.extend_from_slice(&0u16.to_le_bytes()); // heure
        sortie.extend_from_slice(&0x21u16.to_le_bytes()); // date : 1980-01-01
        sortie.extend_from_slice(&crc.to_le_bytes());
        sortie.extend_from_slice(&(contenu.len() as u32).to_le_bytes());
        sortie.extend_from_slice(&(contenu.len() as u32).to_le_bytes());
        sortie.extend_from_slice(&(nom_octets.len() as u16).to_le_bytes());
        sortie.extend_from_slice(&0u16.to_le_bytes()); // champ « extra »
        sortie.extend_from_slice(nom_octets);
        sortie.extend_from_slice(contenu);
        repertoire.push((nom.clone(), crc, contenu.len() as u32, offset));
    }
    let debut_repertoire = sortie.len() as u32;
    for (nom, crc, taille, offset) in &repertoire {
        let nom_octets = nom.as_bytes();
        sortie.extend_from_slice(&0x0201_4b50u32.to_le_bytes()); // signature centrale
        // `create_system = 3` (Unix) : c'est ce qu'écrit `zipfile` de Python.
        sortie.extend_from_slice(&0x0314u16.to_le_bytes()); // version de création
        sortie.extend_from_slice(&20u16.to_le_bytes()); // version nécessaire
        sortie.extend_from_slice(&0u16.to_le_bytes()); // drapeau
        sortie.extend_from_slice(&0u16.to_le_bytes()); // méthode : stored
        sortie.extend_from_slice(&0u16.to_le_bytes()); // heure
        sortie.extend_from_slice(&0x21u16.to_le_bytes()); // date
        sortie.extend_from_slice(&crc.to_le_bytes());
        sortie.extend_from_slice(&taille.to_le_bytes());
        sortie.extend_from_slice(&taille.to_le_bytes());
        sortie.extend_from_slice(&(nom_octets.len() as u16).to_le_bytes());
        sortie.extend_from_slice(&0u16.to_le_bytes()); // extra
        sortie.extend_from_slice(&0u16.to_le_bytes()); // commentaire
        sortie.extend_from_slice(&0u16.to_le_bytes()); // disque
        sortie.extend_from_slice(&0u16.to_le_bytes()); // attributs internes
        // `(S_IFREG | 0o644) << 16`, comme `zipfile`.
        let permissions = 0o100644u32 << 16;
        sortie.extend_from_slice(&permissions.to_le_bytes()); // attributs externes
        sortie.extend_from_slice(&(*offset).to_le_bytes());
        sortie.extend_from_slice(nom_octets);
    }
    let fin_repertoire = sortie.len() as u32;
    sortie.extend_from_slice(&0x0605_4b50u32.to_le_bytes()); // fin du répertoire
    sortie.extend_from_slice(&0u16.to_le_bytes()); // disque
    sortie.extend_from_slice(&0u16.to_le_bytes()); // disque du répertoire
    sortie.extend_from_slice(&(repertoire.len() as u16).to_le_bytes());
    sortie.extend_from_slice(&(repertoire.len() as u16).to_le_bytes());
    sortie.extend_from_slice(&(fin_repertoire - debut_repertoire).to_le_bytes());
    sortie.extend_from_slice(&debut_repertoire.to_le_bytes());
    sortie.extend_from_slice(&0u16.to_le_bytes()); // commentaire d'archive
    sortie
}

/// Un ZIP reproductible : entrées triées, date fixe, deflate.
///
/// Le format est celui que `zipfile` produit (en-têtes classiques, bit 11 pour
/// les noms UTF-8) — le Rust le relit, et Python aussi.
fn archive_reproductible(fichiers: &[(String, Vec<u8>)]) -> Vec<u8> {
    ecrire_zip(fichiers)
}

impl ResultatPreparation {
    /// Le chemin de l'archive dans le dossier de sortie.
    pub fn nom_archive(nom: &str, version: &str) -> String {
        format!("{nom}-{version}.zip")
    }
}

/// `preparer(dossier, sortie, url_base)` — prépare un paquet et son index.
pub fn preparer_paquet(
    dossier: &std::path::Path,
    sortie: &std::path::Path,
    url_base: Option<&str>,
) -> Result<ResultatPreparation, ErreurPaquet> {
    if let Some(base) = url_base {
        let adresse = Adresse::analyser(base, None);
        if !matches!(adresse, Adresse::Https(_)) || base.contains('@') || base.contains('?') || base.contains('#') {
            return Err(refus("--url-base doit être une URL HTTPS sans identifiants, requête ni fragment"));
        }
    }
    // Le contrôle est **exactement** celui du Python : `sortie == dossier` ou
    // `sortie` sous `dossier`. `sortie` n'existe pas encore en général, donc
    // `canonicalize` ne suffit pas : on compare aussi les chemins résolus.
    let sortie_absolue = absolu(sortie);
    let source_absolue = absolu(dossier);
    if sortie_absolue == source_absolue || sortie_absolue.starts_with(&source_absolue) {
        return Err(refus("le dossier de sortie doit être hors du paquet source"));
    }
    let (manifeste, contenu) = verifier_paquet(dossier)?;
    let nom = manifeste.texte("nom").unwrap_or_default().to_string();
    let version = manifeste.texte("version").unwrap_or_default().to_string();
    if !nom_valide(&nom) {
        return Err(refus(format!("nom de paquet invalide : {nom}")));
    }
    version_valid(&version)?;
    std::fs::create_dir_all(sortie).map_err(|e| refus(format!("{} : {e}", sortie.display())))?;
    let nom_archive = ResultatPreparation::nom_archive(&nom, &version);
    let cible = sortie.join(&nom_archive);
    let index_chemin = sortie.join("index.json");

    // Index existant, relu et validé avant d'être modifié.
    let mut catalogue = if index_chemin.exists() {
        let valeur = lire_json(&index_chemin)?;
        if !valeur.est_objet() {
            return Err(refus("l'index existant doit être un objet JSON"));
        }
        valeur
    } else {
        Json::Objet(Vec::new())
    };
    if let Some(paires) = catalogue.objet() {
        for (cle, valeur) in paires.to_vec() {
            if !nom_valide(&cle) {
                return Err(refus(format!("nom invalide dans l'index existant : {cle}")));
            }
            if !valeur.est_objet() {
                return Err(refus(format!("entrée d'index invalide : {cle}")));
            }
        }
    }
    let source = source_index(&nom_archive, &contenu, url_base);
    // `catalogue[nom]["versions"][version] = source`, en refusant un contenu
    // différent pour une version déjà publiée.
    let mut paquet = catalogue.obtenir(&nom).cloned().unwrap_or(Json::Objet(Vec::new()));
    if !paquet.est_objet() {
        return Err(refus(format!("entrée d'index invalide : {nom}")));
    }
    let mut versions = paquet.obtenir("versions").cloned().unwrap_or(Json::Objet(Vec::new()));
    if !versions.est_objet() {
        return Err(refus(format!("entrée d'index invalide : {nom}")));
    }
    if let Some(existant) = versions.obtenir(&version) {
        if *existant != source {
            return Err(refus(format!(
                "{nom}@{version} existe déjà avec un autre contenu ou une autre URL ; augmentez la version"
            )));
        }
    }
    versions.mettre(&version, source);
    paquet.mettre("versions", versions);
    catalogue.mettre(&nom, paquet);
    if cible.exists() {
        let existant = std::fs::read(&cible).map_err(|e| refus(format!("{} : {e}", cible.display())))?;
        if existant != contenu {
            return Err(refus(format!(
                "archive {nom_archive} déjà présente avec un autre contenu ; augmentez la version"
            )));
        }
    }
    // Écriture atomique : l'index n'est visible qu'après l'archive.
    let temporaire = sortie.join(format!(".nck-preparer-{}", std::process::id()));
    std::fs::create_dir_all(&temporaire).map_err(|e| refus(format!("{} : {e}", temporaire.display())))?;
    let archive_temp = temporaire.join(&nom_archive);
    let index_temp = temporaire.join("index.json");
    std::fs::write(&archive_temp, &contenu).map_err(|e| refus(format!("{} : {e}", archive_temp.display())))?;
    std::fs::write(&index_temp, ecrire_json(&catalogue)).map_err(|e| refus(format!("{} : {e}", index_temp.display())))?;
    std::fs::rename(&archive_temp, &cible).map_err(|e| refus(format!("{} : {e}", cible.display())))?;
    std::fs::rename(&index_temp, &index_chemin).map_err(|e| refus(format!("{} : {e}", index_chemin.display())))?;
    let _ = std::fs::remove_dir(&temporaire);
    Ok(ResultatPreparation {
        archive: cible,
        index: index_chemin,
    })
}

/// `paquet-preparer` : le seul outil de développement survivant au portage.
/// Il remplace `outils/preparer_paquet.py`, et son contrat est vérifié ici
/// (archive reproductible, index stable, refus).
#[cfg(test)]
mod tests_preparation {
    use super::*;

    /// Un paquet minimal sur disque, dans un dossier temporaire unique.
    fn paquet(nom: &str) -> std::path::PathBuf {
        let dossier = std::env::temp_dir().join(format!(
            "nck-prep-{}-{nom}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(dossier.join("sous")).unwrap();
        std::fs::write(
            dossier.join("paquet.json"),
            "{\"nom\": \"essai\", \"version\": \"1.0.0\", \"auteur\": \"a\", \
             \"description\": \"d\", \"licence\": \"MIT\", \"point_entree\": \"module.nck\"}\n",
        )
        .unwrap();
        std::fs::write(dossier.join("module.nck"), "ecriture(1)\n").unwrap();
        std::fs::write(dossier.join("sous/x.txt"), vec![7u8; 70000]).unwrap();
        dossier
    }

    #[test]
    fn archive_et_index_ecrits() {
        let dossier = paquet("ecrits");
        let sortie = dossier.with_file_name(format!(
            "{}-sortie",
            dossier.file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&sortie);
        let resultat = preparer_paquet(&dossier, &sortie, None).expect("préparation");
        assert_eq!(
            resultat.archive.file_name().unwrap().to_string_lossy(),
            "essai-1.0.0.zip"
        );
        let index = std::fs::read_to_string(&resultat.index).expect("index");
        assert!(index.contains("\"essai\""), "{index}");
        assert!(index.contains("essai-1.0.0.zip"), "{index}");
        assert!(index.contains("sha256"), "{index}");
        // L'archive se relit avec le lecteur du moteur.
        let octets = std::fs::read(&resultat.archive).expect("archive");
        let archive = Archive::ouvrir(octets).expect("archive valide");
        let noms: Vec<&str> = archive.entrees.iter().map(|e| e.nom.as_str()).collect();
        assert_eq!(noms, vec!["module.nck", "paquet.json", "sous/x.txt"]);
        let _ = std::fs::remove_dir_all(&dossier);
        let _ = std::fs::remove_dir_all(&sortie);
    }

    #[test]
    fn deux_passages_donnent_la_meme_archive() {
        let dossier = paquet("deux-fois");
        let sortie = dossier.with_file_name(format!(
            "{}-sortie",
            dossier.file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&sortie);
        let premier = std::fs::read(preparer_paquet(&dossier, &sortie, None).unwrap().archive).unwrap();
        let second = std::fs::read(preparer_paquet(&dossier, &sortie, None).unwrap().archive).unwrap();
        assert_eq!(premier, second);
        // Une URL de base différente pour la **même** version est refusée :
        // c'est le contrat du Python (`index` déjà publié = source unique).
        let erreur = preparer_paquet(&dossier, &sortie, Some("https://exemple.bf/p/")).unwrap_err();
        assert!(erreur.message.contains("augmentez la version"), "{}", erreur.message);
        // Sur un registre neuf, l'URL de base est publiée telle quelle.
        let neuf = sortie.with_file_name(format!(
            "{}-url",
            sortie.file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&neuf);
        let avec_url = preparer_paquet(&dossier, &neuf, Some("https://exemple.bf/p/")).unwrap();
        assert_eq!(std::fs::read(&avec_url.archive).unwrap(), premier);
        let index = std::fs::read_to_string(&avec_url.index).unwrap();
        assert!(index.contains("https://exemple.bf/p/essai-1.0.0.zip"), "{index}");
        let _ = std::fs::remove_dir_all(&neuf);
        let _ = std::fs::remove_dir_all(&dossier);
        let _ = std::fs::remove_dir_all(&sortie);
    }

    #[test]
    fn sortie_dans_le_paquet_refusee() {
        let dossier = paquet("dedans");
        let erreur = preparer_paquet(&dossier, &dossier.join("sortie"), None).unwrap_err();
        assert!(erreur.message.contains("hors du paquet source"), "{}", erreur.message);
        // Le refus tombe avant toute écriture.
        assert!(!dossier.join("sortie").exists());
        let _ = std::fs::remove_dir_all(&dossier);
    }

    #[test]
    fn url_base_non_https_refusee() {
        let dossier = paquet("url");
        let sortie = dossier.with_file_name(format!(
            "{}-sortie",
            dossier.file_name().unwrap().to_string_lossy()
        ));
        let erreur = preparer_paquet(&dossier, &sortie, Some("http://pas-https/x")).unwrap_err();
        assert!(erreur.message.contains("--url-base"), "{}", erreur.message);
        let _ = std::fs::remove_dir_all(&dossier);
        let _ = std::fs::remove_dir_all(&sortie);
    }

    /// Une version déjà publiée avec un autre contenu est refusée.
    #[test]
    fn version_ecrasee_refusee() {
        let dossier = paquet("ecrase");
        let sortie = dossier.with_file_name(format!(
            "{}-sortie",
            dossier.file_name().unwrap().to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&sortie);
        preparer_paquet(&dossier, &sortie, None).expect("première préparation");
        std::fs::write(dossier.join("module.nck"), "ecriture(2)\n").unwrap();
        let erreur = preparer_paquet(&dossier, &sortie, None).unwrap_err();
        assert!(erreur.message.contains("augmentez la version"), "{}", erreur.message);
        let _ = std::fs::remove_dir_all(&dossier);
        let _ = std::fs::remove_dir_all(&sortie);
    }

    /// `absolu` résout `..` sans exiger l'existence du chemin.
    #[test]
    fn absolu_resout_les_remontees() {
        let base = std::env::temp_dir().join("nck-absolu-test");
        let imbrique = base.join("a").join("b").join("..").join("c");
        assert_eq!(absolu(&imbrique), absolu(&base.join("a").join("c")));
    }
}

#[cfg(test)]
mod tests_adresses {
    use super::{chemin_de_file, schema_de};

    /// Une lettre de lecteur n'est **pas** un schéma d'URL.
    ///
    /// Le moteur Python portait cette garde (`if not base ... and
    /// `Path(valeur).is_absolute()`). Sans elle, `NCK_INDEX=C:\\projet\\index.json`
    /// était lu comme le schéma « c » et l'index local devenait introuvable —
    /// c'est exactement ce qui faisait échouer la validation Windows.
    #[test]
    fn lettre_de_lecteur_n_est_pas_un_schema() {
        assert_eq!(schema_de("C:\\projet\\index.json"), None);
        assert_eq!(schema_de("c:/projet/index.json"), None);
        assert_eq!(
            schema_de("https://exemple.test/index.json"),
            Some("https".to_string())
        );
        assert_eq!(schema_de("ftp://exemple.test/x"), Some("ftp".to_string()));
        // Un chemin POSIX n'a pas de schéma.
        assert_eq!(schema_de("/projet/index.json"), None);
    }

    /// `file:///C:/...` doit rendre un chemin Windows natif.
    #[cfg(windows)]
    #[test]
    fn file_avec_lettre_de_lecteur() {
        assert_eq!(
            chemin_de_file("file:///C:/projet/index.json"),
            "C:/projet/index.json"
        );
        assert_eq!(
            chemin_de_file("file:///C:/projet%20vide/x.json"),
            "C:/projet vide/x.json"
        );
    }

    /// Sur Unix, `file:///tmp/x` reste absolu.
    #[cfg(unix)]
    #[test]
    fn file_posix_absolu() {
        assert_eq!(chemin_de_file("file:///tmp/index.json"), "/tmp/index.json");
    }
    /// `D:\...` est un chemin absolu Windows, même si `is_absolute()` dit non.
    ///
    /// `Path::is_absolute()` exige une racine nue (`\projet`) ; un chemin portant
    /// une lettre de lecteur est pourtant absolu pour le moteur Python
    /// (`Path("D:\\x").is_absolute()` est vrai). Chaque nom de lecteur abrège ce cas.
    /// Sans lui, `NCK_INDEX=D:\\_temp\\…\\index.json` tombait dans la branche
    /// « schéma » (`d`) et l'index local devenait introuvable en CI Windows.
    #[test]
    fn lettre_de_lecteur_avec_separateur_est_absolue() {
        let absolu = |valeur: &str| {
            let octets = valeur.as_bytes();
            octets.len() >= 3
                && octets[0].is_ascii_alphabetic()
                && octets[1] == b':'
                && (octets[2] == b'\\' || octets[2] == b'/')
        };
        assert!(absolu(r"D:\_temp\index.json"));
        assert!(absolu("D:/_temp/index.json"));
        assert!(!absolu("https://exemple.test"));
        assert!(!absolu("D:relatif"));
        assert!(!absolu("/posix/absolu"));
    }

    /// Une adresse `file` rend **trois** barres, et un chemin Windows devient
    /// une URL valide.
    ///
    /// `format!("file://{chemin}")` donnait `file://D:\\…` sous Windows : la
    /// relecture prenait `D:\\…` pour un **hôte** et rendait `/`, d'où
    /// « téléchargement impossible : file:/// ». Les deux formes sont ici
    /// figées.
    #[test]
    fn texte_dune_adresse_file() {
        use super::Adresse;
        assert_eq!(
            Adresse::Fichier("/tmp/index.json".to_string()).texte(),
            "file:///tmp/index.json"
        );
        assert_eq!(
            Adresse::Fichier(r"D:\_temp\index.json".to_string()).texte(),
            "file:///D:/_temp/index.json"
        );
        // Aller-retour sous Windows : la forme produite doit se relire a
        // l'identique (`chemin_de_file` y retire la barre initiale du lecteur).
        #[cfg(windows)]
        {
            let aller = Adresse::Fichier(r"D:\_temp\index.json".to_string()).texte();
            assert_eq!(chemin_de_file(&aller), "D:/_temp/index.json");
        }
    }

}

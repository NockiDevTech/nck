//! Parité du vérificateur — paquet **P2** (`moteur/PLAN.md`).
//!
//! `src/verificateur.rs` doit reproduire `nck/verificateur.py` **exactement** :
//! même espèce d'erreur, même message (octet pour octet), même position
//! (ligne/colonne 1-based, en caractères), mêmes suggestions.
//!
//! Le parseur Rust (`src/parseur.rs`) appartient au paquet P1 et n'existe pas
//! encore : ce test soumet donc des **AST construites à la main** — plus
//! précisément la table générée `cas_verificateur/fixtures.rs`, dont chaque
//! entrée porte l'AST *et* le résultat produit par le moteur Python de
//! référence (voir ``outils/fix_verificateur.py` (supprimé en P8)`).
//!
//! Une fois P1 fusionné, ``outils/parity_verificateur.py` (supprimé en P8)` refait la même
//! comparaison bout-en-bout (source → les deux moteurs).
//!
//! Lancement :
//!
//! ```text
//! cargo test --test port_verificateur
//! ```

#[path = "cas_verificateur/fixtures.rs"]
mod fixtures;

use fixtures::cas;
use nck_moteur::arbre::{Expr, Instr, Programme};
use nck_moteur::erreurs::EspeceErreur;
use nck_moteur::verificateur::verifier;

/// Le fichier utilisé par le moteur Python de référence pour ces cas.
const FICHIER: &str = "<test>";

/// Résultat du vérificateur Rust, sous une forme comparable à l'attendu.
#[derive(Debug, PartialEq, Eq)]
enum Resultat {
    Ok,
    Erreur { espece: EspeceErreur, ligne: usize, colonne: usize, message: String },
}

impl Resultat {
    fn de(resultat: Result<(), nck_moteur::erreurs::ErreurNck>) -> Resultat {
        match resultat {
            Ok(()) => Resultat::Ok,
            Err(erreur) => Resultat::Erreur {
                espece: erreur.espece,
                ligne: erreur.ligne,
                colonne: erreur.colonne,
                message: erreur.message,
            },
        }
    }
}

/// Compare un cas au résultat attendu ; renvoie une description de l'échec.
fn verifier_un_cas(cas: &fixtures::CasFixture) -> Option<String> {
    let obtenu = Resultat::de(verifier(&cas.prog, FICHIER));
    match &cas.attendu {
        Ok(()) => match obtenu {
            Resultat::Ok => None,
            Resultat::Erreur { espece, ligne, colonne, message } => Some(format!(
                "le Python accepte ce programme, le Rust refuse : {espece:?} \
                 '{message}' ({ligne}:{colonne})"
            )),
        },
        Err(attendu) => match obtenu {
            Resultat::Ok => Some(format!(
                "le Python refuse ce programme ({attendu}), le Rust l'accepte"
            )),
            Resultat::Erreur { espece, ligne, colonne, message } => {
                let mut problemes = Vec::new();
                if espece != EspeceErreur::Type {
                    problemes.push(format!("espèce : attendu Type, obtenu {espece:?}"));
                }
                if message != attendu.message {
                    problemes.push(format!(
                        "message :\n      attendu : {}\n      obtenu  : {}",
                        attendu.message, message
                    ));
                }
                if (ligne, colonne) != (attendu.ligne, attendu.colonne) {
                    problemes.push(format!(
                        "position : attendu {}:{}, obtenu {}:{}",
                        attendu.ligne, attendu.colonne, ligne, colonne
                    ));
                }
                if problemes.is_empty() {
                    None
                } else {
                    Some(problemes.join("\n    "))
                }
            }
        },
    }
}

/// **Le test de parité** : tous les cas du corpus, avec les messages exacts.
///
/// Tous les échecs sont remontés d'un coup (pas le premier seul) : quand le
/// portage dévie, on veut la liste complète pour corriger en une passe.
#[test]
fn parite_avec_le_moteur_python() {
    let mut echecs = Vec::new();
    let mut total = 0;
    for cas in cas() {
        total += 1;
        if let Some(probleme) = verifier_un_cas(&cas) {
            let source = cas.source.replace('\n', " ⏎ ");
            let source = if source.chars().count() > 160 {
                format!("{}…", source.chars().take(160).collect::<String>())
            } else {
                source
            };
            echecs.push(format!("• {} (`{source}`)\n    {probleme}", cas.nom));
        }
    }
    assert!(
        echecs.is_empty(),
        "{} cas sur {} divergent du moteur Python :\n\n{}\n",
        echecs.len(),
        total,
        echecs.join("\n\n")
    );
}

/// Garde-fou sur le corpus lui-même : il doit rester sufficiently grand et
/// couvrir les deux issues (sinon un buggy `fixtures.rs` passerait vert).
#[test]
fn le_corpus_couvre_les_deux_issues() {
    let cas = cas();
    let valides = cas.iter().filter(|c| c.attendu.is_ok()).count();
    let erreurs = cas.len() - valides;
    assert!(valides >= 40, "trop peu de programmes valides : {valides}");
    assert!(erreurs >= 60, "trop peu de cas d'erreur : {erreurs}");
    // Chaque espèce d'erreur attendue est bien une `ErreurType`.
    for cas in &cas {
        if let Err(attendu) = &cas.attendu {
            assert!(!attendu.message.is_empty(), "message vide dans {}", cas.nom);
            assert!(attendu.ligne >= 1, "ligne 0 dans {}", cas.nom);
            assert!(attendu.colonne >= 1, "colonne 0 dans {}", cas.nom);
        }
    }
}

// ============================================ tests unitaires ciblés
//
// Le balayage du corpus (`parite_avec_le_moteur_python`) compare des programmes
// entiers. Ces tests ciblent des unités isolées (`type_binaire`, tables, noms)
// pour identifier la déviation immédiatement, sans recompiler tout un programme.

use nck_moteur::types_nck::{
    booleen, dico_de, entier, liste_de, nul, optionnel_de, quelconque, reel, texte, Type,
};
use nck_moteur::verificateur::{
    basename_os, methodes_par_type, nom_module, natifs, operateur_classe_nom, position_instr,
    repr_py, Verificateur,
};

/// Un vérificateur neuf (état partagé vierge), comme `verifier()`.
fn v() -> Verificateur {
    Verificateur::nouveau(FICHIER)
}

/// Type du résultat de `op` appliqué à `gauche` et `droite` (message d'erreur
/// brut, pour les comparaisons de messages).
fn type_de_binaires(op: &str, gauche: Type, droite: Type) -> Result<Type, String> {
    v()
        .type_binaire(op, &gauche, &droite, 1, 1)
        .map_err(|erreur| erreur.message)
}

/// Annotation de type de test (`entier`, `liste<entier>`…).
fn annot(nom: &str, params: Vec<nck_moteur::arbre::TypeAnnot>) -> nck_moteur::arbre::TypeAnnot {
    nck_moteur::arbre::TypeAnnot {
        nom: nom.to_string(),
        params,
        ligne: 1,
        colonne: 1,
    }
}

/// Message d'erreur d'une annotation de type inconnue.
fn message_type_inconnu(nom: &str) -> String {
    v()
        .resoudre_type(&annot(nom, vec![]))
        .expect_err("un type inconnu doit être refusé")
        .message
}

/// `+ - * %` sur deux nombres : `reel` si l'un des deux est un `reel`.
#[test]
fn arithmetique_des_nombres() {
    let un = entier().clone();
    let deux = reel().clone();
    assert_eq!(type_de_binaires("+", un.clone(), un.clone()).unwrap(), un);
    assert_eq!(type_de_binaires("+", un.clone(), deux.clone()).unwrap(), deux);
    assert_eq!(type_de_binaires("+", deux.clone(), un.clone()).unwrap(), deux);
    assert_eq!(type_de_binaires("*", un.clone(), un.clone()).unwrap(), un);
    assert_eq!(type_de_binaires("-", deux.clone(), un.clone()).unwrap(), deux);
    assert_eq!(type_de_binaires("%", un.clone(), un.clone()).unwrap(), un);
    // `/` donne toujours un `reel`, même entre deux entiers.
    assert_eq!(type_de_binaires("/", un.clone(), un.clone()).unwrap(), deux);
}

/// `texte + texte` → `texte` ; `texte * entier` → `texte` ; le reste est refusé.
#[test]
fn operateurs_du_texte() {
    let un = texte().clone();
    let deux = entier().clone();
    assert_eq!(type_de_binaires("+", un.clone(), un.clone()).unwrap(), un);
    assert_eq!(type_de_binaires("*", un.clone(), deux.clone()).unwrap(), un);
    assert_eq!(type_de_binaires("*", deux.clone(), un.clone()).unwrap(), un);
    assert_eq!(
        type_de_binaires("+", un.clone(), deux.clone()).unwrap_err(),
        "impossible d'additionner un texte et un entier : utilisez texte(...) pour convertir"
    );
    assert_eq!(
        type_de_binaires("+", deux.clone(), un.clone()).unwrap_err(),
        "impossible d'additionner un entier et un texte : utilisez texte(...) pour convertir"
    );
}

/// `booleen` n'est **pas** numérique : `1 + vrai` est refusé, sans l'aide
/// « utilisez texte(...) » (qui ne concerne que les textes).
#[test]
fn booleen_non_numerique() {
    let un = booleen().clone();
    let deux = entier().clone();
    assert_eq!(
        type_de_binaires("+", deux.clone(), un.clone()).unwrap_err(),
        "impossible d'additionner un entier et un booleen"
    );
    assert_eq!(
        type_de_binaires("+", un.clone(), un.clone()).unwrap_err(),
        "impossible d'additionner un booleen et un booleen"
    );
}

/// `==`/`!=` renvoient un booleen, sauf entre types vraiment incompatibles.
#[test]
fn comparations_d_egalite() {
    assert_eq!(
        type_de_binaires("==", entier().clone(), reel().clone()).unwrap(),
        booleen().clone()
    );
    assert_eq!(
        type_de_binaires("!=", texte().clone(), texte().clone()).unwrap(),
        booleen().clone()
    );
    // Quelconque rend toujours la comparaison possible.
    assert_eq!(
        type_de_binaires("==", quelconque().clone(), entier().clone()).unwrap(),
        booleen().clone()
    );
    assert_eq!(
        type_de_binaires("==", entier().clone(), texte().clone()).unwrap_err(),
        "comparaison impossible entre entier et texte (toujours faux)"
    );
    assert_eq!(
        type_de_binaires("!=", entier().clone(), texte().clone()).unwrap_err(),
        "comparaison impossible entre entier et texte (toujours vrai)"
    );
}

/// `< > <= >=` : nombres entre eux, textes entre eux, jamais mélangés.
#[test]
fn comparaisons_ordonnees() {
    for op in ["<", ">", "<=", ">="] {
        assert_eq!(
            type_de_binaires(op, entier().clone(), entier().clone()).unwrap(),
            booleen().clone(),
            "op {op}"
        );
        assert_eq!(
            type_de_binaires(op, reel().clone(), entier().clone()).unwrap(),
            booleen().clone(),
            "op {op} mixte"
        );
        assert_eq!(
            type_de_binaires(op, texte().clone(), texte().clone()).unwrap(),
            booleen().clone(),
            "op {op} sur texte"
        );
        assert_eq!(
            type_de_binaires(op, booleen().clone(), booleen().clone()).unwrap_err(),
            format!("'{op}' ne peut pas comparer un booleen et un booleen"),
            "op {op}"
        );
        assert_eq!(
            type_de_binaires(op, entier().clone(), texte().clone()).unwrap_err(),
            format!("'{op}' ne peut pas comparer un entier et un texte"),
            "op {op}"
        );
        // `quelconque` autorise tout.
        assert_eq!(
            type_de_binaires(op, quelconque().clone(), entier().clone()).unwrap(),
            booleen().clone(),
            "op {op} quelconque"
        );
    }
}

/// `liste + liste` unifie les éléments ; `liste * entier` conserve la liste.
#[test]
fn operateurs_des_listes() {
    let un = liste_de(&entier().clone());
    let deux = liste_de(&entier().clone());
    assert_eq!(type_de_binaires("+", un.clone(), deux.clone()).unwrap(), un);
    // Éléments de types différents → `quelconque` (unification la plus large).
    let melange = liste_de(&quelconque().clone());
    assert_eq!(
        type_de_binaires("+", un.clone(), melange.clone()).unwrap(),
        melange
    );
    assert_eq!(
        type_de_binaires("*", un.clone(), entier().clone()).unwrap(),
        un
    );
    // Une liste et un texte ne s'additionnent pas.
    assert!(type_de_binaires("+", un, texte().clone()).is_err());
}

/// Les dicos ne s'additionnent pas (sauf surcharge de classe, hors sujet ici).
#[test]
fn dicos_non_additifs() {
    let un = dico_de(&texte().clone(), &entier().clone());
    let erreur = type_de_binaires("+", un.clone(), dico_de(&texte().clone(), &entier().clone()))
        .unwrap_err();
    assert_eq!(
        erreur,
        "impossible d'additionner un dico<texte, entier> et un dico<texte, entier>"
    );
    assert_eq!(
        type_de_binaires("==", un.clone(), un).unwrap(),
        booleen().clone()
    );
}

/// `??` : seulement sur un optionnel (ou `quelconque`), et la valeur de repli
/// doit être compatible avec la base.
#[test]
fn repli_coalescent() {
    let base = optionnel_de(&texte().clone());
    assert_eq!(type_de_binaires("??", base.clone(), texte().clone()).unwrap(), texte().clone());
    // La valeur de repli peut être optionnelle : le résultat reste optionnel.
    assert_eq!(
        type_de_binaires("??", base.clone(), optionnel_de(&texte().clone()).clone()).unwrap(),
        base
    );
    assert_eq!(
        type_de_binaires("??", quelconque().clone(), entier().clone()).unwrap(),
        quelconque().clone()
    );
    assert_eq!(
        type_de_binaires("??", entier().clone(), quelconque().clone()).unwrap_err(),
        "'??' est inutile : la valeur de gauche est un entier, elle ne peut jamais être nul"
    );
    assert_eq!(
        type_de_binaires("??", base, entier().clone()).unwrap_err(),
        "'??' : la valeur de repli doit être un texte, mais c'est un entier"
    );
}

/// Sur un optionnel, tout opérateur usuel est refusé (la valeur peut être `nul`).
#[test]
fn operations_sur_optionnel_refusees() {
    let base = optionnel_de(&texte().clone());
    assert_eq!(
        type_de_binaires("+", base.clone(), texte().clone()).unwrap_err(),
        "'+' impossible sur un texte? (la valeur peut être nul : testez-la avec 'si x != nul' \
         ou donnez une valeur de repli avec 'x ?? valeur')"
    );
    assert_eq!(
        type_de_binaires("+", texte().clone(), base.clone()).unwrap_err(),
        "'+' impossible sur un texte? (la valeur peut être nul : testez-la avec 'si x != nul' \
         ou donnez une valeur de repli avec 'x ?? valeur')"
    );
    // `==`/`!=` restent autorisés (c'est le test « est nul »).
    assert_eq!(
        type_de_binaires("==", base.clone(), nul().clone()).unwrap(),
        booleen().clone()
    );
}

/// `..` produit une `liste<entier>`, bornes entières ou `quelconque`.
#[test]
fn portee_entiere() {
    assert_eq!(
        type_de_binaires("..", entier().clone(), entier().clone()).unwrap(),
        liste_de(&entier().clone())
    );
    assert_eq!(
        type_de_binaires("..", quelconque().clone(), entier().clone()).unwrap(),
        liste_de(&entier().clone())
    );
    assert_eq!(
        type_de_binaires("..", texte().clone(), entier().clone()).unwrap_err(),
        "'..' attend deux entiers, mais la borne de gauche est un texte"
    );
    assert_eq!(
        type_de_binaires("..", entier().clone(), texte().clone()).unwrap_err(),
        "'..' attend deux entiers, mais la borne de droite est un texte"
    );
}

/// Les opérateurs d'une classe passent par `plus`/`moins`/`egal`/`inferieur`…
#[test]
fn noms_des_operateurs_de_classe() {
    assert_eq!(operateur_classe_nom("+"), Some("plus"));
    assert_eq!(operateur_classe_nom("-"), Some("moins"));
    assert_eq!(operateur_classe_nom("*"), Some("fois"));
    assert_eq!(operateur_classe_nom("/"), Some("divise"));
    assert_eq!(operateur_classe_nom("%"), Some("modulo"));
    assert_eq!(operateur_classe_nom("=="), Some("egal"));
    assert_eq!(operateur_classe_nom("!="), Some("egal"));
    assert_eq!(operateur_classe_nom("<"), Some("inferieur"));
    assert_eq!(operateur_classe_nom("<="), Some("inferieur"));
    // `>` et `>=` sont renversés par `_operateur_classe` (appelé sur l'autre
    // operande) : ils portent le même nom que `<` et `<=`.
    assert_eq!(operateur_classe_nom(">"), Some("inferieur"));
    assert_eq!(operateur_classe_nom(">="), Some("inferieur"));
    assert_eq!(operateur_classe_nom("et"), None);
    assert_eq!(operateur_classe_nom("??"), None);
    assert_eq!(operateur_classe_nom(".."), None);
}

/// Classe sans la méthode → message « ajoutez une méthode … ».
#[test]
fn operateur_de_classe_sans_methode() {
    let vecteur = Type::classe("Vecteur", vec![]);
    assert_eq!(
        type_de_binaires("+", vecteur.clone(), vecteur.clone()).unwrap_err(),
        "'+' n'est pas défini pour un Vecteur : ajoutez une méthode 'plus(autre: Vecteur)' \
         à la classe"
    );
    // `==`/`!=` ne passent pas par là : elles comparent les objets.
    assert_eq!(
        type_de_binaires("==", vecteur.clone(), vecteur.clone()).unwrap(),
        booleen().clone()
    );
    // Deux classes différentes restent comparables (`==`) mais non additives.
    let autre = Type::classe("Poids", vec![]);
    assert!(type_de_binaires("+", vecteur, autre).is_err());
}

/// Un opérateur inconnu tombe sur le message générique.
#[test]
fn operateur_inconnu() {
    assert_eq!(
        type_de_binaires("^", entier().clone(), entier().clone()).unwrap_err(),
        "opérateur inconnu '^'"
    );
}

/// Suggestions de types inconnus : plus proche voisin, sinon rien.
#[test]
fn suggestion_de_type_inconnu() {
    // La table est **explicite** côté Python (`resoudre_type`) : pas de
    // proximité éditoriale, seule la casse est ignorée.
    for (inconnu, attendu) in [
        ("int", "entier"),
        ("float", "reel"),
        ("str", "texte"),
        ("string", "texte"),
        ("bool", "booleen"),
        ("number", "reel"),
        ("void", "rien"),
        ("any", "quelconque"),
        ("list", "liste"),
        ("chaine", "texte"),
        ("dict", "dico"),
        ("map", "dico"),
        ("dictionnaire", "dico"),
        ("object", "dico ou classe"),
        ("nombre", "entier ou reel"),
        ("double", "reel"),
        ("INT", "entier"),
    ] {
        let message = message_type_inconnu(inconnu);
        assert!(
            message.contains(&format!("vouliez-vous dire '{attendu}' ?")),
            "pour '{inconnu}' : {message}"
        );
        assert!(message.starts_with(&format!("type inconnu '{inconnu}'")), "{message}");
    }
    // Sans proche voisin : pas de suggestion entre parenthèses.
    assert_eq!(message_type_inconnu("zzzzzz"), "type inconnu 'zzzzzz'");
}

/// Les types réservés ne sont pas des types annotables par l'utilisateur.
#[test]
fn types_non_annotables() {
    for nom in ["type_meta_enum", "type_meta_classe", "natif"] {
        let message = message_type_inconnu(nom);
        assert!(message.starts_with("type inconnu '"), "{nom} → {message}");
    }
}

/// La table des méthodes natives par type : celle de
/// `nck/documentation.py :: METHODES_PAR_TYPE`.
#[test]
fn methodes_par_type_parity() {
    let table = methodes_par_type();
    let comptes: Vec<(&str, usize)> = table
        .iter()
        .map(|(nom, methodes)| (*nom, methodes.len()))
        .collect();
    assert_eq!(
        comptes,
        vec![
            ("booleen", 2),
            ("dico", 8),
            ("entier", 8),
            ("liste", 23),
            ("reel", 10),
            ("texte", 26),
        ],
        "METHODES_PAR_TYPE a changé côté Python — mettre à jour ce test"
    );
    // L'ordre est celui de `METHODES_PAR_TYPE` côté Python (ordre de
    // déclaration, **pas** alphabétique) : il conditionne la liste
    // « disponibles : … » des messages d'erreur.
    assert_eq!(table["booleen"], ["texte", "entier"]);
    assert_eq!(
        table["entier"],
        [
            "texte",
            "reel",
            "absolu",
            "puissance",
            "caractere",
            "division_entiere",
            "date",
            "formater_date"
        ]
    );
    assert_eq!(
        table["dico"],
        [
            "longueur",
            "contient",
            "cles",
            "valeurs",
            "obtenir",
            "fusionner",
            "copier",
            "vers_json"
        ]
    );
    assert_eq!(
        &table["texte"][..5],
        ["longueur", "contient", "position", "tranche", "majuscule"]
    );
}

/// Les natifs du portage Python doivent rester ceux de `nck/natifs.py :: NATIFS`.
///
/// La table contient désormais des natives **ajoutées après le portage**
/// (base de données, `natifs_sqlite::NOMS_NATIFS_SQLITE`) : la parité se
/// vérifie donc sur le complément, et l'ajout est contrôlé séparément.
#[test]
fn nombre_de_natifs() {
    let ajouts = nck_moteur::natifs_sqlite::NOMS_NATIFS_SQLITE;
    let heritage = natifs()
        .keys()
        .filter(|nom| !ajouts.contains(*nom))
        .count();
    assert_eq!(
        heritage, 80,
        "NATIFS du portage Python a changé — mettre à jour ce test"
    );
    for nom in ajouts {
        assert!(
            natifs().contains_key(nom),
            "native ajoutée non déclarée : {nom}"
        );
    }
    for nom in ["ecrire", "lire", "longueur", "majuscule", "trier", "somme", "intervalle", "texte"]
    {
        assert!(natifs().contains_key(nom), "natif manquant : {nom}");
    }
    assert!(
        !natifs().contains_key("methode_inconnue"),
        "un natif fantôme s'est glissé dans la table"
    );
}

/// `basename_os` / `nom_module` : séparateurs Windows **et** POSIX.
#[test]
fn chemins_de_modules() {
    assert_eq!(basename_os("dossier/fichier.nck"), "fichier.nck");
    assert_eq!(basename_os("fichier.nck"), "fichier.nck");
    assert_eq!(basename_os(""), "");
    // Sous POSIX, `\` est un caractère de nom de fichier (comme
    // `os.path.basename`) ; sous Windows il sépare — `std::path` suit la
    // plateforme, comme le Python.
    if cfg!(windows) {
        assert_eq!(basename_os("dossier\\sous\\fichier.nck"), "fichier.nck");
    } else {
        assert_eq!(basename_os("dossier\\sous\\fichier.nck"), "dossier\\sous\\fichier.nck");
    }
    assert_eq!(nom_module("dossier/fichier.nck"), "fichier");
    // Idem : sous Windows `std::path` découpe au `\`, sous POSIX le `\` fait
    // partie du nom — exactement comme `os.path.basename` de Python.
    if cfg!(windows) {
        assert_eq!(nom_module("dossier\\sous\\fichier.nck"), "fichier");
    } else {
        assert_eq!(nom_module("dossier\\sous\\fichier.nck"), "dossier_sous_fichier");
    }
    assert_eq!(nom_module("fichier.nck"), "fichier");
    assert_eq!(nom_module("sans_extension"), "sans_extension");
}

/// `repr_py` : le `repr()` Python des chaînes (guillemets, échappements).
#[test]
fn representation_python_des_chaines() {
    assert_eq!(repr_py("abc"), "'abc'");
    assert_eq!(repr_py("a'b"), "\"a'b\"");
    assert_eq!(repr_py("a\"b"), "'a\"b'");
    // Le `repr()` de Python préfère les apostrophes et échappe l'apostrophe.
    assert_eq!(repr_py("a\"b'c"), "'a\"b\\'c'");
    assert_eq!(repr_py("a\nb"), "'a\\nb'");
    assert_eq!(repr_py("a\tb"), "'a\\tb'");
    assert_eq!(repr_py("a\r\n"), "'a\\r\\n'");
    assert_eq!(repr_py("café"), "'café'");
    assert_eq!(repr_py(""), "''");
}

/// Position d'une instruction : celle du nœud (`Arreter`), pas du programme.
#[test]
fn positions_des_instructions() {
    let programme = Programme {
        instructions: vec![
            Instr::Arreter(nck_moteur::arbre::Arreter { ligne: 3, colonne: 5 }),
            Instr::ExprInstr(nck_moteur::arbre::ExprInstr {
                expr: Box::new(Expr::Litteral(nck_moteur::arbre::Litteral {
                    valeur: nck_moteur::arbre::ValeurLitteral::Entier("1".to_string()),
                    ligne: 7,
                    colonne: 9,
                })),
                ligne: 7,
                colonne: 1,
            }),
            Instr::Continuer(nck_moteur::arbre::Continuer { ligne: 12, colonne: 3 }),
        ],
        ligne: 1,
        colonne: 1,
    };
    let positions: Vec<(usize, usize)> =
        programme.instructions.iter().map(position_instr).collect();
    assert_eq!(positions, vec![(3, 5), (7, 1), (12, 3)]);
}

/// `arreter`/`continuer` hors boucle : espèce, message, position, fichier.
#[test]
fn arreter_hors_boucle() {
    let programme = Programme {
        instructions: vec![Instr::Arreter(nck_moteur::arbre::Arreter {
            ligne: 4,
            colonne: 7,
        })],
        ligne: 1,
        colonne: 1,
    };
    let erreur = verifier(&programme, FICHIER).unwrap_err();
    assert_eq!(erreur.espece, EspeceErreur::Type);
    assert_eq!(erreur.message, "'arreter' en dehors d'une boucle");
    assert_eq!((erreur.ligne, erreur.colonne), (4, 7));
    assert_eq!(erreur.fichier, FICHIER);

    let programme = Programme {
        instructions: vec![Instr::Continuer(nck_moteur::arbre::Continuer {
            ligne: 2,
            colonne: 1,
        })],
        ligne: 1,
        colonne: 1,
    };
    let erreur = verifier(&programme, FICHIER).unwrap_err();
    assert_eq!(erreur.message, "'continuer' en dehors d'une boucle");
}

/// `retourner` hors fonction.
#[test]
fn retourner_hors_fonction() {
    let programme = Programme {
        instructions: vec![Instr::Retourner(nck_moteur::arbre::Retourner {
            valeur: Some(Box::new(Expr::Litteral(nck_moteur::arbre::Litteral {
                valeur: nck_moteur::arbre::ValeurLitteral::Entier("1".to_string()),
                ligne: 1,
                colonne: 11,
            }))),
            ligne: 1,
            colonne: 1,
        })],
        ligne: 1,
        colonne: 1,
    };
    let erreur = verifier(&programme, FICHIER).unwrap_err();
    assert_eq!(erreur.message, "'retourner' en dehors d'une fonction");
    assert_eq!((erreur.ligne, erreur.colonne), (1, 1));
}

/// `quelconque` et `nul` ne rendent jamais d'erreur statique sur `+`.
#[test]
fn quelconque_ne_refuse_rien() {
    assert!(type_de_binaires("+", quelconque().clone(), entier().clone()).is_ok());
    assert!(type_de_binaires("+", entier().clone(), quelconque().clone()).is_ok());
    // `nul` n'est ni numérique ni texte : l'addition est refusée, avec l'aide
    // « utilisez texte(...) » (parce que l'un des deux operandes EST un texte).
    assert_eq!(
        type_de_binaires("+", nul().clone(), texte().clone()).unwrap_err(),
        "impossible d'additionner un nul et un texte : utilisez texte(...) pour convertir"
    );
    // Le résultat d'une opération sur `quelconque` reste `quelconque`.
    assert_eq!(
        type_de_binaires("+", quelconque().clone(), entier().clone()).unwrap(),
        quelconque().clone()
    );
}

/// Arithmétique sur un type de classe arbitraire : ni numérique, ni texte.
#[test]
fn types_exotiques() {
    let fonction = Type::fonction(vec![entier().clone()], entier().clone(), 1, false);
    assert!(fonction.est_fonction());
    let comme = fonction.comme_fonction().expect("est une fonction");
    assert_eq!(comme.fixes(), [entier().clone()].to_vec());
    assert_eq!(comme.minimum(), 1);
    assert_eq!(comme.maximum(), Some(1));

    let variadique = Type::fonction(vec![entier().clone()], nul().clone(), 0, true);
    assert_eq!(variadique.comme_fonction().unwrap().maximum(), None);

    // Un type fonction n'additionne pas.
    assert!(type_de_binaires("+", fonction.clone(), fonction.clone()).is_err());
    assert!(type_de_binaires("+", variadique, fonction).is_err());
}

/// Énumérations : comparables entre valeurs de la même énumération.
#[test]
fn comparaisons_enum() {
    let rouge = Type::enumeration("Couleur", vec!["ROUGE".to_string(), "VERT".to_string()]);
    let vert = rouge.clone();
    assert_eq!(
        type_de_binaires("<", rouge.clone(), vert.clone()).unwrap(),
        booleen().clone()
    );
    let autre = Type::enumeration("Saison", vec!["ETE".to_string()]);
    assert!(type_de_binaires("<", rouge, autre).is_err());
}

/// Les modules et les classes sont des variantes distinctes de `Type`.
#[test]
fn variantes_de_type() {
    let module = Type::module("maths", "dossier/maths.nck");
    assert!(module.est_module());
    assert_eq!(module.chemin(), "dossier/maths.nck");
    assert!(!module.est_classe());

    let classe = Type::classe("Personne", vec!["Etre".to_string()]);
    assert!(classe.est_classe());
    assert!(classe.herite_de("Etre"));
    assert!(!classe.herite_de("Chose"));

    let liste = liste_de(&texte().clone());
    assert!(nck_moteur::types_nck::est_liste(&liste));
    assert_eq!(nck_moteur::types_nck::element_de(&liste), texte().clone());
    assert!(nck_moteur::types_nck::est_liste(&liste_de(&entier().clone())));
    assert!(!nck_moteur::types_nck::est_liste(&dico_de(&texte().clone(), &entier().clone())));
    assert!(nck_moteur::types_nck::est_dico(&dico_de(&texte().clone(), &entier().clone())));
}

/// La compatibilité de base (`entier` → `reel`, jamais l'inverse).
#[test]
fn compatibilite_des_types() {
    use nck_moteur::types_nck::{compatible, unifier};
    assert!(compatible(&entier().clone(), &reel().clone()));
    assert!(!compatible(&reel().clone(), &entier().clone()));
    assert!(compatible(&entier().clone(), &quelconque().clone()));
    assert!(!compatible(&texte().clone(), &entier().clone()));
    // `liste<?>` accepte toute liste.
    let vide = nck_moteur::types_nck::liste_vide().clone();
    assert!(compatible(&liste_de(&entier().clone()), &vide));
    // Unification : `entier` + `reel` → `reel`.
    assert_eq!(unifier(&entier().clone(), &reel().clone()), reel().clone());
    assert_eq!(unifier(&entier().clone(), &entier().clone()), entier().clone());
}

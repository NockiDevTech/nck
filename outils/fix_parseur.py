#!/usr/bin/env python3
"""Génère `moteur/nck-moteur/tests/cas_parseur/attendus.rs` (paquet **P1**).

Pour que « le parseur Rust doit produire le même arbre, aux mêmes positions, »
soit vérifié **dans** `cargo test` (et pas seulement par le banc Python), ce
script :

1. lit `moteur/nck-moteur/tests/cas_parseur/valides/*.nck` et `…/invalides/*.nck`
   (cas écrits à la main, un par construit syntaxique) ;
2. les parse avec `nck.parseur` → l'attendu est **ce que produit le Python** :
   l'AST complète pour les fichiers valides, l'espèce/message/position pour les
   invalides ;
3. sérialise le tout en littéraux Rust (`arbre::*`, réutilise `fix_verificateur`)
   et écrit `attendus.rs`, que `tests/port_parseur.rs` soumet au parseur Rust.

Le corpus **complet** (exemples, cas P0/P2) reste Comparé en continu par
`outils/parity_parseur.py`, qui passe par le binaire `nck-arbre`.

Usage :
    python3 outils/fix_parseur.py            # régénère attendus.rs
    python3 outils/fix_parseur.py --verbeux  # idem + résumé par cas

Ce fichier est un outil de développement (comme `parity_parseur.py`) : il ne
fait pas partie du moteur et n'est pas exécutable par l'utilisateur final.
"""

from __future__ import annotations

import argparse
import pathlib
import sys

RACINE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE))
sys.path.insert(0, str(RACINE / "outils"))

from nck.erreurs import ErreurNck  # noqa: E402
from nck.parseur import parser  # noqa: E402

import fix_verificateur as fv  # noqa: E402  (réutilise le sérialiseur d'AST)

CAS = RACINE / "moteur" / "nck-moteur" / "tests" / "cas_parseur"
SORTIE = CAS / "attendus.rs"
FICHIER_TEST = "<test>"

#: Cas par morceau généré (la pile des threads de test déborde sinon avec de
#: grands littéraux de structure — même raison que dans `fix_verificateur.py`).
MORCEAU = 6

ENTETE = '''//! CAS DU PARSEUR (paquet P1) — **fichier généré, ne pas éditer à la main**.
//!
//! Régénérer avec : `python3 outils/fix_parseur.py`.
//!
//! Chaque entrée porte le source NCK **et l'attendu produit par le parseur de
//! référence** (`nck/parseur.py`) : l'AST complète (positions comprises) pour
//! les programmes valides, l'espèce/message/position pour les erreurs de
//! syntaxe. `tests/port_parseur.rs` soumet ces sources au parseur Rust
//! (`src/parseur.rs`) et compare.
//!
//! Le corpus complet (exemples + cas des autres paquets) est comparé en continu
//! par `outils/parity_parseur.py` (AST au format JSON du binaire `nck-arbre`).
//!
//! Les attributs dynamiques posés par `parseur.py` (`position_nom`,
//! `position_nom2`, `ligne_fin`) n'existent pas dans l'AST gelé `arbre.rs`
//! (règle R4 de `moteur/PLAN.md`) : ils ne servent qu'aux annotations LSP (P6).
//! Ils n'affectent ni les messages d'erreur ni aucune position.

use nck_moteur::arbre::*;

/// Un programme valide : source et AST du parseur Python de référence.
pub struct CasValide {
    /// Nom du cas (= nom du fichier, sans extension).
    pub nom: &'static str,
    /// Source NCK d'origine (pour les messages d'échec lisibles).
    pub source: &'static str,
    /// AST attendue (positions réelles comprises).
    pub prog: Programme,
}

/// Une erreur de syntaxe attendue : message et position (1-based, en caractères).
pub struct CasInvalide {
    /// Nom du cas (= nom du fichier, sans extension).
    pub nom: &'static str,
    /// Source NCK d'origine.
    pub source: &'static str,
    pub ligne: usize,
    pub colonne: usize,
    pub message: &'static str,
}
'''


def attendu(source: str):
    """Ce que le parseur Python produit : `("OK", programme)` ou `("ERR", e)`."""
    try:
        return ("OK", parser(source, FICHIER_TEST))
    except ErreurNck as exc:
        return ("ERR", exc)


def corpus() -> list[tuple[str, str]]:
    """Tous les fichiers du corpus, dans l'ordre (invalides puis valides)."""
    fichiers = sorted((CAS / "invalides").rglob("*.nck"))
    fichiers += sorted((CAS / "valides").rglob("*.nck"))
    return [(f.stem, f.read_text(encoding="utf-8")) for f in fichiers]


def morceaux(cas: list[tuple[str, str]]) -> str:
    """Le corps de `attendus.rs` : les cas, par morceaux, et les assembleurs."""
    valide = [(nom, source) for nom, source in cas if attendu(source)[0] == "OK"]
    invalide = [(nom, source) for nom, source in cas if attendu(source)[0] != "OK"]

    def fabrique_valide(groupe: list[tuple[str, str]]) -> str:
        lignes = "".join(
            "    cas.push(CasValide {\n"
            f"        nom: {fv.chaine_rust(nom)},\n"
            f"        source: {fv.chaine_rust(source)},\n"
            f"        prog: {fv.e_programme(attendu(source)[1])},\n"
            "    });\n"
            for nom, source in groupe
        )
        return (
            f"    let mut cas = Vec::with_capacity({len(groupe)});\n"
            f"{lignes}"
            "    cas\n"
        )

    def fabrique_invalide(groupe: list[tuple[str, str]]) -> str:
        lignes = "".join(
            "    cas.push(CasInvalide {\n"
            f"        nom: {fv.chaine_rust(nom)},\n"
            f"        source: {fv.chaine_rust(source)},\n"
            f"        ligne: {attendu(source)[1].ligne},\n"
            f"        colonne: {attendu(source)[1].colonne},\n"
            f"        message: {fv.chaine_rust(attendu(source)[1].message)},\n"
            "    });\n"
            for nom, source in groupe
        )
        return (
            f"    let mut cas = Vec::with_capacity({len(groupe)});\n"
            f"{lignes}"
            "    cas\n"
        )

    def genre(elements, type_: str, fabrique) -> list[tuple[str, str]]:
        """Découpe `elements` en morceaux de `MORCEAU`, avec leur fonction Rust."""
        sortie = []
        for index in range(0, len(elements), MORCEAU):
            groupe = elements[index:index + MORCEAU]
            nom_fn = f"{type_}_{index // MORCEAU}"
            corps = (
                f"fn {nom_fn}() -> Vec<{groupe and type_ and ('CasValide' if type_ == 'valide' else 'CasInvalide')}> {{\n"
                f"{fabrique(groupe)}}}\n\n"
            )
            sortie.append((nom_fn, corps))
        return sortie

    morceaux_valides = genre(valide, "valide", fabrique_valide)
    morceaux_invalides = genre(invalide, "invalide", fabrique_invalide)

    texte = "".join(corps for _, corps in morceaux_valides)
    texte += "".join(corps for _, corps in morceaux_invalides)
    texte += (
        "/// Programmes valides du corpus, dans l'ordre du corpus.\n"
        "pub fn valides() -> Vec<CasValide> {\n"
        f"    let mut tous = Vec::with_capacity({len(valide)});\n"
        + "".join(f"    tous.extend({nom}());\n" for nom, _ in morceaux_valides)
        + "    tous\n}\n\n"
        "/// Erreurs de syntaxe attendues, dans l'ordre du corpus.\n"
        "pub fn invalides() -> Vec<CasInvalide> {\n"
        f"    let mut tous = Vec::with_capacity({len(invalide)});\n"
        + "".join(f"    tous.extend({nom}());\n" for nom, _ in morceaux_invalides)
        + "    tous\n}\n"
    )
    return texte


def main() -> int:
    analyseur = argparse.ArgumentParser(description=__doc__)
    analyseur.add_argument("--verbeux", action="store_true", help="résumé par cas")
    options = analyseur.parse_args()

    cas = corpus()
    if not cas:
        print(f"aucun cas dans {CAS}", file=sys.stderr)
        return 1

    texte = ENTETE + "\n" + morceaux(cas)
    SORTIE.write_text(texte, encoding="utf-8")

    nb_valide = sum(1 for _, source in cas if attendu(source)[0] == "OK")
    if options.verbeux:
        for nom, source in cas:
            nature, resultat = attendu(source)
            if nature == "OK":
                detail = f"{len(resultat.instructions)} instruction(s)"
            else:
                detail = f"ligne {resultat.ligne}, colonne {resultat.colonne} : {resultat.message}"
            print(f"{nature}  {nom:<34} {detail}")
    print(
        f"{SORTIE.relative_to(RACINE)} écrit — "
        f"{nb_valide} programme(s) valide(s), {len(cas) - nb_valide} erreur(s) de syntaxe"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
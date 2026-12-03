#!/usr/bin/env python3
"""Parité du vérificateur : `nck/verificateur.py` vs `src/verificateur.rs` (P2).

Deux modes, du plus accessible au plus complet :

**1. `fixtures` (défaut, fonctionne aujourd'hui)**
   Le parseur Rust (`src/parseur.rs`) appartient au paquet P1 : tant qu'il n'est
   pas fusionné, le Rust ne sait pas lire du source NCK. `tests/port_verificateur.rs`
   soumet donc au vérificateur Rust une table d'AST générée
   (`tests/cas_verificateur/fixtures.rs`, voir `outils/fix_verificateur.py`),
   chaque entrée portant **le résultat produit par le moteur Python**. Ce mode
   lance simplement cette suite et la résume.

**2. `sources` (dès que P1 est fusionné)**
   Comparaison bout-en-bout : pour chaque fichier `.nck`, le Python et le Rust
   doivent produire la même espèce d'erreur, le même message, la même position
   — ou tous les deux accepter le programme. Le côté Rust passe par le binaire
   `moteur/nck-moteur/target/debug/nck-verif` (à livrer avec P1 : il n'a rien
   d'autre à faire que `parser` puis `verifier` et dump JSON).

Usage :
    python3 outils/parity_verificateur.py                # mode fixtures
    python3 outils/parity_verificateur.py --sources     # mode bout-en-bout
    python3 outils/parity_verificateur.py a.nck b.nck   # fichiers choisis

Code de retour : 0 si tout est identique, 1 sinon.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE))

MOTEUR = RACINE / "moteur" / "nck-moteur"
BIN = MOTEUR / "target" / "debug" / "nck-verif"
SUITE_FIXTURES = "port_verificateur"

from nck.erreurs import ErreurType  # noqa: E402
from nck.parseur import parser  # noqa: E402
from nck.verificateur import verifier as verifier_py  # noqa: E402


# ------------------------------------------------------------------- mode 1


def nb_cas() -> int:
    """Nombre de cas du corpus (une ligne `cas.push(` par cas dans fixtures.rs)."""
    fixtures = MOTEUR / "tests" / "cas_verificateur" / "fixtures.rs"
    if not fixtures.exists():
        return 0
    return sum(1 for ligne in fixtures.read_text(encoding="utf-8").splitlines()
               if ligne.strip().startswith("cas.push(CasFixture"))


def mode_fixtures(verbeux: bool) -> int:
    """Lance la suite de fixtures (AST générées + attendus du Python)."""
    commande = ["cargo", "test", "--test", SUITE_FIXTURES, "--", "--test-threads=4"]
    if verbeux:
        commande.append("--nocapture")
    print("→ " + " ".join(commande) + f"   (dans {MOTEUR})")
    resultat = subprocess.run(commande, cwd=MOTEUR, capture_output=True, text=True)
    if resultat.stdout:
        print(resultat.stdout.strip())
    if resultat.returncode != 0 and resultat.stderr:
        print(resultat.stderr.strip(), file=sys.stderr)
    if resultat.returncode == 0:
        print(f"PARITÉ OK — {nb_cas()} cas identiques (espèce, message, position)")
    return 0 if resultat.returncode == 0 else 1


# ------------------------------------------------------------------- mode 2


def fichiers_a_comparer(chemins: list[str]) -> list[Path]:
    """Fichiers `.nck` par défaut : exemples + corpus du vérificateur."""
    if chemins:
        return [Path(c) for c in chemins]
    fichiers = sorted((RACINE / "exemples").rglob("*.nck"))
    fichiers = [f for f in fichiers if "gui" not in f.parts]
    fichiers += sorted((MOTEUR / "tests" / "cas_verificateur").rglob("*.nck"))
    return fichiers


def attendu_py(chemin: Path):
    """Ce que le moteur Python produit pour `chemin` (JSON, format du binaire)."""
    source = chemin.read_text(encoding="utf-8")
    try:
        prog = parser(source, str(chemin))
    except Exception as exc:  # noqa: BLE001  (ErreurSyntaxe et cousins)
        return {
            "espece": type(exc).__name__,
            "message": str(exc),
            "ligne": getattr(exc, "ligne", 0),
            "colonne": getattr(exc, "colonne", 0),
        }
    try:
        verifier_py(prog, str(chemin))
    except ErreurType as exc:
        return {
            "espece": "ErreurType",
            "message": exc.message,
            "ligne": exc.ligne,
            "colonne": exc.colonne,
        }
    except Exception as exc:  # noqa: BLE001
        return {"espece": type(exc).__name__, "message": str(exc), "ligne": 0, "colonne": 0}
    return {"espece": None, "message": None, "ligne": 0, "colonne": 0}


def mode_sources(chemins: list[str]) -> int:
    if not BIN.exists():
        print(
            "MODE SOURCES INDISPONIBLE : le binaire `nck-verif` n'existe pas.\n"
            f"Attendu : {BIN}\n"
            "Il arrive avec le paquet P1 (parseur) — voir `moteur/PLAN.md`. En attendant,\n"
            f"le mode `fixtures` (défaut) vérifie déjà le vérificateur sur {nb_cas()} AST.",
            file=sys.stderr,
        )
        return 2

    divergences = 0
    total = 0
    for chemin in fichiers_a_comparer(chemins):
        total += 1
        attendu = attendu_py(chemin)
        obtention = subprocess.run(
            [str(BIN), str(chemin)], capture_output=True, text=True, check=False
        )
        if obtention.returncode != 0:
            print(f"✗ {chemin.name} : le binaire Rust a échoué ({obtention.stderr.strip()})")
            divergences += 1
            continue
        try:
            obtenu = json.loads(obtention.stdout)
        except json.JSONDecodeError as exc:
            print(f"✗ {chemin.name} : sortie JSON illisible ({exc})")
            divergences += 1
            continue
        for cle in ("espece", "message", "ligne", "colonne"):
            if obtenu.get(cle) != attendu[cle]:
                print(f"✗ {chemin.name} : {cle}")
                print(f"    Python : {attendu[cle]!r}")
                print(f"    Rust   : {obtenu.get(cle)!r}")
                divergences += 1
                break
    if divergences:
        print(f"\n{divergences} divergence(s) sur {total} fichier(s)")
        return 1
    print(f"PARITÉ OK — {total}/{total} fichiers identiques (espèce, message, position)")
    return 0


# --------------------------------------------------------------------- CLI


def main() -> int:
    analyseur = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    analyseur.add_argument("fichiers", nargs="*", help="fichiers .nck (mode --sources)")
    analyseur.add_argument(
        "--sources",
        action="store_true",
        help="comparaison bout-en-bout via le binaire `nck-verif` (nécessite P1)",
    )
    analyseur.add_argument("--verbeux", action="store_true", help="détail des cas")
    options = analyseur.parse_args()

    if options.sources:
        return mode_sources(options.fichiers)
    if options.fichiers:
        print(
            "les fichiers donnés ne s'utilisent qu'avec --sources "
            "(le mode fixtures compares des AST déjà générées)",
            file=sys.stderr,
        )
        return 2
    return mode_fixtures(options.verbeux)


if __name__ == "__main__":
    raise SystemExit(main())
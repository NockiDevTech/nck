#!/usr/bin/env python3
"""Compare `verifier_programme` (Python) et `nck-verif` (Rust) programme par programme.

`outils/parity_verificateur.py` couvre le vérificateur dans son ensemble (1 498 cas
générés depuis des AST). Cet outil complète par une comparaison **bout en bout** :
les deux moteurs reçoivent le même AST, mais le Rust passe par le décodeur JSON de
`src/bin/nck-verif.rs`. C'est le seul chemin qui valide ce décodeur, donc le seul
capable de révéler un écart de conversion (un champ oublié, une position perdue).

    python3 outils/parite_nck_verif.py                 # corpus : exemples/ + cas/
    python3 outils/parite_nck_verif.py fichier.nck     # un seul programme

Codes de retour : 0 = parité, 1 = divergence, 2 = binaire absent, 3 = forme hors de
la portée de `nck-verif` (comptée séparément, jamais un échec).
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1]
if str(RACINE) not in sys.path:
    sys.path.insert(0, str(RACINE))

sys.path.insert(0, str(RACINE / "outils"))
from arbre_vers_json import HorsPortee, arbre_vers_json, parse  # noqa: E402

BINAIRES = [
    RACINE / "moteur/target/debug/nck-verif",
    RACINE / "moteur/nck-moteur/target/debug/nck-verif",
]


# ------------------------------------------------------------------------- verdicts
def verdict_python(prog, fichier: str) -> dict:
    """Verdict du vérificateur Python, au format de `nck-verif`."""
    from nck.erreurs import ErreurNck
    from nck.verificateur import verifier

    try:
        verifier(prog, fichier)
    except ErreurNck as exc:
        return {"ok": False, "type": type(exc).__name__, "message": exc.message,
                "l": exc.ligne, "c": exc.colonne, "f": exc.fichier}
    return {"ok": True}


def verdict_rust(binaire: Path, prog, fichier: str) -> dict:
    """Verdict de `nck-verif`, qui reçoit l'AST en JSON sur son entrée standard."""
    texte = json.dumps(arbre_vers_json(prog, fichier), ensure_ascii=False)
    proc = subprocess.run([str(binaire)], input=texte, capture_output=True, text=True)
    if not proc.stdout.strip():
        raise RuntimeError(f"nck-verif n'a rien rendu : {proc.stderr.strip()[:200]}")
    sortie = json.loads(proc.stdout)
    if sortie.get("ok"):
        return {"ok": True}
    if "type" not in sortie:
        # Réponse du décodeur lui-même (« nœud non pris en charge », champ manquant…) :
        # ce n'est pas une divergence de vérification, mais d'abord un écart à signaler.
        return {"ok": False, "type": "<décodeur>", "message": sortie.get("erreur", "?"),
                "l": 0, "c": 0, "f": ""}
    return {"ok": False, "type": sortie["type"], "message": sortie["message"],
            "l": sortie["l"], "c": sortie["c"], "f": sortie.get("f", "")}


def meme_chose(python: dict, rust: dict) -> bool:
    """Comparaison stricte : espèce, message, ligne, colonne, fichier."""
    if python.get("ok") != rust.get("ok"):
        return False
    if python.get("ok"):
        return True
    return all(python.get(cle) == rust.get(cle) for cle in ("type", "message", "l", "c", "f"))


# -------------------------------------------------------------------------- corpus
def corpus() -> list[Path]:
    chemins = sorted((RACINE / "exemples").glob("*.nck"))
    cas = RACINE / "moteur/nck-moteur/tests/cas_verificateur/cas"
    if cas.is_dir():
        chemins += sorted(cas.rglob("*.nck"))
    return chemins


def main(argv=None) -> int:
    analyseur = argparse.ArgumentParser(
        description="Parité bout en bout : vérificateur Python contre nck-verif (Rust).")
    analyseur.add_argument("fichiers", nargs="*", help="programmes .nck (défaut : le corpus)")
    options = analyseur.parse_args(argv)

    binaire = next((b for b in BINAIRES if b.exists()), None)
    if binaire is None:
        sys.stderr.write(
            "nck-verif est introuvable. Compilez-le d'abord :\n"
            "    cd moteur && cargo build --bin nck-verif\n")
        return 2

    fichiers = [Path(f) for f in options.fichiers] if options.fichiers else corpus()
    if not fichiers:
        sys.stderr.write("aucun programme trouvé.\n")
        return 2

    identiques = divergences = hors_portee = 0
    for chemin in fichiers:
        fichier = str(chemin)
        try:
            prog = parse(fichier)
            python = verdict_python(prog, fichier)
            rust = verdict_rust(binaire, prog, fichier)
        except HorsPortee as exc:
            hors_portee += 1
            print(f"  · ignoré ({exc}) : {fichier}")
            continue
        if meme_chose(python, rust):
            identiques += 1
            continue
        divergences += 1
        print(f"  DIVERGENCE {fichier}")
        print(f"    Python : {json.dumps(python, ensure_ascii=False)}")
        print(f"    Rust   : {json.dumps(rust, ensure_ascii=False)}")

    print(f"{identiques} programmes identiques, {divergences} divergence(s), "
          f"{hors_portee} hors de la portée de nck-verif "
          f"(formes que son décodeur ne connaît pas encore).")
    return 1 if divergences else 0


if __name__ == "__main__":
    sys.exit(main())
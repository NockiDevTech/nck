#!/usr/bin/env python3
"""Parité du serveur d'analyse (P6 : `nck/serveur.py` → `src/serveur.rs`).

Le protocole est « une requête JSON par ligne sur stdin, une réponse JSON par
ligne sur stdout ». Ce banc envoie **le même flux** aux deux serveurs
(`python -m nck serveur` et le binaire `nck serveur`) et compare les réponses
ligne à ligne, champ par champ.

Sont comparés : `id`, `resultat` en entier (diagnostics, items, survol,
signature, définition), `erreur`. Le champ `trace` est **exclu** : le Python y
met la pile CPython (`traceback.format_exc()`), le Rust une pile symbolique
réduite — même rôle, textes différents par nature (`src/serveur.rs`).

Le flux couvre aussi le cache : deux requêtes sur le même fichier, dont une
après changement de texte et une après `fermer`, doivent se comporter pareil.
Les lignes vides et le JSON invalide ne produisent aucune réponse dans les
deux moteurs.

Usage :
    python3 outils/parity_serveur.py           # construit si besoin, compare
    python3 outils/parity_serveur.py --verbeux # détail requête par requête
"""

from __future__ import annotations

import json
import os
import subprocess
import sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOTEUR = os.path.join(RACINE, "moteur")
BIN = os.path.join(MOTEUR, "target", "debug", "nck")

SOURCE = "\n".join(
    [
        "classe Point:",
        "    x: entier",
        "    y: entier",
        "",
        "    fonction norme() -> reel:",
        "        retourner 0.0",
        "    fin",
        "fin",
        "",
        "fonction doubler(n: entier) -> entier:",
        "    retourner n * 2",
        "fin",
        "",
        "variable p: Point = Point(3, 4)",
        "variable total: entier = doubler(p.x)",
        "ecrire(total)",
    ]
)

# Le fichier en cours de frappe : parenthèse ouverte à la ligne 2.
INCOMPLET = "\n".join(
    [
        "fonction carre(x: entier) -> entier:",
        "    retourner carre(",
    ]
)


def requete(id_, methode, fichier="t.nck", **autres):
    return {"id": id_, "methode": methode, "fichier": fichier, **autres}


FLUX = [
    # Programme complet : tout le cycle d'analyse.
    requete(1, "analyser", texte=SOURCE),
    requete(2, "completer", ligne=15, colonne=16),
    requete(3, "survoler", ligne=14, colonne=11),
    requete(4, "definition", ligne=16, colonne=20),
    requete(5, "signature", ligne=16, colonne=18),
    # Le cache : même fichier, texte inchangé puis modifié.
    requete(6, "survoler", ligne=15, colonne=10),
    requete(7, "analyser", texte=SOURCE + "\nvariable z: texte = \"x\""),
    requete(8, "definition", ligne=17, colonne=11),
    # Fichier en cours de frappe : analyse tolérante au curseur.
    requete(9, "analyser", fichier="b.nck", texte=INCOMPLET),
    requete(10, "survoler", fichier="b.nck", ligne=2, colonne=15),
    requete(11, "completer", fichier="b.nck", ligne=2, colonne=22),
    # Fichier jamais vu (le serveur part d'un texte vide).
    requete(12, "analyser", fichier="inconnu.nck"),
    # Fermer puis redemander : cache vidé.
    requete(13, "fermer"),
    requete(14, "analyser"),
    # Erreurs : méthode inconnue, requête sans méthode.
    requete(15, "zzz"),
    {"id": 16},
]

ENTREE = "\n".join(json.dumps(r, ensure_ascii=False) for r in FLUX)
# Lignes que les deux serveurs doivent ignorer sans répondre.
ENTREE += "\n\n   \n{pas du json\n"


def comparer_reponses(attendues: list, obtenues: list, verbeux: bool) -> int:
    """Rend le nombre d'écarts."""
    ecarts = 0
    if len(attendues) != len(obtenues):
        print(
            f"ÉCART  nombre de réponses : Python {len(attendues)}, Rust {len(obtenues)}",
            file=sys.stderr,
        )
        ecarts += 1
    for k, (a, b) in enumerate(zip(attendues, obtenues)):
        if a == b:
            if verbeux:
                print(f"OK    réponse {k + 1} (id {a.get('id')})")
            continue
        ecarts += 1
        print(f"ÉCART  réponse {k + 1} (id {a.get('id')})", file=sys.stderr)
        for cle in sorted(set(a) | set(b)):
            if a.get(cle) != b.get(cle):
                print(
                    f"    {cle} :\n      Python {json.dumps(a.get(cle), ensure_ascii=False)[:400]}"
                    f"\n      Rust   {json.dumps(b.get(cle), ensure_ascii=False)[:400]}",
                    file=sys.stderr,
                )
    return ecarts


def jouer(commande: list, env: dict) -> list:
    resultat = subprocess.run(
        commande, input=ENTREE.encode("utf-8"), capture_output=True, cwd=RACINE, env=env
    )
    sortie = resultat.stdout.decode("utf-8", "replace")
    reponses = []
    for ligne in sortie.split("\n"):
        if not ligne.strip():
            continue
        reponse = json.loads(ligne)
        # `trace` : pile CPython côté Python, message symbolique côté Rust.
        reponse.pop("trace", None)
        reponses.append(reponse)
    return reponses


def main(argv: list) -> int:
    verbeux = "--verbeux" in argv
    env = dict(os.environ)
    env["PYTHONPATH"] = RACINE
    if not os.path.exists(BIN) or "--construire" in argv:
        construction = subprocess.run(["cargo", "build", "--bin", "nck"], cwd=MOTEUR, env=env)
        if construction.returncode != 0:
            print("construction du binaire impossible", file=sys.stderr)
            return 1
    python = jouer([sys.executable, "-m", "nck", "serveur"], env)
    rust = jouer([BIN, "serveur"], env)
    ecarts = comparer_reponses(python, rust, verbeux)
    if ecarts:
        print(f"PARITÉ SERVEUR : ÉCHEC ({ecarts} écart(s))", file=sys.stderr)
        return 1
    print(f"PARITÉ SERVEUR OK — {len(FLUX)} requêtes, réponses identiques")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

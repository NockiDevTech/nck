#!/bin/bash
# Démonstration de bout en bout du gestionnaire de paquets NCK — paquet P5.
#
# Le registre public n'existant pas encore, la démo fabrique son propre index
# local : deux paquets, `maths` (deux versions) et `utils` qui dépend de
# `maths`. Tout se passe dans un dossier temporaire, hors du dépôt.
#
#   ./exemples/paquets/demo.sh            # avec le binaire Rust
#   ./exemples/paquets/demo.sh --python   # avec le moteur Python de référence
#
# Les deux doivent produire exactement la même sortie.

set -euo pipefail

RACINE="$(cd "$(dirname "$0")/../.." && pwd)"
if [ "${1:-}" = "--python" ]; then
    NCK=(python3 -m nck)
    export PYTHONPATH="$RACINE"
else
    BINAIRE="$RACINE/moteur/target/debug/nck"
    if [ ! -x "$BINAIRE" ]; then
        echo "le binaire manque : cd moteur && cargo build --bin nck" >&2
        exit 1
    fi
    NCK=("$BINAIRE")
fi

TRAVAIL="$(mktemp -d)"
trap 'rm -rf "$TRAVAIL"' EXIT
cd "$TRAVAIL"

echo "== On fabrique un index local (deux paquets, une dépendance) =="
python3 - "$TRAVAIL" <<'PY'
import hashlib, json, os, sys, zipfile

racine = sys.argv[1]

def paquet(nom, version, dependances, texte=None):
    manifeste = {"nom": nom, "version": version, "description": "",
                 "point_entree": "module.nck", "dependances": dependances}
    chemin = os.path.join(racine, f"{nom}-{version}.zip")
    with zipfile.ZipFile(chemin, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("paquet.json",
                         json.dumps(manifeste, ensure_ascii=False, indent=2) + "\n")
        archive.writestr("module.nck", texte or f"// {nom} {version}\n")
    with open(chemin, "rb") as flux:
        return hashlib.sha256(flux.read()).hexdigest()

maths_12 = paquet("maths", "1.2.0", {}, "fonction carre(n: entier) -> entier:\n    retourner n * n\nfin\n")
maths_13 = paquet("maths", "1.3.0", {}, "fonction carre(n: entier) -> entier:\n    retourner n * n\nfin\n")
utils = paquet("utils", "0.1.0", {"maths": "^1.2"}, "// utils\n")
index = {
    "maths": {"versions": {
        "1.2.0": {"url": "maths-1.2.0.zip", "sha256": maths_12},
        "1.3.0": {"url": "maths-1.3.0.zip", "sha256": maths_13},
    }},
    "utils": {"versions": {
        "0.1.0": {"url": "utils-0.1.0.zip", "sha256": utils},
    }},
}
with open(os.path.join(racine, "index.json"), "w", encoding="utf-8") as flux:
    json.dump(index, flux, indent=2)
PY

echo
echo "== nck init --nom demo =="
mkdir projet && cd projet
"${NCK[@]}" init --nom demo
mkdir -p nck_modules

echo
echo "== nck installer utils (tire maths@^1.2) =="
"${NCK[@]}" installer utils --index ../index.json

echo
echo "== nck paquets =="
"${NCK[@]}" paquets

echo
echo "== le programme importe le paquet =="
cat > programme.nck <<'NCK'
importer "maths" comme maths

ecrire(maths.carre(7))
NCK
"${NCK[@]}" programme.nck

echo
echo "== contenu du verrou =="
cat paquet.verrou.json

echo
echo "== nck desinstaller utils (maths est élagué) =="
"${NCK[@]}" desinstaller utils --index ../index.json
"${NCK[@]}" paquets

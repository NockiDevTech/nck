"""Test fonctionnel de la distribution, sans réseau et hors du dépôt.

    python installateur/verifier_autonome.py dist/nck/nck

Les fixtures elles-mêmes sont préparées par l'exécutable fourni (`nck
paquet-preparer`) : le test exige donc que la distribution suffise à fabriquer et
installer une bibliothèque, sans PYTHONPATH/PYTHONHOME ni Python dans le PATH.
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

class ErreurValidation(Exception):
    pass


def preparer(commande: list[str], env: dict, dossier: Path, sortie: Path) -> tuple[Path, Path]:
    """Prépare une bibliothèque avec l'exécutable testé, pas avec le dépôt.

    C'est lui qui écrira les archives que `nck installer` devra ensuite
    accepter : si `paquet-preparer` manquait ou divergeait, le test échouerait
    ici plutôt que de masquer le défaut avec du code Python.
    """
    resultat = subprocess.run([*commande, 'paquet-preparer', str(dossier), '--sortie', str(sortie)],
                              env=env, capture_output=True, text=True, encoding='utf-8', timeout=60)
    if resultat.returncode != 0:
        raise ErreurValidation(f"paquet-preparer a échoué (code {resultat.returncode})\n"
                               f"{resultat.stdout}{resultat.stderr}")
    manifeste = json.loads((dossier / 'paquet.json').read_text(encoding='utf-8'))
    nom = f"{manifeste['nom']}-{manifeste['version']}.zip"
    return sortie / nom, sortie / 'index.json'


def verifier(commande: list[str], distribution: Path, autonome: bool = True) -> None:
    exemple = distribution / 'exemples/paquets/maths-plus'
    if not (exemple / 'paquet.json').is_file():
        raise ErreurValidation(f"exemple de paquet manquant dans la distribution : {exemple}")
    env = os.environ.copy()
    env.pop('PYTHONPATH', None)
    env.pop('PYTHONHOME', None)
    if autonome:
        # Le **PATH** est réduit au dossier de l'exécutable pour prouver qu'aucun
        # Python n'est utilisé. Sous Windows, cela se paie : `%SystemRoot%\system32`
        # disparaît aussi, or PowerShell, `cmd` et les DLL système y vivent. Le
        # processus enfant n'en a pas besoin (chemin absolu + DLL voisines),
        # mais on garde le dossier système pour que la machine reste saine.
        if os.name == 'nt':
            systeme = os.environ.get('SystemRoot', r'C:\Windows')
            env['PATH'] = os.pathsep.join([str(Path(commande[0]).parent),
                                           os.path.join(systeme, 'system32')])
        else:
            env['PATH'] = str(Path(commande[0]).parent)
    env['PYTHONUTF8'] = '1'
    env['PYTHONIOENCODING'] = 'utf-8'

    # `TemporaryDirectory` lit `TMPDIR`/`TEMP`/`TMP` : sous Windows, un `TEMP`
    # absent fait echouer la creation. On fixe donc la racine explicitement.
    with tempfile.TemporaryDirectory(prefix='nck-validation-',
                                      dir=os.environ.get('RUNNER_TEMP') or None) as temp:
        racine = Path(temp)
        registre = racine / 'registre local espaces'
        archive, index = preparer(commande, env, exemple, registre)
        projet = racine / 'projet avec espaces'
        projet.mkdir()
        env['NCK_INDEX'] = str(index)

        def lancer(*args, attendu=0, sortie=None):
            resultat = subprocess.run([*commande, *args], cwd=projet, env=env,
                                      capture_output=True, text=True, encoding='utf-8', timeout=60)
            if resultat.returncode != attendu or (sortie is not None and sortie not in resultat.stdout):
                raise ErreurValidation(
                    f"échec de {' '.join(args)} (code {resultat.returncode}, attendu {attendu})\n"
                    f"{resultat.stdout}{resultat.stderr}")
            return resultat

        print('ETAPE --version', flush=True)
        lancer('--version', sortie='nck ')
        print('ETAPE info', flush=True)
        info = lancer('info')
        if autonome and 'Autonome (sans Python installé) : oui' not in info.stdout:
            raise ErreurValidation('le programme testé ne se déclare pas autonome')
        print('ETAPE init', flush=True)
        lancer('init', '--nom', 'essai-autonome')
        # Une dépendance transitive vérifie aussi la résolution dans le binaire.
        lib = racine / 'lib-haut'
        lib.mkdir()
        (lib / 'paquet.json').write_text(json.dumps({
            'nom': 'calculs', 'version': '1.0.0', 'point_entree': 'module.nck',
            'dependances': {'maths-plus': '^1.0'},
        }), encoding='utf-8')
        (lib / 'module.nck').write_text(
            'depuis "maths-plus" importer carre, cube\n'
            'fonction resultat() -> entier: retourner carre(5) + cube(3)\n', encoding='utf-8')
        print('ETAPE preparer-lib', flush=True)
        preparer(commande, env, lib, registre)
        print('ETAPE installer', flush=True)
        lancer('installer', 'calculs')
        lancer('paquets', sortie='maths-plus@1.0.0 (transitive)')
        programme = projet / 'module.nck'
        programme.write_text('importer "calculs"\necrire(calculs.resultat())\n', encoding='utf-8')
        lancer('verifier', str(programme), sortie='aucune erreur')
        lancer(str(programme), sortie='52\n')
        verrou = (projet / 'paquet.verrou.json').read_bytes()
        shutil.rmtree(projet / 'nck_modules')
        index.unlink()  # La réinstallation doit fonctionner sans consulter l'index.
        lancer('installer')
        if (projet / 'paquet.verrou.json').read_bytes() != verrou:
            raise ErreurValidation('le verrou a changé pendant la réinstallation')
        lancer(str(programme), sortie='52\n')
        archive.write_bytes(b'archive alteree')
        erreur = lancer('installer', attendu=1)
        if 'SHA-256 incorrect' not in erreur.stderr:
            raise ErreurValidation(f"archive corrompue non détectée : {erreur.stderr}")
        if (projet / 'paquet.verrou.json').read_bytes() != verrou:
            raise ErreurValidation('une installation échouée a modifié le verrou')
        lancer(str(programme), sortie='52\n')
        lancer('desinstaller', 'calculs')
        lancer('paquets', sortie='Aucun paquet installé.')
    print('Validation réussie : exécution, dépendances transitives, verrou, SHA-256 et désinstallation.')


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('executable', type=Path)
    args = ap.parse_args(argv)
    executable = args.executable.resolve()
    try:
        if not executable.is_file():
            raise ErreurValidation(f'exécutable introuvable : {executable}')
        verifier([str(executable)], executable.parent)
    except (ErreurValidation, OSError, subprocess.TimeoutExpired) as exc:
        print(f'Erreur de validation : {exc}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())

//! Sorties du moteur **Python de référence**, figées par
//! `python3 `outils/parity_cli.py` (supprimé en P8) --generer` — ne pas éditer à la main.
//!
//! Soumises au binaire `nck` par `tests/port_cli.rs`. Les valeurs qui
//! dépendent de la machine (chemin de l'installation, lignes de `info`)
//! sont déjà remplacées par leur gabarit, comme dans `parity_cli.py`.

/// Un cas de la ligne de commande.
pub struct Cas {
    pub nom: &'static str,
    pub argv: &'static [&'static str],
    pub entree: &'static str,
    pub stdout: &'static str,
    pub stderr: &'static str,
    pub code: i64,
}

/// Les cas, dans l'ordre de ``outils/parity_cli.py` (supprimé en P8)`.
pub const CAS: &[Cas] = &[
    Cas {
        nom: r#"aide-generale"#,
        argv: &[r#"--help"#],
        entree: r#""#,
        stdout: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...

NCK — langage de programmation simple, typé et en français.

positional arguments:
  {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
    executer            exécute un fichier .nck (commande par défaut)
    verifier            vérifie la syntaxe et les types sans exécuter
    repl                mode interactif
    serveur             serveur d'analyse pour les éditeurs (autocomplétion,
                        survol, erreurs)
    info                affiche la version et l'emplacement de NCK
    init                crée un projet NCK (paquet.json)
    installer           installe un paquet ou les dépendances du projet
    desinstaller        retire une dépendance directe et les paquets
                        inutilisés
    paquets             liste les dépendances installées

options:
  -h, --help            show this help message and exit
  --version             show program's version number and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-courte"#,
        argv: &[r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...

NCK — langage de programmation simple, typé et en français.

positional arguments:
  {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
    executer            exécute un fichier .nck (commande par défaut)
    verifier            vérifie la syntaxe et les types sans exécuter
    repl                mode interactif
    serveur             serveur d'analyse pour les éditeurs (autocomplétion,
                        survol, erreurs)
    info                affiche la version et l'emplacement de NCK
    init                crée un projet NCK (paquet.json)
    installer           installe un paquet ou les dépendances du projet
    desinstaller        retire une dépendance directe et les paquets
                        inutilisés
    paquets             liste les dépendances installées

options:
  -h, --help            show this help message and exit
  --version             show program's version number and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"version"#,
        argv: &[r#"--version"#],
        entree: r#""#,
        stdout: r#"nck 0.13.0
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-executer"#,
        argv: &[r#"executer"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck executer [-h] fichier ...

positional arguments:
  fichier
  arguments   arguments passés au programme (arguments())

options:
  -h, --help  show this help message and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-verifier"#,
        argv: &[r#"verifier"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck verifier [-h] fichier

positional arguments:
  fichier

options:
  -h, --help  show this help message and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-repl"#,
        argv: &[r#"repl"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck repl [-h]

options:
  -h, --help  show this help message and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-serveur"#,
        argv: &[r#"serveur"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck serveur [-h]

options:
  -h, --help  show this help message and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-info"#,
        argv: &[r#"info"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck info [-h]

options:
  -h, --help  show this help message and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-init"#,
        argv: &[r#"init"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck init [-h] [--nom NOM]

options:
  -h, --help  show this help message and exit
  --nom NOM   nom du projet (exemple : maths-plus)
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-installer"#,
        argv: &[r#"installer"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck installer [-h] [--index INDEX] [paquet]

positional arguments:
  paquet         nom ou nom@version (exemple : maths-plus@^1.2)

options:
  -h, --help     show this help message and exit
  --index INDEX  URL HTTPS ou chemin d'un index JSON local
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-desinstaller"#,
        argv: &[r#"desinstaller"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck desinstaller [-h] [--index INDEX] paquet

positional arguments:
  paquet

options:
  -h, --help     show this help message and exit
  --index INDEX  URL HTTPS ou chemin d'un index JSON local
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"aide-paquets"#,
        argv: &[r#"paquets"#, r#"-h"#],
        entree: r#""#,
        stdout: r#"usage: nck paquets [-h]

options:
  -h, --help  show this help message and exit
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"executer-sans-fichier"#,
        argv: &[r#"executer"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck executer [-h] fichier ...
nck executer: error: the following arguments are required: fichier, arguments
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-sans-fichier"#,
        argv: &[r#"verifier"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck verifier [-h] fichier
nck verifier: error: the following arguments are required: fichier
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-trop-arguments"#,
        argv: &[r#"verifier"#, r#"a"#, r#"b"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...
nck: error: unrecognized arguments: b
"#,
        code: 2,
    },
    Cas {
        nom: r#"paquets-trop-arguments"#,
        argv: &[r#"paquets"#, r#"extra"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...
nck: error: unrecognized arguments: extra
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-option-inconnue"#,
        argv: &[r#"executer"#, r#"--inconnu"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck executer [-h] fichier ...
nck executer: error: the following arguments are required: fichier, arguments
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-option-inconnue"#,
        argv: &[r#"verifier"#, r#"--inconnu"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck verifier [-h] fichier
nck verifier: error: the following arguments are required: fichier
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-argument-en-trop"#,
        argv: &[r#"verifier"#, r#"a"#, r#"--inconnu"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...
nck: error: unrecognized arguments: --inconnu
"#,
        code: 2,
    },
    Cas {
        nom: r#"repl-argument-en-trop"#,
        argv: &[r#"repl"#, r#"extra"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...
nck: error: unrecognized arguments: extra
"#,
        code: 2,
    },
    Cas {
        nom: r#"info-argument-en-trop"#,
        argv: &[r#"info"#, r#"extra"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...
nck: error: unrecognized arguments: extra
"#,
        code: 2,
    },
    Cas {
        nom: r#"init-argument-en-trop"#,
        argv: &[r#"init"#, r#"extra"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...
nck: error: unrecognized arguments: extra
"#,
        code: 2,
    },
    Cas {
        nom: r#"init-nom-sans-valeur"#,
        argv: &[r#"init"#, r#"--nom"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck init [-h] [--nom NOM]
nck init: error: argument --nom: expected one argument
"#,
        code: 2,
    },
    Cas {
        nom: r#"installer-index-sans-valeur"#,
        argv: &[r#"installer"#, r#"--index"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck installer [-h] [--index INDEX] [paquet]
nck installer: error: argument --index: expected one argument
"#,
        code: 2,
    },
    Cas {
        nom: r#"desinstaller-sans-paquet"#,
        argv: &[r#"desinstaller"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck desinstaller [-h] [--index INDEX] paquet
nck desinstaller: error: the following arguments are required: paquet
"#,
        code: 2,
    },
    Cas {
        nom: r#"option-generale-inconnue"#,
        argv: &[r#"-x"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"usage: nck executer [-h] fichier ...
nck executer: error: the following arguments are required: fichier, arguments
"#,
        code: 2,
    },
    Cas {
        nom: r#"version-puis-reste"#,
        argv: &[r#"--version"#, r#"extra"#],
        entree: r#""#,
        stdout: r#"nck 0.13.0
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"fichier-introuvable"#,
        argv: &[r#"fichier_inexistant.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : fichier_inexistant.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"mauvaise-extension"#,
        argv: &[r#"README.md"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : le fichier doit avoir l'extension .nck (reçu : README.md)
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-mauvaise-extension"#,
        argv: &[r#"verifier"#, r#"README.md"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : le fichier doit avoir l'extension .nck (reçu : README.md)
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-bonjour"#,
        argv: &[r#"bonjour.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : bonjour.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-bonjour"#,
        argv: &[r#"verifier"#, r#"bonjour.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : bonjour.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-boucles"#,
        argv: &[r#"boucles.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : boucles.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-boucles"#,
        argv: &[r#"verifier"#, r#"boucles.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : boucles.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-classes"#,
        argv: &[r#"classes.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : classes.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-classes"#,
        argv: &[r#"verifier"#, r#"classes.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : classes.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-confort"#,
        argv: &[r#"confort.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : confort.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-confort"#,
        argv: &[r#"verifier"#, r#"confort.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : confort.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-confort2"#,
        argv: &[r#"confort2.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : confort2.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-confort2"#,
        argv: &[r#"verifier"#, r#"confort2.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : confort2.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-devine"#,
        argv: &[r#"devine.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : devine.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-devine"#,
        argv: &[r#"verifier"#, r#"devine.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : devine.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-dictionnaires"#,
        argv: &[r#"dictionnaires.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : dictionnaires.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-dictionnaires"#,
        argv: &[r#"verifier"#, r#"dictionnaires.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : dictionnaires.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-erreurs"#,
        argv: &[r#"erreurs.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : erreurs.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-erreurs"#,
        argv: &[r#"verifier"#, r#"erreurs.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : erreurs.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-essai"#,
        argv: &[r#"essai.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : essai.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-essai"#,
        argv: &[r#"verifier"#, r#"essai.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : essai.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-fonctions"#,
        argv: &[r#"fonctions.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : fonctions.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-fonctions"#,
        argv: &[r#"verifier"#, r#"fonctions.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : fonctions.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-fonctions_anonymes"#,
        argv: &[r#"fonctions_anonymes.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : fonctions_anonymes.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-fonctions_anonymes"#,
        argv: &[r#"verifier"#, r#"fonctions_anonymes.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : fonctions_anonymes.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-poo_avancee"#,
        argv: &[r#"poo_avancee.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : poo_avancee.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-poo_avancee"#,
        argv: &[r#"verifier"#, r#"poo_avancee.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : poo_avancee.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-stdlib"#,
        argv: &[r#"stdlib.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : stdlib.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-stdlib"#,
        argv: &[r#"verifier"#, r#"stdlib.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : stdlib.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-types"#,
        argv: &[r#"types.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : types.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"verifier-types"#,
        argv: &[r#"verifier"#, r#"types.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : types.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-avec-arguments"#,
        argv: &[r#"exemples/confort.nck"#, r#"42"#, r#"a"#, r#"b"#],
        entree: r#""#,
        stdout: r#"Bonjour Awa, tu auras 21 ans l'année prochaine.
Awa en majuscules : AWA ; accolades littérales : {ok}
Bonjour Ali!
Salut Ali!
Bonsoir Ali...
1 -> lundi
2 -> mardi
3 -> mercredi
4 -> jeudi
5 -> vendredi
6 -> week-end
7 -> week-end
Commandes : aide, quitter
1. mangue
2. banane
3. papaye
mangue : 12 en stock
banane : rupture de stock
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"executer-module"#,
        argv: &[r#"exemples/modules/principal.nck"#],
        entree: r#""#,
        stdout: r#"aire d'un cercle de rayon 2 : 12.57
3.141592653589793 9
Awa (20 ans)
Ali (30 ans)
âge moyen : 25.0
erreur du module : moyenne d'une liste vide
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"verifier-programme-invalide"#,
        argv: &[r#"verifier"#, r#"tests/cas_execution/programmes/erreur_type.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : tests/cas_execution/programmes/erreur_type.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"executer-programme-en-erreur"#,
        argv: &[r#"tests/cas_execution/programmes/erreur_non_attrapee.nck"#],
        entree: r#""#,
        stdout: r#""#,
        stderr: r#"Erreur : fichier introuvable : tests/cas_execution/programmes/erreur_non_attrapee.nck
"#,
        code: 2,
    },
    Cas {
        nom: r#"repl-expression"#,
        argv: &[r#"repl"#],
        entree: r#"variable x = 21
x * 2
x
-x
x / 4
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> 42
nck> 21
nck> -21
nck> 5.25
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-instruction-sans-valeur"#,
        argv: &[r#"repl"#],
        entree: r#"ecrire("a")
variable y = 2
y
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> a
nck> nck> 2
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-bloc-pour"#,
        argv: &[r#"repl"#],
        entree: r#"pour i dans 2:
    ecrire(i)
fin
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> ... ... 0
1
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-bloc-si"#,
        argv: &[r#"repl"#],
        entree: r#"si vrai:
    ecrire("oui")
sinon:
    ecrire("non")
fin
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> ... ... ... ... oui
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-fonction"#,
        argv: &[r#"repl"#],
        entree: r#"fonction f(n: entier) -> entier:
    retourner n * 2
fin
f(21)
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> ... ... nck> 42
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-classe"#,
        argv: &[r#"repl"#],
        entree: r#"classe P:
    nom: texte
fin
variable p = P("Awa")
ecrire(p)
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> ... ... nck> nck> P(nom="Awa")
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-liste"#,
        argv: &[r#"repl"#],
        entree: r#"variable l = [3, 1, 2]
trier(l)
longueur(l)
l
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> [1, 2, 3]
nck> 3
nck> [3, 1, 2]
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-dico"#,
        argv: &[r#"repl"#],
        entree: r#"variable d = {"a": 1}
d["b"] = 2
d
cles(d)
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> nck> {"a": 1, "b": 2}
nck> ["a", "b"]
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-erreur-type"#,
        argv: &[r#"repl"#],
        entree: r#"x = 1
x = "texte"
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> nck> 
"#,
        stderr: r#"Erreur de type : variable 'x' inconnue
  --> <repl>:1:1
   |
  1| x = 1
   | ^
Erreur de type : variable 'x' inconnue
  --> <repl>:1:1
   |
  1| x = "texte"
   | ^
"#,
        code: 0,
    },
    Cas {
        nom: r#"repl-erreur-execution"#,
        argv: &[r#"repl"#],
        entree: r#"ecrire("a")
verifier(faux, "non")
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> a
nck> nck> 
"#,
        stderr: r#"Erreur d'exécution : non
  --> <repl>:1:9
   |
  1| verifier(faux, "non")
   |         ^
"#,
        code: 0,
    },
    Cas {
        nom: r#"repl-erreur-syntaxe"#,
        argv: &[r#"repl"#],
        entree: r#"pour i dans 2:
    ecrire(i)
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> ... ... 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-ligne-vide"#,
        argv: &[r#"repl"#],
        entree: r#"

   
1 + 1
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> nck> nck> 2
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-entier-illimite"#,
        argv: &[r#"repl"#],
        entree: r#"variable n = 10 ** 30
n * n
n // 1
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> nck> nck> 
"#,
        stderr: r#"Erreur de syntaxe : expression attendue, mais '*' trouvé
  --> <repl>:1:18
   |
  1| variable n = 10 ** 30
   |                  ^
Erreur de type : variable 'n' inconnue
  --> <repl>:1:1
   |
  1| n * n
   | ^
Erreur de type : variable 'n' inconnue
  --> <repl>:1:1
   |
  1| n // 1
   | ^
"#,
        code: 0,
    },
    Cas {
        nom: r#"repl-importer"#,
        argv: &[r#"repl"#],
        entree: r#"importer maths
cosinus(0)
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> nck> 
"#,
        stderr: r#"Erreur de syntaxe : chemin du fichier attendu entre guillemets après 'importer' (ex : importer "maths.nck"), mais 'maths' trouvé
  --> <repl>:1:10
   |
  1| importer maths
   |          ^
Erreur de type : variable 'cosinus' inconnue
  --> <repl>:1:1
   |
  1| cosinus(0)
   | ^
"#,
        code: 0,
    },
    Cas {
        nom: r#"repl-essayer"#,
        argv: &[r#"repl"#],
        entree: r#"essayer:
    lever Erreur("aïe")
attraper e:
    ecrire(e.message)
fin
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> ... ... ... ... aïe
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-quitter"#,
        argv: &[r#"repl"#],
        entree: r#"quitter()
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> "#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"repl-quitter-code"#,
        argv: &[r#"repl"#],
        entree: r#"quitter(5)
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> "#,
        stderr: r#""#,
        code: 5,
    },
    Cas {
        nom: r#"repl-variable-inconnue"#,
        argv: &[r#"repl"#],
        entree: r#"x
"#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> nck> 
"#,
        stderr: r#"Erreur de type : variable 'x' inconnue
  --> <repl>:1:1
   |
  1| x
   | ^
"#,
        code: 0,
    },
    Cas {
        nom: r#"repl-sans-entree"#,
        argv: &[r#"repl"#],
        entree: r#""#,
        stdout: r#"NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
    Cas {
        nom: r#"sans-argument"#,
        argv: &[],
        entree: r#""#,
        stdout: r#"  _   _  ____ _  __
 | \ | |/ ___| |/ /   NCK 0.13.0 — langage de programmation simple, typé et en français
 |  \| | |   | ' /    installé : <exe>
 | |\  | |___| . \    nck fichier.nck        exécuter un programme
 |_| \_|\____|_|\_\   nck verifier f.nck     vérifier sans exécuter
                      nck repl               mode interactif    |  nck --help : toutes les commandes

NCK 0.13.0 — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir.
nck> 
"#,
        stderr: r#""#,
        code: 0,
    },
];

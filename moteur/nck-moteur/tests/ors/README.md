# Ors de parité (figés en P8)

Ces fichiers sont les **références de comportement** du moteur, produites une
dernière fois par le moteur Python avant sa suppression (P8, `8a2725c`) :

| corpus | contenu | test consommateur |
|---|---|---|
| `doc/reference.json` | `NATIFS_DOC`, `MOTS_CLES_DOC`, `TYPES_DOC`, méthodes | `tests_documentation` |
| `analyse/reference.json` | 6 scènes, 31 requêtes, 58 enregistrements | `tests_analyse` |
| `archives/*.zip` | ZIP stocké et deflaté (3 méthodes de lecture) | `tests_zip` |
| `archives-piegees/` | ZIP que le moteur refuse (symlink, évasion…) | `tests_zip` |
| `execution.json` | sortie attendue des `.nck` exécutables | `tests_execution` |

`cargo test` les lit seul, sans Python : ils sont **versionnés**, contrairement à
l'époque où ils étaient régénérés dans `moteur/target/` (donc perdus à chaque
nettoyage). Ne pas les modifier à la main : un changement de comportement doit se
justifier par un test, pas par une référence réécrite.

Le générateur Python (`outils/figer_ors.py`) a disparu avec le moteur, comme
`outils/figer_tests_nck.py` pour `tests/cas_execution/` et le suivi d'avancement
dans [`moteur/PLAN.md`](../../PLAN.md). Les archives ZIP produites par
`nck paquet-preparer` restent, elles, **identiques octet pour octet** à celles de
l'ancien `outils/preparer_paquet.py`.

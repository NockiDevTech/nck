# decimal

Arithmétique **décimale exacte** en pur NCK, pour tout ce qui touche à l'argent.

Un `reel` NCK est un flottant : `0.1 + 0.2 == 0.3` est **faux**, et une facture
calculée avec des flottants finit par perdre des centimes. `decimal` stocke un
montant sous la forme `(unites, echelle)` — la valeur vaut `unites / 10^echelle`
— et `entier` étant un BigInt de taille illimitée, **aucun arrondi ne se produit
dans un calcul**.

```nck
depuis "decimal" importer Decimal

variable prix = Decimal.analyser("12 500")
variable ttc  = prix.pourcentage(Decimal.analyser("18")) + prix
ecrire(ttc.formater("FCFA"))        // 14 750,00 FCFA
```

## Installation

```bash
nck installer decimal --index /chemin/vers/index.json
```

Ou, pour un index publié :

```bash
nck paquet-preparer . --sortie ../registre --url-base https://exemple.org/nck
nck installer decimal --index https://exemple.org/nck/index.json
```

## API

### Construire

| Appel | Résultat |
|---|---|
| `Decimal.analyser("1 250,50")` | analyse un montant écrit à la française |
| `Decimal.centimes(1250)` | 12,50 (raccourci pour deux décimales) |
| `Decimal.depuis_unites(1250, 2)` | 12,50 |
| `Decimal(42)` | 42 |

`analyser` accepte les espaces (y compris fines et insécables), les symboles
monétaires (`€`, `$`, `£`, `FCFA`, `XOF`, `CFA`), la virgule ou le point comme
séparateur décimal, et les séparateurs de milliers.

!!! warning "Règle des séparateurs — et une ambiguïté assumée"
    - **Une virgule seule est toujours décimale** : `"1,50"` vaut 1,5.
    - Un **point suivi de trois chiffres**, après un préfixe de 1 à 3 chiffres,
      sépare les milliers : `"1.250"` vaut **1 250**.
    - Exception : `"0.125"` est décimal (un zéro seul devant le point).

    Conséquence assumée : `"2.000"` vaut **2 000**, pas 2. C'est
    irréversiblement ambigu avec un montant à trois décimales ; **pour trois
    décimales, écrivez une virgule** : `"2,000"` vaut 2.

### Calculer

Opérateurs surchargés : `+`, `-`, `*`, `/`, `==`, `!=`, `<`, `>`, `<=`, `>=`.
Il n'y a **pas** de `-` unaire (limite du langage) : utilisez `.oppose()`.

| Méthode | Effet |
|---|---|
| `plus` / `moins` / `fois` | arithmétique exacte |
| `divise(autre)` | division **exacte** ; lève si le quotient n'est pas fini (1/3) |
| `diviser_par(autre, decimales)` | division arrondie (arrondi bancaire) |
| `arrondir(decimales)` | arrondi **bancaire** (au pair le plus proche) |
| `tronquer(decimales)` | troncature vers zéro |
| `pourcentage(taux)` | part en pourcentage, au moins au centime |
| `hors_taxe(taux)` | montant HT dont `soi` est le TTC |
| `oppose` / `valeur_absolue` / `signe` | signe et valeur absolue |

L'arrondi est **bancaire** (norme IEEE 754) parce que c'est celui de la
comptabilité : `0,125 → 0,12`, `0,135 → 0,14`, `2,5 → 2`, `3,5 → 4`.
L'arrondi « au plus loin » biaise systématiquement les sommes vers le haut.

### Afficher

| Méthode | Exemple |
|---|---|
| `texte()` | `1234,5` (forme canonique, virgule) |
| `formater(devise, decimales)` | `1 234,50 FCFA` |

### Utilitaires

| Appel | Effet |
|---|---|
| `Decimal.somme([a, b, c])` | somme exacte d'une liste |
| `Decimal.repartir(total, parts, decimales)` | parts égales **sans perdre un centime** |

`repartir` est la réponse au bug classique du partage : `10,00` en 3 ne donne
pas `3,33 × 3 = 9,99`, mais `[3,34, 3,33, 3,33]`, dont la somme vaut
exactement `10,00`.

### Erreurs

Toutes les erreurs du module sont des `ErreurDecimal` (sous-classe de `Erreur`),
attrapables sélectivement :

```nck
essayer:
    variable x = Decimal(1) / Decimal(0)
attraper ErreurDecimal e:
    ecrire("impossible :", e.message)
fin
```

Une division par zéro, une échelle négative, un montant illisible ou un produit
trop précis (> 28 décimales) lèvent une `ErreurDecimal`, jamais une valeur
silencieusement fausse.

Le module est validé en CI sur les deux moteurs (`moteur/nck-moteur/tests/paquet_decimal.rs`) :
la suite tourne sur le binaire `nck` réel, sous Linux **et** Windows, et le
manifeste est vérifié par le validateur du gestionnaire de paquets.

## Tests

```bash
nck verifier tests.nck     # types
nck tests.nck              # 113 assertions → « 113 tests, 0 échec(s) »
nck demo.nck               # une facture complète, commentée
```

## Limites connues

- **28 décimales au maximum** (`MAX_ECHELLE`), largement au-delà des besoins
  monétaires ; un produit qui les dépasserait lève une erreur au lieu de perdre
  de la précision.
- Pas de `-` unaire ni d'affectation composée (`x += y`) sur les objets : ce
  sont des limites du langage, pas du module.
- `valider()` ne lève pas : dans le moteur actuel, une erreur levée pendant
  `valider()` devient une `Erreur` générique, non attrapable comme
  `ErreurDecimal`. Les contrôles sont donc dans `controler()`, appelé
  explicitement.

## Licence

MIT, comme le reste du dépôt NCK.

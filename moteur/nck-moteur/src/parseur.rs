//! Parseur : jetons → arbre syntaxique — **paquet P1, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/parseur.py` (classe `Parseur` + fonction `parser`) :
//! mêmes messages, mêmes positions, mêmes arbres.
//!
//! - Contrat gelé : `pub fn parser(source: &str, fichier: &str) -> Result<Programme, ErreurNck>`
//!   (miroir de `parser(source, fichier="<entrée>") -> Programme` ; les erreurs
//!   Python deviennent des `Err(ErreurNck)` d'espèce `Syntaxe`, messages et
//!   positions inchangés).
//! - Erreurs : `ErreurNck::syntaxe(...)` — jamais `Lexicale` (celle-ci reste au
//!   lexer).
//!
//! ## Attributs de position (`position_nom`, `position_nom2`)
//!
//! `parseur.py` pose `position_nom` (six nœuds) et `position_nom2` (`Pour` à
//! deux variables) dynamiquement. Depuis P6 ce sont des champs **additifs**
//! de `arbre.rs` (R4, accord utilisateur) : le parseur les renseigne comme le
//! Python, et le vérificateur s'en sert pour les enregistrements d'éditeur.
//! `ligne_fin`, lui, reste absent — le vérificateur retombe sur `f.ligne`.
//!
//! ## Dépendance exceptionnelle
//!
//! `_decrire` affiche un littéral avec le `repr()` de Python ; le formatage des
//! réels suit la règle CPython, déjà écrit une fois pour tout le moteur dans
//! [`crate::natifs::repr_reel`]. Ce pur formateur est réutilisé ici plutôt que
//! dupliqué : la parité des messages (R1) prime sur la propreté des couches.

use crate::arbre::{
    Affectation, AffectationMultiple, Appel, Arreter, Attraper, Binaire, Bloc, BrancheSinon, Cas,
    Champ, Conditionnelle, Continuer, DeclClasse, DeclEnum, DeclFonction, DeclMultiple,
    DeclVariable, DicoLit, Essayer, Etalement, Expr, ExprInstr, FonctionAnonyme, Identifiant,
    Importer, Index, Instr, Lever, ListeLit, Litteral, Logique, Membre, Parametre, PartieAst,
    Positionne, Pour, Programme, Retourner, Selon, Si, TantQue, TexteFormate, TypeAnnot, Unaire,
    ValeurLitteral,
};
use crate::erreurs::ErreurNck;
use crate::lexeur::{lexer_dans, Genre, Jeton, MotCle, PartieFTexte};
use crate::natifs::repr_reel;

/// Opérateurs d'affectation composée (`x += 1`).
const AFFECTATIONS_COMPOSEES: [&str; 5] = ["=", "+=", "-=", "*=", "/="];

/// Mots-clés qui ferment un bloc sans le consommer.
const FERMETURES: [&str; 5] = ["fin", "sinon", "attraper", "enfin", "cas"];

pub struct Parseur {
    jetons: Vec<Jeton>,
    pos: usize,
    fichier: String,
    /// `> 0` à l'intérieur de `(` `)` ou `[` `]` : les retours à la ligne sont
    /// ignorés (une expression tient sur plusieurs lignes).
    profondeur: usize,
}

impl Parseur {
    pub fn nouveau(jetons: Vec<Jeton>, fichier: impl Into<String>) -> Self {
        Parseur {
            jetons,
            pos: 0,
            fichier: fichier.into(),
            profondeur: 0,
        }
    }

    // ----------------------------------------------------------- utilitaires

    fn sauter_nl_si_imbrique(&mut self) {
        if self.profondeur > 0 {
            while matches!(self.jetons[self.pos].genre, Genre::Nl) {
                self.pos += 1;
            }
        }
    }

    /// Jeton courant (clone : évite d'empiler des emprunts à chaque niveau).
    fn courant(&mut self) -> Jeton {
        self.sauter_nl_si_imbrique();
        self.jetons[self.pos].clone()
    }

    fn avancer(&mut self) -> Jeton {
        let j = self.courant();
        if !matches!(j.genre, Genre::FinDeFichier) {
            self.pos += 1;
        }
        j
    }

    /// Jeton brut, sans saut de ligne (comme `self.jetons[self.pos]` en Python).
    fn brut(&self) -> &Jeton {
        &self.jetons[self.pos]
    }

    fn est(&mut self, predicat: impl Fn(&Genre) -> bool) -> bool {
        predicat(&self.courant().genre)
    }

    fn est_op(&mut self, valeurs: &[&str]) -> bool {
        match &self.courant().genre {
            Genre::Op(op) => valeurs.contains(op),
            _ => false,
        }
    }

    fn est_ident(&mut self) -> bool {
        self.est(|g| matches!(g, Genre::Ident(_)))
    }

    fn est_texte(&mut self) -> bool {
        self.est(|g| matches!(g, Genre::Texte(_)))
    }

    fn est_motcle(&mut self, valeurs: &[MotCle]) -> bool {
        match self.courant().genre {
            Genre::MotCle(mot) => valeurs.contains(&mot),
            _ => false,
        }
    }

    fn erreur(&self, message: impl Into<String>, jeton: Option<&Jeton>) -> ErreurNck {
        let j = jeton.unwrap_or_else(|| &self.jetons[self.pos]);
        ErreurNck::syntaxe(message, j.ligne, j.colonne, self.fichier.clone())
    }

    fn attendre_op(&mut self, valeur: &str, message: Option<String>) -> Result<Jeton, ErreurNck> {
        if !self.est_op(&[valeur]) {
            let texte = message.unwrap_or_else(|| {
                format!("'{valeur}' attendu, mais {} trouvé", decrire(&self.courant()))
            });
            return Err(self.erreur(texte, None));
        }
        Ok(self.avancer())
    }

    fn attendre_motcle(&mut self, valeur: MotCle) -> Result<Jeton, ErreurNck> {
        if !self.est_motcle(&[valeur]) {
            let nom = nom_motcle(valeur);
            let trouve = decrire(&self.courant());
            return Err(self.erreur(
                format!("mot-clé '{nom}' attendu, mais {trouve} trouvé"),
                None,
            ));
        }
        Ok(self.avancer())
    }

    fn attendre_ident(&mut self, message: &str) -> Result<Jeton, ErreurNck> {
        if !self.est_ident() {
            let trouve = decrire(&self.courant());
            return Err(self.erreur(format!("{message}, mais {trouve} trouvé"), None));
        }
        Ok(self.avancer())
    }


    fn sauter_nl(&mut self) {
        loop {
            let stop = match &self.brut().genre {
                Genre::Nl => false,
                Genre::Op(op) if *op == ";" => false,
                _ => true,
            };
            if stop {
                return;
            }
            self.pos += 1;
        }
    }

    /// Une instruction se termine par `;`, une fin de ligne, la fin du fichier
    /// ou un mot-clé de fermeture.
    fn fin_instruction(&mut self) -> Result<(), ErreurNck> {
        let j = self.brut().clone();
        match &j.genre {
            Genre::Op(op) if *op == ";" => {
                self.pos += 1;
                Ok(())
            }
            Genre::Nl | Genre::FinDeFichier => Ok(()),
            Genre::MotCle(mot) if FERMETURES.contains(&nom_motcle(*mot)) => Ok(()),
            _ => {
                let trouve = decrire(&j);
                Err(self.erreur(format!("fin d'instruction attendue, mais {trouve} trouvé"), Some(&j)))
            }
        }
    }

    // -------------------------------------------------------------- programme

    pub fn programme(&mut self) -> Result<Programme, ErreurNck> {
        let mut instructions = Vec::new();
        self.sauter_nl();
        while !matches!(self.courant().genre, Genre::FinDeFichier) {
            instructions.push(self.instruction()?);
            self.sauter_nl();
        }
        Ok(Programme {
            instructions,
            ligne: 1,
            colonne: 1,
        })
    }

    /// Lit des instructions jusqu'à un mot-clé terminateur (non consommé).
    fn bloc_jusqua(&mut self, terminateurs: &[MotCle]) -> Result<Bloc, ErreurNck> {
        let debut = self.courant();
        let mut instructions = Vec::new();
        self.sauter_nl();
        while !self.est_motcle(terminateurs) {
            if matches!(self.courant().genre, Genre::FinDeFichier) {
                return Err(self.erreur(
                    format!("'fin' attendu pour fermer le bloc commencé ligne {}", debut.ligne),
                    None,
                ));
            }
            instructions.push(self.instruction()?);
            self.sauter_nl();
        }
        Ok(Bloc {
            instructions,
            ligne: debut.ligne,
            colonne: debut.colonne,
        })
    }

    /// Après `:` : soit un bloc multi-lignes, soit une seule instruction sur la
    /// même ligne. Le booléen dit laquelle (Python : `corps() -> (Bloc, bool)`).
    fn corps(&mut self, terminateurs: &[MotCle]) -> Result<(Bloc, bool), ErreurNck> {
        let courant = self.courant();
        let message = format!(
            "':' attendu pour ouvrir le bloc, mais {} trouvé",
            decrire(&courant)
        );
        self.attendre_op(":", Some(message))?;
        if matches!(self.brut().genre, Genre::Nl) {
            return Ok((self.bloc_jusqua(terminateurs)?, true));
        }
        let j = self.courant();
        let instr = self.instruction()?;
        Ok((
            Bloc {
                instructions: vec![instr],
                ligne: j.ligne,
                colonne: j.colonne,
            },
            false,
        ))
    }

    // ----------------------------------------------------------- instructions

    fn instruction(&mut self) -> Result<Instr, ErreurNck> {
        let j = self.courant();
        if let Genre::Op(op) = &j.genre {
            if *op == "@" {
                return self.instr_decor();
            }
        }
        if let Genre::MotCle(mot) = j.genre {
            return match mot {
                MotCle::Variable | MotCle::Constante => self.decl_variable(),
                MotCle::Fonction => self.decl_fonction(false),
                MotCle::Classe => self.decl_classe(),
                MotCle::Enumeration => self.decl_enum(),
                MotCle::Alors => Err(self.erreur(
                    "'alors' inattendu : il s'utilise dans une expression 'si condition alors a sinon b'",
                    Some(&j),
                )),
                MotCle::Si => self.instr_si(),
                MotCle::Essayer => self.instr_essayer(),
                MotCle::Selon => self.instr_selon(),
                MotCle::Cas => Err(self.erreur(
                    "'cas' inattendu : il doit se trouver dans un bloc 'selon'",
                    Some(&j),
                )),
                MotCle::Importer | MotCle::Depuis => self.instr_importer(),
                MotCle::Comme => Err(self.erreur(
                    "'comme' inattendu : il s'utilise après importer \"fichier.nck\"",
                    Some(&j),
                )),
                MotCle::Statique | MotCle::Abstraite => Err(self.erreur(
                    format!(
                        "'{}' ne s'utilise que devant une méthode, à l'intérieur d'une classe",
                        nom_motcle(mot)
                    ),
                    Some(&j),
                )),
                MotCle::Lever => {
                    self.avancer();
                    let valeur = self.expression()?;
                    self.fin_instruction()?;
                    Ok(Instr::Lever(Lever {
                        valeur: Box::new(valeur),
                        ligne: j.ligne,
                        colonne: j.colonne,
                    }))
                }
                MotCle::Attraper | MotCle::Enfin => Err(self.erreur(
                    format!(
                        "'{}' inattendu : il doit suivre un bloc 'essayer:'",
                        nom_motcle(mot)
                    ),
                    Some(&j),
                )),
                MotCle::TantQue => self.instr_tantque(),
                MotCle::Pour => self.instr_pour(),
                MotCle::Retourner => self.instr_retourner(&j),
                MotCle::Arreter => {
                    self.avancer();
                    self.fin_instruction()?;
                    Ok(Instr::Arreter(Arreter { ligne: j.ligne, colonne: j.colonne }))
                }
                MotCle::Continuer => {
                    self.avancer();
                    self.fin_instruction()?;
                    Ok(Instr::Continuer(Continuer { ligne: j.ligne, colonne: j.colonne }))
                }
                MotCle::Fin | MotCle::Sinon => Err(self.erreur(
                    format!("'{}' inattendu : aucun bloc n'est ouvert ici", nom_motcle(mot)),
                    Some(&j),
                )),
                MotCle::Dans => Err(self.erreur("'dans' inattendu", Some(&j))),
                _ => self.instruction_libre(&j),
            };
        }
        self.instruction_libre(&j)
    }

    /// `@décorateur` devant une déclaration `fonction`.
    fn instr_decor(&mut self) -> Result<Instr, ErreurNck> {
        let mut decorateurs = Vec::new();
        while self.est_op(&["@"]) {
            self.avancer();
            decorateurs.push(self.expr_postfixe()?);
            self.sauter_nl();
        }
        if !self.est_motcle(&[MotCle::Fonction]) {
            return Err(self.erreur(
                "un décorateur (@nom) doit être suivi d'une déclaration 'fonction'",
                None,
            ));
        }
        let mut f = self.decl_fonction(false)?;
        if let Instr::DeclFonction(decl) = &mut f {
            decl.decorateurs = decorateurs;
        }
        Ok(f)
    }

    /// `retourner` (avec ou sans valeur, et la forme `retourner a, b`).
    fn instr_retourner(&mut self, j: &Jeton) -> Result<Instr, ErreurNck> {
        self.avancer();
        let suivant = self.brut().clone();
        let ferme = match &suivant.genre {
            Genre::Nl | Genre::FinDeFichier => true,
            Genre::Op(op) if *op == ";" => true,
            Genre::MotCle(mot) => FERMETURES.contains(&nom_motcle(*mot)),
            _ => false,
        };
        let valeur = if ferme {
            None
        } else {
            let mut valeur = self.expression()?;
            if self.est_op(&[","]) {
                let mut valeurs = vec![valeur.clone()];
                while self.est_op(&[","]) {
                    self.avancer();
                    valeurs.push(self.expression()?);
                }
                let (ligne, colonne) = valeur.position();
                valeur = Expr::ListeLit(ListeLit { elements: valeurs, ligne, colonne });
            }
            Some(Box::new(valeur))
        };
        self.fin_instruction()?;
        Ok(Instr::Retourner(Retourner { valeur, ligne: j.ligne, colonne: j.colonne }))
    }

    /// Expression seule, affectation multiple ou affectation composée.
    fn instruction_libre(&mut self, j: &Jeton) -> Result<Instr, ErreurNck> {
        let expr = self.expression()?;
        if self.est_op(&[","]) && affectable(&expr) {
            let mut cibles = vec![expr];
            while self.est_op(&[","]) {
                self.avancer();
                // Python passe le nœud fautif à `erreur(...)` : sa position est
                // celle de son premier jeton.
                let premier = self.courant();
                let c = self.expression()?;
                if !affectable(&c) {
                    return Err(self.erreur(
                        "on ne peut affecter qu'à des variables, éléments de liste ou champs",
                        Some(&premier),
                    ));
                }
                cibles.push(c);
            }
            self.attendre_op(
                "=",
                Some("'=' attendu après la liste de cibles (ex : a, b = b, a)".to_string()),
            )?;
            let mut valeurs = vec![self.expression()?];
            while self.est_op(&[","]) {
                self.avancer();
                valeurs.push(self.expression()?);
            }
            self.fin_instruction()?;
            if valeurs.len() != 1 && valeurs.len() != cibles.len() {
                return Err(self.erreur(
                    format!("{} cibles mais {} valeurs", cibles.len(), valeurs.len()),
                    Some(j),
                ));
            }
            return Ok(Instr::AffectationMultiple(AffectationMultiple {
                cibles,
                valeurs,
                ligne: j.ligne,
                colonne: j.colonne,
            }));
        }
        let composee = AFFECTATIONS_COMPOSEES
            .iter()
            .any(|op| self.est_op(&[op]));
        if composee {
            let jeton = self.avancer();
            let op = match &jeton.genre {
                Genre::Op(op) => op.to_string(),
                _ => unreachable!("opérateur vérifié"),
            };
            if !affectable(&expr) {
                return Err(self.erreur(
                    "on ne peut affecter qu'à une variable, un élément de liste ou un champ",
                    Some(&jeton),
                ));
            }
            let valeur = self.expression()?;
            self.fin_instruction()?;
            return Ok(Instr::Affectation(Affectation {
                cible: Box::new(expr),
                valeur: Box::new(valeur),
                op,
                ligne: j.ligne,
                colonne: j.colonne,
            }));
        }
        self.fin_instruction()?;
        Ok(Instr::ExprInstr(ExprInstr {
            expr: Box::new(expr),
            ligne: j.ligne,
            colonne: j.colonne,
        }))
    }

    fn decl_variable(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let constante = mot.genre == Genre::MotCle(MotCle::Constante);
        let nom = self.attendre_ident("nom de variable attendu")?;
        if self.est_op(&[","]) {
            let mut noms = vec![nom_texte(&nom)];
            let mut positions = vec![(nom.ligne, nom.colonne)];
            while self.est_op(&[","]) {
                self.avancer();
                let n2 = self.attendre_ident("nom de variable attendu après ','")?;
                noms.push(nom_texte(&n2));
                positions.push((n2.ligne, n2.colonne));
            }
            if self.est_op(&[":"]) {
                return Err(self.erreur(
                    "pas d'annotation de type dans une déclaration multiple : les types sont déduits des valeurs",
                    None,
                ));
            }
            self.attendre_op(
                "=",
                Some(format!(
                    "'=' attendu : une déclaration multiple doit recevoir des valeurs (ex : variable {} = …)",
                    noms.join(", ")
                )),
            )?;
            let mut valeurs = vec![self.expression()?];
            while self.est_op(&[","]) {
                self.avancer();
                valeurs.push(self.expression()?);
            }
            self.fin_instruction()?;
            if valeurs.len() != 1 && valeurs.len() != noms.len() {
                return Err(self.erreur(
                    format!("{} variables mais {} valeurs", noms.len(), valeurs.len()),
                    Some(&mot),
                ));
            }
            return Ok(Instr::DeclMultiple(DeclMultiple {
                noms,
                valeurs,
                constante,
                positions: positions.clone(),
                // Python ne pose **pas** `position_nom` sur `DeclMultiple` :
                // il porte `positions`, une par nom (le vérificateur retombe
                // sur le mot-clé `variable` pour la déclaration groupée).
                position_nom: None,
                ligne: mot.ligne,
                colonne: mot.colonne,
            }));
        }
        let mut type_annot = None;
        if self.est_op(&[":"]) {
            self.avancer();
            type_annot = Some(self.type_annot()?);
        }
        let mut valeur = None;
        if self.est_op(&["="]) {
            self.avancer();
            valeur = Some(Box::new(self.expression()?));
        } else if constante {
            return Err(self.erreur(
                format!("la constante '{}' doit recevoir une valeur avec '='", nom_texte(&nom)),
                None,
            ));
        } else if type_annot.is_none() {
            return Err(self.erreur(
                format!(
                    "la variable '{}' doit avoir un type (': entier') ou une valeur ('= ...')",
                    nom_texte(&nom)
                ),
                None,
            ));
        }
        self.fin_instruction()?;
        Ok(Instr::DeclVariable(DeclVariable {
            nom: nom_texte(&nom),
            type_annot,
            valeur,
            constante,
            position_nom: Some((nom.ligne, nom.colonne)),
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn type_annot(&mut self) -> Result<TypeAnnot, ErreurNck> {
        let j = if self.est_motcle(&[MotCle::Fonction]) {
            self.avancer()
        } else {
            self.attendre_ident("nom de type attendu")?
        };
        let mut params = Vec::new();
        if self.est_op(&["<"]) {
            self.avancer();
            params.push(self.type_annot()?);
            while self.est_op(&[","]) {
                self.avancer();
                params.push(self.type_annot()?);
            }
            if self.est_op(&[">="]) {
                // `liste<entier>= [1]` : '>=' collé (E8) → on scinde en '>' puis '='.
                self.jetons[self.pos].genre = Genre::Op("=");
                self.jetons[self.pos].colonne += 1;
            } else {
                self.attendre_op(">", None)?;
            }
        }
        let mut t = TypeAnnot {
            nom: nom_texte(&j),
            params,
            ligne: j.ligne,
            colonne: j.colonne,
        };
        while self.est_op(&["?"]) {
            let q = self.avancer();
            t = TypeAnnot {
                nom: "optionnel".to_string(),
                params: vec![t],
                ligne: q.ligne,
                colonne: q.colonne,
            };
        }
        Ok(t)
    }

    fn decl_fonction(&mut self, abstraite: bool) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let nom = self.attendre_ident("nom de fonction attendu")?;
        let parametres = self.parametres(false)?;
        let type_retour = if self.est_op(&["->"]) {
            self.avancer();
            self.type_annot()?
        } else {
            TypeAnnot {
                nom: "rien".to_string(),
                params: Vec::new(),
                ligne: nom.ligne,
                colonne: nom.colonne,
            }
        };
        if abstraite {
            self.fin_instruction()?;
            return Ok(Instr::DeclFonction(DeclFonction {
                nom: nom_texte(&nom),
                parametres,
                type_retour,
                corps: None,
                decorateurs: Vec::new(),
                statique: false,
                abstraite: true,
                position_nom: Some((nom.ligne, nom.colonne)),
                ligne: mot.ligne,
                colonne: mot.colonne,
            }));
        }
        let (corps, multi) = self.corps(&[MotCle::Fin])?;
        if multi {
            // Python enchaîne `self.attendre_motcle("fin").ligne` pour `ligne_fin`
            // (attribut absent de l'AST gelé) ; le consommage du `fin`, lui, est réel.
            self.attendre_motcle(MotCle::Fin)?;
        }
        Ok(Instr::DeclFonction(DeclFonction {
            nom: nom_texte(&nom),
            parametres,
            type_retour,
            corps: Some(corps),
            decorateurs: Vec::new(),
            statique: false,
            abstraite: false,
            position_nom: Some((nom.ligne, nom.colonne)),
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    /// `fonction(x: entier) -> entier: retourner x * 2`, `fonction(x): x * 2`
    /// ou la forme bloc terminée par `fin`.
    fn fonction_anonyme(&mut self) -> Result<Expr, ErreurNck> {
        let mot = self.avancer();
        let parametres = self.parametres(true)?;
        let mut type_retour = None;
        if self.est_op(&["->"]) {
            self.avancer();
            type_retour = Some(self.type_annot()?);
        }
        self.attendre_op(
            ":",
            Some("':' attendu après les paramètres de la fonction anonyme".to_string()),
        )?;
        if matches!(self.brut().genre, Genre::Nl) {
            let corps = self.bloc_jusqua(&[MotCle::Fin])?;
            self.attendre_motcle(MotCle::Fin)?;
            return Ok(Expr::FonctionAnonyme(FonctionAnonyme {
                parametres,
                type_retour,
                corps: Some(corps),
                expression: None,
                ligne: mot.ligne,
                colonne: mot.colonne,
            }));
        }
        let j = self.courant();
        let instruction = match j.genre {
            Genre::MotCle(mot) => matches!(
                mot,
                MotCle::Retourner
                    | MotCle::Si
                    | MotCle::Pour
                    | MotCle::TantQue
                    | MotCle::Variable
                    | MotCle::Constante
                    | MotCle::Lever
                    | MotCle::Essayer
                    | MotCle::Selon
            ),
            _ => false,
        };
        if instruction {
            let instr = self.instruction()?;
            return Ok(Expr::FonctionAnonyme(FonctionAnonyme {
                parametres,
                type_retour,
                corps: Some(Bloc {
                    instructions: vec![instr],
                    ligne: j.ligne,
                    colonne: j.colonne,
                }),
                expression: None,
                ligne: mot.ligne,
                colonne: mot.colonne,
            }));
        }
        let expr = self.expression()?;
        Ok(Expr::FonctionAnonyme(FonctionAnonyme {
            parametres,
            type_retour,
            corps: None,
            expression: Some(Box::new(expr)),
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn parametres(&mut self, types_facultatifs: bool) -> Result<Vec<Parametre>, ErreurNck> {
        self.attendre_op("(", None)?;
        self.profondeur += 1;
        let mut parametres: Vec<Parametre> = Vec::new();
        if !self.est_op(&[")"]) {
            loop {
                let mut variadique = false;
                if self.est_op(&["..."]) {
                    self.avancer();
                    variadique = true;
                }
                let pnom = self.attendre_ident("nom de paramètre attendu")?;
                if variadique {
                    let mut ptype = TypeAnnot {
                        nom: "liste".to_string(),
                        params: vec![TypeAnnot {
                            nom: "quelconque".to_string(),
                            params: Vec::new(),
                            ligne: pnom.ligne,
                            colonne: pnom.colonne,
                        }],
                        ligne: pnom.ligne,
                        colonne: pnom.colonne,
                    };
                    if self.est_op(&[":"]) {
                        self.avancer();
                        ptype = self.type_annot()?;
                    }
                    parametres.push(Parametre {
                        nom: nom_texte(&pnom),
                        type_annot: Some(ptype),
                        defaut: None,
                        variadique: true,
                        ligne: pnom.ligne,
                        colonne: pnom.colonne,
                    });
                    if !self.est_op(&[")"]) {
                        return Err(self.erreur(
                            format!(
                                "le paramètre variadique '...{}' doit être le dernier",
                                nom_texte(&pnom)
                            ),
                            None,
                        ));
                    }
                    break;
                }
                let mut ptype = None;
                if !(types_facultatifs && !self.est_op(&[":"])) {
                    self.attendre_op(
                        ":",
                        Some(format!(
                            "':' attendu après le paramètre '{}' pour indiquer son type",
                            nom_texte(&pnom)
                        )),
                    )?;
                    ptype = Some(self.type_annot()?);
                }
                let mut defaut = None;
                if self.est_op(&["="]) {
                    self.avancer();
                    defaut = Some(Box::new(self.expression()?));
                } else if let Some(dernier) = parametres.last() {
                    if dernier.defaut.is_some() {
                        return Err(self.erreur(
                            format!(
                                "le paramètre '{}' doit avoir une valeur par défaut car il suit un paramètre qui en a une",
                                nom_texte(&pnom)
                            ),
                            Some(&pnom),
                        ));
                    }
                }
                parametres.push(Parametre {
                    nom: nom_texte(&pnom),
                    type_annot: ptype,
                    defaut,
                    variadique: false,
                    ligne: pnom.ligne,
                    colonne: pnom.colonne,
                });
                if self.est_op(&[","]) {
                    self.avancer();
                    continue;
                }
                break;
            }
        }
        self.profondeur -= 1;
        self.attendre_op(")", None)?;
        Ok(parametres)
    }

    fn decl_enum(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let nom = self.attendre_ident("nom de l'énumération attendu")?;
        self.attendre_op(
            ":",
            Some(format!(
                "':' attendu après le nom de l'énumération '{}'",
                nom_texte(&nom)
            )),
        )?;
        let mut valeurs: Vec<String> = Vec::new();
        let mut positions = Vec::new();
        loop {
            self.sauter_nl();
            if self.est_motcle(&[MotCle::Fin]) {
                self.avancer();
                break;
            }
            if matches!(self.courant().genre, Genre::FinDeFichier) {
                return Err(self.erreur(
                    format!(
                        "'fin' attendu pour fermer l'énumération '{}' (ligne {})",
                        nom_texte(&nom),
                        mot.ligne
                    ),
                    None,
                ));
            }
            let v = self.attendre_ident("nom de valeur attendu dans l'énumération (ex : ROUGE)")?;
            if valeurs.contains(&nom_texte(&v)) {
                return Err(self.erreur(
                    format!(
                        "la valeur '{}' est en double dans l'énumération '{}'",
                        nom_texte(&v),
                        nom_texte(&nom)
                    ),
                    Some(&v),
                ));
            }
            valeurs.push(nom_texte(&v));
            positions.push((v.ligne, v.colonne));
            if self.est_op(&[","]) {
                self.avancer();
            }
        }
        if valeurs.is_empty() {
            return Err(self.erreur(
                format!("l'énumération '{}' doit contenir au moins une valeur", nom_texte(&nom)),
                Some(&nom),
            ));
        }
        self.fin_instruction()?;
        Ok(Instr::DeclEnum(DeclEnum {
            nom: nom_texte(&nom),
            valeurs,
            positions,
            position_nom: Some((nom.ligne, nom.colonne)),
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn decl_classe(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let nom = self.attendre_ident("nom de classe attendu")?;
        let mut parent = None;
        if self.est_motcle(&[MotCle::Herite]) {
            self.avancer();
            parent = Some(nom_texte(&self.attendre_ident("nom de la classe parente attendu")?));
        }
        self.attendre_op(
            ":",
            Some(format!("':' attendu après le nom de la classe '{}'", nom_texte(&nom))),
        )?;
        let mut champs: Vec<Champ> = Vec::new();
        let mut methodes: Vec<DeclFonction> = Vec::new();
        let mut constantes: Vec<DeclVariable> = Vec::new();
        self.sauter_nl();
        while !self.est_motcle(&[MotCle::Fin]) {
            if matches!(self.courant().genre, Genre::FinDeFichier) {
                return Err(self.erreur(
                    format!(
                        "'fin' attendu pour fermer la classe '{}' (ligne {})",
                        nom_texte(&nom),
                        mot.ligne
                    ),
                    None,
                ));
            }
            if self.est_motcle(&[MotCle::Fonction]) {
                methodes.push(self.decl_fonction_instr(false)?);
            } else if self.est_op(&["@"]) {
                match self.instruction()? {
                    Instr::DeclFonction(m) => methodes.push(m),
                    _ => unreachable!("un décorateur ne peut précéder qu'une fonction"),
                }
            } else if self.est_motcle(&[MotCle::Statique]) {
                self.avancer();
                if !self.est_motcle(&[MotCle::Fonction]) {
                    return Err(self.erreur("'statique' doit être suivi de 'fonction'", None));
                }
                let mut m = self.decl_fonction_instr(false)?;
                m.statique = true;
                methodes.push(m);
            } else if self.est_motcle(&[MotCle::Abstraite]) {
                self.avancer();
                if !self.est_motcle(&[MotCle::Fonction]) {
                    return Err(self.erreur("'abstraite' doit être suivi de 'fonction'", None));
                }
                methodes.push(self.decl_fonction_instr(true)?);
            } else if self.est_motcle(&[MotCle::Constante]) {
                match self.decl_variable()? {
                    Instr::DeclVariable(c) => constantes.push(c),
                    _ => unreachable!("'constante' déclare une variable"),
                }
            } else if self.est_motcle(&[MotCle::Variable]) {
                return Err(self.erreur(
                    "dans une classe, un champ s'écrit 'nom: type' (sans 'variable') ; utilisez 'constante' pour une constante de classe",
                    None,
                ));
            } else if self.est_ident() {
                let cnom = self.avancer();
                self.attendre_op(
                    ":",
                    Some(format!(
                        "':' attendu après le champ '{}' pour indiquer son type",
                        nom_texte(&cnom)
                    )),
                )?;
                let ctype = self.type_annot()?;
                let mut defaut = None;
                if self.est_op(&["="]) {
                    self.avancer();
                    defaut = Some(Box::new(self.expression()?));
                }
                self.fin_instruction()?;
                champs.push(Champ {
                    nom: nom_texte(&cnom),
                    type_annot: ctype,
                    defaut,
                    ligne: cnom.ligne,
                    colonne: cnom.colonne,
                });
            } else {
                let trouve = decrire(&self.courant());
                return Err(self.erreur(
                    format!(
                        "dans une classe, seuls des champs ('nom: type'), des méthodes ('fonction ...'), 'statique', 'abstraite' et 'constante' sont autorisés, mais {trouve} trouvé"
                    ),
                    None,
                ));
            }
            self.sauter_nl();
        }
        self.attendre_motcle(MotCle::Fin)?;
        Ok(Instr::DeclClasse(DeclClasse {
            nom: nom_texte(&nom),
            parent,
            champs,
            methodes,
            constantes,
            position_nom: Some((nom.ligne, nom.colonne)),
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    /// `decl_fonction` rend un `Instr` ; ici on veut le `DeclFonction` seul.
    fn decl_fonction_instr(&mut self, abstraite: bool) -> Result<DeclFonction, ErreurNck> {
        match self.decl_fonction(abstraite)? {
            Instr::DeclFonction(f) => Ok(f),
            _ => unreachable!("'fonction' déclare une fonction"),
        }
    }

    fn instr_si(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let condition = Box::new(self.expression()?);
        let (alors, multi) = self.corps(&[MotCle::Fin, MotCle::Sinon])?;
        let mut sinon = None;
        if multi {
            if self.est_motcle(&[MotCle::Sinon]) {
                sinon = Some(self.branche_sinon()?);
            } else {
                self.attendre_motcle(MotCle::Fin)?;
            }
        } else {
            // Forme courte : `si (c): instr` suivie éventuellement de `sinon: instr`.
            let sauvegarde = self.pos;
            self.sauter_nl();
            if self.est_motcle(&[MotCle::Sinon]) {
                sinon = Some(self.branche_sinon()?);
            } else {
                self.pos = sauvegarde;
            }
        }
        Ok(Instr::Si(Si {
            condition,
            alors,
            sinon,
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn branche_sinon(&mut self) -> Result<BrancheSinon, ErreurNck> {
        self.attendre_motcle(MotCle::Sinon)?;
        if self.est_motcle(&[MotCle::Si]) {
            return match self.instr_si()? {
                Instr::Si(s) => Ok(BrancheSinon::Si(Box::new(s))),
                _ => unreachable!("'si' déclare un si"),
            };
        }
        let (bloc, multi) = self.corps(&[MotCle::Fin])?;
        if multi {
            self.attendre_motcle(MotCle::Fin)?;
        }
        Ok(BrancheSinon::Bloc(bloc))
    }

    fn instr_importer(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let depuis = mot.genre == Genre::MotCle(MotCle::Depuis);
        if depuis {
            if !self.est_texte() {
                let trouve = decrire(&self.courant());
                return Err(self.erreur(
                    format!("chemin du fichier attendu entre guillemets après 'depuis', mais {trouve} trouvé"),
                    None,
                ));
            }
            let chemin = nom_texte(&self.avancer());
            self.attendre_motcle(MotCle::Importer)?;
            let mut noms = vec![nom_texte(&self.attendre_ident("nom à importer attendu")?)];
            while self.est_op(&[","]) {
                self.avancer();
                noms.push(nom_texte(&self.attendre_ident("nom à importer attendu")?));
            }
            self.fin_instruction()?;
            return Ok(Instr::Importer(Importer {
                chemin,
                alias: None,
                noms: Some(noms),
                ligne: mot.ligne,
                colonne: mot.colonne,
            }));
        }
        if !self.est_texte() {
            let trouve = decrire(&self.courant());
            return Err(self.erreur(
                format!(
                    "chemin du fichier attendu entre guillemets après 'importer' (ex : importer \"maths.nck\"), mais {trouve} trouvé"
                ),
                None,
            ));
        }
        let chemin = nom_texte(&self.avancer());
        let mut alias = None;
        if self.est_motcle(&[MotCle::Comme]) {
            self.avancer();
            alias = Some(nom_texte(&self.attendre_ident("nom d'alias attendu après 'comme'")?));
        }
        self.fin_instruction()?;
        Ok(Instr::Importer(Importer {
            chemin,
            alias,
            noms: None,
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn instr_essayer(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        self.attendre_op(":", Some("':' attendu après 'essayer'".to_string()))?;
        let corps = self.bloc_jusqua(&[MotCle::Attraper, MotCle::Enfin, MotCle::Fin])?;
        let mut clauses: Vec<Attraper> = Vec::new();
        while self.est_motcle(&[MotCle::Attraper]) {
            let ja = self.avancer();
            // `attraper e:` ou `attraper TypeErreur e:`
            let premier = self.attendre_ident(
                "nom de la variable d'erreur attendu après 'attraper' (ex : attraper e:)",
            )?;
            let mut type_annot = None;
            let var = if self.est_ident() {
                type_annot = Some(TypeAnnot {
                    nom: nom_texte(&premier),
                    params: Vec::new(),
                    ligne: premier.ligne,
                    colonne: premier.colonne,
                });
                self.avancer()
            } else {
                premier
            };
            self.attendre_op(
                ":",
                Some(format!("':' attendu après 'attraper {}'", nom_texte(&var))),
            )?;
            let bloc = self.bloc_jusqua(&[MotCle::Attraper, MotCle::Enfin, MotCle::Fin])?;
            clauses.push(Attraper {
                variable: nom_texte(&var),
                type_annot,
                corps: bloc,
                position_nom: Some((var.ligne, var.colonne)),
                ligne: ja.ligne,
                colonne: ja.colonne,
            });
        }
        let mut enfin = None;
        if self.est_motcle(&[MotCle::Enfin]) {
            self.avancer();
            self.attendre_op(":", Some("':' attendu après 'enfin'".to_string()))?;
            enfin = Some(self.bloc_jusqua(&[MotCle::Fin])?);
        }
        if clauses.is_empty() && enfin.is_none() {
            return Err(self.erreur(
                "un bloc 'essayer' doit avoir au moins un 'attraper' ou un 'enfin'",
                Some(&mot),
            ));
        }
        self.attendre_motcle(MotCle::Fin)?;
        Ok(Instr::Essayer(Essayer {
            corps,
            clauses,
            enfin,
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn instr_selon(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let sujet = Box::new(self.expression()?);
        self.attendre_op(":", Some("':' attendu après la valeur de 'selon'".to_string()))?;
        self.sauter_nl();
        let mut cas: Vec<Cas> = Vec::new();
        let mut sinon = None;
        while !self.est_motcle(&[MotCle::Fin]) {
            if matches!(self.courant().genre, Genre::FinDeFichier) {
                return Err(self.erreur(
                    format!("'fin' attendu pour fermer le 'selon' de la ligne {}", mot.ligne),
                    None,
                ));
            }
            if self.est_motcle(&[MotCle::Cas]) {
                let jc = self.avancer();
                let mut valeurs = vec![self.expression()?];
                while self.est_op(&[","]) {
                    self.avancer();
                    valeurs.push(self.expression()?);
                }
                let (bloc, _multi) = self.corps(&[MotCle::Cas, MotCle::Sinon, MotCle::Fin])?;
                cas.push(Cas {
                    valeurs,
                    corps: bloc,
                    ligne: jc.ligne,
                    colonne: jc.colonne,
                });
            } else if self.est_motcle(&[MotCle::Sinon]) {
                let js = self.avancer();
                if sinon.is_some() {
                    return Err(self.erreur("un seul 'sinon' est autorisé dans un 'selon'", Some(&js)));
                }
                let (bloc, _multi) = self.corps(&[MotCle::Cas, MotCle::Fin])?;
                if self.est_motcle(&[MotCle::Cas]) {
                    return Err(self.erreur("'sinon' doit être le dernier cas du 'selon'", None));
                }
                sinon = Some(bloc);
            } else {
                let trouve = decrire(&self.courant());
                return Err(self.erreur(
                    format!("'cas' ou 'sinon' attendu dans le 'selon', mais {trouve} trouvé"),
                    None,
                ));
            }
            self.sauter_nl();
        }
        self.attendre_motcle(MotCle::Fin)?;
        if cas.is_empty() {
            return Err(self.erreur("un 'selon' doit avoir au moins un 'cas'", Some(&mot)));
        }
        Ok(Instr::Selon(Selon {
            sujet,
            cas,
            sinon,
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn instr_tantque(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let condition = Box::new(self.expression()?);
        let (corps, multi) = self.corps(&[MotCle::Fin])?;
        if multi {
            self.attendre_motcle(MotCle::Fin)?;
        }
        Ok(Instr::TantQue(TantQue {
            condition,
            corps,
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    fn instr_pour(&mut self) -> Result<Instr, ErreurNck> {
        let mot = self.avancer();
        let var = self.attendre_ident("nom de variable de boucle attendu")?;
        let mut variable2 = None;
        let mut position_nom2 = None;
        if self.est_op(&[","]) {
            self.avancer();
            let j2 = self.attendre_ident("deuxième nom de variable attendu après ','")?;
            variable2 = Some(nom_texte(&j2));
            // Python : `pr.position_nom2 = (j2.ligne, j2.colonne)`.
            position_nom2 = Some((j2.ligne, j2.colonne));
        }
        self.attendre_motcle(MotCle::Dans)?;
        let iterable = Box::new(self.expression()?);
        let (corps, multi) = self.corps(&[MotCle::Fin])?;
        if multi {
            self.attendre_motcle(MotCle::Fin)?;
        }
        Ok(Instr::Pour(Pour {
            variable: nom_texte(&var),
            iterable,
            corps,
            variable2,
            position_nom: Some((var.ligne, var.colonne)),
            position_nom2,
            ligne: mot.ligne,
            colonne: mot.colonne,
        }))
    }

    // ------------------------------------------------------ expressions

    fn expression(&mut self) -> Result<Expr, ErreurNck> {
        if self.est_motcle(&[MotCle::Si]) {
            let j = self.avancer();
            let cond = Box::new(self.expr_sinon_nul()?);
            if !self.est_motcle(&[MotCle::Alors]) {
                return Err(self.erreur(
                    "'alors' attendu : un 'si' dans une expression s'écrit 'si condition alors valeur sinon valeur'",
                    None,
                ));
            }
            self.avancer();
            let alors = Box::new(self.expression()?);
            if !self.est_motcle(&[MotCle::Sinon]) {
                return Err(self.erreur(
                    "'sinon' attendu : l'expression 'si … alors …' doit toujours avoir un 'sinon'",
                    None,
                ));
            }
            self.avancer();
            let sinon = Box::new(self.expression()?);
            return Ok(Expr::Conditionnelle(Conditionnelle {
                condition: cond,
                alors,
                sinon,
                ligne: j.ligne,
                colonne: j.colonne,
            }));
        }
        self.expr_sinon_nul()
    }

    fn expr_sinon_nul(&mut self) -> Result<Expr, ErreurNck> {
        let mut g = self.expr_ou()?;
        while self.est_op(&["??"]) {
            let j = self.avancer();
            let d = self.expr_ou()?;
            g = Expr::Binaire(Binaire {
                op: "??".to_string(),
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            });
        }
        Ok(g)
    }

    fn expr_ou(&mut self) -> Result<Expr, ErreurNck> {
        let mut g = self.expr_et()?;
        while self.est_motcle(&[MotCle::Ou]) {
            let j = self.avancer();
            let d = self.expr_et()?;
            g = Expr::Logique(Logique {
                op: "ou".to_string(),
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            });
        }
        Ok(g)
    }

    fn expr_et(&mut self) -> Result<Expr, ErreurNck> {
        let mut g = self.expr_non()?;
        while self.est_motcle(&[MotCle::Et]) {
            let j = self.avancer();
            let d = self.expr_non()?;
            g = Expr::Logique(Logique {
                op: "et".to_string(),
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            });
        }
        Ok(g)
    }

    fn expr_non(&mut self) -> Result<Expr, ErreurNck> {
        if self.est_motcle(&[MotCle::Non]) {
            let j = self.avancer();
            return Ok(Expr::Unaire(Unaire {
                op: "non".to_string(),
                operande: Box::new(self.expr_non()?),
                ligne: j.ligne,
                colonne: j.colonne,
            }));
        }
        self.expr_comparaison()
    }

    fn expr_comparaison(&mut self) -> Result<Expr, ErreurNck> {
        let mut g = self.expr_plage()?;
        while self.est_op(&["==", "!=", "<", ">", "<=", ">="]) {
            let j = self.avancer();
            let d = self.expr_plage()?;
            let op = match &j.genre {
                Genre::Op(op) => op.to_string(),
                _ => unreachable!("opérateur vérifié"),
            };
            g = Expr::Binaire(Binaire {
                op,
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            });
        }
        Ok(g)
    }

    fn expr_plage(&mut self) -> Result<Expr, ErreurNck> {
        let g = self.expr_additive()?;
        if self.est_op(&[".."]) {
            let j = self.avancer();
            let d = self.expr_additive()?;
            return Ok(Expr::Binaire(Binaire {
                op: "..".to_string(),
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            }));
        }
        Ok(g)
    }

    fn expr_additive(&mut self) -> Result<Expr, ErreurNck> {
        let mut g = self.expr_multiplicative()?;
        while self.est_op(&["+", "-"]) {
            let j = self.avancer();
            let d = self.expr_multiplicative()?;
            let op = match &j.genre {
                Genre::Op(op) => op.to_string(),
                _ => unreachable!("opérateur vérifié"),
            };
            g = Expr::Binaire(Binaire {
                op,
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            });
        }
        Ok(g)
    }

    fn expr_multiplicative(&mut self) -> Result<Expr, ErreurNck> {
        let mut g = self.expr_unaire()?;
        while self.est_op(&["*", "/", "%"]) {
            let j = self.avancer();
            let d = self.expr_unaire()?;
            let op = match &j.genre {
                Genre::Op(op) => op.to_string(),
                _ => unreachable!("opérateur vérifié"),
            };
            g = Expr::Binaire(Binaire {
                op,
                gauche: Box::new(g),
                droite: Box::new(d),
                ligne: j.ligne,
                colonne: j.colonne,
            });
        }
        Ok(g)
    }

    fn expr_unaire(&mut self) -> Result<Expr, ErreurNck> {
        if self.est_op(&["-"]) {
            let j = self.avancer();
            return Ok(Expr::Unaire(Unaire {
                op: "-".to_string(),
                operande: Box::new(self.expr_unaire()?),
                ligne: j.ligne,
                colonne: j.colonne,
            }));
        }
        if self.est_op(&["+"]) {
            self.avancer();
            return self.expr_unaire();
        }
        self.expr_postfixe()
    }

    fn expr_postfixe(&mut self) -> Result<Expr, ErreurNck> {
        let mut e = self.expr_primaire()?;
        loop {
            if self.est_op(&["("]) {
                let j = self.avancer();
                self.profondeur += 1;
                let mut args: Vec<Expr> = Vec::new();
                let mut nommes: Vec<(String, Expr)> = Vec::new();
                if !self.est_op(&[")"]) {
                    loop {
                        self.argument(&mut args, &mut nommes)?;
                        if self.est_op(&[","]) {
                            self.avancer();
                            if self.est_op(&[")"]) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.profondeur -= 1;
                self.attendre_op(")", Some("')' attendu pour fermer l'appel".to_string()))?;
                e = Expr::Appel(Appel {
                    cible: Box::new(e),
                    arguments: args,
                    nommes,
                    ligne: j.ligne,
                    colonne: j.colonne,
                });
            } else if self.est_op(&["."]) {
                self.avancer();
                let nom = self.attendre_ident("nom de champ ou de méthode attendu après '.'")?;
                e = Expr::Membre(Membre {
                    objet: Box::new(e),
                    nom: nom_texte(&nom),
                    ligne: nom.ligne,
                    colonne: nom.colonne,
                });
            } else if self.est_op(&["["]) {
                let j = self.avancer();
                self.profondeur += 1;
                let idx = self.expression()?;
                self.profondeur -= 1;
                self.attendre_op("]", Some("']' attendu".to_string()))?;
                e = Expr::Index(Index {
                    cible: Box::new(e),
                    index: Box::new(idx),
                    ligne: j.ligne,
                    colonne: j.colonne,
                });
            } else {
                return Ok(e);
            }
        }
    }

    fn argument(
        &mut self,
        args: &mut Vec<Expr>,
        nommes: &mut Vec<(String, Expr)>,
    ) -> Result<(), ErreurNck> {
        let j = self.courant();
        if self.est_op(&["..."]) {
            self.avancer();
            let (ligne, colonne) = (j.ligne, j.colonne);
            args.push(Expr::Etalement(Etalement {
                valeur: Box::new(self.expression()?),
                ligne,
                colonne,
            }));
            return Ok(());
        }
        let suivant = self.jetons.get(self.pos + 1).cloned();
        let nomme = matches!(j.genre, Genre::Ident(_))
            && matches!(&suivant, Some(s) if matches!(&s.genre, Genre::Op(op) if *op == "="));
        if nomme {
            let nom = nom_texte(&j);
            self.avancer();
            self.avancer();
            nommes.push((nom, self.expression()?));
            return Ok(());
        }
        if !nommes.is_empty() {
            return Err(self.erreur(
                "un argument positionnel ne peut pas suivre un argument nommé",
                Some(&j),
            ));
        }
        args.push(self.expression()?);
        Ok(())
    }

    fn expr_primaire(&mut self) -> Result<Expr, ErreurNck> {
        let j = self.courant();
        match &j.genre {
            Genre::Entier(texte) => {
                self.avancer();
                Ok(litteral(ValeurLitteral::Entier(texte.clone()), &j))
            }
            Genre::Reel(r) => {
                self.avancer();
                Ok(litteral(ValeurLitteral::Reel(*r), &j))
            }
            Genre::Texte(t) => {
                self.avancer();
                Ok(litteral(ValeurLitteral::Texte(t.clone()), &j))
            }
            Genre::TexteFormate(parties) => {
                self.avancer();
                Ok(Expr::TexteFormate(TexteFormate {
                    parties: self.parties_f_texte(parties.clone())?,
                    ligne: j.ligne,
                    colonne: j.colonne,
                }))
            }
            Genre::MotCle(mot) => match mot {
                MotCle::Vrai => {
                    self.avancer();
                    Ok(litteral(ValeurLitteral::Booleen(true), &j))
                }
                MotCle::Faux => {
                    self.avancer();
                    Ok(litteral(ValeurLitteral::Booleen(false), &j))
                }
                MotCle::Nul => {
                    self.avancer();
                    Ok(litteral(ValeurLitteral::Nul, &j))
                }
                MotCle::Parent => {
                    self.avancer();
                    Ok(Expr::Identifiant(Identifiant {
                        nom: "parent".to_string(),
                        ligne: j.ligne,
                        colonne: j.colonne,
                    }))
                }
                MotCle::Fonction => self.fonction_anonyme(),
                _ => Err(self.erreur(
                    format!("le mot-clé '{}' ne peut pas être utilisé ici", nom_motcle(*mot)),
                    None,
                )),
            },
            Genre::Ident(nom) => {
                self.avancer();
                Ok(Expr::Identifiant(Identifiant {
                    nom: nom.clone(),
                    ligne: j.ligne,
                    colonne: j.colonne,
                }))
            }
            Genre::Op(op) if *op == "(" => {
                self.avancer();
                self.profondeur += 1;
                let e = self.expression()?;
                self.profondeur -= 1;
                self.attendre_op(")", Some("')' attendu".to_string()))?;
                Ok(e)
            }
            Genre::Op(op) if *op == "[" => {
                self.avancer();
                self.profondeur += 1;
                let mut elements = Vec::new();
                if !self.est_op(&["]"]) {
                    elements.push(self.expression()?);
                    while self.est_op(&[","]) {
                        self.avancer();
                        if self.est_op(&["]"]) {
                            break;
                        }
                        elements.push(self.expression()?);
                    }
                }
                self.profondeur -= 1;
                self.attendre_op("]", Some("']' attendu pour fermer la liste".to_string()))?;
                Ok(Expr::ListeLit(ListeLit {
                    elements,
                    ligne: j.ligne,
                    colonne: j.colonne,
                }))
            }
            Genre::Op(op) if *op == "{" => {
                self.avancer();
                self.profondeur += 1;
                let mut entrees = Vec::new();
                if !self.est_op(&["}"]) {
                    loop {
                        let cle = self.expression()?;
                        self.attendre_op(
                            ":",
                            Some("':' attendu entre la clé et la valeur du dictionnaire".to_string()),
                        )?;
                        entrees.push((cle, self.expression()?));
                        if self.est_op(&[","]) {
                            self.avancer();
                            if self.est_op(&["}"]) {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
                self.profondeur -= 1;
                self.attendre_op("}", Some("'}' attendu pour fermer le dictionnaire".to_string()))?;
                Ok(Expr::DicoLit(DicoLit {
                    entrees,
                    ligne: j.ligne,
                    colonne: j.colonne,
                }))
            }
            _ => {
                let trouve = decrire(&j);
                Err(self.erreur(format!("expression attendue, mais {trouve} trouvé"), None))
            }
        }
    }

    /// Les parties d'un `f"…"` : le texte brut passe tel quel, le code entre
    /// `{`…`} est re-lexé avec les positions réelles du fichier.
    fn parties_f_texte(&self, parties: Vec<PartieFTexte>) -> Result<Vec<PartieAst>, ErreurNck> {
        let mut sortie = Vec::with_capacity(parties.len());
        for partie in parties {
            match partie {
                PartieFTexte::Texte(texte) => sortie.push(PartieAst::Texte(texte)),
                PartieFTexte::Code { code, ligne, colonne } => {
                    // Python : `lexer(code, self.fichier)` — les erreurs du
                    // sous-lexeur gardent leurs positions relatives au morceau de
                    // code (aucun décalage n'est appliqué).
                    let jetons = lexer_dans(&code, &self.fichier)?;
                    let jetons: Vec<Jeton> = jetons
                        .into_iter()
                        .map(|mut j| {
                            j.ligne = ligne;
                            j.colonne += colonne - 1;
                            j
                        })
                        .collect();
                    let mut sous = Parseur::nouveau(jetons, self.fichier.clone());
                    sous.profondeur = 1;
                    let expr = sous.expression()?;
                    if !matches!(sous.courant().genre, Genre::FinDeFichier) {
                        let trouve = decrire(&sous.courant());
                        return Err(sous.erreur(
                            format!("fin de l'expression attendue dans le texte formaté, mais {trouve} trouvé"),
                            None,
                        ));
                    }
                    sortie.push(PartieAst::Code(Box::new(expr)));
                }
            }
        }
        Ok(sortie)
    }
}

/// `_decrire(jeton)` : la description d'un jeton dans les messages d'erreur
/// (miroir exact de la méthode statique homonyme du Python).
fn decrire(j: &Jeton) -> String {
    match &j.genre {
        Genre::FinDeFichier => "la fin du fichier".to_string(),
        Genre::Nl => "une fin de ligne".to_string(),
        Genre::Texte(t) => format!("le texte {}", crate::verificateur::repr_py(t)),
        Genre::Entier(texte) => format!("'{texte}'"),
        Genre::Reel(r) => format!("'{}'", repr_reel(*r)),
        Genre::Ident(nom) => format!("'{nom}'"),
        Genre::MotCle(mot) => format!("'{}'", nom_motcle(*mot)),
        Genre::Op(op) => format!("'{op}'"),
        Genre::TexteFormate(_) => "'ftexte'".to_string(),
    }
}

/// `parser(source, fichier)` — miroir de `nck/parseur.py :: parser`.
pub fn parser(source: &str, fichier: &str) -> Result<Programme, ErreurNck> {
    let jetons = lexer_dans(source, fichier)?;
    Parseur::nouveau(jetons, fichier).programme()
}

fn litteral(valeur: ValeurLitteral, j: &Jeton) -> Expr {
    Expr::Litteral(Litteral {
        valeur,
        ligne: j.ligne,
        colonne: j.colonne,
    })
}

/// Le texte d'un jeton (`Ident`, `MotCle`, `Texte`, …) : c'est la valeur Python
/// de `j.valeur` dans `parseur.py`.
fn nom_texte(j: &Jeton) -> String {
    match &j.genre {
        Genre::Ident(nom) => nom.clone(),
        Genre::Texte(t) => t.clone(),
        Genre::Entier(texte) => texte.clone(),
        Genre::MotCle(mot) => nom_motcle(*mot).to_string(),
        Genre::Op(op) => op.to_string(),
        Genre::Reel(r) => repr_reel(*r),
        Genre::Nl => "nl".to_string(),
        Genre::FinDeFichier => "fin".to_string(),
        Genre::TexteFormate(_) => "ftexte".to_string(),
    }
}

/// Cibles d'une affectation : variable, élément de liste ou champ.
fn affectable(e: &Expr) -> bool {
    matches!(e, Expr::Identifiant(_) | Expr::Index(_) | Expr::Membre(_))
}

/// Le nom d'un mot-clé, tel qu'il est écrit dans les messages d'erreur.
pub fn nom_motcle(mot: MotCle) -> &'static str {
    match mot {
        MotCle::Variable => "variable",
        MotCle::Constante => "constante",
        MotCle::Fonction => "fonction",
        MotCle::Retourner => "retourner",
        MotCle::Si => "si",
        MotCle::Sinon => "sinon",
        MotCle::TantQue => "tantque",
        MotCle::Pour => "pour",
        MotCle::Dans => "dans",
        MotCle::Fin => "fin",
        MotCle::Arreter => "arreter",
        MotCle::Continuer => "continuer",
        MotCle::Classe => "classe",
        MotCle::Herite => "herite",
        MotCle::Essayer => "essayer",
        MotCle::Attraper => "attraper",
        MotCle::Enfin => "enfin",
        MotCle::Lever => "lever",
        MotCle::Importer => "importer",
        MotCle::Depuis => "depuis",
        MotCle::Comme => "comme",
        MotCle::Selon => "selon",
        MotCle::Cas => "cas",
        MotCle::Statique => "statique",
        MotCle::Abstraite => "abstraite",
        MotCle::Parent => "parent",
        MotCle::Alors => "alors",
        MotCle::Enumeration => "enumeration",
        MotCle::Et => "et",
        MotCle::Ou => "ou",
        MotCle::Non => "non",
        MotCle::Vrai => "vrai",
        MotCle::Faux => "faux",
        MotCle::Nul => "nul",
    }
}
//! Expressions des Mélanges à variables : quantité calculée à partir de valeurs saisies
//! (ex. `surface * 1,1`). Calcul en `Decimal` uniquement, jamais en flottant.
//!
//! ```text
//! expression := terme (("+" | "-" | "−") terme)*
//! terme      := facteur (("*" | "×" | "/" | "÷") facteur)*
//! facteur    := ("-" | "−" | "+") facteur | nombre | variable | "(" expression ")"
//! ```

use std::collections::BTreeMap;
use std::fmt;

use rust_decimal::Decimal;

const LONGUEUR_MAX: usize = 200;
const PROFONDEUR_MAX: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenreErreur {
    Vide,
    CaractereInattendu(char),
    ParentheseManquante,
    NombreInvalide,
    VariableInconnue { nom: String, disponibles: String },
    DivisionParZero,
    Depassement,
    TropLongue,
    TropImbriquee,
}

/// Erreur d'analyse ou de calcul ; `position` : rang du caractère (à partir de 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurExpression {
    pub position: usize,
    pub genre: GenreErreur,
}

impl fmt::Display for ErreurExpression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = self.position;
        match &self.genre {
            GenreErreur::Vide => {
                write!(f, "formule vide : saisissez un calcul, ex. « surface * 2 »")
            }
            GenreErreur::CaractereInattendu(c) => {
                write!(f, "caractère « {c} » inattendu au rang {p}")
            }
            GenreErreur::ParentheseManquante => write!(f, "parenthèse manquante au rang {p}"),
            GenreErreur::NombreInvalide => write!(f, "nombre illisible au rang {p}"),
            GenreErreur::VariableInconnue { nom, disponibles } if disponibles.is_empty() => {
                write!(
                    f,
                    "variable inconnue « {nom} » : ce Mélange n'a pas de variable"
                )
            }
            GenreErreur::VariableInconnue { nom, disponibles } => write!(
                f,
                "variable inconnue « {nom} » ; variables disponibles : {disponibles}"
            ),
            GenreErreur::DivisionParZero => write!(f, "division par zéro au rang {p}"),
            GenreErreur::Depassement => write!(f, "résultat trop grand au rang {p}"),
            GenreErreur::TropLongue => {
                write!(f, "formule trop longue ({LONGUEUR_MAX} caractères au plus)")
            }
            GenreErreur::TropImbriquee => {
                write!(
                    f,
                    "trop de parenthèses imbriquées ({PROFONDEUR_MAX} au plus)"
                )
            }
        }
    }
}

impl std::error::Error for ErreurExpression {}

struct Analyseur<'a> {
    car: Vec<char>,
    i: usize,
    profondeur: usize,
    valeurs: &'a BTreeMap<String, Decimal>,
}

impl Analyseur<'_> {
    fn erreur(&self, genre: GenreErreur) -> ErreurExpression {
        ErreurExpression {
            position: self.i + 1,
            genre,
        }
    }

    fn espaces(&mut self) {
        while self.car.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn courant(&mut self) -> Option<char> {
        self.espaces();
        self.car.get(self.i).copied()
    }

    fn expression(&mut self) -> Result<Decimal, ErreurExpression> {
        let mut v = self.terme()?;
        while let Some(c @ ('+' | '-' | '−')) = self.courant() {
            let pos = self.i;
            self.i += 1;
            let d = self.terme()?;
            let r = if c == '+' {
                v.checked_add(d)
            } else {
                v.checked_sub(d)
            };
            v = r.ok_or(ErreurExpression {
                position: pos + 1,
                genre: GenreErreur::Depassement,
            })?;
        }
        Ok(v)
    }

    fn terme(&mut self) -> Result<Decimal, ErreurExpression> {
        let mut v = self.facteur()?;
        while let Some(c @ ('*' | '×' | '/' | '÷')) = self.courant() {
            let pos = self.i;
            self.i += 1;
            let d = self.facteur()?;
            let erreur = |genre| ErreurExpression {
                position: pos + 1,
                genre,
            };
            v = if matches!(c, '*' | '×') {
                v.checked_mul(d).ok_or(erreur(GenreErreur::Depassement))?
            } else if d.is_zero() {
                return Err(erreur(GenreErreur::DivisionParZero));
            } else {
                v.checked_div(d).ok_or(erreur(GenreErreur::Depassement))?
            };
        }
        Ok(v)
    }

    fn facteur(&mut self) -> Result<Decimal, ErreurExpression> {
        self.profondeur += 1;
        if self.profondeur > PROFONDEUR_MAX {
            return Err(self.erreur(GenreErreur::TropImbriquee));
        }
        let r = self.facteur_simple();
        self.profondeur -= 1;
        r
    }

    fn facteur_simple(&mut self) -> Result<Decimal, ErreurExpression> {
        match self.courant() {
            None => Err(self.erreur(GenreErreur::Vide)),
            Some('-' | '−') => {
                self.i += 1;
                Ok(-self.facteur()?)
            }
            Some('+') => {
                self.i += 1;
                self.facteur()
            }
            Some('(') => {
                self.i += 1;
                let v = self.expression()?;
                if self.courant() != Some(')') {
                    return Err(self.erreur(GenreErreur::ParentheseManquante));
                }
                self.i += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() => self.nombre(),
            Some(c) if c.is_alphabetic() => self.variable(),
            Some(c) => Err(self.erreur(GenreErreur::CaractereInattendu(c))),
        }
    }

    fn nombre(&mut self) -> Result<Decimal, ErreurExpression> {
        let debut = self.i;
        let mut texte = String::new();
        let mut separateur = false;
        while let Some(&c) = self.car.get(self.i) {
            if c.is_ascii_digit() {
                texte.push(c);
            } else if matches!(c, '.' | ',') && !separateur {
                separateur = true;
                texte.push('.');
            } else {
                break;
            }
            self.i += 1;
        }
        texte.parse().map_err(|_| ErreurExpression {
            position: debut + 1,
            genre: GenreErreur::NombreInvalide,
        })
    }

    fn variable(&mut self) -> Result<Decimal, ErreurExpression> {
        let debut = self.i;
        let mut nom = String::new();
        while let Some(&c) = self.car.get(self.i) {
            if c.is_alphanumeric() || c == '_' {
                nom.push(c);
                self.i += 1;
            } else {
                break;
            }
        }
        self.valeurs
            .get(&nom)
            .copied()
            .ok_or_else(|| ErreurExpression {
                position: debut + 1,
                genre: GenreErreur::VariableInconnue {
                    disponibles: self.valeurs.keys().cloned().collect::<Vec<_>>().join(", "),
                    nom,
                },
            })
    }
}

/// Évalue `expression` avec les `valeurs` des variables. Résultat non arrondi.
pub fn evaluer(
    expression: &str,
    valeurs: &BTreeMap<String, Decimal>,
) -> Result<Decimal, ErreurExpression> {
    let car: Vec<char> = expression.chars().collect();
    if car.len() > LONGUEUR_MAX {
        return Err(ErreurExpression {
            position: LONGUEUR_MAX + 1,
            genre: GenreErreur::TropLongue,
        });
    }
    let mut a = Analyseur {
        car,
        i: 0,
        profondeur: 0,
        valeurs,
    };
    if a.courant().is_none() {
        return Err(a.erreur(GenreErreur::Vide));
    }
    let v = a.expression()?;
    match a.courant() {
        None => Ok(v),
        Some(')') => Err(a.erreur(GenreErreur::CaractereInattendu(')'))),
        Some(c) => Err(a.erreur(GenreErreur::CaractereInattendu(c))),
    }
}

/// Noms de variables cités par l'expression (pour vérifier un Mélange sans valeurs).
pub fn variables_citees(expression: &str) -> Vec<String> {
    let mut noms = Vec::new();
    let mut courant = String::new();
    let mut dans_nombre = false;
    for c in expression.chars().chain(std::iter::once(' ')) {
        if c.is_alphabetic() || (!courant.is_empty() && (c.is_alphanumeric() || c == '_')) {
            if !dans_nombre {
                courant.push(c);
            }
        } else {
            if !courant.is_empty() && !noms.contains(&courant) {
                noms.push(std::mem::take(&mut courant));
            }
            courant.clear();
            dans_nombre = c.is_ascii_digit() || (dans_nombre && matches!(c, '.' | ','));
        }
    }
    noms
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn v(paires: &[(&str, Decimal)]) -> BTreeMap<String, Decimal> {
        paires.iter().map(|(n, d)| ((*n).to_string(), *d)).collect()
    }

    fn calc(e: &str) -> Result<Decimal, ErreurExpression> {
        evaluer(e, &v(&[("surface", dec!(12.5)), ("pièces", dec!(3))]))
    }

    #[test]
    fn expression_priorites_et_parentheses() {
        assert_eq!(calc("2 + 3 * 4").unwrap(), dec!(14));
        assert_eq!(calc("(2 + 3) × 4").unwrap(), dec!(20));
        assert_eq!(calc("surface * 1,1").unwrap(), dec!(13.75));
        assert_eq!(calc("−pièces + 10 ÷ 4").unwrap(), dec!(-0.5));
        assert_eq!(
            calc("surface / pièces * pièces").unwrap().round_dp(10),
            dec!(12.5)
        );
    }

    #[test]
    fn expression_decimal_0_1_plus_0_2_egal_0_3() {
        assert_eq!(calc("0,1 + 0.2").unwrap(), dec!(0.3));
    }

    #[test]
    fn expression_division_par_zero_refusee() {
        assert_eq!(
            calc("surface / (pièces - 3)").unwrap_err().genre,
            GenreErreur::DivisionParZero
        );
    }

    #[test]
    fn expression_variable_inconnue_refusee() {
        let e = calc("surfce * 2").unwrap_err();
        assert_eq!(e.position, 1);
        assert!(e.to_string().contains("pièces, surface"), "{e}");
    }

    #[test]
    fn expression_trop_imbriquee_ou_trop_longue_refusee() {
        let e = format!("{}1{}", "(".repeat(30), ")".repeat(30));
        assert_eq!(calc(&e).unwrap_err().genre, GenreErreur::TropImbriquee);
        assert_eq!(
            calc(&"1+".repeat(150)).unwrap_err().genre,
            GenreErreur::TropLongue
        );
    }

    #[test]
    fn expression_syntaxe_invalide_situee() {
        assert_eq!(calc("").unwrap_err().genre, GenreErreur::Vide);
        assert_eq!(
            calc("(2 + 3").unwrap_err().genre,
            GenreErreur::ParentheseManquante
        );
        let e = calc("2 $ 3").unwrap_err();
        assert_eq!(
            (e.position, e.genre),
            (3, GenreErreur::CaractereInattendu('$'))
        );
        assert!(calc("2 3").is_err());
        assert!(calc("2 +").is_err());
    }

    #[test]
    fn variables_citees_sans_les_nombres() {
        assert_eq!(
            variables_citees("surface*1,1 + (pièces_2 - 3)"),
            vec!["surface".to_string(), "pièces_2".into()]
        );
    }
}

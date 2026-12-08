//! Thèmes de document (ADR 0003) : mise en forme seulement. Le thème vit dans le profil
//! (`Entreprise::theme`) et se fige avec le vendeur à l'émission. Aucun réglage ne peut masquer
//! une mention : elles sont imprimées par une fonction commune à tous les thèmes.

use serde::{Deserialize, Serialize};

use crate::Error;

/// Thèmes disponibles : (identifiant, libellé). Chaque identifiant a son fichier Typst.
pub const THEMES: &[(&str, &str)] = &[
    ("sobre", "Sobre"),
    ("moderne", "Moderne"),
    ("artisan", "Artisan"),
    ("creatif", "Créatif"),
    ("compact", "Compact"),
    ("elegant", "Élégant"),
    ("classique", "Classique"),
    ("contraste", "Contrasté"),
];

/// Polices embarquées (`assets/polices`) : les seules possibles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Police {
    Fraunces,
    DmSans,
}

impl Police {
    /// Nom de famille Typst.
    pub fn famille(self) -> &'static str {
        match self {
            Police::Fraunces => "Fraunces 9pt",
            Police::DmSans => "DM Sans",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionLogo {
    #[default]
    Gauche,
    Centre,
    Droite,
}

/// Colonnes masquables. Quantité, prix, TVA et montant ne le sont jamais (`[C]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colonnes {
    pub unite: bool,
    pub description: bool,
    pub numero_ligne: bool,
}

impl Default for Colonnes {
    fn default() -> Self {
        Colonnes {
            unite: true,
            description: true,
            numero_ligne: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReglagesTheme {
    pub nom: String,
    /// Couleur d'accent `#RRGGBB` ; `None` : celle du thème.
    #[serde(default)]
    pub couleur: Option<String>,
    #[serde(default)]
    pub police_titres: Option<Police>,
    #[serde(default)]
    pub police_texte: Option<Police>,
    #[serde(default)]
    pub position_logo: PositionLogo,
    #[serde(default)]
    pub colonnes: Colonnes,
}

impl Default for ReglagesTheme {
    fn default() -> Self {
        ReglagesTheme {
            nom: "sobre".into(),
            couleur: None,
            police_titres: None,
            police_texte: None,
            position_logo: PositionLogo::Gauche,
            colonnes: Colonnes::default(),
        }
    }
}

/// Seuil de contraste de la couleur d'accent sur blanc (WCAG AA, choix d'accessibilité).
pub const CONTRASTE_MIN: f64 = 4.5;

impl ReglagesTheme {
    /// Thème connu ; couleur lisible sur fond blanc.
    pub fn verifier(&self) -> Result<(), Error> {
        if !THEMES.iter().any(|(id, _)| *id == self.nom) {
            return Err(Error::Theme(format!("thème « {} » inconnu", self.nom)));
        }
        if let Some(c) = &self.couleur {
            let rgb = couleur(c).ok_or_else(|| {
                Error::Theme(format!("couleur « {c} » invalide : format #RRGGBB attendu"))
            })?;
            let ratio = contraste(rgb, (255, 255, 255));
            if ratio < CONTRASTE_MIN {
                return Err(Error::Theme(format!(
                    "couleur « {c} » trop claire sur fond blanc (contraste {ratio:.1}:1, {CONTRASTE_MIN}:1 au moins) : choisissez une teinte plus foncée"
                )));
            }
        }
        Ok(())
    }
}

/// `#RRGGBB` → composantes.
pub fn couleur(texte: &str) -> Option<(u8, u8, u8)> {
    let h = texte.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((c(0)?, c(2)?, c(4)?))
}

fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let canal = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(r) + 0.7152 * canal(g) + 0.0722 * canal(b)
}

/// Rapport de contraste WCAG entre deux couleurs. Calcul en `f64` : ce n'est pas un montant,
/// l'invariant `Decimal` ne s'applique pas.
pub fn contraste(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (claire, foncee) = if la > lb { (la, lb) } else { (lb, la) };
    (claire + 0.05) / (foncee + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_couleur_contraste_insuffisant_refusee() {
        let mut t = ReglagesTheme {
            couleur: Some("#3B2116".into()),
            ..ReglagesTheme::default()
        };
        assert!(t.verifier().is_ok());
        t.couleur = Some("#F7F0E6".into());
        assert!(
            t.verifier()
                .unwrap_err()
                .to_string()
                .contains("trop claire")
        );
        t.couleur = Some("caramel".into());
        assert!(t.verifier().is_err());
        t.couleur = None;
        t.nom = "fluo".into();
        assert!(t.verifier().is_err());
    }

    #[test]
    fn contraste_noir_blanc_21() {
        assert!((contraste((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.01);
    }
}

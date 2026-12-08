//! Couleur d'accent de l'interface : ajustée par thème (clair, sombre) pour rester lisible.
//! Seuils : composant (bordure, indicateur) 3:1 sur le fond ; texte (boutons, liens) 4,5:1.

use ristreo_domaine::{contraste, couleur};

type Rgb = (u8, u8, u8);

const FOND_CLAIR: Rgb = (0xF7, 0xF0, 0xE6);
const FOND_SOMBRE: Rgb = (0x1E, 0x12, 0x0C);
const TEXTE_SUR_BOUTON_CLAIR: Rgb = (0xF7, 0xF0, 0xE6);
const TEXTE_SUR_BOUTON_SOMBRE: Rgb = (0x1E, 0x12, 0x0C);
const COMPOSANT_MIN: f64 = 3.0;
const TEXTE_MIN: f64 = 4.5;

/// Valeurs CSS à poser pour un thème, et si la teinte choisie a dû être modifiée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentAjuste {
    pub accent: String,
    pub accent_texte: String,
    pub bouton_fond: String,
    pub bouton_texte: String,
    pub modifie: bool,
}

fn hex((r, g, b): Rgb) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn vers_hsl((r, g, b): Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    );
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if (max - r).abs() < f64::EPSILON {
        ((g - b) / d).rem_euclid(6.0)
    } else if (max - g).abs() < f64::EPSILON {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn depuis_hsl(h: f64, s: f64, l: f64) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let p = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (p(r), p(g), p(b))
}

/// Éclaircit (`plus`) ou assombrit la teinte, par pas de 1 % de luminosité, jusqu'à `ok`.
fn jusqu_a(c: Rgb, plus: bool, ok: impl Fn(Rgb) -> bool) -> Rgb {
    let (h, s, mut l) = vers_hsl(c);
    let mut cur = c;
    while !ok(cur) && (0.0..=1.0).contains(&l) {
        l += if plus { 0.01 } else { -0.01 };
        cur = depuis_hsl(h, s, l.clamp(0.0, 1.0));
        if l <= 0.0 || l >= 1.0 {
            break;
        }
    }
    cur
}

/// Ajuste `choisie` (`#RRGGBB`) pour le thème ; `None` si la couleur est invalide.
pub fn ajuster(choisie: &str, sombre: bool) -> Option<AccentAjuste> {
    let base = couleur(choisie)?;
    let (fond, texte_bouton) = if sombre {
        (FOND_SOMBRE, TEXTE_SUR_BOUTON_SOMBRE)
    } else {
        (FOND_CLAIR, TEXTE_SUR_BOUTON_CLAIR)
    };
    // Sombre : on éclaircit pour se détacher du fond ; clair : on assombrit.
    let accent = jusqu_a(base, sombre, |c| contraste(c, fond) >= COMPOSANT_MIN);
    let accent_texte = jusqu_a(base, sombre, |c| contraste(c, fond) >= TEXTE_MIN);
    let bouton = jusqu_a(base, sombre, |c| {
        contraste(c, texte_bouton) >= TEXTE_MIN && contraste(c, fond) >= COMPOSANT_MIN
    });
    Some(AccentAjuste {
        modifie: accent != base || bouton != base,
        accent: hex(accent),
        accent_texte: hex(accent_texte),
        bouton_fond: hex(bouton),
        bouton_texte: hex(texte_bouton),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(h: &str) -> Rgb {
        couleur(h).unwrap_or_default()
    }

    #[test]
    fn jaune_pale_assombri_en_clair_et_seuils_atteints() {
        let Some(a) = ajuster("#FFEE88", false) else {
            panic!("couleur valide")
        };
        assert!(a.modifie);
        assert!(contraste(rgb(&a.accent), FOND_CLAIR) >= 3.0);
        assert!(contraste(rgb(&a.bouton_fond), rgb(&a.bouton_texte)) >= 4.5);
        assert!(contraste(rgb(&a.accent_texte), FOND_CLAIR) >= 4.5);
    }

    #[test]
    fn bleu_fonce_eclairci_en_sombre_et_seuils_atteints() {
        let Some(a) = ajuster("#112266", true) else {
            panic!("couleur valide")
        };
        assert!(a.modifie);
        assert!(contraste(rgb(&a.accent), FOND_SOMBRE) >= 3.0);
        assert!(contraste(rgb(&a.bouton_fond), rgb(&a.bouton_texte)) >= 4.5);
    }

    #[test]
    fn couleur_invalide_refusee() {
        assert!(ajuster("rouge", false).is_none());
    }
}

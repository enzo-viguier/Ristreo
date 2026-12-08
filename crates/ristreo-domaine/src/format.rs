//! Formats français des nombres, montants et dates.

use chrono::NaiveDate;
use rust_decimal::Decimal;

/// « 1 234,5 » : virgule décimale, espace insécable pour les milliers.
pub fn nombre(d: Decimal) -> String {
    let texte = d.normalize().to_string();
    let (entier, decimales) = texte.split_once('.').unwrap_or((&texte, ""));
    let (signe, chiffres) = entier.strip_prefix('-').map_or(("", entier), |c| ("-", c));
    let mut groupe = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i) % 3 == 0 {
            groupe.push('\u{a0}');
        }
        groupe.push(c);
    }
    match decimales {
        "" => format!("{signe}{groupe}"),
        _ => format!("{signe}{groupe},{decimales}"),
    }
}

/// « 1 234,50 € » : au moins 2 décimales, sans perdre celles d'un prix unitaire plus précis.
pub fn euros(d: Decimal) -> String {
    format!("{}\u{a0}€", montant(d))
}

/// « 1 234,50 » : au moins 2 décimales.
pub fn montant(d: Decimal) -> String {
    let mut d = d.normalize();
    if d.scale() < 2 {
        d.rescale(2);
    }
    let texte = nombre(d);
    // `nombre` normalise : on rétablit les zéros finaux perdus.
    match texte.split_once(',') {
        Some((_, dec)) if dec.len() >= 2 => texte,
        Some((_, dec)) => format!("{texte}{}", "0".repeat(2 - dec.len())),
        None => format!("{texte},00"),
    }
}

/// « 08/12/2026 ».
pub fn date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn format_francais_des_montants() {
        assert_eq!(euros(dec!(1234.5)), "1\u{a0}234,50\u{a0}€");
        assert_eq!(euros(dec!(-0.5)), "-0,50\u{a0}€");
        assert_eq!(euros(dec!(40)), "40,00\u{a0}€");
        assert_eq!(nombre(dec!(1234567)), "1\u{a0}234\u{a0}567");
        assert_eq!(nombre(dec!(12.50)), "12,5");
        assert_eq!(euros(dec!(33.333)), "33,333\u{a0}€");
    }
}

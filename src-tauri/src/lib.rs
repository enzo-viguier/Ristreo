//! Application Tauri de Ristréo : commandes et câblage.

use ristreo_domaine::{Ligne, Nature, Totaux, calculer_totaux};

/// Totaux de la facture de démonstration A du J0 (deux taux).
#[tauri::command]
fn calculer_totaux_demo() -> Totaux {
    let ligne = |designation: &str, quantite: i64, prix_centimes: i64, taux: i64, nature| Ligne {
        designation: designation.into(),
        quantite: quantite.into(),
        unite: String::new(),
        prix_unitaire_ht: rust_decimal::Decimal::new(prix_centimes, 2),
        taux_tva: Some(taux.into()),
        nature,
        ..Ligne::default()
    };
    calculer_totaux(
        &[
            ligne("Formation barista", 4, 8500, 20, Nature::Service),
            ligne("Café en grains", 12, 1850, 10, Nature::Bien),
            ligne("Entretien du moulin", 1, 12000, 20, Nature::Service),
        ],
        None,
        false,
    )
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![calculer_totaux_demo])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn f47_totaux_demo() {
        let t = calculer_totaux_demo();
        assert_eq!(t.total_ht, dec!(682.00));
        assert_eq!(t.total_ttc, dec!(796.20));
    }
}

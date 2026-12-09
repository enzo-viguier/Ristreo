//! Fiches des règles (`fiches_regles.tsv`) : nom lisible, explication et source officielle.
//! Texte d'interface seulement ; les valeurs légales restent dans les règles datées.

const FICHES: &str = include_str!("fiches_regles.tsv");

pub struct Fiche {
    pub nom: String,
    pub explication: &'static str,
    pub source: Option<&'static str>,
}

/// Colonnes d'une ligne : clé ou motif, nom, explication, source.
fn lignes() -> impl Iterator<Item = [&'static str; 4]> {
    FICHES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let mut c = l.split('\t');
            [(); 4].map(|()| c.next().unwrap_or("").trim())
        })
}

/// Un motif contient au plus un `*`, qui remplace une suite de caractères.
fn correspond(motif: &str, cle: &str) -> bool {
    match motif.split_once('*') {
        None => motif == cle,
        Some((debut, fin)) => {
            cle.len() >= debut.len() + fin.len() && cle.starts_with(debut) && cle.ends_with(fin)
        }
    }
}

pub fn fiche(cle: &str) -> Fiche {
    let exacte = lignes().find(|l| l[0] == cle);
    let motif = lignes().find(|l| l[0].contains('*') && correspond(l[0], cle));
    let pris = |i: usize| {
        [exacte, motif]
            .into_iter()
            .flatten()
            .map(|l| l[i])
            .find(|t| !t.is_empty())
    };
    Fiche {
        nom: pris(1).map_or_else(|| repli(cle), str::to_string),
        explication: pris(2).unwrap_or(""),
        source: pris(3),
    }
}

/// Clé sans fiche (règle ajoutée après cette version) : la clé rendue lisible.
fn repli(cle: &str) -> String {
    let t = cle.replace(['.', '_'], " ");
    let mut c = t.chars();
    c.next()
        .map(|p| p.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// Thème d'un groupe de règles (premier segment de la clé), dans l'ordre d'affichage.
pub const THEMES: &[(&str, &str)] = &[
    ("taux", "Taux de pénalités et d'intérêt"),
    ("franchise", "Franchise de TVA"),
    ("tva", "TVA"),
    ("delai", "Délais de paiement"),
    ("montant", "Montants"),
    ("seuil", "Seuils"),
    ("mention", "Mentions imprimées"),
    ("libelle", "Libellés imprimés"),
    ("formulaire", "Formulaires"),
    ("devis", "Devis"),
    ("numerotation", "Numérotation"),
    ("conservation", "Conservation"),
    ("modele", "Modèles d'e-mail et de relance"),
    ("date", "Calendrier de la facturation électronique"),
    ("flux", "Facturation électronique"),
    ("pa", "Plateforme agréée"),
    ("ereporting", "E-reporting"),
    ("alerte", "Messages d'alerte"),
];

/// Rang et nom du thème d'une clé ; un thème inconnu passe en dernier.
pub fn theme(cle: &str) -> (usize, &'static str) {
    let groupe = cle.split('.').next().unwrap_or("");
    THEMES
        .iter()
        .position(|(g, _)| *g == groupe)
        .map_or((THEMES.len(), "Autres"), |i| (i, THEMES[i].1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fiche_exacte_puis_motif() {
        let f = fiche("taux.penalites_bce_plus_10");
        assert_eq!(f.nom, "Taux des pénalités de retard (%)");
        assert!(f.source.is_some_and(|s| s.starts_with("https://")));
        // Nom exact, explication reprise du motif « tva.*.vatex ».
        let f = fiche("tva.export.vatex");
        assert_eq!(f.nom, "Code d'exonération : export");
        assert!(f.explication.contains("Factur-X"));
        assert_eq!(fiche("cle.inconnue_ici").nom, "Cle inconnue ici");
    }

    #[test]
    fn fiches_bien_formees() {
        for l in lignes() {
            assert!(
                !l[0].is_empty() && !l[1].is_empty(),
                "fiche incomplète : {l:?}"
            );
            assert!(l[0].matches('*').count() <= 1, "un seul * : {}", l[0]);
            assert!(
                l[3].is_empty() || l[3].starts_with("https://"),
                "source : {}",
                l[3]
            );
        }
    }

    #[test]
    fn toutes_les_regles_livrees_ont_un_nom_et_un_theme() {
        let regles = ristreo_domaine::Regles::initiales().unwrap();
        for r in regles.lignes() {
            assert!(
                lignes().any(|l| l[0] == r.cle),
                "règle sans fiche : {}",
                r.cle
            );
            assert!(
                theme(&r.cle).0 < THEMES.len(),
                "règle sans thème : {}",
                r.cle
            );
        }
    }
}

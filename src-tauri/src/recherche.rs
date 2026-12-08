//! Pré-remplissage du profil par l'API publique Recherche d'entreprises (DINUM).
//! Appel uniquement sur action de l'utilisateur ; tout échec laisse la saisie manuelle.
//! Limite de débit : un appel par clic ; une réponse 429 (trop de demandes) donne un message
//! « réessayez » au lieu d'une erreur technique. Aucune valeur de limite n'est codée (`[C]`).

use std::time::Duration;

use ristreo_domaine::{Adresse, Entreprise, FormeJuridique};
use serde::Deserialize;

const URL: &str = "https://recherche-entreprises.api.gouv.fr/search";

#[derive(Deserialize)]
struct Reponse {
    results: Vec<Resultat>,
}

#[derive(Deserialize)]
struct Resultat {
    siren: String,
    nom_raison_sociale: Option<String>,
    nom_complet: Option<String>,
    nature_juridique: Option<String>,
    siege: Siege,
}

#[derive(Deserialize)]
struct Siege {
    siret: Option<String>,
    numero_voie: Option<String>,
    type_voie: Option<String>,
    libelle_voie: Option<String>,
    complement_adresse: Option<String>,
    code_postal: Option<String>,
    libelle_commune: Option<String>,
}

/// SIREN (9 chiffres) ou SIRET (14 chiffres), espaces ignorés.
pub fn normaliser(numero: &str) -> Result<String, String> {
    let chiffres: String = numero.chars().filter(|c| !c.is_whitespace()).collect();
    if chiffres.chars().all(|c| c.is_ascii_digit()) && matches!(chiffres.len(), 9 | 14) {
        Ok(chiffres)
    } else {
        Err("Saisissez un SIREN (9 chiffres) ou un SIRET (14 chiffres).".into())
    }
}

/// Codes de catégorie juridique INSEE les plus courants ; les autres restent à choisir.
fn forme(code: Option<&str>) -> Option<FormeJuridique> {
    Some(match code? {
        "1000" => FormeJuridique::EiReel,
        "5498" => FormeJuridique::Eurl,
        "5499" => FormeJuridique::Sarl,
        "5710" => FormeJuridique::Sas,
        "5720" => FormeJuridique::Sasu,
        c if c.starts_with("55") || c.starts_with("56") => FormeJuridique::Sa,
        _ => return None,
    })
}

/// Profil pré-rempli (champs trouvés seulement) ; message d'erreur actionnable sinon.
pub async fn rechercher(numero: &str) -> Result<Entreprise, String> {
    let numero = normaliser(numero)?;
    let indisponible = |e: reqwest::Error| {
        format!(
            "Service Recherche d'entreprises indisponible ({e}). Saisissez les informations à la main."
        )
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("Ristreo (logiciel de facturation)")
        .build()
        .map_err(indisponible)?;
    let reponse = client
        // `numero` ne contient que des chiffres (vérifié par `normaliser`).
        .get(format!("{URL}?q={numero}&page=1&per_page=1"))
        .send()
        .await
        .map_err(indisponible)?;
    if reponse.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(
            "Trop de recherches en peu de temps : réessayez dans quelques secondes.".into(),
        );
    }
    let reponse: Reponse = reponse
        .error_for_status()
        .map_err(indisponible)?
        .json()
        .await
        .map_err(indisponible)?;
    let r = reponse
        .results
        .into_iter()
        .find(|r| numero.starts_with(&r.siren))
        .ok_or("Aucune entreprise trouvée pour ce numéro : vérifiez-le ou saisissez les informations à la main.")?;
    let s = r.siege;
    let voie = [s.numero_voie, s.type_voie, s.libelle_voie]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let ligne = match s.complement_adresse {
        Some(c) if !c.is_empty() => format!("{c}, {voie}"),
        _ => voie,
    };
    Ok(Entreprise {
        denomination: r.nom_raison_sociale.or(r.nom_complet).unwrap_or_default(),
        forme: forme(r.nature_juridique.as_deref()).unwrap_or_default(),
        adresse_siege: Adresse {
            ligne,
            code_postal: s.code_postal.unwrap_or_default(),
            ville: s.libelle_commune.unwrap_or_default(),
            pays: "FR".into(),
        },
        siren: Some(r.siren),
        siret: if numero.len() == 14 {
            Some(numero)
        } else {
            s.siret
        },
        ..Entreprise::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_valide_seulement() {
        assert_eq!(normaliser("900 000 001").unwrap(), "900000001");
        assert!(normaliser("90000000100012").is_ok());
        assert!(normaliser("12345").is_err());
        assert!(normaliser("90000000A").is_err());
    }

    #[test]
    fn formes_courantes() {
        assert_eq!(forme(Some("5710")), Some(FormeJuridique::Sas));
        assert_eq!(forme(Some("5599")), Some(FormeJuridique::Sa));
        assert_eq!(forme(Some("7120")), None);
    }

    /// Appel réseau réel : `cargo test -p ristreo -- --ignored`.
    #[test]
    #[ignore]
    fn recherche_reelle_par_siren() {
        let e = tauri::async_runtime::block_on(rechercher("130025265")).unwrap();
        assert_eq!(e.siren.as_deref(), Some("130025265"));
        assert_eq!(e.adresse_siege.code_postal, "75007");
    }
}

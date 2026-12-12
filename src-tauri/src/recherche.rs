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

/// Forme juridique déduite de la catégorie juridique INSEE (niveau III, 4 chiffres).
///
/// Source : nomenclature des catégories juridiques de l'INSEE, version du 01/09/2022,
/// https://www.insee.fr/fr/information/2028129 (fichier `cj_septembre_2022.xls`).
/// - `1000` (entrepreneur individuel) : aucune, l'INSEE ne distingue pas micro-entrepreneur et
///   entreprise individuelle au réel.
/// - `5498` (EURL) et `5720` (SASU) ne figurent plus dans la nomenclature (fondues dans `5499` et
///   `5710`) ; gardés pour les fiches anciennes. Une EURL est une SARL et une SASU une SAS :
///   `5499` et `5710` restent exacts, l'utilisateur précise s'il est seul associé.
/// - Sociétés d'exercice libéral (`5485`, `5585`, `5685`, `5785`), SPFPL (`5470`, `5570`,
///   `5670`, `5770`), fonds à forme sociétale (`5520`, `5620`) et société européenne (`5800`) :
///   aucune, leur sigle n'est pas celui de la variante la plus proche.
///
/// Tout code non couvert donne `None` : la forme est à choisir, jamais devinée.
fn forme(code: Option<&str>) -> Option<FormeJuridique> {
    let code = code?;
    Some(match code {
        "5498" => FormeJuridique::Eurl,
        "5720" => FormeJuridique::Sasu,
        "5710" => FormeJuridique::Sas,
        "5470" | "5485" | "5520" | "5570" | "5585" | "5620" | "5670" | "5685" => return None,
        // 54 : SARL (nationale, d'économie mixte, coopératives…, et 5499 sans autre indication).
        c if c.len() == 4 && c.starts_with("54") => FormeJuridique::Sarl,
        // 55 : SA à conseil d'administration ; 56 : SA à directoire.
        c if c.len() == 4 && (c.starts_with("55") || c.starts_with("56")) => FormeJuridique::Sa,
        _ => return None,
    })
}

/// Résultat du pré-remplissage : `forme_trouvee` est faux quand la catégorie INSEE ne donne pas
/// de forme sûre ; l'interface demande alors de la choisir (la forme de `entreprise` est ignorée).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preremplissage {
    pub entreprise: Entreprise,
    pub forme_trouvee: bool,
}

/// Profil pré-rempli (champs trouvés seulement) ; message d'erreur actionnable sinon.
pub async fn rechercher(numero: &str) -> Result<Preremplissage, String> {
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
    let forme = forme(r.nature_juridique.as_deref());
    let entreprise = Entreprise {
        denomination: r.nom_raison_sociale.or(r.nom_complet).unwrap_or_default(),
        forme: forme.clone().unwrap_or_default(),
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
    };
    Ok(Preremplissage {
        entreprise,
        forme_trouvee: forme.is_some(),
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
    fn un_code_connu_par_forme() {
        assert_eq!(forme(Some("5499")), Some(FormeJuridique::Sarl));
        assert_eq!(forme(Some("5458")), Some(FormeJuridique::Sarl));
        assert_eq!(forme(Some("5498")), Some(FormeJuridique::Eurl));
        assert_eq!(forme(Some("5710")), Some(FormeJuridique::Sas));
        assert_eq!(forme(Some("5720")), Some(FormeJuridique::Sasu));
        assert_eq!(forme(Some("5599")), Some(FormeJuridique::Sa));
        assert_eq!(forme(Some("5699")), Some(FormeJuridique::Sa));
    }

    #[test]
    fn code_inconnu_ou_ambigu_donne_none() {
        // Entrepreneur individuel : micro ou réel, l'INSEE ne le dit pas.
        assert_eq!(forme(Some("1000")), None);
        // Société européenne (essai de la revue 0.2.0), SEL, SPFPL, fonds, associations.
        for code in [
            "5800", "5485", "5785", "5470", "5770", "5520", "7120", "9220", "54", "",
        ] {
            assert_eq!(forme(Some(code)), None, "{code}");
        }
        assert_eq!(forme(None), None);
    }

    /// Appel réseau réel : `cargo test -p ristreo -- --ignored`.
    #[test]
    #[ignore]
    fn recherche_reelle_par_siren() {
        let e = tauri::async_runtime::block_on(rechercher("130025265"))
            .unwrap()
            .entreprise;
        assert_eq!(e.siren.as_deref(), Some("130025265"));
        assert_eq!(e.adresse_siege.code_postal, "75007");
    }
}

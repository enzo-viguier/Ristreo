//! Plateforme agréée : types d'échange des commandes, libellés venant des règles, pastille et frise.
//!
//! Les types `LigneFile`, `StatutHistorise`, `ResumeRecue` et `DeclarationEnregistree` vivent dans
//! `ristreo-stockage`, dont l'interface ne dépend pas : leurs miroirs en lecture seule sont ici.
//! Aucun libellé de statut ni texte légal n'est écrit dans l'interface : ils viennent de `config_pa`.

use chrono::{DateTime, NaiveDate};
use leptos::prelude::*;
use ristreo_domaine::{CodeStatut, ConfigPa, DonneesRecues, EReporting, EtatFile, EtatPa};
use serde::Deserialize;
use uuid::Uuid;

use crate::api::appeler;
use crate::etat::{Ctx, ctx};
use crate::util::date_fr;

/// Réponse de `config_pa`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct EtatConfigPa {
    pub config: ConfigPa,
    /// Un secret est enregistré au trousseau.
    pub secret: bool,
    pub libelles: Vec<(CodeStatut, String)>,
    pub alerte_simulee: String,
    pub depot_conseille: String,
}

impl EtatConfigPa {
    pub fn simulee(&self) -> bool {
        self.config.plateforme == "simulee"
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct LigneFile {
    pub operation_id: Uuid,
    pub genre: String,
    pub document_id: Option<Uuid>,
    pub numero: Option<String>,
    pub etat: EtatFile,
    pub tentatives: usize,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct StatutHistorise {
    pub sens: String,
    pub code: CodeStatut,
    pub code_pa: Option<String>,
    pub motif: Option<String>,
    pub horodatage_pa: Option<String>,
    pub plateforme: String,
    pub recu_le: String,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct ResumeRecue {
    pub id: Uuid,
    pub identifiant_pa: String,
    pub recu_le: String,
    pub nom_fichier: String,
    pub donnees: Option<DonneesRecues>,
    pub dernier_statut: Option<CodeStatut>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct DeclarationEnregistree {
    pub id: Uuid,
    pub declaration: EReporting,
    pub cree_le: String,
    pub etat: EtatFile,
    #[serde(default)]
    pub operation_id: Option<Uuid>,
}

/// Libellé d'un statut d'après les règles ; code absent de la liste : `brut`, sinon la clé du code.
pub fn libelle(c: Ctx, code: CodeStatut, brut: Option<&str>) -> String {
    c.pa.with(|p| {
        p.as_ref()
            .and_then(|p| p.libelles.iter().find(|(k, _)| *k == code))
            .map(|(_, l)| l.clone())
    })
    .or_else(|| brut.map(str::to_string))
    .unwrap_or_else(|| code.cle().to_string())
}

/// « 08/12/2026 14:05 » depuis un horodatage RFC 3339 ; texte brut s'il n'est pas lisible.
pub fn date_heure(h: &str) -> String {
    if let Ok(d) = DateTime::parse_from_rfc3339(h) {
        return d.format("%d/%m/%Y %H:%M").to_string();
    }
    match h.get(..10).and_then(|j| j.parse::<NaiveDate>().ok()) {
        Some(j) => date_fr(j),
        None => h.to_string(),
    }
}

/// Date seule (« 08/12/2026 ») depuis un horodatage ou une date ISO.
pub fn jour(h: &str) -> String {
    h.get(..10)
        .and_then(|j| j.parse::<NaiveDate>().ok())
        .map_or_else(|| h.to_string(), date_fr)
}

/// Nature d'une opération de la file (texte d'interface).
pub fn nature(genre: &str) -> String {
    match genre {
        "depot" => "Dépôt de facture".into(),
        "statut" => "Statut envoyé".into(),
        "ereporting" => "E-reporting".into(),
        autre => autre.to_string(),
    }
}

/// Texte de l'état de la file (outil, jamais une affirmation légale).
pub fn texte_file(etat: &EtatFile) -> String {
    match etat {
        EtatFile::EnAttente => "En attente".into(),
        EtatFile::EnEchec { .. } => "Échec".into(),
        EtatFile::Transmise => "Transmise".into(),
    }
}

fn classe_statut(code: CodeStatut) -> &'static str {
    match code {
        CodeStatut::Deposee => "pastille accent",
        CodeStatut::Encaissee | CodeStatut::Acceptee => "pastille succes",
        CodeStatut::Rejetee | CodeStatut::Refusee => "pastille erreur",
        CodeStatut::Autre => "pastille neutre",
    }
}

/// Pastille d'état de transmission. La couleur vient du `CodeStatut`, jamais du libellé.
#[component]
pub fn PastillePa(etat: EtatPa) -> impl IntoView {
    let c = ctx();
    let e = etat.clone();
    let (classe, info) = match (&etat.file, etat.dernier_statut) {
        (Some(EtatFile::EnAttente), _) => ("pastille neutre", None),
        (Some(EtatFile::EnEchec { definitif, .. }), _) => (
            "pastille erreur",
            Some(if *definitif {
                "À rejouer depuis la facture"
            } else {
                "Nouvel essai automatique"
            }),
        ),
        (_, Some(code)) => (classe_statut(code), None),
        _ => ("pastille neutre", None),
    };
    let texte = move || match (&e.file, e.dernier_statut) {
        (Some(EtatFile::EnAttente), _) => "En attente".to_string(),
        (Some(EtatFile::EnEchec { .. }), _) => "Échec".to_string(),
        (_, Some(code)) => libelle(c, code, None),
        (Some(EtatFile::Transmise), None) => "Transmise".to_string(),
        (None, None) => "—".to_string(),
    };
    let e2 = etat.clone();
    let texte_nom = texte.clone();
    let nom = move || {
        let base = match &e2.file {
            Some(EtatFile::EnAttente) => "en attente".to_string(),
            Some(EtatFile::EnEchec {
                definitif: true, ..
            }) => "échec, à rejouer".to_string(),
            Some(EtatFile::EnEchec { .. }) => "échec, nouvel essai automatique".to_string(),
            _ => texte_nom(),
        };
        format!(
            "Plateforme : {base}{}",
            if e2.simulee { " (simulée)" } else { "" }
        )
    };
    let echec = matches!(etat.file, Some(EtatFile::EnEchec { .. }));
    view! {
        <span class=classe title=info aria-label=nom>
            {texte}
            {echec.then(|| view! { " "<span aria-hidden="true">"↻"</span> })}
            {etat.simulee.then(|| view! { <sup class="simulee">"simulée"</sup> })}
        </span>
    }
}

/// Frise des statuts, plus ancien en haut. `tete` : état de la file, s'il n'est pas transmis.
#[component]
pub fn Frise(statuts: Vec<StatutHistorise>, #[prop(optional)] tete: Vec<String>) -> impl IntoView {
    let c = ctx();
    view! {
        <ol class="frise">
            {tete.into_iter().map(|t| view! { <li class="frise-tete">{t}</li> }).collect_view()}
            {statuts.into_iter().map(|s| {
                let date = date_heure(s.horodatage_pa.as_deref().unwrap_or(&s.recu_le));
                let lib = libelle(c, s.code, s.code_pa.as_deref());
                view! {
                    <li>
                        <span class="frise-date">{date}</span>
                        <strong>{lib}</strong>
                        {(s.sens == "emis").then(|| view! { <span class="doux">" — envoyé par vous"</span> })}
                        {(s.plateforme == "simulee").then(|| view! { <span class="doux">" — simulée"</span> })}
                        {s.motif.map(|m| view! { <div class="frise-motif">"Motif : "{m}</div> })}
                    </li>
                }
            }).collect_view()}
        </ol>
    }
}

/// Opération de la file à rejouer pour un document (échec définitif).
pub async fn operation_a_rejouer(id: Uuid) -> Option<Uuid> {
    let file = appeler::<Vec<LigneFile>>("file_pa", serde_json::json!({}))
        .await
        .ok()?;
    file.into_iter()
        .find(|l| {
            l.document_id == Some(id)
                && matches!(
                    l.etat,
                    EtatFile::EnEchec {
                        definitif: true,
                        ..
                    }
                )
        })
        .map(|l| l.operation_id)
}

/// Recharge le réglage de la plateforme dans le contexte.
pub fn charger_config(c: Ctx) {
    leptos::task::spawn_local(async move {
        if let Ok(p) = appeler::<EtatConfigPa>("config_pa", serde_json::json!({})).await {
            let _ = c.pa.try_set(Some(p));
        }
    });
}

/// Badges et bandeaux : réglage, règles à renouveler, factures échues et reçues à traiter.
pub fn charger_indicateurs(c: Ctx) {
    charger_config(c);
    leptos::task::spawn_local(async move {
        if let Ok(r) = appeler::<Vec<(String, NaiveDate)>>(
            "regles_a_renouveler_bientot",
            serde_json::json!({}),
        )
        .await
        {
            let _ = c.renouveler.try_set(r);
        }
        if let Ok(r) = appeler::<Vec<serde_json::Value>>("relances", serde_json::json!({})).await {
            let _ = c.echues.try_set(r.len());
        }
        if let Ok(r) = appeler::<Vec<ResumeRecue>>("factures_recues", serde_json::json!({})).await {
            let _ = c
                .a_traiter
                .try_set(r.iter().filter(|f| f.dernier_statut.is_none()).count());
        }
    });
}

/// Rejoue une opération et recharge ; toast de retour.
pub fn rejouer(c: Ctx, operation: Option<Uuid>, texte_ok: &'static str) {
    leptos::task::spawn_local(async move {
        match appeler::<()>("rejouer_pa", serde_json::json!({"operationId": operation})).await {
            Ok(()) => c.toast(texte_ok),
            Err(m) => c.toast(m),
        }
        c.actualiser();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horodatage_lisible_ou_brut() {
        assert_eq!(date_heure("2026-12-08T14:05:00+01:00"), "08/12/2026 14:05");
        assert_eq!(date_heure("2026-12-08"), "08/12/2026");
        assert_eq!(date_heure("hier"), "hier");
        assert_eq!(jour("2026-12-08T14:05:00Z"), "08/12/2026");
    }

    #[test]
    fn nature_connue_ou_valeur_brute() {
        assert_eq!(nature("depot"), "Dépôt de facture");
        assert_eq!(nature("autre-chose"), "autre-chose");
    }
}

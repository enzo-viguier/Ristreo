//! Paramètres → Messagerie : serveur SMTP. Le mot de passe va dans le trousseau du système
//! et n'est jamais réaffiché.

use leptos::prelude::*;
use ristreo_domaine::{ConfigSmtp, Securite};
use serde::Deserialize;

use crate::api::appeler;
use crate::composants::{Bandeau, Champ, Choix, Squelette};
use crate::etat::ctx;
use crate::util::{valeur_evt, vide_en_none};

#[derive(Deserialize)]
struct EtatSmtp {
    config: Option<ConfigSmtp>,
    mot_de_passe: bool,
}

#[component]
pub fn Messagerie() -> impl IntoView {
    let c = ctx();
    let config = RwSignal::new(ConfigSmtp {
        port: 465,
        ..ConfigSmtp::default()
    });
    let mot_de_passe = RwSignal::new(String::new());
    let dans_trousseau = RwSignal::new(false);
    let pret = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let message = RwSignal::new(None::<(bool, String)>);
    let occupe = RwSignal::new(false);
    let occupe_essai = RwSignal::new(false);

    let charger = move || {
        leptos::task::spawn_local(async move {
            match appeler::<EtatSmtp>("config_smtp", serde_json::json!({})).await {
                Ok(e) => {
                    if let Some(cf) = e.config {
                        let _ = config.try_set(cf);
                    }
                    let _ = dans_trousseau.try_set(e.mot_de_passe);
                    let _ = erreur.try_set(None);
                    let _ = pret.try_set(true);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    charger();

    // Enregistre ; `essai` envoie ensuite un message d'essai à l'expéditeur.
    let enregistrer = move |essai: bool| {
        message.set(None);
        let port = config.with_untracked(|c| c.port);
        if port == 0 {
            message.set(Some((
                false,
                "Port : un nombre entre 1 et 65535 (465 ou 587 en général).".into(),
            )));
            crate::util::focus_id("smtp-port".into());
            return;
        }
        let drapeau = if essai { occupe_essai } else { occupe };
        drapeau.set(true);
        leptos::task::spawn_local(async move {
            let mdp = vide_en_none(mot_de_passe.get_untracked().trim().to_string());
            let r = async {
                appeler::<()>(
                    "enregistrer_smtp",
                    serde_json::json!({"config": config.get_untracked(), "motDePasse": mdp}),
                )
                .await?;
                if mdp.is_some() {
                    let _ = mot_de_passe.try_set(String::new());
                    let _ = dans_trousseau.try_set(true);
                }
                if essai {
                    appeler::<String>("tester_smtp", serde_json::json!({})).await
                } else {
                    Ok("Messagerie enregistrée.".to_string())
                }
            }
            .await;
            let _ = message.try_set(Some(match r {
                Ok(m) => (true, m),
                Err(m) => (false, m),
            }));
            let _ = drapeau.try_set(false);
        });
    };
    let oublier = move |_| {
        leptos::task::spawn_local(async move {
            match appeler::<()>("oublier_smtp", serde_json::json!({})).await {
                Ok(()) => {
                    let _ = dans_trousseau.try_set(false);
                    c.toast("Mot de passe retiré du trousseau.");
                }
                Err(m) => {
                    let _ = message.try_set(Some((false, m)));
                }
            }
        });
    };
    let securite = |s: &mut ConfigSmtp, v: String| {
        // Le port suit la connexion choisie ; il reste modifiable ensuite.
        if v == "start_tls" {
            s.securite = Securite::StartTls;
            if s.port == 465 {
                s.port = 587;
            }
        } else {
            s.securite = Securite::Tls;
            if s.port == 587 {
                s.port = 465;
            }
        }
    };

    view! {
        <section aria-labelledby="messagerie-titre">
            <h2 id="messagerie-titre" tabindex="-1">"Messagerie"</h2>
            <p class="doux">"Pour envoyer vos devis et factures depuis Ristréo. Sans configuration, « Ouvrir dans ma messagerie » reste disponible. Le mot de passe est gardé dans le trousseau de votre système, jamais dans la base ni dans les sauvegardes."</p>
            <Bandeau erreur reessayer=Callback::new(move |()| charger()) />
            {move || if !pret.get() {
                erreur.get().is_none().then(|| view! { <Squelette /> }).into_any()
            } else {
                view! {
                    <div class="rangee">
                        <Champ label="Serveur SMTP" id="smtp-hote" etat=config requis=true aide="Par exemple smtp.exemple.fr"
                            lire=|c: &ConfigSmtp| c.hote.clone() ecrire=|c: &mut ConfigSmtp, v: String| c.hote = v.trim().to_string() />
                        <Choix label="Connexion" id="smtp-securite" etat=config
                            options=vec![("tls".into(), "TLS, port 465".into()), ("start_tls".into(), "STARTTLS, port 587".into())]
                            lire=|c: &ConfigSmtp| if c.securite == Securite::StartTls { "start_tls".into() } else { "tls".into() }
                            ecrire=securite />
                        <Champ label="Port" id="smtp-port" etat=config type_="number"
                            lire=|c: &ConfigSmtp| c.port.to_string()
                            ecrire=|c: &mut ConfigSmtp, v: String| c.port = v.trim().parse().unwrap_or(0)
                            aide="Entre 1 et 65535 (465 ou 587 en général)." />
                    </div>
                    <div class="rangee">
                        <Champ label="Identifiant de connexion" id="smtp-utilisateur" etat=config requis=true
                            lire=|c: &ConfigSmtp| c.utilisateur.clone() ecrire=|c: &mut ConfigSmtp, v: String| c.utilisateur = v />
                        <div class="champ">
                            <label for="smtp-mdp">"Mot de passe"</label>
                            <input id="smtp-mdp" type="password" autocomplete="new-password" aria-describedby="smtp-mdp-aide"
                                prop:value=move || mot_de_passe.get() on:input=move |e| mot_de_passe.set(valeur_evt(&e)) />
                            <div id="smtp-mdp-aide" class="aide">
                                {move || if dans_trousseau.get() {
                                    "Un mot de passe est enregistré dans le trousseau. Laissez vide pour le conserver."
                                } else {
                                    "Aucun mot de passe enregistré. Il sera gardé dans le trousseau du système."
                                }}
                            </div>
                        </div>
                    </div>
                    <div class="rangee">
                        <Champ label="Adresse d'expédition" id="smtp-expediteur" etat=config requis=true type_="email"
                            lire=|c: &ConfigSmtp| c.expediteur.clone() ecrire=|c: &mut ConfigSmtp, v: String| c.expediteur = v.trim().to_string() />
                        <Champ label="Nom affiché (facultatif)" id="smtp-nom" etat=config
                            lire=|c: &ConfigSmtp| c.nom_expediteur.clone().unwrap_or_default()
                            ecrire=|c: &mut ConfigSmtp, v: String| c.nom_expediteur = vide_en_none(v) />
                    </div>
                    {move || message.get().map(|(ok, m)| view! {
                        <p class=if ok { "succes-texte" } else { "erreur-champ" } role=if ok { "status" } else { "alert" }>{m}</p>
                    })}
                    <div class="dialogue-actions gauche">
                        <button class="btn principal" disabled=move || occupe.get() || occupe_essai.get() on:click=move |_| enregistrer(false)>
                            {move || if occupe.get() { "Enregistrement…" } else { "Enregistrer" }}
                        </button>
                        <button class="btn" disabled=move || occupe.get() || occupe_essai.get() on:click=move |_| enregistrer(true)>
                            {move || if occupe_essai.get() { "Envoi en cours…" } else { "Enregistrer et envoyer un message d'essai" }}
                        </button>
                        {move || dans_trousseau.get().then(|| view! {
                            <button class="btn danger" on:click=oublier>"Oublier le mot de passe"</button>
                        })}
                    </div>
                }.into_any()
            }}
        </section>
    }
}

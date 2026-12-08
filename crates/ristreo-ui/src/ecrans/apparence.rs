//! Profil → « Apparence des documents » : thème, couleur, polices, logo, colonnes, aperçu.

use leptos::prelude::*;
use ristreo_domaine::{
    Adresse, AdresseClient, CONTRASTE_MIN, Client, Document, Entreprise, Ligne, Police,
    PositionLogo, TypeDocument, contraste, couleur,
};
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::api::appeler;
use crate::composants::{Case, Choix};
use crate::etat::{Modif, Route, ctx};
use crate::util::{anti_rebond, valeur_evt};

#[derive(Deserialize, Clone)]
struct Theme {
    id: String,
    libelle: String,
}

/// Description courte d'un thème (texte d'interface, sans valeur légale).
fn description(id: &str) -> &'static str {
    match id {
        "sobre" => "Neutre et lisible, le choix par défaut.",
        "moderne" => "Lignes nettes, accent de couleur.",
        "artisan" => "Chaleureux, adapté aux devis de chantier.",
        "creatif" => "Plus expressif, titres mis en avant.",
        "compact" => "Resserré : plus de lignes par page.",
        "elegant" => "Aéré, titres en empattement.",
        "classique" => "Mise en page traditionnelle.",
        "contraste" => "Fort contraste, lecture facilitée.",
        _ => "",
    }
}

/// Erreur de contraste d'une couleur d'accent sur fond blanc, ou `None` si elle convient.
pub fn erreur_couleur(c: &str) -> Option<String> {
    let Some(rgb) = couleur(c) else {
        return Some("Couleur invalide : choisissez-en une avec le sélecteur.".into());
    };
    let r = contraste(rgb, (255, 255, 255));
    (r < CONTRASTE_MIN).then(|| {
        format!(
            "Cette couleur est trop claire sur le papier blanc (contraste {r:.1}:1, minimum {CONTRASTE_MIN}:1). Choisissez une teinte plus foncée."
        )
    })
}

fn document_demo(jour: chrono::NaiveDate, type_document: TypeDocument) -> Document {
    let ligne = |des: &str, q: i64, p: i64| Ligne {
        designation: des.into(),
        description: Some("Détail de la prestation d'exemple.".into()),
        quantite: Decimal::new(q, 0),
        unite: "u".into(),
        code_unite: "C62".into(),
        prix_unitaire_ht: Decimal::new(p, 0),
        taux_tva: Some(Decimal::new(20, 0)),
        ..Ligne::default()
    };
    // Client d'exemple : l'aperçu passe par le figement, qui exige un client.
    let client = Client {
        nom: "Client d'exemple".into(),
        adresses: vec![AdresseClient {
            adresse: Adresse {
                ligne: "1 rue de l'Exemple".into(),
                code_postal: "75001".into(),
                ville: "Paris".into(),
                pays: "FR".into(),
            },
            ..AdresseClient::default()
        }],
        ..Client::default()
    };
    Document {
        client: Some(client),
        lignes: vec![
            ligne("Prestation d'exemple", 2, 120),
            ligne("Fourniture d'exemple", 5, 18),
        ],
        ..Document::nouveau(type_document, jour, 30)
    }
}

#[component]
pub fn SectionApparence(ent: RwSignal<Entreprise>) -> impl IntoView {
    let c = ctx();
    let modif = use_context::<Modif>();
    let themes = RwSignal::new(Vec::<Theme>::new());
    let erreur_c = RwSignal::new(None::<String>);
    let coul = RwSignal::new(
        ent.with_untracked(|e| e.theme.couleur.clone())
            .unwrap_or_else(|| "#3b2116".into()),
    );
    let pages = RwSignal::new(Vec::<String>::new());
    let erreur_ap = RwSignal::new(None::<String>);
    let occupe = RwSignal::new(false);
    let generation = RwSignal::new(0u64);
    // Le bloc légal d'une facture diffère de celui d'un devis : on peut vérifier les deux.
    let nature = RwSignal::new(TypeDocument::Devis);
    let notifier = move || {
        if let Some(m) = modif {
            m.0.update(|n| *n += 1);
        }
    };
    leptos::task::spawn_local(async move {
        if let Ok(t) = appeler::<Vec<Theme>>("themes", serde_json::json!({})).await {
            let _ = themes.try_set(t);
        }
    });

    let lancer = anti_rebond(500, move || {
        let g = generation.get_untracked() + 1;
        generation.set(g);
        let theme = ent.with_untracked(|e| e.theme.clone());
        // Une couleur refusée n'est jamais envoyée : l'aperçu garde la dernière valeur valable.
        let doc = document_demo(c.aujourdhui.get_untracked(), nature.get_untracked());
        occupe.set(true);
        leptos::task::spawn_local(async move {
            let r = appeler::<Vec<String>>(
                "apercu",
                serde_json::json!({"document": doc, "theme": theme}),
            )
            .await;
            if generation.try_get_untracked() != Some(g) {
                return;
            }
            match r {
                Ok(p) => {
                    let _ = pages.try_set(p);
                    let _ = erreur_ap.try_set(None);
                }
                Err(m) => {
                    let _ = erreur_ap.try_set(Some(m));
                }
            }
            let _ = occupe.try_set(false);
        });
    });
    Effect::new({
        let lancer = lancer.clone();
        move |_| {
            ent.with(|e| e.theme.clone());
            nature.track();
            lancer();
        }
    });

    let choisir_theme = move |id: String| {
        ent.update(|e| e.theme.nom = id);
        notifier();
    };
    let choisir_couleur = move |v: String| {
        coul.set(v.clone());
        match erreur_couleur(&v) {
            Some(m) => erreur_c.set(Some(m)),
            None => {
                erreur_c.set(None);
                ent.update(|e| e.theme.couleur = Some(v));
                notifier();
            }
        }
    };
    let couleur_du_theme = move |_| {
        erreur_c.set(None);
        ent.update(|e| e.theme.couleur = None);
        notifier();
    };
    let polices = || {
        vec![
            (String::new(), "Celle du thème".to_string()),
            ("fraunces".into(), "Fraunces (titres, empattement)".into()),
            ("dm_sans".into(), "DM Sans (texte, sans empattement)".into()),
        ]
    };
    view! {
        <section aria-labelledby="apparence-titre">
            <h2 id="apparence-titre" tabindex="-1">"Apparence des documents"</h2>
            <p class="doux">"S'applique aux prochains documents et aux brouillons. Les documents déjà émis gardent l'apparence qu'ils avaient à l'émission. Aucun réglage ne peut masquer une mention obligatoire."</p>
            <div class="apparence">
                <div>
                    <fieldset class="vignettes">
                        <legend>"Thème"</legend>
                        <div class="vignettes-liste">
                            <For each=move || themes.get() key=|t| t.id.clone() let:t>
                                {
                                    let id = t.id.clone();
                                    let id2 = t.id.clone();
                                    let id3 = t.id.clone();
                                    view! {
                                        <label class="vignette" class:choisie=move || ent.with(|e| e.theme.nom == id)>
                                            <input type="radio" name="theme-document" value=id2.clone()
                                                prop:checked=move || ent.with(|e| e.theme.nom == id2)
                                                on:change=move |_| choisir_theme(id3.clone()) />
                                            <span class="vignette-nom">{t.libelle.clone()}</span>
                                            <span class="doux">{description(&t.id)}</span>
                                        </label>
                                    }
                                }
                            </For>
                        </div>
                    </fieldset>
                    <div class="champ">
                        <label for="theme-couleur">"Couleur d'accent des documents"</label>
                        <div class="rangee-couleur">
                            <input id="theme-couleur" type="color" prop:value=move || coul.get()
                                aria-describedby="theme-couleur-aide"
                                on:input=move |e| choisir_couleur(valeur_evt(&e)) />
                            <button class="btn petit" on:click=couleur_du_theme>"Couleur du thème"</button>
                            <span class="doux">{move || ent.with(|e| e.theme.couleur.clone()).unwrap_or_else(|| "couleur du thème".into())}</span>
                        </div>
                        <div id="theme-couleur-aide" class="aide" aria-live="polite">
                            {format!("Doit rester lisible sur papier blanc (contraste d'au moins {CONTRASTE_MIN}:1).")}
                            {move || erreur_c.get().map(|m| view! { <span class="erreur-champ">" "{m}</span> })}
                        </div>
                    </div>
                    <div class="rangee">
                        <Choix label="Police des titres" id="theme-police-titres" etat=ent options=polices()
                            lire=|e: &Entreprise| match e.theme.police_titres { None => String::new(), Some(Police::Fraunces) => "fraunces".into(), Some(Police::DmSans) => "dm_sans".into() }
                            ecrire=|e: &mut Entreprise, v: String| e.theme.police_titres = match v.as_str() { "fraunces" => Some(Police::Fraunces), "dm_sans" => Some(Police::DmSans), _ => None } />
                        <Choix label="Police du texte" id="theme-police-texte" etat=ent options=polices()
                            lire=|e: &Entreprise| match e.theme.police_texte { None => String::new(), Some(Police::Fraunces) => "fraunces".into(), Some(Police::DmSans) => "dm_sans".into() }
                            ecrire=|e: &mut Entreprise, v: String| e.theme.police_texte = match v.as_str() { "fraunces" => Some(Police::Fraunces), "dm_sans" => Some(Police::DmSans), _ => None } />
                        <Choix label="Position du logo" id="theme-logo" etat=ent
                            options=vec![("gauche".into(), "À gauche".into()), ("centre".into(), "Au centre".into()), ("droite".into(), "À droite".into())]
                            lire=|e: &Entreprise| match e.theme.position_logo { PositionLogo::Gauche => "gauche".into(), PositionLogo::Centre => "centre".into(), PositionLogo::Droite => "droite".into() }
                            ecrire=|e: &mut Entreprise, v: String| e.theme.position_logo = match v.as_str() { "centre" => PositionLogo::Centre, "droite" => PositionLogo::Droite, _ => PositionLogo::Gauche } />
                    </div>
                    <fieldset>
                        <legend>"Colonnes du tableau des lignes"</legend>
                        <Case label="Afficher l'unité" etat=ent lire=|e: &Entreprise| e.theme.colonnes.unite ecrire=|e: &mut Entreprise, v| e.theme.colonnes.unite = v />
                        <Case label="Afficher la description" etat=ent lire=|e: &Entreprise| e.theme.colonnes.description ecrire=|e: &mut Entreprise, v| e.theme.colonnes.description = v />
                        <Case label="Numéroter les lignes" etat=ent lire=|e: &Entreprise| e.theme.colonnes.numero_ligne ecrire=|e: &mut Entreprise, v| e.theme.colonnes.numero_ligne = v />
                        <p class="doux">"La quantité, l'unité, le prix, la TVA et le montant restent toujours visibles ; masquer la colonne Unité la place à côté de la quantité."</p>
                    </fieldset>
                </div>
                <div class="apercu-theme" aria-label="Aperçu avec ce réglage">
                    <div class="onglets" role="group" aria-label="Type de document d'exemple"
                        on:keydown=move |e: web_sys::KeyboardEvent| if matches!(e.key().as_str(), "ArrowLeft" | "ArrowRight") {
                            e.prevent_default();
                            let (autre, id) = if nature.get_untracked() == TypeDocument::Devis {
                                (TypeDocument::Facture, "apercu-facture")
                            } else {
                                (TypeDocument::Devis, "apercu-devis")
                            };
                            nature.set(autre);
                            crate::util::focus_id(id.into());
                        }>
                        <button id="apercu-devis" aria-pressed=move || (nature.get() == TypeDocument::Devis).to_string()
                            on:click=move |_| nature.set(TypeDocument::Devis)>"Devis"</button>
                        <button id="apercu-facture" aria-pressed=move || (nature.get() == TypeDocument::Facture).to_string()
                            on:click=move |_| nature.set(TypeDocument::Facture)>"Facture"</button>
                    </div>
                    {move || erreur_ap.get().map(|m| view! {
                        <p class="bandeau-erreur" role="alert"><span>{m}</span>
                            <button class="btn" on:click=move |_| c.aller(Route::Regles(None))>"Ouvrir les Règles"</button></p>
                    })}
                    <div class="pages" aria-busy=move || occupe.get().to_string() class:occupe=move || occupe.get()>
                        {move || {
                            let p = pages.get();
                            let n = p.len();
                            let de = if nature.get() == TypeDocument::Devis { "du devis" } else { "de la facture" };
                            p.into_iter().enumerate().map(|(i, svg)| {
                                let src = format!("data:image/svg+xml;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&svg)));
                                view! { <img class="page" src=src alt=format!("Page {} sur {n} {de} d'exemple", i + 1) /> }
                            }).collect_view()
                        }}
                        {move || (pages.with(|p| p.is_empty()) && erreur_ap.get().is_none()).then(|| view! { <p class="doux">"Aperçu en préparation…"</p> })}
                    </div>
                    <p class="doux">{move || if nature.get() == TypeDocument::Devis { "Devis d'exemple, sans valeur." } else { "Facture d'exemple, sans valeur." }}</p>
                </div>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn couleur_trop_claire_refusee_et_foncee_acceptee() {
        assert!(erreur_couleur("#ffff00").is_some());
        assert!(erreur_couleur("zzz").is_some());
        assert!(erreur_couleur("#3b2116").is_none());
    }
}

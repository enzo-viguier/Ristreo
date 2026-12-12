//! Grille de lignes (devis, factures, Mélanges) : une `<input>` par cellule, tout au clavier,
//! autocomplétion depuis la Carte.

use leptos::prelude::*;
use ristreo_domaine::{Article, GenreLigne, Ligne, Unite, Variable, evaluer, format::euros};
use rust_decimal::Decimal;
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::etat::ctx;
use crate::util::{anti_rebond, decimal, focus_id, mod_actif, saisie, saisie_opt, valeur_evt};

/// Une ligne en cours de saisie : les cellules sont des textes, converties à la demande.
#[derive(Clone, Copy)]
pub struct Rangee {
    pub cle: u64,
    /// Ce que les cellules ne montrent pas (description, code d'unité, nature, catégorie, garantie).
    pub base: RwSignal<Ligne>,
    pub designation: RwSignal<String>,
    pub qte: RwSignal<String>,
    pub unite: RwSignal<String>,
    pub pu: RwSignal<String>,
    pub tva: RwSignal<String>,
    pub rem: RwSignal<String>,
    /// Ajouter la ligne à la Carte quand on la quitte.
    pub vers_carte: RwSignal<bool>,
}

impl Rangee {
    pub fn depuis(cle: u64, l: Ligne) -> Self {
        Rangee {
            cle,
            designation: RwSignal::new(l.designation.clone()),
            qte: RwSignal::new(saisie(l.quantite)),
            unite: RwSignal::new(l.unite.clone()),
            pu: RwSignal::new(saisie(l.prix_unitaire_ht)),
            tva: RwSignal::new(saisie_opt(l.taux_tva)),
            rem: RwSignal::new(saisie_opt(l.remise_pct)),
            base: RwSignal::new(l),
            vers_carte: RwSignal::new(false),
        }
    }

    /// La ligne du modèle ; `suivi` : lecture réactive (affichage) ou instantanée (envoi).
    pub fn ligne(&self, suivi: bool) -> Ligne {
        let t = |s: &RwSignal<String>| if suivi { s.get() } else { s.get_untracked() };
        let mut l = if suivi {
            self.base.get()
        } else {
            self.base.get_untracked()
        };
        l.designation = t(&self.designation);
        if l.genre == GenreLigne::Article {
            l.quantite = decimal(&t(&self.qte)).unwrap_or_default();
            l.unite = t(&self.unite);
            l.prix_unitaire_ht = decimal(&t(&self.pu)).unwrap_or_default();
            l.taux_tva = decimal(&t(&self.tva));
            l.remise_pct = decimal(&t(&self.rem));
        }
        l
    }
}

#[derive(Clone)]
pub struct Suggestion {
    pub cle: u64,
    pub articles: Vec<Article>,
    pub choix: Option<usize>,
}

#[derive(Clone, Copy)]
pub struct Grille {
    pub rangees: RwSignal<Vec<Rangee>>,
    prochain: RwSignal<u64>,
    suggestions: RwSignal<Option<Suggestion>>,
    annuler: RwSignal<Option<(usize, Ligne)>>,
    /// Propriétaire des signaux de lignes : ils ne doivent pas mourir avec un effet qui les crée.
    proprietaire: StoredValue<Option<Owner>>,
}

impl Grille {
    pub fn nouvelle() -> Self {
        Grille {
            rangees: RwSignal::new(vec![]),
            prochain: RwSignal::new(1),
            suggestions: RwSignal::new(None),
            annuler: RwSignal::new(None),
            proprietaire: StoredValue::new(Owner::current()),
        }
    }

    /// Crée une ligne dont les signaux appartiennent à la grille.
    fn rangee(&self, l: Ligne) -> Rangee {
        let k = self.cle();
        match self.proprietaire.get_value() {
            Some(o) => o.with(|| Rangee::depuis(k, l)),
            None => Rangee::depuis(k, l),
        }
    }

    fn cle(&self) -> u64 {
        let k = self.prochain.get_untracked();
        self.prochain.set(k + 1);
        k
    }

    /// Remplace le contenu ; les lignes vides (saisie) ne sont jamais envoyées.
    pub fn charger(&self, lignes: Vec<Ligne>) {
        let v = lignes
            .into_iter()
            .map(|l| Rangee::depuis(self.cle(), l))
            .collect();
        self.rangees.set(v);
    }

    /// Lignes à envoyer : on ignore les lignes dont la désignation est vide.
    pub fn lignes(&self) -> Vec<Ligne> {
        self.rangees
            .get_untracked()
            .iter()
            .map(|r| r.ligne(false))
            .filter(|l| !l.designation.trim().is_empty())
            .collect()
    }

    /// Lignes pour l'affichage réactif (totaux).
    pub fn lignes_suivies(&self) -> Vec<Ligne> {
        self.rangees
            .get()
            .iter()
            .map(|r| r.ligne(true))
            .filter(|l| !l.designation.trim().is_empty())
            .collect()
    }

    pub fn premiere_vide(&self) -> Option<u64> {
        self.rangees
            .get_untracked()
            .iter()
            .find(|r| r.designation.get_untracked().trim().is_empty())
            .map(|r| r.cle)
    }
}

const COLS: [&str; 6] = ["des", "qte", "uni", "pu", "tva", "rem"];

pub fn id_cellule(prefixe: &str, cle: u64, col: &str) -> String {
    format!("{prefixe}-{cle}-{col}")
}

#[component]
pub fn GrilleVue(
    grille: Grille,
    #[prop(into)] lecture_seule: Signal<bool>,
    #[prop(into)] franchise: Signal<bool>,
    #[prop(into)] taux: Signal<Vec<String>>,
    #[prop(into)] unites: Signal<Vec<Unite>>,
    modif: Callback<()>,
    prefixe: &'static str,
    /// Colonne « Option » (devis seulement).
    #[prop(optional)]
    options: bool,
    /// Mélanges à variables : colonne « Formule » et vérification sous le champ.
    #[prop(optional)]
    variables: Option<Signal<Vec<Variable>>>,
    /// Masque la ligne d'aide des raccourcis (elle reste dans l'aide `?`).
    #[prop(optional)]
    sans_aide: bool,
) -> impl IntoView {
    let c = ctx();
    let requete = RwSignal::new((0u64, String::new()));
    let lancer_f = anti_rebond(150, move || {
        let (cle, texte) = requete.get_untracked();
        leptos::task::spawn_local(async move {
            let r = appeler::<Vec<Article>>(
                "chercher_articles",
                serde_json::json!({"recherche": texte}),
            )
            .await;
            if requete.try_get_untracked() == Some((cle, texte)) {
                let articles: Vec<Article> = r.unwrap_or_default().into_iter().take(6).collect();
                let choix = (!articles.is_empty()).then_some(0);
                let _ = grille.suggestions.try_set(Some(Suggestion {
                    cle,
                    articles,
                    choix,
                }));
            }
        });
    });

    let lancer = Callback::new(move |()| lancer_f());
    let neuve = move |genre: GenreLigne| {
        let tva = if c.en_franchise() {
            String::new()
        } else {
            c.taux_tva()
                .into_iter()
                .find(|t| t == "20")
                .unwrap_or_default()
        };
        let u = unites.get_untracked().first().cloned().unwrap_or_default();
        grille.rangee(Ligne {
            genre,
            quantite: Decimal::ONE,
            unite: u.libelle,
            code_unite: u.code_un,
            taux_tva: decimal(&tva),
            ..Ligne::default()
        })
    };
    // Toujours une ligne de saisie disponible.
    Effect::new(move |_| {
        if grille.rangees.with(|v| v.is_empty()) && !lecture_seule.get_untracked() {
            grille.rangees.set(vec![neuve(GenreLigne::Article)]);
        }
    });

    let position = move |cle: u64| {
        grille
            .rangees
            .with_untracked(|v| v.iter().position(|r| r.cle == cle))
    };
    let inserer_a = move |i: usize, genre: GenreLigne| {
        let r = neuve(genre);
        grille.rangees.update(|v| v.insert(i.min(v.len()), r));
        focus_id(id_cellule(prefixe, r.cle, "des"));
        modif.run(());
    };
    let inserer = move |apres: Option<usize>, genre: GenreLigne| {
        let i = apres.map_or(usize::MAX, |p| p + 1);
        inserer_a(i, genre);
    };
    // Boutons sous la grille : ajout à la fin, mais avant la dernière ligne d'article encore
    // vide (celle qui attend la saisie) ; « + Ligne » va simplement sur cette ligne vide.
    let ajouter = move |genre: GenreLigne| {
        let (n, vide) = grille.rangees.with_untracked(|v| {
            let vide = v.last().copied().filter(|r| {
                r.base.get_untracked().genre == GenreLigne::Article
                    && r.designation.get_untracked().trim().is_empty()
            });
            (v.len(), vide)
        });
        match (genre, vide) {
            (GenreLigne::Article, Some(r)) => focus_id(id_cellule(prefixe, r.cle, "des")),
            (_, Some(_)) => inserer_a(n - 1, genre),
            (_, None) => inserer_a(n, genre),
        }
    };
    let entree = move |cle: u64| {
        let Some(p) = position(cle) else { return };
        let suivante = grille.rangees.with_untracked(|v| v.get(p + 1).copied());
        match suivante {
            Some(s)
                if s.designation.get_untracked().trim().is_empty()
                    && s.base.get_untracked().genre == GenreLigne::Article =>
            {
                focus_id(id_cellule(prefixe, s.cle, "des"))
            }
            _ => inserer(Some(p), GenreLigne::Article),
        }
    };
    let supprimer = move |cle: u64| {
        let Some(p) = position(cle) else { return };
        let r = grille.rangees.with_untracked(|v| v[p]);
        let ligne = r.ligne(false);
        grille.rangees.update(|v| {
            v.remove(p);
        });
        if grille.rangees.with_untracked(|v| v.is_empty()) {
            grille.rangees.set(vec![neuve(GenreLigne::Article)]);
        }
        let cible = grille
            .rangees
            .with_untracked(|v| v.get(p).or(v.last()).map(|r| r.cle));
        if let Some(k) = cible {
            focus_id(id_cellule(prefixe, k, "des"));
        }
        grille.annuler.set(Some((p, ligne)));
        crate::util::dans(5000, move || {
            let _ = grille.annuler.try_set(None);
        });
        modif.run(());
        c.toast_action(
            "Ligne supprimée",
            "Annuler (Ctrl+Z)",
            Callback::new(move |()| restaurer(grille, prefixe, modif)),
        );
    };
    let deplacer = move |cle: u64, bas: bool| {
        let Some(p) = position(cle) else { return };
        let q = if bas { p + 1 } else { p.wrapping_sub(1) };
        if q < grille.rangees.with_untracked(|v| v.len()) {
            grille.rangees.update(|v| v.swap(p, q));
            modif.run(());
        }
    };
    let choisir = move |cle: u64, idx: usize| {
        let Some(s) = grille.suggestions.get_untracked().filter(|s| s.cle == cle) else {
            return;
        };
        let Some(r) = grille
            .rangees
            .with_untracked(|v| v.iter().find(|r| r.cle == cle).copied())
        else {
            return;
        };
        grille.suggestions.set(None);
        if let Some(a) = s.articles.get(idx) {
            let mut l = Ligne::depuis_article(a, Decimal::ONE);
            if c.en_franchise() {
                l.taux_tva = None;
            }
            r.designation.set(l.designation.clone());
            r.unite.set(l.unite.clone());
            r.pu.set(saisie(l.prix_unitaire_ht));
            r.tva.set(saisie_opt(l.taux_tva));
            r.rem.set(String::new());
            if decimal(&r.qte.get_untracked()).is_none() {
                r.qte.set("1".into());
            }
            r.base.set(l);
        } else {
            r.vers_carte.set(true);
            c.toast("Cette ligne sera ajoutée à la Carte quand vous la quitterez.");
        }
        modif.run(());
        focus_id(id_cellule(prefixe, cle, "qte"));
    };

    let touche = move |ev: web_sys::KeyboardEvent, cle: u64, col: &'static str| {
        let ouverte = col == "des"
            && grille
                .suggestions
                .with_untracked(|s| s.as_ref().is_some_and(|s| s.cle == cle));
        let choix = grille
            .suggestions
            .with_untracked(|s| s.as_ref().filter(|s| s.cle == cle).and_then(|s| s.choix));
        let ro = lecture_seule.get_untracked();
        let ctrl = mod_actif(&ev);
        let navig = |delta: isize| {
            let Some(p) = position(cle) else { return };
            let q = p as isize + delta;
            if q >= 0 {
                let cible = grille
                    .rangees
                    .with_untracked(|v| v.get(q as usize).copied());
                if let Some(t) = cible {
                    ev.prevent_default();
                    let col = if t.base.get_untracked().genre == GenreLigne::Article {
                        col
                    } else {
                        "des"
                    };
                    focus_id(id_cellule(prefixe, t.cle, col));
                }
            }
        };
        match ev.key().as_str() {
            "Enter" if ouverte && choix.is_some() => {
                ev.prevent_default();
                if let Some(i) = choix {
                    choisir(cle, i);
                }
            }
            "Tab" if ouverte && choix.is_some() && !ev.shift_key() => {
                ev.prevent_default();
                if let Some(i) = choix {
                    choisir(cle, i);
                }
            }
            // Ctrl+Entrée est réservé à Envoyer / Valider (écouteur global).
            "Enter" if !ro && !ctrl => {
                ev.prevent_default();
                grille.suggestions.set(None);
                let texte = grille
                    .rangees
                    .with_untracked(|v| v.iter().find(|r| r.cle == cle).copied())
                    .map(|r| (r.designation.get_untracked(), r.base.get_untracked().genre));
                match texte {
                    // Entrée avant l'arrivée de la liste : on la consulte tout de suite
                    // plutôt que de perdre la frappe (le premier article correspondant est pris).
                    Some((t, GenreLigne::Article)) if col == "des" && t.chars().count() >= 2 => {
                        requete.set((0, String::new()));
                        leptos::task::spawn_local(async move {
                            let r = appeler::<Vec<Article>>(
                                "chercher_articles",
                                serde_json::json!({"recherche": t}),
                            )
                            .await;
                            match r.ok().filter(|a| !a.is_empty()) {
                                Some(articles) => {
                                    let _ = grille.suggestions.try_set(Some(Suggestion {
                                        cle,
                                        articles,
                                        choix: Some(0),
                                    }));
                                    choisir(cle, 0);
                                }
                                None => entree(cle),
                            }
                        });
                    }
                    _ => entree(cle),
                }
            }
            "Escape" if ouverte => {
                ev.stop_propagation();
                grille.suggestions.set(None);
            }
            "ArrowDown" | "ArrowUp" if ouverte => {
                ev.prevent_default();
                let bas = ev.key() == "ArrowDown";
                grille.suggestions.update(|s| {
                    if let Some(s) = s {
                        let n = s.articles.len() + 1;
                        s.choix = Some(match s.choix {
                            None => {
                                if bas {
                                    0
                                } else {
                                    n - 1
                                }
                            }
                            Some(i) => {
                                if bas {
                                    (i + 1) % n
                                } else {
                                    (i + n - 1) % n
                                }
                            }
                        });
                    }
                });
            }
            "ArrowDown" if ev.alt_key() && !ro => {
                ev.prevent_default();
                deplacer(cle, true);
                focus_id(id_cellule(prefixe, cle, col));
            }
            "ArrowUp" if ev.alt_key() && !ro => {
                ev.prevent_default();
                deplacer(cle, false);
                focus_id(id_cellule(prefixe, cle, col));
            }
            "ArrowDown" => navig(1),
            "ArrowUp" => navig(-1),
            "Delete" if ctrl && !ro => {
                ev.prevent_default();
                supprimer(cle);
            }
            _ if ev.alt_key() && !ro && ev.code() == "KeyS" => {
                ev.prevent_default();
                inserer(position(cle), GenreLigne::Section);
            }
            _ if ev.alt_key() && !ro && ev.code() == "KeyT" => {
                ev.prevent_default();
                inserer(position(cle), GenreLigne::Texte);
            }
            _ if ctrl
                && !ev.shift_key()
                && ev.key().eq_ignore_ascii_case("z")
                && grille.annuler.get_untracked().is_some() =>
            {
                ev.prevent_default();
                restaurer(grille, prefixe, modif);
            }
            _ => {}
        }
    };

    let sortie_ligne = move |ev: web_sys::FocusEvent, r: Rangee| {
        let dedans = ev
            .related_target()
            .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
            .zip(
                ev.current_target()
                    .and_then(|t| t.dyn_into::<web_sys::Node>().ok()),
            )
            .is_some_and(|(cible, ligne)| ligne.contains(Some(&cible)));
        if !dedans && r.vers_carte.get_untracked() {
            r.vers_carte.set(false);
            let l = r.ligne(false);
            let article = Article {
                designation: l.designation,
                description: l.description,
                unite: l.unite,
                code_unite: l.code_unite,
                prix_unitaire_ht: l.prix_unitaire_ht,
                taux_tva: l.taux_tva,
                nature: l.nature,
                categorie_travaux: l.categorie_travaux,
                garantie_conformite: l.garantie_conformite,
                ..Article::default()
            };
            leptos::task::spawn_local(async move {
                match appeler::<Article>(
                    "enregistrer_article",
                    serde_json::json!({"article": article}),
                )
                .await
                {
                    Ok(_) => c.toast("Ajouté à la Carte."),
                    Err(m) => c.toast(m),
                }
            });
        }
    };

    let cellule = move |r: Rangee,
                        col: &'static str,
                        etiquette: &'static str,
                        valeur: RwSignal<String>,
                        classe: &'static str,
                        liste: Option<String>| {
        view! {
            <td class=classe>
                <input id=id_cellule(prefixe, r.cle, col) class=classe inputmode=(classe == "num").then_some("decimal")
                    list=liste readonly=move || lecture_seule.get()
                    aria-label=move || format!("Ligne {}, {}", grille.rangees.with(|v| v.iter().position(|x| x.cle == r.cle).unwrap_or(0)) + 1, etiquette)
                    prop:value=move || valeur.get()
                    on:focus=move |ev| { if let Some(i) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.select(); } }
                    on:input=move |ev| { valeur.set(valeur_evt(&ev)); modif.run(()); }
                    on:keydown=move |ev| touche(ev, r.cle, col) />
            </td>
        }
    };

    let _ = COLS;
    // Désignation, quantité, unité, prix, remise, total + TVA, formule, option selon l'écran.
    let nb_colonnes = move || {
        6 + usize::from(!franchise.get()) + usize::from(variables.is_some()) + usize::from(options)
    };
    view! {
        <div class="defile">
        <table class="liste grille" role="grid" aria-label="Lignes du document">
            <thead><tr>
                <th scope="col">"Désignation"</th>
                <th scope="col" class="num">"Qté"</th>
                <th scope="col">"Unité"</th>
                <th scope="col" class="num">"PU HT"</th>
                {move || (!franchise.get()).then(|| view! { <th scope="col" class="num">"TVA %"</th> })}
                <th scope="col" class="num">"Rem. %"</th>
                {variables.map(|_| view! { <th scope="col">"Formule de quantité"</th> })}
                <th scope="col" class="num">"Total HT"</th>
                {options.then(|| view! { <th scope="col" title="Proposée au client, non comprise dans le total">"Option"</th> })}
            </tr></thead>
            <tbody>
                <For each=move || grille.rangees.get() key=|r| r.cle let:r>
                    {move || {
                        let genre = r.base.get_untracked().genre;
                        let designation = view! {
                            <td class="cel-des" colspan=(genre != GenreLigne::Article).then_some(nb_colonnes().to_string())>
                                <input id=id_cellule(prefixe, r.cle, "des")
                                    class=if genre == GenreLigne::Section { "section" } else { "" }
                                    role=(genre == GenreLigne::Article).then_some("combobox")
                                    aria-autocomplete="list" readonly=move || lecture_seule.get()
                                    aria-expanded=move || grille.suggestions.with(|s| s.as_ref().is_some_and(|s| s.cle == r.cle)).to_string()
                                    aria-controls=id_cellule(prefixe, r.cle, "liste")
                                    aria-activedescendant=move || grille.suggestions.with(|s| s.as_ref().filter(|s| s.cle == r.cle)
                                        .and_then(|s| s.choix).map(|i| format!("{}-{}", id_cellule(prefixe, r.cle, "opt"), i)))
                                    placeholder=match genre { GenreLigne::Article => "Désignation", GenreLigne::Section => "Titre de section", GenreLigne::Texte => "Texte libre" }
                                    aria-label=move || format!("Ligne {}, {}", grille.rangees.with(|v| v.iter().position(|x| x.cle == r.cle).unwrap_or(0)) + 1,
                                        match genre { GenreLigne::Article => "Désignation", GenreLigne::Section => "Titre de section", GenreLigne::Texte => "Texte libre" })
                                    prop:value=move || r.designation.get()
                                    on:focus=move |ev| { if let Some(i) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.select(); } }
                                    on:blur=move |_| grille.suggestions.update(|s| if s.as_ref().is_some_and(|x| x.cle == r.cle) { *s = None })
                                    on:input=move |ev| {
                                        let v = valeur_evt(&ev);
                                        r.designation.set(v.clone());
                                        modif.run(());
                                        if genre == GenreLigne::Article && v.chars().count() >= 2 && !lecture_seule.get_untracked() {
                                            requete.set((r.cle, v));
                                            lancer.run(());
                                        } else {
                                            grille.suggestions.set(None);
                                        }
                                    }
                                    on:keydown=move |ev| touche(ev, r.cle, "des") />
                                {move || grille.suggestions.get().filter(|s| s.cle == r.cle).map(|s| {
                                    let n = s.articles.len();
                                    let texte = r.designation.get_untracked();
                                    view! {
                                        <ul class="suggestions" role="listbox" id=id_cellule(prefixe, r.cle, "liste") aria-label="Articles de la Carte">
                                            {s.articles.into_iter().enumerate().map(|(i, a)| view! {
                                                <li role="option" id=format!("{}-{}", id_cellule(prefixe, r.cle, "opt"), i)
                                                    aria-selected=move || grille.suggestions.with(|s| s.as_ref().is_some_and(|s| s.choix == Some(i))).to_string()
                                                    class:actif=move || grille.suggestions.with(|s| s.as_ref().is_some_and(|s| s.choix == Some(i)))
                                                    on:mousedown=move |ev| { ev.prevent_default(); choisir(r.cle, i); }>
                                                    <span>{a.designation.clone()}</span>
                                                    <span class="doux">{format!("{} · {}", a.unite, euros(a.prix_unitaire_ht))}</span>
                                                </li>
                                            }).collect_view()}
                                            <li role="option" id=format!("{}-{}", id_cellule(prefixe, r.cle, "opt"), n)
                                                aria-selected=move || grille.suggestions.with(|s| s.as_ref().is_some_and(|s| s.choix == Some(n))).to_string()
                                                class:actif=move || grille.suggestions.with(|s| s.as_ref().is_some_and(|s| s.choix == Some(n)))
                                                on:mousedown=move |ev| { ev.prevent_default(); choisir(r.cle, n); }>
                                                {format!("Ajouter « {texte} » à la Carte")}
                                            </li>
                                        </ul>
                                    }
                                })}
                            </td>
                        };
                        view! {
                            <tr on:focusout=move |ev| sortie_ligne(ev, r)>
                                {designation}
                                {(genre == GenreLigne::Article).then(|| view! {
                                    {cellule(r, "qte", "Quantité", r.qte, "num", None)}
                                    {cellule(r, "uni", "Unité", r.unite, "", Some(format!("{prefixe}-unites")))}
                                    {cellule(r, "pu", "Prix unitaire HT", r.pu, "num", None)}
                                    {move || (!franchise.get()).then(|| cellule(r, "tva", "TVA", r.tva, "num", Some(format!("{prefixe}-taux"))))}
                                    {cellule(r, "rem", "Remise en pourcentage", r.rem, "num", None)}
                                    {variables.map(|v| view! { <CelluleFormule r prefixe variables=v modif lecture_seule /> })}
                                    <td class="num total-ligne">{move || euros(r.ligne(true).montant_ht())}</td>
                                    {options.then(|| view! {
                                        <td class="cel-option">
                                            <input type="checkbox" disabled=move || lecture_seule.get()
                                                aria-label=move || format!("Ligne {}, option (hors du total)", grille.rangees.with(|v| v.iter().position(|x| x.cle == r.cle).unwrap_or(0)) + 1)
                                                prop:checked=move || r.base.with(|l| l.optionnelle)
                                                on:change=move |ev| {
                                                    let coche = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()).is_some_and(|i| i.checked());
                                                    r.base.update(|l| l.optionnelle = coche);
                                                    modif.run(());
                                                } />
                                        </td>
                                    })}
                                })}
                            </tr>
                        }
                    }}
                </For>
            </tbody>
        </table>
        </div>
        <datalist id=format!("{prefixe}-unites")>
            {move || unites.get().into_iter().map(|u| view! { <option value=u.libelle></option> }).collect_view()}
        </datalist>
        <datalist id=format!("{prefixe}-taux")>
            {move || taux.get().into_iter().map(|t| view! { <option value=t.replace('.', ",")></option> }).collect_view()}
        </datalist>
        {move || (!lecture_seule.get()).then(|| view! {
            <div class="ajout-lignes" role="group" aria-label="Ajouter une ligne">
                <button class="btn petit" on:click=move |_| ajouter(GenreLigne::Article)>"+ Ligne"</button>
                <button class="btn petit" title="Détail sans quantité ni prix, ex. le contenu d'une formule" on:click=move |_| ajouter(GenreLigne::Texte)>
                    "+ Texte sans prix " <kbd>"Alt+T"</kbd></button>
                <button class="btn petit" on:click=move |_| ajouter(GenreLigne::Section)>"+ Titre de section " <kbd>"Alt+S"</kbd></button>
            </div>
        })}
        {(!sans_aide).then(|| view! {
            <p class="aide">"Entrée : ligne suivante · Alt+↑/↓ : déplacer · Ctrl+Suppr : supprimer · Alt+S : section · Alt+T : texte · ? (hors d'une case) : toutes les touches"</p>
        })}
    }
}

fn restaurer(grille: Grille, prefixe: &'static str, modif: Callback<()>) {
    if let Some((p, l)) = grille.annuler.get_untracked() {
        let r = grille.rangee(l);
        grille.rangees.update(|v| {
            let i = p.min(v.len());
            v.insert(i, r);
        });
        grille.annuler.set(None);
        focus_id(id_cellule(prefixe, r.cle, "des"));
        modif.run(());
    }
}

/// Formule de quantité d'une ligne de Mélange ; l'erreur s'affiche dessous, à sa position.
#[component]
fn CelluleFormule(
    r: Rangee,
    prefixe: &'static str,
    variables: Signal<Vec<Variable>>,
    modif: Callback<()>,
    lecture_seule: Signal<bool>,
) -> impl IntoView {
    let formule = move || r.base.with(|l| l.formule.clone().unwrap_or_default());
    // Valeurs d'essai : défaut de la variable, sinon 1 (la syntaxe et les noms sont vérifiés).
    let erreur = move || {
        let f = formule();
        if f.trim().is_empty() {
            return None;
        }
        let essai = variables
            .get()
            .into_iter()
            .map(|v| {
                (
                    v.nom,
                    v.defaut.filter(|d| !d.is_zero()).unwrap_or(Decimal::ONE),
                )
            })
            .collect();
        evaluer(&f, &essai)
            .err()
            .map(|e| (e.position, e.to_string(), f))
    };
    let id = id_cellule(prefixe, r.cle, "formule");
    let id_err = format!("{id}-err");
    view! {
        <td class="cel-formule">
            <input id=id.clone() readonly=move || lecture_seule.get() placeholder="ex. surface * 1,1"
                aria-label="Formule de quantité" aria-describedby=id_err.clone()
                aria-invalid=move || erreur().is_some().then_some("true")
                prop:value=formule
                on:input=move |ev| {
                    let v = valeur_evt(&ev);
                    r.base.update(|l| l.formule = (!v.trim().is_empty()).then_some(v));
                    modif.run(());
                } />
            <div id=id_err class="erreur-champ petit-texte" >
                {move || erreur().map(|(pos, msg, f)| {
                    let avant: String = f.chars().take(pos.saturating_sub(1)).collect();
                    let sur: String = f.chars().nth(pos.saturating_sub(1)).map(String::from).unwrap_or_default();
                    let apres: String = f.chars().skip(pos).collect();
                    view! {
                        <code class="formule-erreur">{avant}<mark>{if sur.is_empty() { "␣".to_string() } else { sur }}</mark>{apres}</code>
                        " "{msg}
                    }
                })}
            </div>
        </td>
    }
}

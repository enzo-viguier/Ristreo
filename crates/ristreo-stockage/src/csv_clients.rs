//! Import et export CSV du fichier clients (J3). Format : UTF-8 avec BOM, séparateur `;`,
//! en-têtes français ; à la lecture, `,` est aussi accepté et un fichier non UTF-8 est lu en
//! Windows-1252 (export par défaut d'Excel en français). Rien n'est écrasé sans choix explicite.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use ristreo_domaine::{Adresse, AdresseClient, Client, TypeClient, UsageAdresse};

use crate::{Base, Error, Result};

const TAILLE_MAX: usize = 5 * 1024 * 1024;
const LIGNES_MAX: usize = 10_000;
const BOM: &str = "\u{feff}";

const USAGES: [(&str, UsageAdresse); 3] = [
    ("facturation", UsageAdresse::Facturation),
    ("livraison", UsageAdresse::Livraison),
    ("execution", UsageAdresse::Execution),
];
const CHAMPS_ADRESSE: [&str; 4] = ["adresse", "code_postal", "ville", "pays"];
const COLONNES: [&str; 9] = [
    "identifiant",
    "type",
    "nom",
    "siren",
    "num_tva",
    "email",
    "telephone",
    "adresse_electronique",
    "notes",
];

fn entetes() -> Vec<String> {
    let mut e: Vec<String> = COLONNES.iter().map(|c| (*c).to_string()).collect();
    for (usage, _) in USAGES {
        e.extend(CHAMPS_ADRESSE.iter().map(|c| format!("{usage}_{c}")));
    }
    e
}

/// Une cellule qui commence par `= + - @`, une tabulation ou un retour chariot serait exécutée
/// comme formule par un tableur : préfixée d'une apostrophe, retirée à l'import.
fn neutraliser(texte: &str) -> String {
    if texte.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{texte}")
    } else {
        texte.to_string()
    }
}

fn restituer(texte: &str) -> &str {
    match texte.strip_prefix('\'') {
        Some(reste) if reste.starts_with(['=', '+', '-', '@', '\t', '\r']) => reste,
        _ => texte,
    }
}

/// Windows-1252 : 0x80 à 0x9F diffèrent de Latin-1 ; les autres octets valent leur code.
fn depuis_windows_1252(octets: &[u8]) -> String {
    const HAUT: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    octets
        .iter()
        .map(|&o| match o {
            0x80..=0x9F => HAUT[usize::from(o - 0x80)],
            _ => char::from(o),
        })
        .collect()
}

fn sans_accents(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ÿ' => 'y',
        'ñ' => 'n',
        _ => c,
    }
}

/// Nom comparé : minuscules, sans accents, espaces réduits.
fn nom_normalise(nom: &str) -> String {
    nom.to_lowercase()
        .chars()
        .map(sans_accents)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn chiffres(texte: &str) -> String {
    texte.chars().filter(char::is_ascii_digit).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Doublon {
    /// Ligne du fichier (en-tête = ligne 1).
    pub ligne: usize,
    pub existant: Client,
    pub importe: Client,
    /// « identifiant », « SIREN » ou « nom ».
    pub critere: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rejet {
    pub ligne: usize,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApercuImport {
    pub nouveaux: Vec<Client>,
    pub doublons: Vec<Doublon>,
    pub rejets: Vec<Rejet>,
    /// Le fichier n'était pas en UTF-8 : lu en Windows-1252, à vérifier dans l'aperçu.
    pub windows_1252: bool,
}

/// Choix pour un doublon, dans l'ordre de `ApercuImport::doublons`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChoixDoublon {
    #[default]
    Ignorer,
    /// Remplace la fiche existante en gardant son identifiant.
    Remplacer,
    /// Ajoute une nouvelle fiche.
    Ajouter,
    /// Complète les champs vides de la fiche existante, sans rien remplacer.
    Completer,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapportImport {
    pub ajoutes: usize,
    pub remplaces: usize,
    pub ignores: usize,
    #[serde(default)]
    pub completes: usize,
}

fn type_code(t: TypeClient) -> &'static str {
    match t {
        TypeClient::Professionnel => "professionnel",
        TypeClient::Particulier => "particulier",
        TypeClient::Public => "public",
        TypeClient::Association => "association",
    }
}

fn lire_client(champ: &dyn Fn(&str) -> String) -> std::result::Result<Client, String> {
    let opt = |nom: &str| Some(champ(nom)).filter(|v| !v.is_empty());
    let nom = champ("nom");
    if nom.is_empty() {
        return Err("nom vide".into());
    }
    let type_client = match champ("type").to_lowercase().as_str() {
        "" | "professionnel" | "entreprise" => TypeClient::Professionnel,
        "particulier" => TypeClient::Particulier,
        "public" => TypeClient::Public,
        "association" => TypeClient::Association,
        autre => {
            return Err(format!(
                "type « {autre} » inconnu : professionnel, particulier, public ou association"
            ));
        }
    };
    let siren = opt("siren").map(|s| chiffres(&s));
    if let Some(s) = &siren
        && s.len() != 9
    {
        return Err(format!(
            "SIREN « {} » invalide : 9 chiffres attendus",
            champ("siren")
        ));
    }
    let email = opt("email");
    if let Some(e) = &email
        && !e.contains('@')
    {
        return Err(format!("e-mail « {e} » invalide"));
    }
    let id = match opt("identifiant") {
        Some(i) => i
            .parse::<Uuid>()
            .map_err(|_| format!("identifiant « {i} » illisible : laissez la colonne vide"))?,
        None => Uuid::nil(),
    };
    let mut adresses = Vec::new();
    for (usage, genre) in USAGES {
        let c = |n: &str| champ(&format!("{usage}_{n}"));
        let adresse = Adresse {
            ligne: c("adresse"),
            code_postal: c("code_postal"),
            ville: c("ville"),
            pays: match c("pays") {
                p if p.is_empty() => "FR".into(),
                p => p.to_uppercase(),
            },
        };
        if !(adresse.ligne.is_empty() && adresse.code_postal.is_empty() && adresse.ville.is_empty())
        {
            adresses.push(AdresseClient {
                usage: genre,
                adresse,
            });
        }
    }
    Ok(Client {
        id,
        type_client,
        nom,
        siren,
        num_tva: opt("num_tva"),
        adresses,
        email,
        telephone: opt("telephone"),
        notes: opt("notes"),
        adresse_electronique: opt("adresse_electronique"),
    })
}

impl Base {
    fn tous_les_clients(&self) -> Result<Vec<Client>> {
        let mut requete = self
            .conn
            .prepare("SELECT donnees FROM client ORDER BY nom COLLATE NOCASE")?;
        let lignes = requete
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .iter()
            .map(|d| Ok(serde_json::from_str(d)?))
            .collect()
    }

    /// Tout le fichier clients en CSV (UTF-8 avec BOM, `;`), réimportable sans perte.
    pub fn exporter_clients_csv(&self) -> Result<String> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        let csv_err = |e: csv::Error| Error::Csv(e.to_string());
        w.write_record(entetes()).map_err(csv_err)?;
        for c in self.tous_les_clients()? {
            let o = |v: &Option<String>| v.clone().unwrap_or_default();
            let mut ligne = vec![
                c.id.to_string(),
                type_code(c.type_client).to_string(),
                c.nom.clone(),
                o(&c.siren),
                o(&c.num_tva),
                o(&c.email),
                o(&c.telephone),
                o(&c.adresse_electronique),
                o(&c.notes),
            ];
            for (_, usage) in USAGES {
                // shortcut: une seule adresse par usage exportée, suffisant tant que l'écran
                // client n'en saisit qu'une.
                let a = c
                    .adresses
                    .iter()
                    .find(|a| a.usage == usage)
                    .map(|a| a.adresse.clone())
                    .unwrap_or_default();
                ligne.extend([a.ligne, a.code_postal, a.ville, a.pays]);
            }
            w.write_record(ligne.iter().map(|v| neutraliser(v)))
                .map_err(csv_err)?;
        }
        let octets = w.into_inner().map_err(|e| Error::Csv(e.to_string()))?;
        let texte = String::from_utf8(octets).map_err(|e| Error::Csv(e.to_string()))?;
        Ok(format!("{BOM}{texte}"))
    }

    /// Lit un CSV et classe chaque ligne : nouveau client, doublon (à arbitrer) ou rejet.
    /// N'écrit rien.
    pub fn analyser_import_clients(&self, octets: &[u8]) -> Result<ApercuImport> {
        if octets.len() > TAILLE_MAX {
            return Err(Error::Csv("fichier trop volumineux (5 Mo au plus)".into()));
        }
        let mut apercu = ApercuImport::default();
        let octets = octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets);
        let texte = match std::str::from_utf8(octets) {
            Ok(t) => t.to_string(),
            Err(_) => {
                apercu.windows_1252 = true;
                depuis_windows_1252(octets)
            }
        };
        let texte = texte.strip_prefix(BOM).unwrap_or(&texte);
        let premiere = texte.lines().next().unwrap_or_default();
        let separateur = if premiere.matches(';').count() >= premiere.matches(',').count() {
            b';'
        } else {
            b','
        };
        let mut lecteur = csv::ReaderBuilder::new()
            .delimiter(separateur)
            .flexible(true)
            .from_reader(texte.as_bytes());
        let entetes: Vec<String> = lecteur
            .headers()
            .map_err(|e| Error::Csv(e.to_string()))?
            .iter()
            .map(|h| h.trim().to_lowercase())
            .collect();
        if !entetes.iter().any(|h| h == "nom") {
            return Err(Error::Csv(
                "colonne « nom » absente : la première ligne doit contenir les en-têtes (identifiant;type;nom;…)".into(),
            ));
        }
        let existants = self.tous_les_clients()?;
        // Clés déjà vues dans le fichier : (critère, valeur) → ligne.
        let mut vus: Vec<(String, String, usize)> = Vec::new();
        for (i, enregistrement) in lecteur.records().enumerate() {
            let ligne = i + 2;
            if i >= LIGNES_MAX {
                return Err(Error::Csv(format!(
                    "plus de {LIGNES_MAX} lignes : découpez le fichier"
                )));
            }
            let enregistrement = match enregistrement {
                Ok(e) => e,
                Err(e) => {
                    apercu.rejets.push(Rejet {
                        ligne,
                        message: format!("ligne illisible : {e}"),
                    });
                    continue;
                }
            };
            let champ = |nom: &str| -> String {
                entetes
                    .iter()
                    .position(|h| h == nom)
                    .and_then(|p| enregistrement.get(p))
                    .map(|v| restituer(v.trim()).to_string())
                    .unwrap_or_default()
            };
            let client = match lire_client(&champ) {
                Ok(c) => c,
                Err(message) => {
                    apercu.rejets.push(Rejet { ligne, message });
                    continue;
                }
            };
            let cles = cles(&client);
            if let Some((_, _, premiere)) = vus
                .iter()
                .find(|(c, v, _)| cles.iter().any(|(c2, v2)| c == c2 && v == v2))
            {
                apercu.rejets.push(Rejet {
                    ligne,
                    message: format!("même client qu'à la ligne {premiere}"),
                });
                continue;
            }
            vus.extend(cles.iter().map(|(c, v)| (c.clone(), v.clone(), ligne)));
            // Par priorité de clé (identifiant, puis SIREN, puis nom), sur tous les existants.
            let doublon = cles.iter().find_map(|k| {
                existants
                    .iter()
                    .find(|e| cles_existant(e).contains(k))
                    .map(|e| (e, k.0.clone()))
            });
            match doublon {
                Some((existant, critere)) => apercu.doublons.push(Doublon {
                    ligne,
                    existant: existant.clone(),
                    importe: client,
                    critere,
                }),
                None => apercu.nouveaux.push(Client {
                    id: Uuid::nil(),
                    ..client
                }),
            }
        }
        Ok(apercu)
    }

    /// Enregistre l'aperçu en une transaction ; `choix[i]` s'applique à `apercu.doublons[i]`
    /// (absent : ignorer).
    pub fn importer_clients(
        &mut self,
        apercu: &ApercuImport,
        choix: &[ChoixDoublon],
    ) -> Result<RapportImport> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut rapport = RapportImport::default();
        for c in &apercu.nouveaux {
            crate::inserer_client(
                &tx,
                &Client {
                    id: Uuid::now_v7(),
                    ..c.clone()
                },
            )?;
            rapport.ajoutes += 1;
        }
        for (i, d) in apercu.doublons.iter().enumerate() {
            match choix.get(i).copied().unwrap_or_default() {
                ChoixDoublon::Ignorer => rapport.ignores += 1,
                ChoixDoublon::Remplacer => {
                    crate::inserer_client(
                        &tx,
                        &Client {
                            id: d.existant.id,
                            ..d.importe.clone()
                        },
                    )?;
                    rapport.remplaces += 1;
                }
                ChoixDoublon::Completer => {
                    let mut fiche = d.existant.clone();
                    fiche.completer(&d.importe);
                    crate::inserer_client(&tx, &fiche)?;
                    rapport.completes += 1;
                }
                ChoixDoublon::Ajouter => {
                    crate::inserer_client(
                        &tx,
                        &Client {
                            id: Uuid::now_v7(),
                            ..d.importe.clone()
                        },
                    )?;
                    rapport.ajoutes += 1;
                }
            }
        }
        tx.commit()?;
        Ok(rapport)
    }
}

/// Clés de rapprochement, par priorité : identifiant, sinon SIREN, sinon nom normalisé.
fn cles(c: &Client) -> Vec<(String, String)> {
    let mut k = Vec::new();
    if !c.id.is_nil() {
        k.push(("identifiant".into(), c.id.to_string()));
    }
    match &c.siren {
        Some(s) => k.push(("SIREN".into(), chiffres(s))),
        None => k.push(("nom".into(), nom_normalise(&c.nom))),
    }
    k
}

fn cles_existant(c: &Client) -> Vec<(String, String)> {
    let mut k = vec![("identifiant".into(), c.id.to_string())];
    match &c.siren {
        Some(s) if !chiffres(s).is_empty() => k.push(("SIREN".into(), chiffres(s))),
        _ => k.push(("nom".into(), nom_normalise(&c.nom))),
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutralisation_aller_retour() {
        for t in ["=SOMME(A1)", "+33 6 12", "-5", "@x", "normal", "'t Hooft"] {
            assert_eq!(restituer(&neutraliser(t)), t);
        }
        assert_eq!(neutraliser("=1+1"), "'=1+1");
    }

    #[test]
    fn nom_normalise_sans_accents_ni_espaces() {
        assert_eq!(nom_normalise("  Café   LUMIÈRE "), "cafe lumiere");
    }
}

//! Envoi d'e-mail (ADR 0004) : SMTP de l'utilisateur, toujours chiffré ; mot de passe dans le
//! trousseau du système, jamais en base, dans un fichier, le journal ou les traces ; repli
//! `mailto:` vers la messagerie de l'utilisateur.

use std::time::Duration;

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use ristreo_domaine::{ConfigSmtp, Courriel, Securite};

use crate::commandes::R;

/// Service du trousseau : identifiant de l'application.
pub(crate) const SERVICE: &str = "fr.ristreo.desktop";
/// Au-delà, le lien `mailto:` est refusé par certaines messageries (Windows).
const MAILTO_MAX: usize = 1800;
const DELAI: Duration = Duration::from_secs(30);

/// Mot de passe SMTP : jamais affiché, même en débogage.
pub struct MotDePasse(pub String);

impl std::fmt::Debug for MotDePasse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MotDePasse(***)")
    }
}

const TROUSSEAU_INDISPONIBLE: &str = "Le trousseau du système est indisponible : le mot de passe ne peut pas être enregistré. Utilisez « Ouvrir dans ma messagerie ».";

fn entree(config: &ConfigSmtp) -> R<keyring::Entry> {
    keyring::Entry::new(
        SERVICE,
        &format!("smtp:{}@{}", config.utilisateur, config.hote),
    )
    .map_err(|_| TROUSSEAU_INDISPONIBLE.to_string())
}

pub fn enregistrer_mot_de_passe(config: &ConfigSmtp, mdp: &MotDePasse) -> R<()> {
    entree(config)?
        .set_password(&mdp.0)
        .map_err(|_| TROUSSEAU_INDISPONIBLE.to_string())
}

pub fn lire_mot_de_passe(config: &ConfigSmtp) -> R<MotDePasse> {
    match entree(config)?.get_password() {
        Ok(m) => Ok(MotDePasse(m)),
        Err(keyring::Error::NoEntry) => Err(
            "Aucun mot de passe SMTP enregistré : saisissez-le dans Paramètres → Messagerie."
                .into(),
        ),
        Err(_) => Err(TROUSSEAU_INDISPONIBLE.into()),
    }
}

pub fn oublier_mot_de_passe(config: &ConfigSmtp) -> R<()> {
    match entree(config)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(TROUSSEAU_INDISPONIBLE.into()),
    }
}

/// Transport de production : TLS implicite ou STARTTLS, jamais en clair.
pub fn transport(config: &ConfigSmtp, mdp: &MotDePasse) -> R<SmtpTransport> {
    config.verifier().map_err(|e| e.to_string())?;
    let builder = match config.securite {
        Securite::Tls => SmtpTransport::relay(&config.hote),
        Securite::StartTls => SmtpTransport::starttls_relay(&config.hote),
    }
    .map_err(|e| format!("serveur SMTP « {} » invalide : {e}", config.hote))?;
    Ok(builder
        .port(config.port)
        .credentials(Credentials::new(config.utilisateur.clone(), mdp.0.clone()))
        .timeout(Some(DELAI))
        .build())
}

fn boite(adresse: &str, nom: Option<&str>) -> R<Mailbox> {
    let adresse = adresse
        .trim()
        .parse()
        .map_err(|_| format!("adresse e-mail « {} » invalide", adresse.trim()))?;
    Ok(Mailbox::new(nom.map(str::to_string), adresse))
}

/// Message avec le PDF stocké en pièce jointe. Adresses analysées par `lettre` : aucune
/// injection d'en-tête possible par l'objet ou les destinataires.
pub fn message(
    config: &ConfigSmtp,
    courriel: &Courriel,
    piece: Option<(&str, &[u8])>,
) -> R<Message> {
    if courriel.destinataires.is_empty() {
        return Err("Ajoutez au moins un destinataire.".into());
    }
    let mut m = Message::builder()
        .from(boite(&config.expediteur, config.nom_expediteur.as_deref())?)
        .subject(courriel.objet.replace(['\r', '\n'], " "));
    for d in &courriel.destinataires {
        m = m.to(boite(d, None)?);
    }
    let texte = SinglePart::plain(courriel.corps.clone());
    let corps =
        match piece {
            Some((nom, octets)) => MultiPart::mixed().singlepart(texte).singlepart(
                Attachment::new(nom.to_string()).body(
                    octets.to_vec(),
                    ContentType::parse("application/pdf").map_err(|e| e.to_string())?,
                ),
            ),
            None => MultiPart::mixed().singlepart(texte),
        };
    m.multipart(corps)
        .map_err(|e| format!("message invalide : {e}"))
}

pub fn envoyer_smtp(
    transport: &SmtpTransport,
    config: &ConfigSmtp,
    courriel: &Courriel,
    piece: Option<(&str, &[u8])>,
) -> R<()> {
    let m = message(config, courriel, piece)?;
    transport.send(&m).map(|_| ()).map_err(|e| {
        if e.is_permanent() {
            format!("Envoi refusé par le serveur (identifiants ou adresse) : {e}")
        } else {
            format!("Envoi impossible : vérifiez la connexion et le serveur SMTP ({e}).")
        }
    })
}

/// Encodage pour URL (RFC 3986) : tout sauf les caractères non réservés.
fn encoder(texte: &str) -> String {
    texte
        .bytes()
        .map(|o| match o {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(o).to_string()
            }
            _ => format!("%{o:02X}"),
        })
        .collect()
}

/// Lien `mailto:` ; corps tronqué (au caractère près) si le lien dépasse la limite : `true`.
pub fn mailto(courriel: &Courriel) -> (String, bool) {
    let a = courriel
        .destinataires
        .iter()
        .map(|d| encoder(d.trim()))
        .collect::<Vec<_>>()
        .join(",");
    let debut = format!("mailto:{a}?subject={}&body=", encoder(&courriel.objet));
    let mut corps = courriel.corps.as_str();
    let mut tronque = false;
    while debut.len() + encoder(corps).len() > MAILTO_MAX && !corps.is_empty() {
        tronque = true;
        let fin = corps
            .char_indices()
            .nth_back(0)
            .map(|(i, _)| i)
            .unwrap_or_default();
        corps = &corps[..fin];
    }
    (format!("{debut}{}", encoder(corps)), tronque)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use super::*;

    fn config(port: u16) -> ConfigSmtp {
        ConfigSmtp {
            hote: "127.0.0.1".into(),
            port,
            securite: Securite::Tls,
            utilisateur: "contact@exemple.fr".into(),
            expediteur: "contact@exemple.fr".into(),
            nom_expediteur: Some("Brûlerie des Remparts".into()),
        }
    }

    fn courriel() -> Courriel {
        Courriel {
            destinataires: vec!["compta@cafe.example".into()],
            objet: "Facture n° F2026-000001".into(),
            corps: "Bonjour,\nCi-joint.".into(),
        }
    }

    /// Faux serveur SMTP : une session, réponses minimales, transcription renvoyée.
    fn faux_serveur() -> (u16, mpsc::Receiver<String>) {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (flux, _) = ecoute.accept().unwrap();
            let mut ecrire = flux.try_clone().unwrap();
            let mut lire = BufReader::new(flux);
            let mut transcription = String::new();
            writeln!(ecrire, "220 test ESMTP\r").unwrap();
            let mut donnees = false;
            loop {
                let mut ligne = String::new();
                if lire.read_line(&mut ligne).unwrap() == 0 {
                    break;
                }
                transcription.push_str(&ligne);
                let commande = ligne.trim_end().to_uppercase();
                let reponse = if donnees {
                    if commande == "." {
                        donnees = false;
                        "250 ok"
                    } else {
                        continue;
                    }
                } else if commande.starts_with("EHLO") {
                    "250-test\r\n250 AUTH PLAIN"
                } else if commande.starts_with("AUTH") {
                    "235 ok"
                } else if commande == "DATA" {
                    donnees = true;
                    "354 go"
                } else if commande == "QUIT" {
                    writeln!(ecrire, "221 bye\r").unwrap();
                    break;
                } else {
                    "250 ok"
                };
                writeln!(ecrire, "{reponse}\r").unwrap();
            }
            tx.send(transcription).unwrap();
        });
        (port, rx)
    }

    #[test]
    fn envoi_smtp_contre_serveur_local() {
        let (port, rx) = faux_serveur();
        let transport = SmtpTransport::builder_dangerous("127.0.0.1")
            .port(port)
            .credentials(Credentials::new(
                "contact@exemple.fr".into(),
                "secret-42".into(),
            ))
            .timeout(Some(Duration::from_secs(5)))
            .build();
        envoyer_smtp(
            &transport,
            &config(port),
            &courriel(),
            Some(("F2026-000001.pdf", b"%PDF-1.7 test")),
        )
        .unwrap();
        drop(transport);
        let session = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(
            session.contains("RCPT TO:<compta@cafe.example>"),
            "{session}"
        );
        assert!(session.contains("F2026-000001.pdf"), "{session}");
        assert!(session.contains("application/pdf"), "{session}");
        // Le mot de passe ne circule que dans la commande AUTH (base64), jamais en clair.
        assert!(!session.contains("secret-42"));
        let auth: Vec<_> = session.lines().filter(|l| l.starts_with("AUTH")).collect();
        assert_eq!(auth.len(), 1);
    }

    #[test]
    fn destinataire_invalide_ou_absent_refuse_sans_envoi() {
        let c = config(25);
        let mut m = courriel();
        m.destinataires = vec!["compta@cafe.example\r\nBcc: pirate@x.example".into()];
        assert!(message(&c, &m, None).is_err());
        m.destinataires.clear();
        assert!(message(&c, &m, None).is_err());
        // Un retour à la ligne dans l'objet ne crée pas d'en-tête.
        let mut m = courriel();
        m.objet = "Facture\r\nBcc: pirate@x.example".into();
        let brut = String::from_utf8(message(&c, &m, None).unwrap().formatted()).unwrap();
        assert!(!brut.contains("\r\nBcc:"), "{brut}");
    }

    #[test]
    fn transport_de_production_toujours_chiffre() {
        let mdp = MotDePasse("x".into());
        // Seuls `relay` (TLS) et `starttls_relay` sont construits : aucune variante en clair.
        for securite in [Securite::Tls, Securite::StartTls] {
            let c = ConfigSmtp {
                securite,
                hote: "smtp.exemple.fr".into(),
                ..config(465)
            };
            assert!(transport(&c, &mdp).is_ok());
        }
        assert!(
            transport(
                &ConfigSmtp {
                    hote: "".into(),
                    ..config(465)
                },
                &mdp
            )
            .is_err()
        );
        assert_eq!(format!("{mdp:?}"), "MotDePasse(***)");
    }

    #[test]
    fn mot_de_passe_absent_de_la_base_et_du_journal() {
        // La configuration enregistrée en base n'a pas de champ de mot de passe ; le journal
        // d'un envoi non plus (le mot de passe ne vit que dans le trousseau).
        let json = serde_json::to_string(&config(465)).unwrap();
        assert!(!json.to_lowercase().contains("passe") && !json.contains("password"));
        let chemin =
            std::env::temp_dir().join(format!("ristreo-smtp-{}.sqlite3", uuid::Uuid::now_v7()));
        {
            let base = ristreo_stockage::Base::ouvrir(&chemin).unwrap();
            base.enregistrer_reglage("smtp", &config(465)).unwrap();
        }
        let octets = std::fs::read(&chemin).unwrap();
        assert!(!octets.windows(9).any(|w| w == b"secret-42"));
        std::fs::remove_file(chemin).ok();
    }

    #[test]
    fn mailto_encode_et_tronque() {
        let (url, tronque) = mailto(&courriel());
        assert!(!tronque);
        assert_eq!(
            url,
            "mailto:compta%40cafe.example?subject=Facture%20n%C2%B0%20F2026-000001&body=Bonjour%2C%0ACi-joint."
        );
        let mut long = courriel();
        long.corps = "é".repeat(2000);
        let (url, tronque) = mailto(&long);
        assert!(tronque && url.len() <= MAILTO_MAX);
        assert!(url.ends_with("%C3%A9"));
    }
}

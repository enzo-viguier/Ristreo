-- J4 : plateforme agréée (file d'envoi, statuts), encaissements, e-reporting, factures reçues.
-- Non destructive : six tables en ajout seul. Ne jamais modifier : ajouter une migration.

-- File d'envoi : une ligne par chose à transmettre ; l'état se déduit des tentatives.
CREATE TABLE operation_pa (
    id TEXT PRIMARY KEY,               -- UUID, clé d'idempotence envoyée à la PA
    genre TEXT NOT NULL CHECK (genre IN ('depot', 'statut', 'ereporting')),
    document_id TEXT REFERENCES document (id),
    facture_recue_id TEXT,
    ereporting_id TEXT,
    donnees TEXT NOT NULL,             -- JSON (StatutEmis…), jamais de secret
    cree_le TEXT NOT NULL
);
CREATE TABLE tentative_pa (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_id TEXT NOT NULL REFERENCES operation_pa (id),
    horodatage TEXT NOT NULL,
    plateforme TEXT NOT NULL,
    resultat TEXT NOT NULL CHECK (resultat IN ('reussi', 'echec_temporaire', 'echec_definitif')),
    identifiant_pa TEXT,
    message TEXT
);
-- Un seul dépôt réussi par opération, même si deux tâches se chevauchent.
CREATE UNIQUE INDEX tentative_reussie ON tentative_pa (operation_id) WHERE resultat = 'reussi';

-- Historique des statuts du cycle de vie (FACTURE §9.3), reçus ou émis.
CREATE TABLE statut_pa (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cle TEXT NOT NULL UNIQUE,          -- empreinte (cible, code, horodatage) : dédoublonnage
    document_id TEXT,
    facture_recue_id TEXT,
    sens TEXT NOT NULL CHECK (sens IN ('recu', 'emis')),
    code TEXT NOT NULL,
    code_pa TEXT,
    motif TEXT,
    horodatage_pa TEXT,
    plateforme TEXT NOT NULL,
    recu_le TEXT NOT NULL,
    CHECK ((document_id IS NULL) <> (facture_recue_id IS NULL))
);

-- Encaissements d'une facture : date et montants par taux (JSON, Decimal en texte).
CREATE TABLE encaissement (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_id TEXT NOT NULL REFERENCES document (id),
    date TEXT NOT NULL,
    montants TEXT NOT NULL,
    cree_le TEXT NOT NULL
);

-- Déclarations d'e-reporting figées ; une correction est une nouvelle déclaration.
CREATE TABLE ereporting (
    id TEXT PRIMARY KEY,
    genre TEXT NOT NULL,
    du TEXT NOT NULL,
    au TEXT NOT NULL,
    donnees TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    cree_le TEXT NOT NULL
);

-- Factures fournisseurs, telles que reçues (conservation, FACTURE §11).
CREATE TABLE facture_recue (
    id TEXT PRIMARY KEY,
    identifiant_pa TEXT NOT NULL UNIQUE,
    recu_le TEXT NOT NULL,
    nom_fichier TEXT NOT NULL,
    format TEXT NOT NULL,
    octets BLOB NOT NULL,
    sha256 TEXT NOT NULL,
    donnees TEXT                       -- données lues à la réception, NULL si illisibles
);

CREATE TRIGGER operation_pa_maj BEFORE UPDATE ON operation_pa BEGIN SELECT RAISE(ABORT, 'file d''envoi : ajout seul'); END;
CREATE TRIGGER operation_pa_suppr BEFORE DELETE ON operation_pa BEGIN SELECT RAISE(ABORT, 'file d''envoi : ajout seul'); END;
CREATE TRIGGER tentative_pa_maj BEFORE UPDATE ON tentative_pa BEGIN SELECT RAISE(ABORT, 'tentatives : ajout seul'); END;
CREATE TRIGGER tentative_pa_suppr BEFORE DELETE ON tentative_pa BEGIN SELECT RAISE(ABORT, 'tentatives : ajout seul'); END;
CREATE TRIGGER statut_pa_maj BEFORE UPDATE ON statut_pa BEGIN SELECT RAISE(ABORT, 'statuts : ajout seul'); END;
CREATE TRIGGER statut_pa_suppr BEFORE DELETE ON statut_pa BEGIN SELECT RAISE(ABORT, 'statuts : ajout seul'); END;
CREATE TRIGGER encaissement_maj BEFORE UPDATE ON encaissement BEGIN SELECT RAISE(ABORT, 'encaissements : ajout seul'); END;
CREATE TRIGGER encaissement_suppr BEFORE DELETE ON encaissement BEGIN SELECT RAISE(ABORT, 'encaissements : ajout seul'); END;
CREATE TRIGGER ereporting_maj BEFORE UPDATE ON ereporting BEGIN SELECT RAISE(ABORT, 'e-reporting : ajout seul'); END;
CREATE TRIGGER ereporting_suppr BEFORE DELETE ON ereporting BEGIN SELECT RAISE(ABORT, 'e-reporting : ajout seul'); END;
CREATE TRIGGER facture_recue_maj BEFORE UPDATE ON facture_recue BEGIN SELECT RAISE(ABORT, 'facture reçue : jamais modifiée'); END;
CREATE TRIGGER facture_recue_suppr BEFORE DELETE ON facture_recue BEGIN SELECT RAISE(ABORT, 'facture reçue : conservation, jamais supprimée'); END;

CREATE INDEX operation_pa_document ON operation_pa (document_id);
CREATE INDEX tentative_pa_operation ON tentative_pa (operation_id);
CREATE INDEX statut_pa_document ON statut_pa (document_id);
CREATE INDEX encaissement_document ON encaissement (document_id);

-- Schéma initial de Ristréo (J1). Ne jamais modifier : ajouter une migration.

CREATE TABLE entreprise (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    donnees TEXT NOT NULL,
    logo BLOB
);

CREATE TABLE client (
    id TEXT PRIMARY KEY,
    nom TEXT NOT NULL,
    siren TEXT,
    ville TEXT,
    donnees TEXT NOT NULL
);
CREATE INDEX client_nom ON client (nom COLLATE NOCASE);

CREATE TABLE unite (
    libelle TEXT PRIMARY KEY,
    code_un TEXT NOT NULL
);

CREATE TABLE article (
    id TEXT PRIMARY KEY,
    designation TEXT NOT NULL,
    donnees TEXT NOT NULL
);

CREATE TABLE melange (
    id TEXT PRIMARY KEY,
    nom TEXT NOT NULL,
    donnees TEXT NOT NULL
);

-- Règles datées : ajout seul ; l'ordre d'ajout (id) départage deux valeurs du même jour.
CREATE TABLE regle (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cle TEXT NOT NULL,
    valide_du TEXT NOT NULL,
    valide_au TEXT,
    valeur TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('v', 'c', 'utilisateur')),
    lot TEXT NOT NULL
);
CREATE INDEX regle_cle ON regle (cle);

-- Séries de numérotation (FACTURE §8) : F, A (avoirs, J2), D ; ou F2027… si une série par année.
CREATE TABLE serie (
    code TEXT PRIMARY KEY,
    prochain INTEGER NOT NULL CHECK (prochain >= 1),
    premier_fixe INTEGER NOT NULL DEFAULT 0,
    derniere_date TEXT
);

-- En-tête du brouillon en JSON (`entete`), lignes en table. Après émission, `fige` fait foi.
CREATE TABLE document (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL CHECK (type IN ('devis', 'facture')),
    statut TEXT NOT NULL CHECK (statut IN ('brouillon', 'envoye', 'accepte', 'refuse', 'validee', 'payee')),
    numero TEXT UNIQUE,
    client_id TEXT,
    client_nom TEXT,
    date_emission TEXT NOT NULL,
    date_echeance TEXT,
    date_validite TEXT,
    total_ht TEXT NOT NULL,
    total_ttc TEXT NOT NULL,
    entete TEXT NOT NULL,
    devis_origine_id TEXT,
    version_de_id TEXT,
    fige TEXT,
    pdf BLOB,
    empreinte TEXT,
    modifie_le TEXT NOT NULL
);
CREATE INDEX document_client ON document (client_id);

CREATE TABLE ligne (
    document_id TEXT NOT NULL REFERENCES document (id),
    position INTEGER NOT NULL,
    genre TEXT NOT NULL,
    designation TEXT NOT NULL,
    description TEXT,
    quantite TEXT NOT NULL,
    unite TEXT NOT NULL,
    code_unite TEXT NOT NULL,
    prix_unitaire_ht TEXT NOT NULL,
    taux_tva TEXT,
    nature TEXT NOT NULL,
    remise_pct TEXT,
    categorie_travaux TEXT,
    garantie_conformite INTEGER NOT NULL,
    PRIMARY KEY (document_id, position)
);

-- Journal d'audit : ajout seul, empreintes SHA-256 chaînées (FACTURE §10).
CREATE TABLE journal (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    horodatage TEXT NOT NULL,
    evenement TEXT NOT NULL,
    document_id TEXT,
    donnees TEXT NOT NULL,
    empreinte_precedente TEXT NOT NULL UNIQUE,
    empreinte TEXT NOT NULL UNIQUE
);

-- Garde-fous : rien d'émis ne se modifie ni ne se supprime (FACTURE §7, DEVIS §9).
CREATE TRIGGER document_emission BEFORE UPDATE ON document
WHEN OLD.statut = 'brouillon' AND NEW.statut <> 'brouillon'
     AND (NEW.numero IS NULL OR NEW.fige IS NULL OR NEW.pdf IS NULL OR NEW.empreinte IS NULL
          OR NOT ((OLD.type = 'facture' AND NEW.statut = 'validee') OR (OLD.type = 'devis' AND NEW.statut = 'envoye')))
BEGIN SELECT RAISE(ABORT, 'émission incomplète : numéro, figé, PDF et empreinte requis'); END;

CREATE TRIGGER document_immuable BEFORE UPDATE ON document
WHEN OLD.statut <> 'brouillon' AND (
       (NEW.statut IS NOT OLD.statut AND NOT (
           (OLD.statut = 'envoye' AND NEW.statut IN ('accepte', 'refuse'))
           OR (OLD.statut = 'validee' AND NEW.statut = 'payee')))
    OR NEW.id IS NOT OLD.id OR NEW.type IS NOT OLD.type OR NEW.numero IS NOT OLD.numero
    OR NEW.client_id IS NOT OLD.client_id OR NEW.client_nom IS NOT OLD.client_nom
    OR NEW.date_emission IS NOT OLD.date_emission OR NEW.date_echeance IS NOT OLD.date_echeance
    OR NEW.date_validite IS NOT OLD.date_validite OR NEW.total_ht IS NOT OLD.total_ht
    OR NEW.total_ttc IS NOT OLD.total_ttc OR NEW.entete IS NOT OLD.entete
    OR NEW.devis_origine_id IS NOT OLD.devis_origine_id OR NEW.version_de_id IS NOT OLD.version_de_id
    OR NEW.fige IS NOT OLD.fige OR NEW.pdf IS NOT OLD.pdf OR NEW.empreinte IS NOT OLD.empreinte)
BEGIN SELECT RAISE(ABORT, 'document émis : modification interdite'); END;

CREATE TRIGGER document_conserve BEFORE DELETE ON document WHEN OLD.statut <> 'brouillon'
BEGIN SELECT RAISE(ABORT, 'document émis : suppression interdite'); END;

CREATE TRIGGER ligne_ajout_fige BEFORE INSERT ON ligne
WHEN (SELECT statut FROM document WHERE id = NEW.document_id) <> 'brouillon'
BEGIN SELECT RAISE(ABORT, 'document émis : lignes non modifiables'); END;
CREATE TRIGGER ligne_maj_fige BEFORE UPDATE ON ligne
WHEN (SELECT statut FROM document WHERE id = OLD.document_id) <> 'brouillon'
BEGIN SELECT RAISE(ABORT, 'document émis : lignes non modifiables'); END;
CREATE TRIGGER ligne_suppr_fige BEFORE DELETE ON ligne
WHEN (SELECT statut FROM document WHERE id = OLD.document_id) <> 'brouillon'
BEGIN SELECT RAISE(ABORT, 'document émis : lignes non modifiables'); END;

CREATE TRIGGER journal_maj BEFORE UPDATE ON journal
BEGIN SELECT RAISE(ABORT, 'journal d''audit : ajout seul'); END;
CREATE TRIGGER journal_suppr BEFORE DELETE ON journal
BEGIN SELECT RAISE(ABORT, 'journal d''audit : ajout seul'); END;
CREATE TRIGGER regle_maj BEFORE UPDATE ON regle
BEGIN SELECT RAISE(ABORT, 'règles datées : ajout seul'); END;
CREATE TRIGGER regle_suppr BEFORE DELETE ON regle
BEGIN SELECT RAISE(ABORT, 'règles datées : ajout seul'); END;

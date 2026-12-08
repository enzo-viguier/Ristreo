-- J2 : avoirs, acomptes, situations, soldes, avenants, Factur-X, logo figé. Non destructive.
-- Ne jamais modifier : ajouter une migration.

-- Genre de la pièce (le CHECK de `type` en 0001 n'admet pas « avoir » : un avoir garde
-- type = 'facture', le genre le distingue). Immuable après émission.
ALTER TABLE document ADD COLUMN genre TEXT
    CHECK (genre IS NULL OR genre IN ('avoir', 'acompte', 'situation', 'solde'));
-- Avoir → facture d'origine ; avenant → devis d'origine.
ALTER TABLE document ADD COLUMN origine_id TEXT;
-- XML CII joint au Factur-X (copie pour l'export), immuable après émission.
ALTER TABLE document ADD COLUMN xml BLOB;
CREATE INDEX document_origine ON document (origine_id);
CREATE INDEX document_devis ON document (devis_origine_id);

-- Ligne de déduction : numéro de la facture déduite.
ALTER TABLE ligne ADD COLUMN reference TEXT;

CREATE TRIGGER document_immuable_j2 BEFORE UPDATE ON document
WHEN OLD.statut <> 'brouillon' AND (
       NEW.genre IS NOT OLD.genre OR NEW.origine_id IS NOT OLD.origine_id OR NEW.xml IS NOT OLD.xml)
BEGIN SELECT RAISE(ABORT, 'document émis : modification interdite'); END;

-- Logos imprimés sur des documents émis, par empreinte SHA-256 : ajout seul.
CREATE TABLE logo_fige (
    sha256 TEXT PRIMARY KEY,
    octets BLOB NOT NULL
);
CREATE TRIGGER logo_fige_maj BEFORE UPDATE ON logo_fige
BEGIN SELECT RAISE(ABORT, 'logo figé : ajout seul'); END;
CREATE TRIGGER logo_fige_suppr BEFORE DELETE ON logo_fige
BEGIN SELECT RAISE(ABORT, 'logo figé : ajout seul'); END;

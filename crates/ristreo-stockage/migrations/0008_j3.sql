-- J3 : lignes optionnelles, options retenues à l'acceptation, réglages, index du journal.
-- Non destructive. Ne jamais modifier : ajouter une migration.

ALTER TABLE ligne ADD COLUMN optionnelle INTEGER NOT NULL DEFAULT 0;

-- Positions des options retenues par le client (JSON, ex. [3,5]) : posées avec le passage
-- envoyé → accepté (DEVIS §9), puis immuables. L'en-tête du devis émis n'est jamais réécrit.
ALTER TABLE document ADD COLUMN options_retenues TEXT;

CREATE TRIGGER document_immuable_j3 BEFORE UPDATE ON document
WHEN OLD.statut <> 'brouillon' AND NEW.options_retenues IS NOT OLD.options_retenues
     AND NOT (OLD.statut = 'envoye' AND NEW.statut = 'accepte' AND OLD.options_retenues IS NULL)
BEGIN SELECT RAISE(ABORT, 'document émis : options retenues non modifiables'); END;

-- Réglages de l'application (configuration SMTP en JSON, sans aucun secret : ADR 0004).
CREATE TABLE reglage (
    cle TEXT PRIMARY KEY,
    donnees TEXT NOT NULL
);

-- Envois et relances lus par document dans le journal.
CREATE INDEX journal_document ON journal (document_id);

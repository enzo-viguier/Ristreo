#!/usr/bin/env bash
# Notes d'une version, depuis le tag précédent : nouveautés (commits feat et fix) et nouvelles
# valeurs légales (lots crates/ristreo-domaine/regles/*.tsv ajoutés), avec leur source tirée
# des commentaires du lot. Texte brut : il est affiché tel quel dans le bandeau de mise à jour.
#
# Usage : scripts/notes-de-version.sh [tag]   (défaut : HEAD ; le tag précédent est cherché avant)
set -euo pipefail
cd "$(dirname "$0")/.."
fin="${1:-HEAD}"
if ! debut=$(git describe --tags --abbrev=0 "$fin^" 2>/dev/null); then
  echo "Première version publiée de Ristréo : elle s'installe et se met à jour depuis l'application."
  echo "Les valeurs légales en vigueur sont listées dans l'écran Règles, avec leur source officielle."
  exit 0
fi

echo "Nouveautés"
git log --format='%s' "$debut..$fin" \
  | grep -E '^(feat|fix)(\([^)]*\))?: ' \
  | sed -E 's/^(feat|fix)(\([^)]*\))?: /- /' \
  || echo "- Corrections mineures."

lots=$(git diff --name-only --diff-filter=A "$debut" "$fin" -- 'crates/ristreo-domaine/regles/*.tsv')
echo
echo "Nouvelles valeurs légales"
if [ -z "$lots" ]; then
  echo "- Aucune."
  exit 0
fi
fiches=$(git show "$fin:crates/ristreo-ui/src/fiches_regles.tsv")
for lot in $lots; do
  # Libellé lisible de l'écran Règles (clé exacte, sinon premier motif « préfixe* ») ; dates
  # en JJ/MM/AAAA, virgule décimale ; des commentaires du lot, seules les phrases de source.
  git show "$fin:$lot" | awk -F '\t' -v fiches="$fiches" '
    function jma(d) { return substr(d, 9, 2) "/" substr(d, 6, 2) "/" substr(d, 1, 4) }
    function nom(cle,   i) {
      if (cle in exact) return exact[cle]
      for (i = 1; i <= nmotifs; i++) if (index(cle, motif[i]) == 1) return libelle[i]
      return cle
    }
    BEGIN {
      n = split(fiches, lignes, "\n")
      for (i = 1; i <= n; i++) {
        if (lignes[i] ~ /^#/ || split(lignes[i], c, "\t") < 2) continue
        if (c[1] ~ /\*$/) { motif[++nmotifs] = substr(c[1], 1, length(c[1]) - 1); libelle[nmotifs] = c[2] }
        else exact[c[1]] = c[2]
      }
    }
    /^#/ {
      sub(/^# ?/, ""); gsub(/ ?Ne jamais modifier ce fichier : ajouter un nouveau lot\./, "")
      if ($0 ~ /[Ss]ource|https?:|arrêté|Journal officiel/) print "  " $0
      next
    }
    NF >= 5 && $1 ~ /taux|seuil|montant|indemnite/ {
      v = $5; if (v ~ /^[0-9.]+$/) gsub(/\./, ",", v)
      au = ($3 == "" ? "" : " au " jma($3))
      print "- " nom($1) " : " v " (du " jma($2) au ")"
    }'
done

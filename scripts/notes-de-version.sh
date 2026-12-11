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
for lot in $lots; do
  git show "$fin:$lot" | awk -F '\t' '
    /^#/ { sub(/^# ?/, ""); print "  " $0; next }
    NF >= 5 && $1 ~ /taux|seuil|montant|indemnite/ {
      au = ($3 == "" ? "sans date de fin" : "au " $3)
      print "- " $1 " : " $5 " (du " $2 " " au ")"
    }'
done

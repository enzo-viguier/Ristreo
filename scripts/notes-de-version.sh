#!/usr/bin/env bash
# Notes d'une version, affichées telles quelles dans le bandeau de mise à jour (texte brut) :
# - nouveautés : la section « ## X.Y.Z » de NOUVEAUTES.md, écrite pour l'utilisateur ; à défaut,
#   les sujets des commits feat et fix depuis le tag précédent (mots de développeur) ;
# - nouvelles valeurs légales : lots crates/ristreo-domaine/regles/*.tsv ajoutés depuis le tag
#   précédent, avec leur source tirée des commentaires du lot.
#
# Usage : scripts/notes-de-version.sh [--exiger] [vX.Y.Z]
#   vX.Y.Z    tag de la version (défaut : HEAD et la version du Cargo.toml). Un tag qui n'existe
#             pas encore est accepté : les notes sont alors celles de HEAD (essai avant publication).
#   --exiger  échoue si NOUVEAUTES.md n'a pas de section pour la version (publier.yml).
set -euo pipefail
cd "$(dirname "$0")/.."
exiger=false
if [ "${1:-}" = "--exiger" ]; then
  exiger=true
  shift
fi
arg="${1:-HEAD}"
case "$arg" in
  -*) echo "Option inconnue : $arg (seule --exiger existe)." >&2; exit 2 ;;
esac
if git rev-parse -q --verify "$arg^{commit}" >/dev/null; then fin="$arg"; else fin=HEAD; fi
case "$arg" in
  v[0-9]*) version="${arg#v}" ;;
  *) version=$(git show "$fin:Cargo.toml" | sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p') ;;
esac

# Section « ## X.Y.Z » de NOUVEAUTES.md (jusqu'à la suivante), sans les lignes vides du début.
section=$({ git show "$fin:NOUVEAUTES.md" 2>/dev/null || true; } | awk -v v="$version" '
  /^## / { t = $2; sub(/^v/, "", t); dedans = (t == v); next }
  dedans { print }' | sed -e '/./,$!d')
if [ -z "$section" ] && $exiger; then
  echo "::error::NOUVEAUTES.md n'a pas de section « ## $version » : écrivez les nouveautés pour l'utilisateur avant de publier (docs/publier-une-version.md)." >&2
  exit 1
fi

if ! debut=$(git describe --tags --abbrev=0 "$fin^" 2>/dev/null); then
  if [ -n "$section" ]; then
    echo "Nouveautés"
    echo "$section"
    exit 0
  fi
  echo "Première version publiée de Ristréo : elle s'installe et se met à jour depuis l'application."
  echo "Les valeurs légales en vigueur sont listées dans l'écran Règles, avec leur source officielle."
  exit 0
fi

echo "Nouveautés"
if [ -n "$section" ]; then
  echo "$section"
else
  git log --format='%s' "$debut..$fin" \
    | grep -E '^(feat|fix)(\([^)]*\))?: ' \
    | sed -E 's/^(feat|fix)(\([^)]*\))?: /- /' \
    || echo "- Corrections mineures."
fi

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

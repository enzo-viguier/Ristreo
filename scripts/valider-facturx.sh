#!/usr/bin/env bash
# Valide les documents produits (par défaut : target/demo/*.pdf et target/facturx/*.pdf).
# Les fichiers « devis-*.pdf » ne portent pas de XML : PDF/A-3 seulement.
#   - veraPDF : conformité PDF/A-3 ;
#   - Mustang : Factur-X (XMP, XML joint, XSD, schématrons EN 16931 et CIUS française).
# Sort en erreur (code 1) si un fichier est invalide, (code 2) si un validateur manque.
#
# Usage : scripts/valider-facturx.sh [fichier.pdf ...]
#         scripts/valider-facturx.sh --pdfa-seul [fichier.pdf ...]   (PDF/A-3 seulement)
#
# Installation des validateurs (Java 17+ requis), dans outils/ (ignoré par Git) :
#   mkdir -p outils && cd outils
#   # Mustang (https://github.com/ZUGFeRD/mustangproject)
#   curl -fLO https://github.com/ZUGFeRD/mustangproject/releases/download/core-2.26.0/Mustang-CLI-2.26.0.jar
#   # veraPDF (https://verapdf.org), installation sans interface
#   curl -fLO https://software.verapdf.org/releases/verapdf-installer.zip
#   unzip -q verapdf-installer.zip -d verapdf-installer
#   # Fichier de réponses IzPack : voir la fonction reponses_verapdf ci-dessous.
#   scripts/valider-facturx.sh --installer-verapdf
set -euo pipefail

racine="$(cd "$(dirname "$0")/.." && pwd)"
outils="$racine/outils"
mustang="$outils/Mustang-CLI-2.26.0.jar"
verapdf="$outils/verapdf/verapdf"

reponses_verapdf() {
  cat <<XML
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<AutomatedInstallation langpack="eng">
<com.izforge.izpack.panels.htmlhello.HTMLHelloPanel id="welcome"/>
<com.izforge.izpack.panels.target.TargetPanel id="install_dir"><installpath>$outils/verapdf</installpath></com.izforge.izpack.panels.target.TargetPanel>
<com.izforge.izpack.panels.packs.PacksPanel id="sdk_pack_select">
<pack index="0" name="veraPDF GUI" selected="true"/>
<pack index="1" name="veraPDF Batch files" selected="true"/>
<pack index="2" name="veraPDF Validation model" selected="false"/>
<pack index="3" name="veraPDF Documentation" selected="false"/>
<pack index="4" name="veraPDF Sample Plugins" selected="false"/>
</com.izforge.izpack.panels.packs.PacksPanel>
<com.izforge.izpack.panels.install.InstallPanel id="install"/>
<com.izforge.izpack.panels.finish.FinishPanel id="finish"/>
</AutomatedInstallation>
XML
}

if [[ "${1:-}" == "--installer-verapdf" ]]; then
  installeur=$(ls "$outils"/verapdf-installer/*/verapdf-izpack-installer-*.jar | head -1)
  reponses_verapdf > "$outils/verapdf-auto.xml"
  java -jar "$installeur" "$outils/verapdf-auto.xml"
  exit 0
fi

pdfa_seul=0
if [[ "${1:-}" == "--pdfa-seul" ]]; then pdfa_seul=1; shift; fi

for outil in "$mustang" "$verapdf"; do
  if [[ ! -e "$outil" ]]; then
    echo "Validateur introuvable : $outil (voir l'en-tête de ce script pour l'installer)." >&2
    exit 2
  fi
done

shopt -s nullglob
if [[ $# -gt 0 ]]; then fichiers=("$@")
else fichiers=("$racine"/target/demo/*.pdf "$racine"/target/facturx/*.pdf); fi
if [[ ${#fichiers[@]} -eq 0 || ! -e "${fichiers[0]}" ]]; then
  echo "Aucun PDF à valider. Lancez d'abord : cargo run -p ristreo-documents --example demo (ou facturx_demo)" >&2
  exit 1
fi

echoue=0
for pdf in "${fichiers[@]}"; do
  nom=$(basename "$pdf")
  # veraPDF : profil déduit des métadonnées (PDF/A-3b attendu).
  if sortie=$("$verapdf" --format text "$pdf" 2>&1) && grep -q '^PASS .* 3[abu]$' <<<"$sortie"; then
    echo "OK     PDF/A-3  $nom ($(awk '{print $NF}' <<<"$sortie"))"
  else
    echo "ÉCHEC  PDF/A-3  $nom"; echo "$sortie" | sed 's/^/       /'; echoue=1
  fi
  [[ $pdfa_seul == 1 || $nom == devis-* ]] && continue
  # Mustang : dernier <summary> = verdict global (PDF + XML).
  sortie=$(java -jar "$mustang" --no-notices --action validate --source "$pdf" 2>/dev/null || true)
  global=$(grep -o '<summary status="[a-z]*"' <<<"$sortie" | tail -1 | cut -d'"' -f2)
  erreurs=$(grep -c '<error' <<<"$sortie" || true)
  if [[ "$global" == "valid" && "$erreurs" == "0" ]]; then
    echo "OK     Factur-X $nom ($(grep -o '<profile>[^<]*' <<<"$sortie" | head -1 | cut -c10-))"
  else
    echo "ÉCHEC  Factur-X $nom (statut : ${global:-inconnu}, erreurs : $erreurs)"
    grep -oE '<error[^>]*>[^<]*' <<<"$sortie" | sed 's/<error[^>]*>/       /'; echoue=1
  fi
done
exit $echoue

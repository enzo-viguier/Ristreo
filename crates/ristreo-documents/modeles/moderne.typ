// Thème « moderne ». Moderne : bandeau de couleur, en-tête de tableau teinté.
// Style seulement : mise en page et bloc légal dans commun.typ.
#import "commun.typ": rendu
#rendu((
  accent: rgb("#1F5F8B"),
  encre: rgb("#1C2430"),
  gris: luma(105),
  titres: "DM Sans",
  texte: "DM Sans",
  taille: 9.5pt,
  taille-titre: 18pt,
  marges: (x: 16mm, top: 14mm, bottom: 20mm),
  entete: "bandeau",
  cadres: "fond",
  rayon: 6pt,
  tableau: "fond",
  majuscules: true,
  interligne: 6pt,
))

// Thème « contraste ». Contrasté : noir sur blanc, texte plus grand, lisibilité maximale.
// Style seulement : mise en page et bloc légal dans commun.typ.
#import "commun.typ": rendu
#rendu((
  accent: rgb("#000000"),
  encre: rgb("#000000"),
  gris: luma(40),
  titres: "DM Sans",
  texte: "DM Sans",
  taille: 10.5pt,
  taille-titre: 18pt,
  marges: (x: 18mm, top: 16mm, bottom: 20mm),
  entete: "filet",
  cadres: "trait",
  rayon: 0pt,
  tableau: "grille",
  majuscules: true,
  interligne: 6pt,
))

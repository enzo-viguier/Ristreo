// Thème « sobre » (J0, minimal). Données : sys.inputs.donnees (JSON), sys.inputs.xml (factur-x.xml).
// Aucun texte légal ici : les mentions arrivent toutes faites dans les données.
#let d = json(bytes(sys.inputs.donnees))
#let espresso = rgb("#3B2116")
#let caramel = rgb("#C8692D")

#set document(title: d.titre + " " + d.numero, author: d.vendeur.nom, date: datetime(year: d.date.annee, month: d.date.mois, day: d.date.jour))
#set page(paper: "a4", margin: (x: 18mm, top: 16mm, bottom: 18mm))
#set text(font: "DM Sans", size: 9.5pt, fill: espresso, lang: "fr")
#show heading: set text(font: "Fraunces 9pt", weight: "semibold", fill: espresso)

#pdf.attach(
  "factur-x.xml",
  bytes(sys.inputs.xml),
  relationship: "alternative",
  mime-type: "text/xml",
  description: "Factur-X",
)

#grid(
  columns: (1fr, auto),
  align: (left + horizon, right + horizon),
  image("logo.svg", height: 16mm, alt: "Logo " + d.vendeur.nom),
  [
    #heading(level: 1)[#d.titre]
    N° #strong(d.numero) \
    Date d'émission : #d.date_emission \
    Échéance : #d.date_echeance
  ],
)

#v(8mm)

#let partie(titre, p) = block(width: 100%, inset: 8pt, radius: 3pt, stroke: 0.5pt + caramel)[
  #text(size: 8pt, fill: caramel, upper(titre)) \
  #strong(p.nom) \
  #for l in p.lignes [#l \ ]
]
#grid(columns: (1fr, 1fr), gutter: 10mm, partie("Vendeur", d.vendeur), partie("Client", d.client))

#v(8mm)

#table(
  columns: (1fr, auto, auto, auto, auto, auto),
  align: (left, right, left, right, right, right),
  stroke: (x, y) => if y == 0 { (bottom: 1pt + espresso) } else { (bottom: 0.3pt + luma(200)) },
  inset: (x: 5pt, y: 6pt),
  table.header(
    [*Désignation*], [*Qté*], [*Unité*], [*PU HT*], [*TVA*], [*Montant HT*],
  ),
  ..d.lignes.map(l => (l.designation, l.quantite, l.unite, l.prix_unitaire_ht, l.tva, l.montant_ht)).flatten(),
)

#v(4mm)

#align(right, table(
  columns: (auto, auto),
  align: (left, right),
  stroke: none,
  inset: (x: 6pt, y: 4pt),
  ..d.par_taux.map(t => ([Base HT #t.libelle], t.base_ht, [TVA #t.libelle], t.tva)).flatten(),
  table.hline(stroke: 0.5pt + espresso),
  [Total HT], d.total_ht,
  [Total TVA], d.total_tva,
  [*Total TTC*], strong(d.total_ttc),
))

#v(1fr)

#set text(size: 8pt)
#for m in d.mentions [#m \ ]

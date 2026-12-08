// Thème « sobre ». Données : sys.inputs.donnees (JSON), sys.inputs.logo (octets, facultatif),
// sys.inputs.xml (factur-x.xml, facultatif). Aucun texte légal ici : les mentions arrivent
// toutes faites du domaine et sont toutes imprimées, dans l'ordre reçu.
#let d = json(bytes(sys.inputs.donnees))
#let espresso = rgb("#3B2116")
#let caramel = rgb("#C8692D")
#let gris = luma(110)

#let numero = if d.numero == none { "Brouillon" } else { d.numero }
#set document(title: d.titre + " " + numero, author: d.vendeur.nom, date: datetime(year: d.date.annee, month: d.date.mois, day: d.date.jour))
#set page(
  paper: "a4",
  margin: (x: 18mm, top: 16mm, bottom: 20mm),
  footer: context [
    #set text(size: 7.5pt, fill: gris)
    #d.vendeur.nom · #d.titre #numero #h(1fr) Page #counter(page).display() / #counter(page).final().first()
  ],
)
#set text(font: "DM Sans", size: 9.5pt, fill: espresso, lang: "fr")
#show heading: set text(font: "Fraunces 9pt", weight: "semibold", fill: espresso)

#if "xml" in sys.inputs {
  pdf.attach(
    "factur-x.xml",
    bytes(sys.inputs.xml),
    relationship: "alternative",
    mime-type: "text/xml",
    description: "Factur-X",
  )
}

// En-tête : logo (ou nom), titre, numéro, dates.
#grid(
  columns: (1fr, auto),
  align: (left + horizon, right + horizon),
  if "logo" in sys.inputs {
    image(sys.inputs.logo, height: 16mm, alt: "Logo " + d.vendeur.nom)
  } else {
    text(font: "Fraunces 9pt", weight: "semibold", size: 14pt, d.vendeur.nom)
  },
  [
    #heading(level: 1)[#d.titre]
    N° #strong(numero) \
    Date : #d.date_emission
    #if d.date_validite != none [\ Valable jusqu'au : #d.date_validite]
    #if d.date_echeance != none [\ Échéance : #d.date_echeance]
  ],
)

#v(6mm)

#let partie(titre, p) = block(width: 100%, inset: 8pt, radius: 3pt, stroke: 0.5pt + caramel)[
  #text(size: 8pt, fill: caramel, upper(titre)) \
  #strong(p.nom) \
  #for l in p.lignes [#l \ ]
]
#grid(columns: (1fr, 1fr), gutter: 10mm, partie("Émetteur", d.vendeur), partie("Client", d.client))

#v(6mm)

// Lignes : colonnes selon TVA (absente en franchise et exonération) et prix TTC (particulier).
#let entetes = ([*Désignation*], [*Qté*], [*Unité*], [*PU HT*])
#if d.prix_ttc { entetes.push([*PU TTC*]) }
#if d.avec_tva { entetes.push([*TVA*]) }
#entetes.push([*Montant HT*])
#if d.prix_ttc { entetes.push([*Montant TTC*]) }
#let n = entetes.len()

#let cellules = ()
#for l in d.lignes {
  if l.genre == "section" {
    cellules.push(table.cell(colspan: n, inset: (top: 9pt, bottom: 4pt), text(weight: "bold", fill: caramel, l.designation)))
  } else if l.genre == "texte" {
    cellules.push(table.cell(colspan: n, text(style: "italic", l.designation)))
  } else {
    let desc = [#l.designation]
    if l.categorie != "" { desc = [#desc #text(size: 8pt, fill: gris)[(#l.categorie)]] }
    if l.description != "" { desc = [#desc \ #text(size: 8pt, fill: gris, l.description)] }
    if l.remise != "" { desc = [#desc \ #text(size: 8pt, fill: gris)[Remise #l.remise]] }
    cellules.push(desc)
    cellules.push(l.quantite)
    cellules.push(l.unite)
    cellules.push(l.prix_unitaire_ht)
    if d.prix_ttc { cellules.push(l.prix_unitaire_ttc) }
    if d.avec_tva { cellules.push(l.tva) }
    cellules.push(l.montant_ht)
    if d.prix_ttc { cellules.push(l.montant_ttc) }
  }
}

#table(
  columns: (1fr,) + (auto,) * (n - 1),
  align: (x, y) => if x == 0 or x == 2 { left } else { right },
  stroke: (x, y) => if y == 0 { (bottom: 1pt + espresso) } else { (bottom: 0.3pt + luma(210)) },
  inset: (x: 5pt, y: 6pt),
  table.header(..entetes),
  ..cellules,
)

#v(3mm)

// Totaux.
#let totaux = ()
#if d.remise_globale != none {
  totaux += ([Total des lignes HT], d.total_lignes_ht, [Remise], d.remise_globale)
}
#if d.avec_tva {
  for t in d.par_taux { totaux += ([Base HT #t.libelle], t.base_ht, [TVA #t.libelle], t.tva) }
  totaux += ([Total HT], d.total_ht, [Total TVA], d.total_tva, [*Total TTC*], strong(d.total_ttc))
} else {
  totaux += ([*Total*], strong(d.total_ttc))
}
#align(right, table(
  columns: (auto, auto),
  align: (left, right),
  stroke: none,
  inset: (x: 6pt, y: 3.5pt),
  ..totaux,
))

#if d.conditions != none and d.conditions != "" {
  v(3mm)
  block(width: 100%)[
    #text(size: 8pt, fill: caramel, upper("Conditions")) \
    #for l in d.conditions.split("\n") [#l \ ]
  ]
}

#v(4mm)
#block(width: 100%)[
  #set text(size: 8pt)
  #for m in d.mentions [#m \ ]
  #if d.iban != none [IBAN : #d.iban]
]

#if d.acceptation != none {
  v(6mm)
  block(width: 100%, inset: 10pt, radius: 3pt, stroke: 0.5pt + espresso, breakable: false)[
    #text(size: 8pt, fill: caramel, upper("Acceptation du client")) \
    Mention manuscrite « #d.acceptation », date et signature :
    #v(22mm)
  ]
}

#if d.formulaire != none {
  pagebreak()
  block(width: 100%, inset: 12pt, stroke: (dash: "dashed", paint: espresso, thickness: 0.6pt))[
    #let lignes = d.formulaire.split("\n")
    #heading(level: 2, lignes.first())
    #for l in lignes.slice(1) [#l \ #v(2mm)]
  ]
}

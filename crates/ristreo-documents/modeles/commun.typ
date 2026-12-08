// Mise en page commune à tous les thèmes (ADR 0003). Un thème ne fournit qu'un dictionnaire de
// style ; il ne touche ni aux données ni au bloc légal. Données : sys.inputs.donnees (JSON),
// sys.inputs.logo (octets, facultatif), sys.inputs.xml (factur-x.xml, facultatif).
// Aucun texte légal ici : les mentions arrivent toutes faites du domaine et `pied-legal` les
// imprime toutes, dans l'ordre reçu, avec une taille et une couleur que le thème ne règle pas.

#let d = json(bytes(sys.inputs.donnees))

// Bloc légal obligatoire : taille plancher, encre foncée, aucun réglage de thème.
#let pied-legal(d) = block(width: 100%, breakable: true)[
  #set text(size: 8pt, fill: rgb("#1F1A17"), font: "DM Sans", hyphenate: false)
  #set par(justify: false)
  #for m in d.mentions [#m \ ]
  #if d.iban != none [IBAN : #d.iban]
]

#let police(nom, defaut) = if nom == "fraunces" { "Fraunces 9pt" } else if nom == "dm_sans" { "DM Sans" } else { defaut }

#let rendu(s) = {
  let t = d.theme
  let accent = if t.couleur != none { rgb(t.couleur) } else { s.accent }
  let encre = s.encre
  let gris = s.gris
  let titres = police(t.police_titres, s.titres)
  let texte = police(t.police_texte, s.texte)
  let etiquette(x) = text(size: 7.5pt, fill: accent, weight: "medium", if s.majuscules { upper(x) } else { x })
  let numero = if d.numero == none { "Brouillon" } else { d.numero }

  set document(title: d.titre + " " + numero, author: d.vendeur.nom, date: datetime(year: d.date.annee, month: d.date.mois, day: d.date.jour))
  set page(
    paper: "a4",
    margin: s.marges,
    footer: context [
      #set text(size: 7.5pt, fill: gris, font: texte)
      #d.vendeur.nom · #d.titre #numero #h(1fr) Page #counter(page).display() / #counter(page).final().first()
    ],
  )
  set text(font: texte, size: s.taille, fill: encre, lang: "fr")
  show heading: set text(font: titres, weight: "semibold", fill: if s.entete == "bandeau" { white } else { encre })

  if "xml" in sys.inputs {
    pdf.attach(
      "factur-x.xml",
      bytes(sys.inputs.xml),
      relationship: "alternative",
      mime-type: "text/xml",
      description: "Factur-X",
    )
  }

  // En-tête.
  let logo = if "logo" in sys.inputs {
    image(sys.inputs.logo, height: 16mm, alt: "Logo " + d.vendeur.nom)
  } else {
    text(font: titres, weight: "semibold", size: 14pt, fill: if s.entete == "bandeau" { white } else { encre }, d.vendeur.nom)
  }
  let references = [
    #heading(level: 1, text(size: s.taille-titre, d.titre))
    N° #strong(numero) \
    Date : #d.date_emission
    #if d.date_validite != none [\ Valable jusqu'au : #d.date_validite]
    #if d.date_echeance != none [\ Échéance : #d.date_echeance]
  ]
  let entete = if t.position_logo == "centre" or s.entete == "centre" {
    align(center, stack(spacing: 4mm, logo, references))
  } else if t.position_logo == "droite" {
    grid(columns: (1fr, auto), align: (left + horizon, right + horizon), align(left, references), logo)
  } else {
    grid(columns: (1fr, auto), align: (left + horizon, right + horizon), logo, align(right, references))
  }
  if s.entete == "bandeau" {
    block(width: 100%, fill: accent, inset: 10pt, radius: s.rayon, {
      set text(fill: white)
      entete
    })
  } else {
    entete
    if s.entete == "filet" { line(length: 100%, stroke: 1.5pt + accent) }
  }

  v(6mm)

  let partie(titre, p) = {
    let corps = [
      #etiquette(titre) \
      #strong(p.nom) \
      #for l in p.lignes [#l \ ]
    ]
    if s.cadres == "trait" {
      block(width: 100%, inset: 8pt, radius: s.rayon, stroke: 0.5pt + accent, corps)
    } else if s.cadres == "fond" {
      block(width: 100%, inset: 8pt, radius: s.rayon, fill: accent.lighten(90%), corps)
    } else {
      block(width: 100%, inset: (y: 4pt), corps)
    }
  }
  grid(columns: (1fr, 1fr), gutter: 10mm, partie("Émetteur", d.vendeur), partie("Client", d.client))

  v(6mm)

  // Lignes : colonnes selon TVA (absente en franchise et exonération), prix TTC (particulier)
  // et réglages du thème (n° de ligne, unité, description). Quantité, prix, TVA et montant
  // ne sont jamais masqués.
  let col = t.colonnes
  let entetes = ()
  if col.numero_ligne { entetes.push([*N°*]) }
  entetes += ([*Désignation*], [*Qté*])
  if col.unite { entetes.push([*Unité*]) }
  entetes.push([*PU HT*])
  if d.prix_ttc { entetes.push([*PU TTC*]) }
  if d.avec_tva { entetes.push([*TVA*]) }
  entetes.push([*Montant HT*])
  if d.prix_ttc { entetes.push([*Montant TTC*]) }
  let n = entetes.len()
  let gauche = if col.numero_ligne { (1,) } else { (0,) }
  let col-unite = if col.unite { gauche.first() + 2 } else { -1 }

  let tableau(lignes) = {
    let cellules = ()
    let rang = 0
    for l in lignes {
      if l.genre == "section" {
        cellules.push(table.cell(colspan: n, inset: (top: 9pt, bottom: 4pt), text(weight: "bold", fill: accent, l.designation)))
      } else if l.genre == "texte" {
        cellules.push(table.cell(colspan: n, text(style: "italic", l.designation)))
      } else {
        rang += 1
        let desc = [#l.designation]
        if l.categorie != "" { desc = [#desc #text(size: 8pt, fill: gris)[(#l.categorie)]] }
        if col.description and l.description != "" { desc = [#desc \ #text(size: 8pt, fill: gris, l.description)] }
        if l.remise != "" { desc = [#desc \ #text(size: 8pt, fill: gris)[Remise #l.remise]] }
        if col.numero_ligne { cellules.push(str(rang)) }
        cellules.push(desc)
        // Unité toujours imprimée (décompte détaillé du devis) : à côté de la quantité si sa
        // colonne est masquée.
        cellules.push(if col.unite { l.quantite } else { l.quantite + " " + l.unite })
        if col.unite { cellules.push(l.unite) }
        cellules.push(l.prix_unitaire_ht)
        if d.prix_ttc { cellules.push(l.prix_unitaire_ttc) }
        if d.avec_tva { cellules.push(l.tva) }
        cellules.push(l.montant_ht)
        if d.prix_ttc { cellules.push(l.montant_ttc) }
      }
    }
    let largeurs = range(n).map(x => if x == gauche.first() { 1fr } else { auto })
    table(
      columns: largeurs,
      align: (x, y) => if x == gauche.first() or x == col-unite { left } else { right },
      fill: (x, y) => if y == 0 and s.tableau == "fond" { accent.lighten(85%) } else if y > 0 and s.tableau == "zebre" and calc.even(y) { luma(245) } else { none },
      stroke: (x, y) => if s.tableau == "grille" { 0.4pt + luma(170) } else if y == 0 { (bottom: 1pt + accent) } else { (bottom: 0.3pt + luma(210)) },
      inset: (x: 5pt, y: s.interligne),
      table.header(..entetes),
      ..cellules,
    )
  }

  tableau(d.lignes.filter(l => not l.optionnelle))

  v(3mm)

  // Totaux.
  let totaux = ()
  if d.remise_globale != none {
    totaux += ([Total des lignes HT], d.total_lignes_ht, [Remise], d.remise_globale)
  }
  if d.avec_tva {
    for x in d.par_taux { totaux += ([Base HT #x.libelle], x.base_ht, [TVA #x.libelle], x.tva) }
    totaux += ([Total HT], d.total_ht, [Total TVA], d.total_tva, [*Total TTC*], strong(d.total_ttc))
  } else {
    totaux += ([*Total*], strong(d.total_ttc))
  }
  align(right, table(
    columns: (auto, auto),
    align: (left, right),
    stroke: none,
    inset: (x: 6pt, y: 3.5pt),
    ..totaux,
  ))

  // Options du devis : hors total, sous-total à part.
  if d.options != none {
    v(4mm)
    etiquette(d.options.libelle)
    tableau(d.lignes.filter(l => l.optionnelle))
    align(right, table(
      columns: (auto, auto),
      align: (left, right),
      stroke: none,
      inset: (x: 6pt, y: 3.5pt),
      ..if d.avec_tva {
        ([Options HT], d.options.total_ht, [Options TTC], d.options.total_ttc)
      } else {
        ([Options], d.options.total_ttc)
      },
    ))
  }

  if d.conditions != none and d.conditions != "" {
    v(3mm)
    block(width: 100%)[
      #etiquette("Conditions") \
      #for l in d.conditions.split("\n") [#l \ ]
    ]
  }

  // Acceptation près des totaux, avant le bloc légal : la signature ne part pas seule en page 2.
  if d.acceptation != none {
    v(6mm)
    block(width: 100%, inset: 10pt, radius: s.rayon, stroke: 0.5pt + encre, breakable: false)[
      #etiquette("Acceptation du client") \
      Mention manuscrite « #d.acceptation », date et signature :
      #v(16mm)
    ]
  }

  v(4mm)
  pied-legal(d)

  if d.formulaire != none {
    pagebreak()
    block(width: 100%, inset: 12pt, stroke: (dash: "dashed", paint: encre, thickness: 0.6pt))[
      #let lignes = d.formulaire.split("\n")
      #heading(level: 2, lignes.first())
      #for l in lignes.slice(1) [#l \ #v(2mm)]
    ]
  }
}

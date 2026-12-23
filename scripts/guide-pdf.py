#!/usr/bin/env python3
"""Met le guide (docs/GUIDE.md ou docs/GUIDE.en.md) en page HTML, pour
l'imprimer en PDF (scripts/guide-pdf.sh s'en charge avec Chrome).

Ne connaît que le markdown du guide : titres, paragraphes, listes, tableaux,
blocs de code, images, liens, `code`, **gras**, *italique*. Les images SVG
sont recopiées dans la page : le fichier HTML se suffit à lui-même.

Usage : scripts/guide-pdf.py <guide.md> <page.html>
"""
import html
import os
import re
import sys
import unicodedata

STYLE = """
@page { size: A4; margin: 14mm 13mm 16mm 13mm; }
body { font-family: "DejaVu Sans", "Noto Sans", sans-serif; font-size: 10pt;
       line-height: 1.45; color: #1d1d1f; }
h1 { font-size: 22pt; margin: 0 0 4pt; color: #0b3d6b; }
h2 { font-size: 14pt; color: #0b3d6b; border-bottom: 1.5pt solid #0b3d6b;
     padding-bottom: 2pt; margin-top: 18pt; break-after: avoid; }
h2.saut { break-before: page; margin-top: 0; }
p, li { orphans: 3; widows: 3; }
code { font-family: "DejaVu Sans Mono", monospace; font-size: 8.8pt;
       background: #eef1f4; padding: 0 2pt; border-radius: 2pt; }
pre { background: #1e1e1e; color: #d4d4d4; padding: 7pt 9pt; border-radius: 4pt;
      font-size: 7.6pt; line-height: 1.35; white-space: pre-wrap; word-break: break-word; }
pre code { background: none; color: inherit; padding: 0; font-size: inherit; }
table { border-collapse: collapse; margin: 6pt 0; break-inside: avoid; }
th, td { border: 0.6pt solid #b8c2cc; padding: 2.5pt 6pt; vertical-align: top; text-align: left; }
th { background: #e4ebf2; }
figure { margin: 8pt 0 10pt; break-inside: avoid; text-align: center; }
figure svg { width: 100%; height: auto; }
figcaption { font-size: 8.5pt; color: #555; margin-top: 2pt; }
a { color: #0b5cad; text-decoration: none; }
em { color: #444; }
"""


def ancre(titre):
    """L'ancre que GitHub donne à un titre (pour garder les liens du sommaire)."""
    t = re.sub(r"[`*]", "", titre).strip().lower()
    t = "".join(c for c in t if c in " -_" or unicodedata.category(c)[0] in "LN")
    return t.replace(" ", "-")


def en_ligne(texte, dossier):
    # Les `code` d'abord mis de côté : ni gras ni lien à l'intérieur.
    codes = []

    def garder(m):
        codes.append(f"<code>{html.escape(m.group(1))}</code>")
        return f"\x00{len(codes) - 1}\x00"

    m = html.escape(re.sub(r"`([^`]+)`", garder, texte), quote=False)
    m = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", m)
    m = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", m)

    def lien(l):
        cible = l.group(2)
        if not cible.startswith(("#", "http")):
            # Un fichier du dépôt : son adresse sur GitHub.
            chemin = os.path.normpath(os.path.join("docs", cible))
            cible = f"https://github.com/Corasec/j-disk-doctor/blob/main/{chemin}"
        return f'<a href="{html.escape(cible)}">{l.group(1)}</a>'

    m = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", lien, m)
    return re.sub(r"\x00(\d+)\x00", lambda c: codes[int(c.group(1))], m)


def image(legende, chemin, dossier):
    with open(os.path.join(dossier, chemin), encoding="utf-8") as f:
        svg = f.read()
    svg = re.sub(r'(<svg[^>]*?) width="\d+" height="\d+"', r"\1", svg, count=1)
    return f"<figure>{svg}<figcaption>{html.escape(legende)}</figcaption></figure>"


def convertir(md, dossier):
    lignes = md.split("\n")
    sortie, i, n_h2 = [], 0, 0
    while i < len(lignes):
        l = lignes[i]
        if l.startswith("```"):
            bloc = []
            i += 1
            while not lignes[i].startswith("```"):
                bloc.append(lignes[i])
                i += 1
            sortie.append(f"<pre><code>{html.escape(chr(10).join(bloc))}</code></pre>")
        elif m := re.match(r"(#{1,3}) (.*)", l):
            niveau, titre = len(m.group(1)), m.group(2)
            classe = ""
            if niveau == 2:
                n_h2 += 1
                # Titre et sommaire seuls sur la première page ; la suite
                # s'enchaîne (une image n'est jamais coupée en deux).
                if n_h2 == 2:
                    classe = ' class="saut"'
            sortie.append(f'<h{niveau} id="{ancre(titre)}"{classe}>{en_ligne(titre, dossier)}</h{niveau}>')
        elif m := re.match(r"!\[([^\]]*)\]\(([^)]+)\)$", l):
            sortie.append(image(m.group(1), m.group(2), dossier))
        elif l.startswith("|"):
            rangs = []
            while i < len(lignes) and lignes[i].startswith("|"):
                rangs.append([c.strip() for c in lignes[i].strip("|").split("|")])
                i += 1
            i -= 1
            t = ["<table>", "<tr>" + "".join(f"<th>{en_ligne(c, dossier)}</th>" for c in rangs[0]) + "</tr>"]
            for r in rangs[2:]:
                t.append("<tr>" + "".join(f"<td>{en_ligne(c, dossier)}</td>" for c in r) + "</tr>")
            sortie.append("\n".join(t + ["</table>"]))
        elif re.match(r"(\d+\.|-) ", l):
            ordonnee = l[0].isdigit()
            elements = []
            while i < len(lignes) and re.match(r"(\d+\.|-) ", lignes[i]):
                elements.append(re.sub(r"^(\d+\.|-) ", "", lignes[i]))
                i += 1
            i -= 1
            balise = "ol" if ordonnee else "ul"
            sortie.append(f"<{balise}>" + "".join(f"<li>{en_ligne(e, dossier)}</li>" for e in elements) + f"</{balise}>")
        elif l.strip():
            par = [l]
            while i + 1 < len(lignes) and lignes[i + 1].strip() and not re.match(r"(#|```|!\[|\||-|\d+\.)", lignes[i + 1]):
                i += 1
                par.append(lignes[i])
            sortie.append(f"<p>{en_ligne(' '.join(par), dossier)}</p>")
        i += 1
    return "\n".join(sortie)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    source = sys.argv[1]
    with open(source, encoding="utf-8") as f:
        md = f.read()
    langue = "en" if source.endswith(".en.md") else "fr"
    titre = re.search(r"^# (.*)$", md, re.M).group(1)
    corps = convertir(md, os.path.dirname(os.path.abspath(source)))
    page = (f'<!DOCTYPE html>\n<html lang="{langue}"><head><meta charset="utf-8">'
            f"<title>{html.escape(titre)}</title><style>{STYLE}</style></head>"
            f"<body>\n{corps}\n</body></html>\n")
    with open(sys.argv[2], "w", encoding="utf-8") as f:
        f.write(page)


if __name__ == "__main__":
    main()

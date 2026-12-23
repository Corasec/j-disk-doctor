#!/usr/bin/env python3
"""Transforme un écran de terminal (sortie de `tmux capture-pane -e -p`,
avec ses séquences de couleur ANSI) en image SVG, pour le guide.

Chaque caractère a sa colonne : la grille reste juste quelle que soit la
police à chasse fixe du lecteur. Couleurs reconnues : les 16 de base, les
256 et les couleurs 24 bits ; gras, italique, souligné, inverse, atténué.

Usage : scripts/ansi-vers-svg.py <écran.ansi> <image.svg> [colonnes lignes]
"""
import html
import re
import sys

FOND, TEXTE = "#1e1e1e", "#d4d4d4"
BASE = [  # 16 couleurs, proches de celles des terminaux courants
    "#000000", "#cd3131", "#0dbc79", "#e5e510", "#2472c8", "#bc3fbc", "#11a8cd", "#e5e5e5",
    "#666666", "#f14c4c", "#23d18b", "#f5f543", "#3b8eea", "#d670d6", "#29b8db", "#ffffff",
]


def couleur_256(n):
    if n < 16:
        return BASE[n]
    if n < 232:
        n -= 16
        niveaux = [0, 95, 135, 175, 215, 255]
        r, g, b = niveaux[n // 36], niveaux[(n // 6) % 6], niveaux[n % 6]
        return f"#{r:02x}{g:02x}{b:02x}"
    v = 8 + (n - 232) * 10
    return f"#{v:02x}{v:02x}{v:02x}"


class Style:
    def __init__(self):
        self.av, self.ar = None, None
        self.gras = self.ital = self.soul = self.inv = self.att = False

    def copie(self):
        s = Style()
        s.__dict__.update(self.__dict__)
        return s

    def cle(self):
        return tuple(self.__dict__.values())


def appliquer(style, params):
    p = [int(x) if x else 0 for x in params.split(";")] if params else [0]
    i = 0
    while i < len(p):
        c = p[i]
        if c == 0:
            style.__init__()
        elif c == 1:
            style.gras = True
        elif c == 2:
            style.att = True
        elif c == 3:
            style.ital = True
        elif c == 4:
            style.soul = True
        elif c == 7:
            style.inv = True
        elif c == 22:
            style.gras = style.att = False
        elif c == 23:
            style.ital = False
        elif c == 24:
            style.soul = False
        elif c == 27:
            style.inv = False
        elif 30 <= c <= 37:
            style.av = BASE[c - 30]
        elif 90 <= c <= 97:
            style.av = BASE[c - 90 + 8]
        elif c == 39:
            style.av = None
        elif 40 <= c <= 47:
            style.ar = BASE[c - 40]
        elif 100 <= c <= 107:
            style.ar = BASE[c - 100 + 8]
        elif c == 49:
            style.ar = None
        elif c in (38, 48) and i + 1 < len(p):
            if p[i + 1] == 5 and i + 2 < len(p):
                val = couleur_256(p[i + 2])
                i += 2
            elif p[i + 1] == 2 and i + 4 < len(p):
                val = f"#{p[i + 2]:02x}{p[i + 3]:02x}{p[i + 4]:02x}"
                i += 4
            else:
                val = None
            if c == 38:
                style.av = val
            else:
                style.ar = val
            i += 1
        i += 1


def lire(texte, colonnes, lignes):
    grille = [[(" ", Style())] * colonnes for _ in range(lignes)]
    for y, ligne in enumerate(texte.split("\n")[:lignes]):
        style, x = Style(), 0
        for morceau in re.split(r"(\x1b\[[0-9;]*[A-Za-z])", ligne):
            m = re.fullmatch(r"\x1b\[([0-9;]*)([A-Za-z])", morceau)
            if m:
                if m.group(2) == "m":
                    appliquer(style, m.group(1))
                continue
            for car in morceau:
                if x < colonnes:
                    grille[y][x] = (car, style.copie())
                x += 1
    return grille


def svg(grille, colonnes, lignes):
    cw, ch, marge = 8.4, 17.0, 12
    l, h = colonnes * cw + 2 * marge, lignes * ch + 2 * marge
    sortie = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{l:.0f}" height="{h:.0f}" '
        f'viewBox="0 0 {l:.0f} {h:.0f}" font-family="DejaVu Sans Mono, Menlo, Consolas, monospace" font-size="14">',
        f'<rect width="100%" height="100%" rx="6" fill="{FOND}"/>',
    ]
    for y, ligne in enumerate(grille):
        base = marge + y * ch
        x = 0
        while x < colonnes:  # fonds : par plages de même couleur
            car, st = ligne[x]
            ar = (st.av or TEXTE) if st.inv else st.ar
            debut = x
            while x < colonnes and ((ligne[x][1].av or TEXTE) if ligne[x][1].inv else ligne[x][1].ar) == ar:
                x += 1
            if ar:
                sortie.append(f'<rect x="{marge + debut * cw:.1f}" y="{base:.1f}" '
                              f'width="{(x - debut) * cw:.1f}" height="{ch:.1f}" fill="{ar}"/>')
        x = 0
        while x < colonnes:  # textes : par plages de même style
            st = ligne[x][1]
            debut, cle = x, st.cle()
            while x < colonnes and ligne[x][1].cle() == cle:
                x += 1
            texte = "".join(c for c, _ in ligne[debut:x])
            if not texte.strip():
                continue
            av = (st.ar or FOND) if st.inv else (st.av or TEXTE)
            attrs = f'fill="{av}"'
            if st.gras:
                attrs += ' font-weight="bold"'
            if st.ital:
                attrs += ' font-style="italic"'
            if st.soul:
                attrs += ' text-decoration="underline"'
            if st.att:
                attrs += ' opacity="0.6"'
            xs = " ".join(f"{marge + (debut + i) * cw:.1f}" for i in range(x - debut))
            sortie.append(f'<text x="{xs}" y="{base + ch * 0.76:.1f}" {attrs} '
                          f'xml:space="preserve">{html.escape(texte)}</text>')
    sortie.append("</svg>")
    return "\n".join(sortie) + "\n"


def main():
    if len(sys.argv) not in (3, 5):
        sys.exit(__doc__)
    colonnes, lignes = (int(sys.argv[3]), int(sys.argv[4])) if len(sys.argv) == 5 else (120, 32)
    with open(sys.argv[1], encoding="utf-8", errors="replace") as f:
        grille = lire(f.read().rstrip("\n"), colonnes, lignes)
    with open(sys.argv[2], "w", encoding="utf-8") as f:
        f.write(svg(grille, colonnes, lignes))


if __name__ == "__main__":
    main()

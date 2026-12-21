"""Dit si un binaire macOS (Mach-O 64 bits) est signé, sans Mac (D-114).

Affiche « ad hoc » (signature sans identité, celle que pose l'éditeur de
liens), « identité » (signature par un certificat) ou « aucune ». Échoue
(code 1) si le fichier n'est pas un Mach-O 64 bits lisible.

Format (documenté dans les sources publiques d'Apple : mach-o/loader.h,
cs_blobs.h) : après l'en-tête, des commandes de chargement ; celle de type
LC_CODE_SIGNATURE (0x1d) désigne un « SuperBlob » (en gros-boutiste) dont
le « CodeDirectory » porte le drapeau CS_ADHOC (0x2) pour une signature
ad hoc. Sur macOS, `codesign -dv <binaire>` donne la même réponse.

Usage : python3 -I scripts/signature-macos.py <binaire>
"""

import struct
import sys

MH_MAGIC_64 = 0xFEEDFACF
LC_CODE_SIGNATURE = 0x1D
CSMAGIC_EMBEDDED_SIGNATURE = 0xFADE0CC0
CSMAGIC_CODEDIRECTORY = 0xFADE0C02
CSSLOT_CODEDIRECTORY = 0
CS_ADHOC = 0x2


def signature(octets):
    magic, _, _, _, ncmds = struct.unpack_from("<IiiII", octets, 0)
    if magic != MH_MAGIC_64:
        raise ValueError("pas un Mach-O 64 bits")
    position = 32  # taille de l'en-tête mach_header_64
    for _ in range(ncmds):
        commande, taille = struct.unpack_from("<II", octets, position)
        if commande == LC_CODE_SIGNATURE:
            debut, longueur = struct.unpack_from("<II", octets, position + 8)
            blob = octets[debut : debut + longueur]
            magic, _, nombre = struct.unpack_from(">III", blob, 0)
            if magic != CSMAGIC_EMBEDDED_SIGNATURE:
                raise ValueError("signature illisible")
            for i in range(nombre):
                sorte, decalage = struct.unpack_from(">II", blob, 12 + 8 * i)
                if sorte == CSSLOT_CODEDIRECTORY:
                    magic, _, _, drapeaux = struct.unpack_from(">IIII", blob, decalage)
                    if magic != CSMAGIC_CODEDIRECTORY:
                        raise ValueError("répertoire de code illisible")
                    return "ad hoc" if drapeaux & CS_ADHOC else "identité"
            raise ValueError("signature sans répertoire de code")
        if taille < 8:
            raise ValueError("commande de chargement abîmée")
        position += taille
    return "aucune"


def main():
    if len(sys.argv) != 2:
        print("usage : signature-macos.py <binaire>", file=sys.stderr)
        return 2
    try:
        with open(sys.argv[1], "rb") as f:
            print(signature(f.read()))
    except (OSError, ValueError, struct.error) as e:
        print(f"{sys.argv[1]} : {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

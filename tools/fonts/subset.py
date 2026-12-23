"""Cut a Nerd Font down to the characters the game uses. Run by `nur font`.

Usage: subset.py <full font> <src/icons.rs> <output>
"""

import re
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

FAMILY = "MesloLGS bevy-ball"
LETTERS = [
    (0x20, 0x7E),  # ASCII
    (0xA0, 0x24F),  # accented Latin letters
    (0x370, 0x3FF),  # Greek
    (0x400, 0x4FF),  # Cyrillic
    (0x2010, 0x2026),  # dashes, quotes, ellipsis
]

source, icons, output = sys.argv[1:]
codes = {code for first, last in LETTERS for code in range(first, last + 1)}
codes |= {
    int(code, 16) for code in re.findall(r"\\u\{([0-9a-f]+)\}", Path(icons).read_text("utf-8"))
}

font = TTFont(source, recalcTimestamp=False)
options = subset.Options()
options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]  # copyright, names, version, licence
options.layout_features = []  # no ligatures
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=codes)
subsetter.subset(font)

for record in font["name"].names:
    if record.nameID in (1, 3, 4):
        record.string = FAMILY
    elif record.nameID == 6:  # no spaces allowed in this one
        record.string = FAMILY.replace(" ", "-")
font.save(output)

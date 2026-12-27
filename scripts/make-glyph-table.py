"""Writes Sources/WaraqCore/GlyphTable.swift: which letters each drawn shape in the bundled fonts stands for.
PDF import needs it because some programs store the wrong letters behind correct shapes. Needs: pip install fonttools"""
import base64, collections, os, struct, zlib
from fontTools.ttLib import TTFont
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
A1, A2, A3, B1, B2 = '\ue110', '\ue111', '\ue112', '\ue113', '\ue114'  # dots: one, two, three above; one, two below
JOIN = '\ue11f'  # a connecting stroke the font adds itself, not a letter
MARK = dict(ب=B1, ج=B1, ن=A1, ف=A1, خ=A1, ذ=A1, ز=A1, ض=A1, ظ=A1, غ=A1, ت=A2, ق=A2, ة=A2, ث=A3, ش=A3, ي=B2, ئ='\u0654', أ='\u0654', ؤ='\u0654', إ='\u0655', آ='\u0653', پ='\ue115', چ='\ue115', ڤ=A3)
BODY = dict(ب='ٮ', ت='ٮ', ث='ٮ', پ='ٮ', ن='ں', ي='ى', ئ='ى', ج='ح', خ='ح', چ='ح', ذ='د', ز='ر', ض='ص', ظ='ط', غ='ع', ف='ڡ', ڤ='ڡ', ق='ٯ', ة='ه', ش='س', أ='ا', إ='ا', آ='ا', ؤ='و')
COMMON = 'ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىيـ' + ''.join(map(chr, range(0x64b, 0x656))) + '\u0670' + '٠١٢٣٤٥٦٧٨٩،؛؟٪٫٬پچڤگٮٯڡں'
START = list(COMMON) + [chr(c) for c in range(33, 127)] + [chr(c) for c in range(0xa1, 0x180)] + list('–—‘’“”„•…‹›€')
RANK = {c: i for i, c in enumerate(COMMON)}

def fnv(ints):
    h = 0x811c9dc5
    for v in ints:
        for s in (0, 8): h = ((h ^ (v >> s & 255)) * 0x01000193) & 0xffffffff
    return h
def outline(f, g, depth=0):
    """Every point of the shape, following components. PDFImport.swift does exactly the same."""
    t = f['glyf'][g]; out = []
    if t.isComposite():
        for c in t.components:
            assert hasattr(c, 'x'), g
            out += [c.x, c.y] + outline(f, c.glyphName, depth + 1)
    elif t.numberOfContours > 0:
        for x, y in t.coordinates: out += [x, y]
        out += list(t.endPtsOfContours)
    return out

def letters(f):
    cmap = f.getBestCmap(); text = {}
    def give(g, s):
        old = text.get(g)
        if s and (old is None or (len(s), [RANK.get(c, 999) for c in s]) < (len(old), [RANK.get(c, 999) for c in old]) and not old_fixed.get(g)):
            text[g] = s; return True
        return False
    old_fixed = {}
    for c in reversed(START):
        g = cmap.get(ord(c))
        if g and f['glyf'][g].numberOfContours: text[g] = c
    for g in text: old_fixed[g] = True
    subs = []
    for l in f['GSUB'].table.LookupList.Lookup:
        for st in l.SubTable:
            if st.LookupType == 7: st = st.ExtSubTable
            if st.LookupType in (1, 2, 3, 4): subs.append(st)
    body = collections.defaultdict(set); changed = True
    while changed:
        changed = False
        for st in subs:
            if st.LookupType == 1:
                for a, b in st.mapping.items():
                    if a in text: changed |= give(b, text[a])
            elif st.LookupType == 3:
                for a, bs in st.alternates.items():
                    if a in text:
                        for b in bs: changed |= give(b, text[a])
            elif st.LookupType == 2:
                for a, bs in st.mapping.items():
                    s = text.get(a)
                    if s and len(bs) == 2 and bs[0] == a: changed |= give(bs[1], JOIN)
                    elif s in MARK and len(bs) == 2: changed |= give(bs[0], BODY[s]) | give(bs[1], MARK[s])
                    elif s and len(bs) == 1: changed |= give(bs[0], s)
            else:
                for a, ls in st.ligatures.items():
                    for l in ls:
                        p = [text.get(x) for x in [a] + l.Component]
                        if all(p): changed |= give(l.LigGlyph, ''.join(p))
    for g, s in text.items():
        if s == 'ـ' and g != cmap.get(0x640): text[g] = JOIN
    return text

table, clash = {}, []
for n in ['Amiri-Regular', 'Amiri-Bold', 'ReemKufi-Regular', 'ReemKufi-Bold', 'ArefRuqaa-Regular', 'ArefRuqaa-Bold']:
    f = TTFont(f'{ROOT}/Resources/Fonts/{n}.ttf'); t = letters(f)
    for g, s in t.items():
        o = outline(f, g)
        if not o: continue
        h = fnv(o)
        if table.get(h, s) != s: clash.append((n, g, s, table[h]))
        if h not in table or (len(s), [RANK.get(c, 999) for c in s]) < (len(table[h]), [RANK.get(c, 999) for c in table[h]]): table[h] = s
    print(n, len(t), 'of', len(f.getGlyphOrder()))
print('same shape, different letters:', len(clash), clash[:40])
by = collections.defaultdict(list)
for h, s in table.items(): by[s].append(h)
raw = b''
for s in sorted(by):
    u = s.encode(); hs = sorted(by[s]); raw += bytes([len(u)]) + u + struct.pack('<H', len(hs)) + b''.join(struct.pack('<I', h) for h in hs)
z = zlib.compress(raw, 9)[2:-4]
open(f'{ROOT}/Sources/WaraqCore/GlyphTable.swift', 'w').write(f'''/// Made by scripts/make-glyph-table.py from the bundled fonts. Shape hash to letters, deflated.
enum GlyphTable {{
    static let size = {len(raw)}
    static let data = "{base64.b64encode(z).decode()}"
}}
''')
print(len(table), 'shapes', len(by), 'texts', len(raw), len(z))

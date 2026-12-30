# Promail's icons from Phosphor's raw strokes (https://github.com/phosphor-icons/core, raw/regular).
#   python3 gen.py <folder of .svg> <icons_phosphor.rs>      (needs svgelements)
import math, os, sys
import xml.etree.ElementTree as ET
from svgelements import Path, Circle, Ellipse, Rect, Move, Close, Matrix, Line as L
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'map.py')).read())
S = 16.0 / 256.0

def shape_path(tag, a):
    g = lambda k, d=0: float(a.get(k, d))
    if tag == 'path': p = Path(a['d'])
    elif tag == 'circle': p = Path(Circle(g('cx'), g('cy'), g('r')))
    elif tag == 'ellipse': p = Path(Ellipse(g('cx'), g('cy'), g('rx'), g('ry')))
    elif tag == 'rect':
        rx = g('rx'); p = Path(Rect(g('x'), g('y'), g('width'), g('height'), rx, g('ry', rx)))
    elif tag == 'line': p = Path('M%s %s L%s %s' % (a['x1'], a['y1'], a['x2'], a['y2']))
    elif tag == 'polyline': p = Path('M' + a['points'])
    elif tag == 'polygon': p = Path('M' + a['points'] + 'Z')
    else: raise Exception(tag)
    if 'transform' in a: p = Path(p * Matrix(a['transform']))
    p.reify()
    return p

def flatten(path):
    out = []
    for sub in path.as_subpaths():
        pts = []; corners = []; closed = False
        for seg in Path(sub):
            if isinstance(seg, Move):
                pts = [seg.end]; corners = [seg.end]; continue
            if isinstance(seg, Close):
                closed = True
                if pts and abs(pts[-1] - pts[0]) < 1e-3: pts.pop()
                continue
            if isinstance(seg, L):
                pts.append(seg.end)
            else:
                n = max(2, min(24, int(math.ceil(seg.length(error=1e-2) * S / 0.6))))
                pts += [seg.point(i / n) for i in range(1, n + 1)]
            corners.append(seg.end)
        if len(pts) == 1: pts.append(pts[0])
        # An outline that ends where it began is closed, whatever it says.
        if not closed and len(pts) > 3 and abs(pts[-1] - pts[0]) < 0.05: closed = True; pts.pop()
        out.append(([(p.x * S, p.y * S) for p in pts], closed, [(c.x * S, c.y * S) for c in corners]))
    return out

def fl(v):
    s = ('%.2f' % v).rstrip('0')
    return s + '0' if s.endswith('.') else s
pts_rs = lambda v: ', '.join('(%s, %s)' % (fl(x), fl(y)) for x, y in v)

src, dst = sys.argv[1:3]
lines = ['//! Promail\'s icons: Phosphor, regular (https://phosphoricons.com, MIT licence, see',
         '//! LICENSE-PHOSPHOR.txt), flattened to lines on the 16-unit grid by promail/icons/gen.py.',
         '//! Generated: don\'t edit by hand.', '', 'use super::icons::Icon;', '',
         '/// A stroke: its points, whether it closes, and the points where it turns (drawn round).',
         'pub(super) type Stroke = (&\'static [(f32, f32)], bool, &\'static [(f32, f32)]);',
         '/// A filled dot: its centre and radius.', 'pub(super) type Dot = (f32, f32, f32);', '',
         '/// An icon\'s strokes and dots (Phosphor\'s name for it above each).',
         'pub(super) fn drawing(icon: Icon) -> (&\'static [Stroke], &\'static [Dot]) {', '    match icon {']
for icon, name in MAP.items():
    strokes = []; dots = []
    for e in ET.parse(os.path.join(src, name + '.svg')).getroot():
        tag = e.tag.split('}')[1]; a = e.attrib
        if tag == 'rect' and a.get('width') == '256': continue
        if a.get('fill') == 'none' or 'stroke' in a: strokes += flatten(shape_path(tag, a))
        elif tag == 'circle': dots.append(tuple(float(a[k]) * S for k in ('cx', 'cy', 'r')))
        else: raise Exception(name + ': filled ' + tag)
    body = ', '.join('(&[%s], %s, &[%s])' % (pts_rs(p), 'true' if c else 'false', pts_rs(k)) for p, c, k in strokes)
    dot = ', '.join('(%s, %s, %s)' % tuple(map(fl, d)) for d in dots)
    lines += ['        // %s' % name, '        Icon::%s => (&[%s], &[%s]),' % (icon, body, dot)]
lines += ['    }', '}', '']
open(dst, 'w').write('\n'.join(lines))
print('ok', len(MAP))

import json, math, sys
sys.path.insert(0, 'pylib')
from svgelements import Path, Circle, Ellipse, Rect, Line, Polyline, Move, Close, Line as L
exec(open('map.py').read())
nodes = json.load(open('package/icon-nodes.json'))
S = 16.0 / 24.0

def shape_path(tag, a):
    if tag == 'path': return Path(a['d'])
    if tag == 'circle': return Path(Circle(float(a['cx']), float(a['cy']), float(a['r'])))
    if tag == 'ellipse': return Path(Ellipse(float(a['cx']), float(a['cy']), float(a['rx']), float(a['ry'])))
    if tag == 'rect':
        rx = float(a.get('rx', 0)); ry = float(a.get('ry', rx))
        return Path(Rect(float(a.get('x', 0)), float(a.get('y', 0)), float(a['width']), float(a['height']), rx, ry))
    if tag == 'line': return Path('M%s %s L%s %s' % (a['x1'], a['y1'], a['x2'], a['y2']))
    if tag == 'polyline': return Path('M' + a['points'])
    raise Exception(tag)

def flatten(path):
    out = []
    for sub in path.as_subpaths():
        pts = []; corners = []; closed = False
        for seg in sub:
            if isinstance(seg, Move):
                pts = [seg.end]; corners = [seg.end]; continue
            if isinstance(seg, Close):
                closed = True
                if pts and abs(pts[-1] - pts[0]) < 1e-6: pts.pop()
                continue
            if isinstance(seg, L):
                pts.append(seg.end)
            else:
                ln = seg.length(error=1e-3)
                n = max(2, min(24, int(math.ceil(ln / 0.9))))
                for i in range(1, n + 1):
                    pts.append(seg.point(i / n))
            corners.append(seg.end)
        if len(pts) >= 2 or (len(pts) == 1):
            if len(pts) == 1: pts.append(pts[0])
            out.append(([(p.x * S, p.y * S) for p in pts], closed, [(c.x * S, c.y * S) for c in corners]))
    return out

f = lambda v: ('%.2f' % v).rstrip('0').rstrip('.') if '.' in '%.2f' % v else '%.2f' % v
def fl(v):
    s = '%.2f' % v
    s = s.rstrip('0')
    return s + '0' if s.endswith('.') else s

lines = ['//! Promail\'s icons: Lucide (https://lucide.dev, ISC licence, see LICENSE-LUCIDE.txt), flattened',
         '//! to lines on the 16-unit grid by promail/icons/gen.py. Generated: don\'t edit by hand.', '',
         'use super::icons::Icon;', '',
         '/// A stroke: its points, whether it closes, and the points where it turns (drawn round).',
         'pub(super) type Stroke = (&\'static [(f32, f32)], bool, &\'static [(f32, f32)]);', '',
         '/// Lucide\'s name for each icon, as the generator drew it.',
         'pub(super) fn strokes(icon: Icon) -> &\'static [Stroke] {', '    match icon {']
for icon, name in MAP.items():
    strokes = []
    for tag, a in nodes[name]:
        strokes += flatten(shape_path(tag, a))
    body = []
    for pts, closed, corners in strokes:
        body.append('(&[%s], %s, &[%s])' % (', '.join('(%s, %s)' % (fl(x), fl(y)) for x, y in pts), 'true' if closed else 'false',
                                            ', '.join('(%s, %s)' % (fl(x), fl(y)) for x, y in corners)))
    lines.append('        // %s' % name)
    lines.append('        Icon::%s => &[%s],' % (icon, ', '.join(body)))
lines += ['    }', '}', '']
open(sys.argv[1], 'w').write('\n'.join(lines))
print('ok', len(MAP))

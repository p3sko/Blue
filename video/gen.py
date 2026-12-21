"""Builds comp.jsx: the Blue trailer as an EffectCraft (After Effects-style) composition.
Times come from the voice-over's word timestamps (+1 s, the voice starts at 1 s). Motion is written as
dense keyframes sampled from easing curves, so it is smooth whatever interpolation the engine uses."""
import os, json, math

P = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/") + "/"
FPS, DUR = 30, 39.0
js = []

def out_expo(t): return 1 if t >= 1 else 1 - 2 ** (-10 * t)
def in_cubic(t): return t ** 3
def in_out(t): return 3 * t * t - 2 * t ** 3
def lin(t): return t

def lerp(a, b, t):
    if isinstance(a, (list, tuple)): return [lerp(x, y, t) for x, y in zip(a, b)]
    return a + (b - a) * t

def anim(layer, prop, keys):
    """keys: [(time, value, easing into this key)]; the first key's easing is ignored."""
    pts = []
    for (t0, v0, _), (t1, v1, e) in zip(keys, keys[1:]):
        n = max(1, round((t1 - t0) * 15))
        for i in range(n):
            u = i / n
            pts.append((t0 + (t1 - t0) * u, lerp(v0, v1, e(u))))
    pts.append((keys[-1][0], keys[-1][1]))
    if len(keys) == 1: pts = [(keys[0][0], keys[0][1])]
    js.append(f"kf({layer}, {json.dumps(prop)}, {json.dumps([[round(t, 4), v] for t, v in pts])});")

n_layers = 0
def layer(item_expr, tin, tout, three_d=False, start=0.0, mblur=True):
    global n_layers
    n_layers += 1
    name = f"L{n_layers}"
    js.append(f"var {name} = lay({item_expr}, {tin}, {tout}, {str(three_d).lower()}, {start}, {str(mblur).lower()});")
    return name

def text(s, tin, tout, size, color=(1, 1, 1), font="Bahnschrift-BoldCondensed", tracking=40, three_d=False, glow=False, stroke=False):
    global n_layers
    n_layers += 1
    name = f"L{n_layers}"
    js.append(f"var {name} = txt({json.dumps(s)}, {tin}, {tout}, {size}, {json.dumps(list(color))}, {json.dumps(font)}, {tracking}, {str(three_d).lower()}, {str(glow).lower()}, {str(stroke).lower()});")
    return name

def flash(t, peak=70, color=(0.75, 0.88, 1.0)):
    n = layer(f"solid({json.dumps(list(color))}, 'flash')", t - 0.02, t + 0.3)
    anim(n, "Opacity", [(t - 0.02, 0, lin), (t + 0.03, peak, lin), (t + 0.3, 0, lin)])

BLUE = (0.36, 0.62, 0.98)
ICE = (0.53, 0.84, 1.0)

def pop_in(n, t, pos, z0=500, scale=100, dur=0.6):
    anim(n, "Position", [(t, [pos[0], pos[1], z0], lin), (t + dur, [pos[0], pos[1], 0], out_expo)])
    anim(n, "Opacity", [(t, 0, lin), (t + 0.18, 100, lin)])

def pop_out(n, t, dur=0.2):
    anim(n, "Opacity", [(t - dur, 100, lin), (t, 0, in_cubic)])

# ---------- background, the whole film ----------
bg = layer("solid([0.024, 0.031, 0.05], 'bg')", 0, DUR, mblur=False)
glow = layer("imp('assets/glow.png')", 0, DUR, mblur=False)
anim(glow, "Scale", [(0, [210, 210], lin), (DUR, [260, 260], lin)])
anim(glow, "Position", [(0, [700, 420], lin), (DUR / 2, [1250, 560], in_out), (DUR, [800, 520], in_out)])
anim(glow, "Opacity", [(0, 0, lin), (1.2, 75, lin)])
grid = layer("imp('assets/grid.png')", 0, DUR, three_d=True, mblur=False)
js.append(f"{grid}.property('Transform').property('X Rotation').setValue(80);")
anim(grid, "Scale", [(0, [150, 150, 150], lin)])
anim(grid, "Position", [(0, [960, 980, 900], lin), (DUR, [960, 980, -300], lin)])
anim(grid, "Opacity", [(0, 0, lin), (1.5, 60, lin)])

# ---------- A: hook, then the 3D logo lands on "Blue." (3.8 s, the music drop) ----------
t1 = text("CHAQUE PARTIE SE GAGNE", 1.1, 3.75, 120, three_d=True, tracking=60)
pop_in(t1, 1.1, (960, 500), z0=700, dur=0.9)
anim(t1, "Scale", [(1.1, [100, 100, 100], lin), (3.75, [108, 108, 108], lin)])
pop_out(t1, 3.75)
t2 = text("AVANT LE PREMIER SBIRE", 1.95, 3.75, 120, color=BLUE, three_d=True, tracking=60, glow=True)
pop_in(t2, 1.95, (960, 640), z0=700, dur=0.9)
pop_out(t2, 3.75)
logo = layer("seq('logo/logo_0001.png')", 2.8, 6.0, start=2.8, mblur=False)
anim(logo, "Position", [(2.8, [960, 470], lin)])
anim(logo, "Scale", [(2.8, [78, 78], lin)])
logo_hold = layer("imp('logo/logo_0096.png')", 5.99, 6.4, mblur=False)
anim(logo_hold, "Position", [(5.99, [960, 470], lin)])
anim(logo_hold, "Scale", [(5.99, [78, 78], lin), (6.4, [60, 60], in_cubic)])
anim(logo_hold, "Opacity", [(6.15, 100, lin), (6.4, 0, in_cubic)])
flash(3.8, 85)
blue = text("BLUE", 3.82, 6.35, 170, tracking=420, three_d=True, glow=True)
anim(blue, "Position", [(3.82, [960, 900, -200], lin), (4.4, [960, 880, 0], out_expo)])
anim(blue, "Opacity", [(3.82, 0, lin), (3.95, 100, lin), (6.15, 100, lin), (6.35, 0, in_cubic)])
sub = text("TON COMPAGNON LEAGUE OF LEGENDS", 4.5, 6.35, 46, color=ICE, tracking=320, font="Bahnschrift-SemiBold")
anim(sub, "Position", [(4.5, [960, 960], lin)])
anim(sub, "Opacity", [(4.5, 0, lin), (4.9, 100, out_expo), (6.15, 100, lin), (6.35, 0, in_cubic)])

# ---------- B: champion select (6.3 - 13.1) ----------
sel = layer("imp('assets/1-select.png')", 6.25, 13.2, three_d=True)
anim(sel, "Scale", [(6.25, [64, 64, 64], lin)])
anim(sel, "Position", [(6.25, [1120, 560, 1600], lin), (7.0, [1120, 560, 0], out_expo), (12.9, [1080, 540, -120], lin), (13.2, [700, 540, -900], in_cubic)])
anim(sel, "Y Rotation", [(6.25, 55, lin), (7.0, 22, out_expo), (12.9, 14, lin), (13.2, -40, in_cubic)])
anim(sel, "X Rotation", [(6.25, 10, lin), (12.9, 4, lin)])
anim(sel, "Opacity", [(6.25, 0, lin), (6.5, 100, lin), (13.0, 100, lin), (13.2, 0, lin)])
flash(6.3, 45)
title_b = text("EN SÉLECTION", 6.45, 13.0, 64, color=ICE, tracking=260, font="Bahnschrift-SemiBold")
anim(title_b, "Position", [(6.45, [120, 150], lin)])
js.append(f"{title_b}.property('Source Text').value; setJust({title_b}, 'left');")
anim(title_b, "Opacity", [(6.45, 0, lin), (6.8, 100, lin), (12.8, 100, lin), (13.0, 0, lin)])
for i, (word, t) in enumerate([("RUNES", 8.0), ("SORTS", 8.68), ("BUILD", 9.32)]):
    w = text(word, t, 12.9, 110, three_d=True, glow=True, stroke=True, tracking=80)
    pop_in(w, t, (330, 430 + i * 150), z0=-600, dur=0.45)
    js.append(f"setJust({w}, 'left');")
    pop_out(w, 12.95)
role = text("POUR TON RÔLE ET TON RANG", 10.16, 12.9, 58, color=ICE, tracking=200, font="Bahnschrift-SemiBold", stroke=True)
anim(role, "Position", [(10.16, [960, 960], lin)])
anim(role, "Opacity", [(10.16, 0, lin), (10.4, 100, lin), (11.3, 100, lin), (11.45, 0, lin)])
clic = text("UN CLIC  →  IMPORTÉ", 11.45, 12.95, 120, color=BLUE, three_d=True, glow=True, stroke=True, tracking=80)
anim(clic, "Position", [(11.45, [960, 990, -300], lin), (11.8, [960, 980, 0], out_expo)])
anim(clic, "Scale", [(11.45, [140, 140, 140], lin), (11.8, [100, 100, 100], out_expo)])
anim(clic, "Opacity", [(11.45, 0, lin), (11.55, 100, lin), (12.8, 100, lin), (12.95, 0, lin)])
flash(11.45, 30)

# ---------- C: in game (13.1 - 17.3) ----------
live = layer("imp('assets/2-live.png')", 13.05, 17.4, three_d=True)
anim(live, "Scale", [(13.05, [64, 64, 64], lin)])
anim(live, "Position", [(13.05, [1500, 560, 1400], lin), (13.7, [900, 560, 0], out_expo), (17.1, [860, 550, -150], lin), (17.4, [400, 520, -700], in_cubic)])
anim(live, "Y Rotation", [(13.05, -60, lin), (13.7, -16, out_expo), (17.1, -10, lin), (17.4, 30, in_cubic)])
anim(live, "X Rotation", [(13.05, 8, lin)])
anim(live, "Opacity", [(13.05, 0, lin), (13.25, 100, lin), (17.2, 100, lin), (17.4, 0, lin)])
flash(13.1, 45)
title_c = text("EN PARTIE", 13.2, 17.2, 64, color=ICE, tracking=260, font="Bahnschrift-SemiBold")
js.append(f"setJust({title_c}, 'left');")
anim(title_c, "Position", [(13.2, [120, 150], lin)])
anim(title_c, "Opacity", [(13.2, 0, lin), (13.5, 100, lin), (17.0, 100, lin), (17.2, 0, lin)])
disc = text("DISCRET", 13.4, 15.3, 150, three_d=True, glow=True, stroke=True, tracking=200)
pop_in(disc, 13.4, (960, 600), z0=-500, dur=0.5)
pop_out(disc, 15.3)
notes = layer("imp('assets/9-notices.png')", 15.35, 17.35, three_d=True)
anim(notes, "Scale", [(15.35, [95, 95, 95], lin)])
anim(notes, "Position", [(15.35, [2300, 560, -300], lin), (15.85, [1460, 560, -300], out_expo), (17.1, [1440, 560, -340], lin), (17.35, [2400, 560, -300], in_cubic)])
anim(notes, "Y Rotation", [(15.35, -45, lin), (15.85, -18, out_expo)])
for word, t, y in [("OBJECTIFS", 15.44, 860), ("PICS DE PUISSANCE", 16.28, 960)]:
    w = text(word, t, 17.2, 72, color=BLUE, glow=True, stroke=True, tracking=120)
    js.append(f"setJust({w}, 'left');")
    anim(w, "Position", [(t, [-400, y], lin), (t + 0.4, [140, y], out_expo)])
    anim(w, "Opacity", [(t, 100, lin), (17.0, 100, lin), (17.2, 0, lin)])

# ---------- C2: what to buy (17.3 - 21.3) ----------
shop = layer("imp('assets/shop.png')", 17.3, 21.4, three_d=True)
anim(shop, "Scale", [(17.3, [130, 130, 130], lin)])
anim(shop, "Position", [(17.3, [960, 1400, 600], lin), (17.9, [960, 640, 0], out_expo), (21.1, [960, 620, -220], lin), (21.4, [960, -400, -200], in_cubic)])
anim(shop, "X Rotation", [(17.3, 50, lin), (17.9, 12, out_expo), (21.1, 6, lin)])
anim(shop, "Opacity", [(17.3, 0, lin), (17.45, 100, lin), (21.2, 100, lin), (21.4, 0, lin)])
flash(17.3, 45)
buy1 = text("QUOI ACHETER.", 17.4, 21.2, 130, three_d=True, glow=True, tracking=60)
pop_in(buy1, 17.4, (960, 240), z0=-400, dur=0.5)
buy2 = text("MAINTENANT.", 17.9, 21.2, 130, color=BLUE, three_d=True, glow=True, tracking=60)
pop_in(buy2, 17.9, (960, 370), z0=-400, dur=0.5)
adv = text("ADAPTÉ À L'ÉQUIPE ADVERSE", 18.72, 21.2, 56, color=ICE, tracking=260, font="Bahnschrift-SemiBold")
anim(adv, "Position", [(18.72, [960, 980], lin)])
anim(adv, "Opacity", [(18.72, 0, lin), (19.0, 100, lin), (21.0, 100, lin), (21.2, 0, lin)])
for n in (buy1, buy2): pop_out(n, 21.2)
streak = layer("imp('assets/streak.png')", 18.6, 19.6, mblur=False)
js.append(f"{streak}.property('Transform').property('Rotation').setValue(-18); try {{ {streak}.blendingMode = BlendingMode.ADD; }} catch(e) {{}}")
anim(streak, "Position", [(18.6, [-800, 700], lin), (19.6, [2700, 560], in_out)])

# ---------- D: after the game (21.3 - 25.5) ----------
prof = layer("imp('assets/profile.png')", 21.3, 25.6, three_d=True)
anim(prof, "Scale", [(21.3, [58, 58, 58], lin)])
anim(prof, "Position", [(21.3, [700, 520, 1600], lin), (21.9, [720, 500, 400], out_expo), (25.3, [740, 500, 300], lin), (25.6, [-300, 500, 300], in_cubic)])
anim(prof, "Y Rotation", [(21.3, 40, lin), (21.9, 24, out_expo)])
anim(prof, "Opacity", [(21.3, 0, lin), (21.5, 70, lin), (25.4, 70, lin), (25.6, 0, lin)])
flash(21.35, 45)
rec = layer("imp('assets/recap.png')", 21.5, 25.6, three_d=True)
anim(rec, "Scale", [(21.5, [70, 70, 70], lin)])
anim(rec, "Position", [(21.5, [1200, 1500, -100], lin), (22.1, [1180, 720, -250], out_expo), (25.3, [1180, 700, -300], lin), (25.6, [2600, 700, -300], in_cubic)])
anim(rec, "Y Rotation", [(21.5, -25, lin), (22.1, -12, out_expo)])
anim(rec, "Opacity", [(21.5, 0, lin), (21.7, 100, lin)])
for word, t, y in [("TA NOTE", 21.47, 200), ("TES AXES DE PROGRÈS", 22.16, 300), ("TA COURBE DE LP", 23.28, 400)]:
    w = text(word, t, 25.4, 84, color=(1, 1, 1) if word != "TA COURBE DE LP" else BLUE, glow=True, stroke=True, tracking=100)
    js.append(f"setJust({w}, 'left');")
    anim(w, "Position", [(t, [-700, y], lin), (t + 0.45, [120, y], out_expo)])
    anim(w, "Opacity", [(t, 100, lin), (25.25, 100, lin), (25.4, 0, lin)])

# ---------- E: tier lists, matchups, Arena (25.5 - 28.6) ----------
cards = [("assets/5-tiers.png", 25.6, "TIER LISTS"), ("assets/1-select.png", 26.44, "MATCHUPS"), ("assets/4b-champion-scrolled.png", 27.24, "ARENA")]
for i, (img, t, label) in enumerate(cards):
    c = layer(f"imp('{img}')", t - 0.05, 28.7, three_d=True)
    anim(c, "Scale", [(t, [52, 52, 52], lin)])
    keys = [(t - 0.05, [2700, 540, 200], lin), (t + 0.45, [960, 540, 0], out_expo)]
    nxt = [x[1] for x in cards[i + 1:]]
    pos = [960, 540, 0]
    for j, tn in enumerate(nxt):
        pos = [960 - 700 * (j + 1), 540, 500 * (j + 1)]
        keys.append((tn - 0.05, keys[-1][1], lin))
        keys.append((tn + 0.45, pos, out_expo))
    keys.append((28.45, keys[-1][1], lin))
    keys.append((28.7, [pos[0], pos[1] - 1400, pos[2]], in_cubic))
    anim(c, "Position", keys)
    anim(c, "Y Rotation", [(t - 0.05, -50, lin), (t + 0.45, 18, out_expo)])
    anim(c, "Opacity", [(t - 0.05, 0, lin), (t + 0.1, 100, lin)])
    lab = text(label, t, 28.45 if i == 2 else cards[i + 1][1], 150, color=BLUE if i == 2 else (1, 1, 1), three_d=True, glow=True, stroke=True, tracking=160)
    pop_in(lab, t, (960, 990), z0=-500, dur=0.4)
    flash(t, 30)
tout = text("TOUT EST LÀ.", 27.85, 28.6, 64, color=ICE, tracking=300, font="Bahnschrift-SemiBold")
anim(tout, "Position", [(27.85, [960, 150], lin)])
anim(tout, "Opacity", [(27.85, 0, lin), (28.0, 100, lin), (28.45, 100, lin), (28.6, 0, lin)])

# ---------- F: light, free, no ads, within Riot's rules (28.6 - 33.3) ----------
for word, t, t_end, col in [("LÉGER", 28.68, 29.38, (1, 1, 1)), ("GRATUIT", 29.4, 30.22, BLUE), ("SANS PUB", 30.24, 31.0, (1, 1, 1))]:
    w = text(word, t, t_end, 260, color=col, three_d=True, glow=True, tracking=120)
    anim(w, "Position", [(t, [960, 620, -700], lin), (t + 0.35, [960, 620, 0], out_expo)])
    anim(w, "Scale", [(t, [100, 100, 100], lin), (t_end, [112, 112, 112], lin)])
    anim(w, "Opacity", [(t, 0, lin), (t + 0.06, 100, lin), (t_end - 0.06, 100, lin), (t_end, 0, lin)])
    flash(t, 35)
spec = text("1,5 Mo  ·  moins de 1 % de CPU  ·  5 Mo de mémoire", 28.75, 29.38, 44, color=ICE, tracking=160, font="Bahnschrift-SemiBold")
anim(spec, "Position", [(28.75, [960, 760], lin)])
anim(spec, "Opacity", [(28.75, 0, lin), (28.9, 100, lin), (29.3, 100, lin), (29.38, 0, lin)])
r1 = text("100 %", 31.04, 33.3, 230, color=BLUE, three_d=True, glow=True, tracking=80)
pop_in(r1, 31.04, (960, 520), z0=-700, dur=0.45)
r2 = text("DANS LES RÈGLES DE RIOT", 31.5, 33.3, 96, three_d=True, glow=True, tracking=160)
pop_in(r2, 31.5, (960, 680), z0=-500, dur=0.45)
r3 = text("API officielles uniquement  ·  aucune lecture de la mémoire du jeu", 31.9, 33.3, 40, color=ICE, tracking=120, font="Bahnschrift-SemiBold")
anim(r3, "Position", [(31.9, [960, 790], lin)])
anim(r3, "Opacity", [(31.9, 0, lin), (32.2, 100, lin)])
for n in (r1, r2, r3): pop_out(n, 33.3)
flash(31.04, 45)

# ---------- G: end card (33.3 - 39) ----------
logo2 = layer("seq('logo/logo_0001.png')", 32.44, 35.64, start=32.44, mblur=False)
anim(logo2, "Position", [(32.44, [960, 440], lin)])
anim(logo2, "Scale", [(32.44, [74, 74], lin)])
logo2h = layer("imp('logo/logo_0096.png')", 35.63, DUR, mblur=False)
anim(logo2h, "Position", [(35.63, [960, 440], lin)])
anim(logo2h, "Scale", [(35.63, [74, 74], lin), (DUR, [70, 70], lin)])
flash(33.44, 85)
blue2 = text("BLUE", 33.46, DUR, 170, tracking=420, three_d=True, glow=True)
anim(blue2, "Position", [(33.46, [960, 860, -200], lin), (34.0, [960, 840, 0], out_expo)])
anim(blue2, "Opacity", [(33.46, 0, lin), (33.6, 100, lin)])
joue = text("JOUE MIEUX.", 34.04, DUR, 76, color=BLUE, tracking=360, glow=True)
anim(joue, "Position", [(34.04, [960, 940], lin)])
anim(joue, "Opacity", [(34.04, 0, lin), (34.35, 100, out_expo)])
url = text("Gratuit  ·  github.com/p3sko/Blue", 35.0, DUR, 38, color=(0.75, 0.82, 0.9), tracking=120, font="Bahnschrift-SemiBold")
anim(url, "Position", [(35.0, [960, 1010], lin)])
anim(url, "Opacity", [(35.0, 0, lin), (35.5, 100, lin)])
legal = text("Blue n'est pas approuvé par Riot Games. League of Legends est une marque de Riot Games, Inc.", 35.2, DUR, 22, color=(0.45, 0.5, 0.58), tracking=40, font="Bahnschrift")
anim(legal, "Position", [(35.2, [960, 1062], lin)])
anim(legal, "Opacity", [(35.2, 0, lin), (35.7, 100, lin)])

# Fades from and to black over everything.
fade = layer("solid([0, 0, 0], 'fade')", 0, DUR, mblur=False)
anim(fade, "Opacity", [(0, 100, lin), (0.5, 0, lin), (37.6, 0, lin), (DUR, 100, in_out)])

head = f"""
var P = "{P}";
var comp = app.project.items.addComp("Blue", 1920, 1080, 1, {DUR}, {FPS});
comp.motionBlur = true;
var cam = comp.layers.addCamera("cam", [960, 540]);
function imp(n) {{ return app.project.importFile(new ImportOptions(new File(P + n))); }}
function seq(n) {{ var io = new ImportOptions(new File(P + n)); io.sequence = true; return app.project.importFile(io); }}
var solids = 0;
function solid(c, n) {{ solids++; return {{ solid: c, name: n + solids }}; }}
function lay(item, tin, tout, threeD, start, mblur) {{
  var l;
  if (item.solid) {{ l = comp.layers.addSolid(item.solid, item.name, 1920, 1080, 1); }} else {{ l = comp.layers.add(item); }}
  l.startTime = start; l.inPoint = tin; l.outPoint = tout;
  if (threeD) l.threeDLayer = true;
  if (mblur) l.motionBlur = true;
  return l;
}}
function tr(l, name) {{ return name == "Opacity" ? l.property("Transform").property("Opacity") : l.property("Transform").property(name); }}
function kf(l, name, pts) {{ var p = tr(l, name); for (var i = 0; i < pts.length; i++) p.setValueAtTime(pts[i][0], pts[i][1]); }}
function txt(s, tin, tout, size, color, font, tracking, threeD, glow, stroke) {{
  var l = comp.layers.addText(s);
  var td = l.property("Source Text").value;
  td.font = font; td.fontSize = size; td.fillColor = color; td.tracking = tracking;
  td.justification = ParagraphJustification.CENTER_JUSTIFY;
  if (stroke) {{ try {{ td.applyStroke = true; td.strokeColor = [0.02, 0.03, 0.06]; td.strokeWidth = Math.max(4, size / 14); td.strokeOverFill = false; }} catch (e) {{}} }}
  l.property("Source Text").setValue(td);
  l.inPoint = tin; l.outPoint = tout;
  if (threeD) l.threeDLayer = true;
  l.motionBlur = true;
  if (glow) {{ try {{ var g = l.property("Effects").addProperty("ADBE Glo2"); try {{ g.property("Glow Radius").setValue(size / 3); g.property("Glow Intensity").setValue(0.6); g.property("Glow Threshold").setValue(55); }} catch (e) {{}} }} catch (e) {{}} }}
  return l;
}}
function setJust(l, j) {{ var td = l.property("Source Text").value; td.justification = j == "left" ? ParagraphJustification.LEFT_JUSTIFY : ParagraphJustification.CENTER_JUSTIFY; l.property("Source Text").setValue(td); }}
"""
tail = f"""
try {{ cam.moveToBeginning(); }} catch (e) {{}}
writeLn("layers " + comp.numLayers);
app.project.save(new File(P + "blue_trailer.ecproj"));
"""
open(P + "comp.jsx", "w", encoding="utf-8").write(head + "\n".join(js) + tail)
print("layers", n_layers, "lines", len(js))

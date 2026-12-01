"""Heartland: the menu battle of RA2 Mode (docs/menu-demo.md, "Heartland").

    python -m tools.menu_maps heartland src/map/bundled/vera-menu-heartland.map

A small temperate map made only from Red Alert 2's own tiles, structures and
units, so it plays in RA2 Mode (docs/ra2-mode.md), where Frontline's and
Invasion's Yuri's Revenge units do not exist: an Allied and a Soviet base
facing each other across farmland, armies already in contact, equal
reinforcement waves from off screen behind each base, and a still camera.
"""
from .common import MenuMap, WATCHER, wp_letter

# Tile indices are the same in temperat.ini (RA2) and temperatmd.ini.
CLEAR, ROUGH, SAND, PAVE = 0, 418, 493, 534

m = MenuMap(60, 50, 110, (2, 2, 56, 47), seed=20001024, base_tile=CLEAR)
rng, tiles, cell, blob = m.rng, m.tiles, m.cell, m.blob
building, unit, squad, occupied = m.building, m.unit, m.squad, m.occupied


def tree(x, y):
    m.tree(x, y, avoid=(PAVE,))


# ---------------------------------------------------------------- terrain
# Rough pasture over the field, and churned dirt where the armies meet.
for _ in range(30):
    x, y = rng.choice(list(tiles))
    blob(x, y, rng.uniform(2, 5), ROUGH)
for _ in range(12):
    x, y = cell(rng.randint(-14, 14), rng.randint(-12, 14))
    blob(x, y, rng.uniform(1.5, 3.5), SAND)
# A country road from base to base, and a farm square to the north.
for sx in range(-60, 61):
    for dy in (-1, 0, 1):
        c = cell(sx, 2 + dy + (sx // 16) % 2)
        if c in tiles:
            tiles[c] = PAVE
sq = cell(-2, -26)
blob(sq[0], sq[1], 2.8, PAVE, jitter=0.1)

# ---------------------------------------------------------------- objects
EAST, WEST = 32, 160  # facing screen right / left
A, S, N = 'Americans', 'Russians', 'Neutral'

# The armies' waves come from off screen behind each base (waypoints 9 and
# 10) and fly in from the edges, so each base needs no doors.
# Power: Allies 4 x 200 = 800 for 485 drawn; Soviets 4 x 150 = 600 for 485.

# Allied base (screen left).
for sy in (-16, -4, 8, 20):
    building(A, 'GAPOWR', -44, sy, (2, 2))
building(A, 'GAAIRC', -36, -24, (3, 2))
building(A, 'GAWEAP', -34, -8, (5, 3))
building(A, 'GAPILE', -31, 12, (3, 2))
for sx, sy in ((-22, -14), (-20, 0), (-20, 12), (-22, 22)):
    building(A, 'ATESLA', sx, sy, (1, 1))
for sx, sy in ((-17, -8), (-17, 6), (-17, 17)):
    building(A, 'GAPILL', sx, sy, (1, 1))
for sx, sy in ((-26, -18), (-26, 24)):
    building(A, 'NASAM', sx, sy, (1, 1))
# Soviet base (screen right).
for sy in (-16, -4, 8, 20):
    building(S, 'NAPOWR', 42, sy, (3, 2))
building(S, 'NARADR', 34, -24, (2, 2))
building(S, 'NAWEAP', 28, -8, (5, 3))
building(S, 'NAHAND', 30, 12, (2, 2))
for sx, sy in ((22, -14), (20, 0), (20, 12), (22, 22)):
    building(S, 'TESLA', sx, sy, (1, 1))
for sx, sy in ((17, -8), (17, 6), (17, 17)):
    building(S, 'NALASR', sx, sy, (1, 1))
for sx, sy in ((26, -18), (26, 24)):
    building(S, 'NAFLAK', sx, sy, (1, 1))
# A farm to the north of the road, and a hamlet to the south.
building(N, 'CABARN02', -6, -28, (2, 2))
building(N, 'CAHSE06', 2, -30, (2, 1))
building(N, 'CAWT01', 4, -24, (1, 1))
building(N, 'CAHSE01', -12, 24, (3, 2))
building(N, 'CAHSE04', 10, 26, (3, 2))

# The two armies, already in contact at the first frame, all hunting.
for i, sy in enumerate((-6, -2, 2, 6, 10, 14)):
    unit(A, 'MTNK', -9 - (i % 2) * 2, sy, EAST)
    unit(S, 'HTNK', 9 + (i % 2) * 2, sy, WEST)
for sy in (-2, 10):
    unit(A, 'FV', -13, sy, EAST)
    unit(S, 'HTK', 13, sy, WEST)
unit(A, 'MGTK', -15, 4, EAST)
unit(S, 'TTNK', 15, 4, WEST)
unit(A, 'SREF', -18, 2, EAST)
unit(S, 'APOC', 18, 2, WEST)
for sy in (-4, 0, 4, 8, 12):
    squad(A, ['E1', 'E1', 'E1', 'E1'], -6, sy, EAST)
    squad(S, ['E2', 'E2', 'SHK', 'E2'], 6, sy, WEST)

m.craters(18, (-12, 12), (-12, 14))

# Woods round the edges and hedgerows, kept off the bases and the field.
for _ in range(340):
    sx = rng.randint(-58, 58)
    sy = rng.randint(-46, 46)
    if abs(sx) < 50 and -34 < sy < 32:
        continue
    tree(*cell(sx, sy))
for _ in range(36):
    sx = rng.choice((-1, 1)) * rng.randint(8, 14)
    tree(*cell(sx, rng.choice((-1, 1)) * rng.randint(22, 32)))

# ---------------------------------------------------------------- waypoints
m.waypoints.update({
    0: cell(0, 2),       # camera home: the middle of the fight
    1: cell(-6, 2),      # Allied hold point
    2: cell(6, 2),       # Soviet hold point
    7: cell(-56, -20),   # Allied air arrives
    8: cell(56, -20),    # Soviet air arrives
    9: cell(-54, 2),     # Allied rear, off screen
    10: cell(54, 2),     # Soviet rear, off screen
    11: cell(-26, 2),    # the Allied base
    12: cell(26, 2),     # the Soviet base
})

# ---------------------------------------------------------------- scripting
m.task_forces.update({
    'TFAARM': ('Allied armour', [(5, 'MTNK'), (1, 'MGTK')]),
    'TFAINF': ('Allied infantry', [(8, 'E1'), (2, 'SNIPE')]),
    'TFAHVY': ('Allied heavy', [(3, 'SREF'), (2, 'TNKD'), (2, 'FV')]),
    'TFAAIR': ('Allied air', [(4, 'ORCA')]),
    'TFAEGL': ('Allied eagles', [(2, 'BEAG')]),
    'TFSARM': ('Soviet armour', [(5, 'HTNK'), (1, 'HTK')]),
    'TFSINF': ('Soviet infantry', [(8, 'E2'), (2, 'SHK'), (1, 'FLAKT')]),
    'TFSHVY': ('Soviet heavy', [(1, 'APOC'), (3, 'V3'), (1, 'TTNK')]),
    'TFSAIR': ('Soviet Kirovs', [(2, 'ZEP')]),
    # Each base's guard: it holds the base a while, then joins the hunt.
    'TFAGRD': ('Allied guard', [(3, 'MTNK'), (5, 'E1')]),
    'TFSGRD': ('Soviet guard', [(3, 'HTNK'), (4, 'E2'), (1, 'FLAKT')]),
})
m.scripts.update({
    # In from the rear to the field, then hunt (Attack, quarry 1: anything)
    # for as long as the team lives.
    'SCAHOLD': ('Allied hunt', [(3, 1), (0, 1), (6, 2)]),
    'SCSHOLD': ('Soviet hunt', [(3, 2), (0, 1), (6, 2)]),
    # A base's guard: to the base, guard it, then hunt like the rest.
    'SCAGRD': ('Allied guard', [(3, 11), (5, 60), (0, 1), (6, 3)]),
    'SCSGRD': ('Soviet guard', [(3, 12), (5, 60), (0, 1), (6, 3)]),
    # Aircraft go for anything near the field; Kirovs drift over it.
    'SCAAIR': ('Allied air strike', [(1, 2), (1, 2), (3, 7), (6, 1)]),
    'SCSAIR': ('Soviet airships', [(3, 1), (1, 1), (1, 1), (6, 2)]),
})
m.teams.update({
    'TMAARM': ('Allied armour', A, 'TFAARM', 'SCAHOLD', 9),
    'TMAINF': ('Allied infantry', A, 'TFAINF', 'SCAHOLD', 9),
    'TMAHVY': ('Allied heavy', A, 'TFAHVY', 'SCAHOLD', 9),
    'TMAAIR': ('Allied air', A, 'TFAAIR', 'SCAAIR', 7),
    'TMAEGL': ('Allied eagles', A, 'TFAEGL', 'SCAAIR', 7),
    'TMAGRD': ('Allied guard', A, 'TFAGRD', 'SCAGRD', 9),
    'TMSARM': ('Soviet armour', S, 'TFSARM', 'SCSHOLD', 10),
    'TMSINF': ('Soviet infantry', S, 'TFSINF', 'SCSHOLD', 10),
    'TMSHVY': ('Soviet heavy', S, 'TFSHVY', 'SCSHOLD', 10),
    'TMSAIR': ('Soviet Kirovs', S, 'TFSAIR', 'SCSAIR', 8),
    'TMSGRD': ('Soviet guard', S, 'TFSGRD', 'SCSGRD', 10),
})
# (id, house, name, game seconds, (team, waypoint) list); every one repeats.
WAVES = [
    ('TRAARM', A, 'Allied armour wave', 35, [('TMAARM', 9)]),
    ('TRAINF', A, 'Allied infantry wave', 35, [('TMAINF', 9)]),
    ('TRAHVY', A, 'Allied heavy wave', 70, [('TMAHVY', 9)]),
    ('TRAAIR', A, 'Allied air strike', 90, [('TMAAIR', 7)]),
    ('TRAEGL', A, 'Allied eagles', 130, [('TMAEGL', 7)]),
    ('TRAGRD', A, 'Allied base guard', 60, [('TMAGRD', 9)]),
    ('TRSARM', S, 'Soviet armour wave', 35, [('TMSARM', 10)]),
    ('TRSINF', S, 'Soviet infantry wave', 35, [('TMSINF', 10)]),
    ('TRSHVY', S, 'Soviet heavy wave', 70, [('TMSHVY', 10)]),
    ('TRSAIR', S, 'Soviet Kirovs', 110, [('TMSAIR', 8)]),
    ('TRSGRD', S, 'Soviet base guard', 60, [('TMSGRD', 10)]),
]

# ---------------------------------------------------------------- triggers
# Opening: reveal the battlefield and centre the view on the fight (Jump
# camera, action 112, to waypoint 0).
m.trigger('TRSTART', 'Reveal the battlefield', '13,0,0',
          ['16,0,0,0,0,0,0,A', '112,0,0,0,0,0,0,A'], tag='TGSTART')
for tid, house, name, secs, acts in WAVES:
    m.trigger(tid, name, f'13,0,{secs}',
              [f'80,1,{team},0,0,0,0,{wp_letter(wp)}' for team, wp in acts],
              house=house, repeat=2)
# The first waves come early, all at once, while the opening fight is on.
m.trigger('TRFIRST', 'First waves', '13,0,12',
          [f'80,1,{team},0,0,0,0,{wp_letter(wp)}'
           for team, wp in (('TMAARM', 9), ('TMSARM', 10), ('TMAGRD', 9), ('TMSGRD', 10))])
# The camera stays on the field (no tour, as Frontline's CAMERA_TOUR_ON off):
# a repeating trigger only eases it back there.
m.chain([('TRCAM1', 30, ['48,0,0,0,0,0,0,A'])], 'Camera')
# Start the battle afresh now and then (about ten minutes at the menu's
# speed): the menu demo reloads a lost mission.
m.trigger('TRRESET', 'Start again', '13,0,1200', ['68,0,0,0,0,0,0,A'])

HOUSES = [
    (WATCHER, WATCHER, 'Grey', WATCHER, 'yes'),
    (A, A, 'DarkBlue', 'Americans,Neutral', 'no'),
    (S, S, 'DarkRed', 'Russians,Neutral', 'no'),
    (N, N, 'Grey', 'Neutral,Americans,Russians', 'no'),
]
# A clear late afternoon.
LIGHTING = (('Ambient', 0.82), ('Red', 1.02), ('Green', 0.98), ('Blue', 0.92),
            ('Ground', 0.0), ('Level', 0.012), ('IonAmbient', 0.87), ('IonRed', 0.3),
            ('IonGreen', 0.4), ('IonBlue', 0.75), ('IonGround', 0.0), ('IonLevel', 0.0))

# The bases' production and power stand longer than retail's, so a
# breakthrough does not end the show (a map's rules sections override
# RULES.INI's).
TOUGHER = {kind: 4000 for kind in (
    'GAWEAP', 'GAPILE', 'GAPOWR', 'GAAIRC', 'NAWEAP', 'NAHAND', 'NAPOWR', 'NARADR')}


def write(path):
    return m.write(path, [
        '; VERA20k menu demo battle for RA2 Mode: Allies and Soviets across',
        '; farmland, made for the battle behind the menus (docs/menu-demo.md).',
        '; An original layout from retail Red Alert 2 tiles, objects and units.',
    ], 'Heartland', 'TEMPERATE', LIGHTING, HOUSES,
        rules=[(kind, [('Strength', str(value))]) for kind, value in TOUGHER.items()])

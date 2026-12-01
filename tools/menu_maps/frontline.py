"""Frontline: VERA's default menu battle (docs/menu-demo.md, "Frontline").

    python -m tools.menu_maps frontline src/map/bundled/vera-menu-frontline.map

A small temperate map: Allied, Soviet and Yuri outposts round a crossing,
armies already in contact, equal reinforcement waves out of each side's
factory and barracks, a camera tour and a day-night cycle.
"""
from .common import MenuMap, WATCHER, wp_letter

CLEAR, ROUGH, SAND, PAVE = 0, 418, 493, 534

m = MenuMap(60, 50, 110, (2, 2, 56, 47), seed=20261130, base_tile=CLEAR)
rng, tiles, cell, blob = m.rng, m.tiles, m.cell, m.blob
building, unit, squad, occupied, smudges = m.building, m.unit, m.squad, m.occupied, m.smudges


def tree(x, y):
    m.tree(x, y, avoid=(PAVE,))


# ---------------------------------------------------------------- terrain
# Rough grass scattered over the field.
for _ in range(28):
    x, y = rng.choice(list(tiles))
    blob(x, y, rng.uniform(2, 5), ROUGH)
# Churned dirt across no-man's land.
for _ in range(10):
    x, y = cell(rng.randint(-14, 14), rng.randint(-14, 14))
    blob(x, y, rng.uniform(1.5, 3.5), SAND)
# A paved road across the screen through the middle, and a small square.
for sx in range(-60, 61):
    for dy in (-1, 0, 1, 2):
        c = cell(sx, 6 + dy + (sx // 14) % 2)
        if c in tiles:
            tiles[c] = PAVE
sq = cell(4, -12)
blob(sq[0], sq[1], 3.2, PAVE, jitter=0.1)


# ---------------------------------------------------------------- objects
EAST, WEST, SOUTH = 32, 160, 96  # screen right / left / down
A, S, Y = 'Americans', 'Russians', 'YuriCountry'

# Each side's outpost: production buildings at the back, a defence line in
# front. `doors` notes where a building's new units appear: a vehicle by the
# war factory's door, infantry beside the barracks (Reinforcement walks an
# all-infantry team out of a building next to its waypoint).
doors = {}


def factory(house, kind, sx, sy, size, key):
    building(house, kind, sx, sy, size)
    x, y = cell(sx, sy)
    if kind.endswith('WEAP'):
        doors[key] = (x + size[0] // 2, y + size[1])  # the door, screen-down
    else:
        doors[key] = (x - 1, y + size[1] // 2)  # beside the barracks


# Each outpost sits 5 screen units nearer the crossing than before, with
# enough power plants that its defences fire:
# Allies 4 x 200 for 485; Soviets 4 x 150 for 485; Yuri 3 x 150 for 385.
AX, SX, YY = 5, -5, 5  # how far each outpost moved in

# Allied outpost (screen left).
for sy in (-14, -2, 10, 22):
    building(A, 'GAPOWR', -46 + AX, sy, (2, 2))
building(A, 'GAAIRC', -40 + AX, -24, (3, 2))
factory(A, 'GAWEAP', -38 + AX, -8, (5, 3), 'A_ARM')
factory(A, 'GAPILE', -35 + AX, 12, (3, 2), 'A_INF')
for sx, sy in ((-26, -14), (-24, 0), (-24, 14), (-26, 24)):
    building(A, 'ATESLA', sx + AX, sy, (1, 1))
for sx, sy in ((-21, -8), (-21, 6), (-21, 18)):
    building(A, 'GAPILL', sx + AX, sy, (1, 1))
for sx, sy in ((-30, -18), (-30, 22)):
    building(A, 'NASAM', sx + AX, sy, (1, 1))
# Soviet outpost (screen right).
for sy in (-14, -2, 10, 22):
    building(S, 'NAPOWR', 45 + SX, sy, (3, 2))
building(S, 'NARADR', 38 + SX, -24, (2, 2))
factory(S, 'NAWEAP', 32 + SX, -8, (5, 3), 'S_ARM')
factory(S, 'NAHAND', 34 + SX, 12, (2, 2), 'S_INF')
for sx, sy in ((26, -14), (24, 0), (24, 14), (26, 24)):
    building(S, 'TESLA', sx + SX, sy, (1, 1))
for sx, sy in ((21, -8), (21, 6), (21, 18)):
    building(S, 'NALASR', sx + SX, sy, (1, 1))
for sx, sy in ((30, -18), (30, 22)):
    building(S, 'NAFLAK', sx + SX, sy, (1, 1))
# Yuri outpost (screen top).
for sx in (-16, 0, 16):
    building(Y, 'YAPOWR', sx, -36 + YY, (2, 2))
factory(Y, 'YAWEAP', -8, -30 + YY, (5, 3), 'Y_ARM')
factory(Y, 'YABRCK', 10, -28 + YY, (2, 3), 'Y_INF')
for sx, sy in ((-12, -18), (0, -16), (12, -18)):
    building(Y, 'YAGGUN', sx, sy + YY, (1, 1))
for sx, sy in ((-6, -20), (6, -20)):
    building(Y, 'YAPSYT', sx, sy + YY, (1, 1))
# A village south of the crossing.
N = 'Neutral'
building(N, 'CAHSE01', -14, 22, (3, 2))
building(N, 'CAHSE04', 12, 24, (3, 2))
building(N, 'CABARN02', -4, 30, (2, 2))
building(N, 'CAHSE06', 4, 28, (2, 1))
building(N, 'CAWT01', 0, 20, (1, 1))

# The three armies, already in contact at the first frame.
for i, sy in enumerate((-4, 0, 4, 8, 12, 16)):
    unit(A, 'MTNK', -9 - (i % 2) * 2, sy, EAST)
    unit(S, 'HTNK', 9 + (i % 2) * 2, sy, WEST)
for sx in (-8, -4, 0, 4, 8):
    unit(Y, 'LTNK', sx, -10 if sx % 8 else -8, SOUTH)
for sy in (0, 10):
    unit(A, 'FV', -13, sy, EAST)
    unit(S, 'HTK', 13, sy, WEST)
unit(A, 'MGTK', -15, 4, EAST)
unit(S, 'TTNK', 15, 4, WEST)
unit(Y, 'YTNK', -4, -12, SOUTH)
unit(Y, 'YTNK', 4, -12, SOUTH)
unit(Y, 'TELE', 0, -14, SOUTH)
unit(A, 'SREF', -18, 6, EAST)
unit(S, 'APOC', 18, 6, WEST)
for sy in (0, 4, 8, 12):
    squad(A, ['E1', 'E1', 'E1', 'E1'], -6, sy, EAST)
    squad(S, ['E2', 'E2', 'SHK', 'SHK'], 6, sy, WEST)
for sx in (-6, -2, 2, 6):
    squad(Y, ['INIT', 'INIT', 'BRUTE', 'INIT'], sx, -4, SOUTH)

# Craters on the front line.
for _ in range(18):
    x, y = cell(rng.randint(-12, 12), rng.randint(-12, 16))
    if (x, y) not in occupied:
        smudges.append(f'{rng.choice(["CR1", "CR2", "CR3", "CR4", "CR5", "CR6"])},{x},{y},0')

# Woods round the edges, kept off the bases and the crossing.
for _ in range(320):
    sx = rng.randint(-58, 58)
    sy = rng.randint(-46, 46)
    if abs(sx) < 50 and -38 < sy < 34:
        continue
    tree(*cell(sx, sy))
for _ in range(40):
    sx = rng.choice((-1, 1)) * rng.randint(18, 40)
    tree(*cell(sx, rng.choice((-1, 1)) * rng.randint(26, 36)))

# ---------------------------------------------------------------- waypoints
m.waypoints.update({
    0: cell(0, 2),       # camera home: the middle of the fight
    1: cell(-6, 6),      # Allied hold point
    2: cell(6, 6),       # Soviet hold point
    3: doors['A_ARM'],   # Allied war factory
    4: doors['A_INF'],   # Allied barracks
    5: doors['S_ARM'],   # Soviet war factory
    6: doors['S_INF'],   # Soviet barracks
    7: cell(-56, -20),   # Allied air arrives
    8: cell(56, -20),    # Soviet air arrives
    9: cell(-54, 6),     # Allied rear, off screen
    10: cell(54, 6),     # Soviet rear, off screen
    11: cell(-26, 2),    # camera tour: the Allied base
    12: cell(26, 2),     # camera tour: the Soviet base
    13: cell(0, -20),    # camera tour: the Yuri base
    14: cell(0, 22),     # camera tour: the village
    15: cell(0, -4),     # Yuri hold point
    16: doors['Y_ARM'],  # Yuri war factory
    17: doors['Y_INF'],  # Yuri barracks
    18: cell(-20, -46),  # Yuri air arrives
    19: cell(0, -48),    # Yuri rear, off screen
})


# ---------------------------------------------------------------- scripting
task_forces = {
    'TFAARM': ('Allied armour', [(5, 'MTNK'), (1, 'MGTK')]),
    'TFAINF': ('Allied infantry', [(8, 'E1'), (2, 'GGI'), (1, 'SNIPE')]),
    'TFAHVY': ('Allied heavy', [(3, 'SREF'), (2, 'TNKD'), (2, 'FV')]),
    'TFAAIR': ('Allied air', [(4, 'ORCA')]),
    'TFAEGL': ('Allied eagles', [(2, 'BEAG')]),
    'TFSARM': ('Soviet armour', [(5, 'HTNK'), (1, 'HTK')]),
    'TFSINF': ('Soviet infantry', [(8, 'E2'), (2, 'SHK'), (1, 'FLAKT')]),
    'TFSHVY': ('Soviet heavy', [(1, 'APOC'), (3, 'V3'), (1, 'TTNK'), (1, 'DTRUCK')]),
    'TFSAIR': ('Soviet Kirovs', [(2, 'ZEP')]),
    'TFSCHP': ('Soviet choppers', [(2, 'SCHP')]),
    'TFYARM': ('Yuri armour', [(5, 'LTNK'), (1, 'YTNK')]),
    'TFYINF': ('Yuri infantry', [(8, 'INIT'), (3, 'BRUTE'), (1, 'YURI')]),
    'TFYHVY': ('Yuri heavy', [(2, 'TELE'), (2, 'YTNK'), (1, 'CAOS')]),
    'TFYAIR': ('Yuri discs', [(3, 'DISK')]),
    # Each base's guard: it holds the base a while, then joins the hunt.
    'TFAGRD': ('Allied guard', [(3, 'MTNK'), (4, 'E1'), (1, 'GGI')]),
    'TFSGRD': ('Soviet guard', [(3, 'HTNK'), (4, 'E2'), (1, 'FLAKT')]),
    'TFYGRD': ('Yuri guard', [(3, 'LTNK'), (4, 'INIT'), (1, 'BRUTE')]),
}
scripts = {
    # In from the rear to the crossing, then hunt (Attack, quarry 1:
    # anything) for as long as the team lives.
    'SCAHOLD': ('Allied hunt', [(3, 1), (0, 1), (6, 2)]),
    'SCSHOLD': ('Soviet hunt', [(3, 2), (0, 1), (6, 2)]),
    'SCYHOLD': ('Yuri hunt', [(3, 15), (0, 1), (6, 2)]),
    # A base's guard: to the base, guard it, then hunt like the rest.
    'SCAGRD': ('Allied guard', [(3, 11), (5, 60), (0, 1), (6, 3)]),
    'SCSGRD': ('Soviet guard', [(3, 12), (5, 60), (0, 1), (6, 3)]),
    'SCYGRD': ('Yuri guard', [(3, 13), (5, 60), (0, 1), (6, 3)]),
    # Aircraft, Kirovs and discs go for anything near the crossing.
    'SCAAIR': ('Allied air strike', [(1, 2), (1, 15), (3, 7), (6, 1)]),
    'SCSAIR': ('Soviet airships', [(3, 15), (1, 15), (1, 1), (6, 2)]),
    'SCYAIR': ('Yuri discs', [(3, 0), (5, 60), (3, 19), (31, 0)]),
}
teams = {
    'TMAARM': ('Allied armour', A, 'TFAARM', 'SCAHOLD', 9),
    'TMAINF': ('Allied infantry', A, 'TFAINF', 'SCAHOLD', 9),
    'TMAHVY': ('Allied heavy', A, 'TFAHVY', 'SCAHOLD', 9),
    'TMAAIR': ('Allied air', A, 'TFAAIR', 'SCAAIR', 7),
    'TMAEGL': ('Allied eagles', A, 'TFAEGL', 'SCAAIR', 7),
    'TMSARM': ('Soviet armour', S, 'TFSARM', 'SCSHOLD', 10),
    'TMSINF': ('Soviet infantry', S, 'TFSINF', 'SCSHOLD', 10),
    'TMSHVY': ('Soviet heavy', S, 'TFSHVY', 'SCSHOLD', 10),
    'TMSAIR': ('Soviet Kirovs', S, 'TFSAIR', 'SCSAIR', 8),
    'TMSCHP': ('Soviet choppers', S, 'TFSCHP', 'SCSHOLD', 8),
    'TMYARM': ('Yuri armour', Y, 'TFYARM', 'SCYHOLD', 19),
    'TMYINF': ('Yuri infantry', Y, 'TFYINF', 'SCYHOLD', 19),
    'TMYHVY': ('Yuri heavy', Y, 'TFYHVY', 'SCYHOLD', 19),
    'TMYAIR': ('Yuri discs', Y, 'TFYAIR', 'SCYAIR', 18),
    'TMAGRD': ('Allied guard', A, 'TFAGRD', 'SCAGRD', 9),
    'TMSGRD': ('Soviet guard', S, 'TFSGRD', 'SCSGRD', 10),
    'TMYGRD': ('Yuri guard', Y, 'TFYGRD', 'SCYGRD', 19),
}
# (id, house, name, seconds, actions); every one repeats.
waves = [
    ('TRAARM', A, 'Allied armour wave', 35, [('TMAARM', 9)]),
    ('TRAINF', A, 'Allied infantry wave', 35, [('TMAINF', 9)]),
    ('TRAHVY', A, 'Allied heavy wave', 70, [('TMAHVY', 9)]),
    ('TRAAIR', A, 'Allied air strike', 90, [('TMAAIR', 7)]),
    ('TRAEGL', A, 'Allied eagles', 130, [('TMAEGL', 7)]),
    ('TRSARM', S, 'Soviet armour wave', 35, [('TMSARM', 10)]),
    ('TRSINF', S, 'Soviet infantry wave', 35, [('TMSINF', 10)]),
    ('TRSHVY', S, 'Soviet heavy wave', 70, [('TMSHVY', 10)]),
    ('TRSAIR', S, 'Soviet Kirovs', 90, [('TMSAIR', 8)]),
    ('TRSCHP', S, 'Soviet choppers', 130, [('TMSCHP', 8)]),
    ('TRYARM', Y, 'Yuri armour wave', 35, [('TMYARM', 19)]),
    ('TRYINF', Y, 'Yuri infantry wave', 35, [('TMYINF', 19)]),
    ('TRYHVY', Y, 'Yuri heavy wave', 70, [('TMYHVY', 19)]),
    ('TRYAIR', Y, 'Yuri discs', 90, [('TMYAIR', 18)]),
    # A fresh guard for each base, a minute apart.
    ('TRAGRD', A, 'Allied base guard', 60, [('TMAGRD', 9)]),
    ('TRSGRD', S, 'Soviet base guard', 60, [('TMSGRD', 10)]),
    ('TRYGRD', Y, 'Yuri base guard', 60, [('TMYGRD', 19)]),
]
# A camera tour, a chain of triggers each enabled by the one before:
# (id, waypoint, game seconds before it pans, pan speed). FocusOn's rate 0
# is its slowest, about 20 seconds at the menu's game speed; 1 is twice
# as fast, for the sweeps from one base to another.
# Day and night, a chain of triggers like the camera's. Each phase sets the
# ambient light the game then fades to (action 73, AmbientChangeRate and
# Step), and steps the light's colour (actions 142 to 144) over a few
# triggers so the tint turns gradually: (name, game seconds the phase
# lasts, ambient %, red %, green %, blue %).
LIGHT_PHASES = [
    ('Day', 120, 80, 100, 97, 94),
    ('Dusk', 60, 58, 100, 84, 70),
    ('Night', 120, 38, 72, 84, 124),
    ('Dawn', 60, 58, 96, 90, 94),
]
LIGHT_STEPS = 4  # colour steps from one phase into the next
light_cycle = []  # (id, game seconds before it fires, ambient or None, rgb)
for i, (name, secs, *_rest) in enumerate(LIGHT_PHASES):
    _, _, amb, *rgb = LIGHT_PHASES[(i + 1) % len(LIGHT_PHASES)]
    _, _, _, *was = LIGHT_PHASES[i]
    for step in range(1, LIGHT_STEPS + 1):
        mix = [round(a + (b - a) * step / LIGHT_STEPS) for a, b in zip(was, rgb)]
        wait = secs if step == 1 else 8
        light_cycle.append((f'TRLT{i}{step}', wait, amb if step == 1 else None, mix))

# The tour is off for now (CAMERA_TOUR_ON): the camera only keeps easing
# back to the crossing.
CAMERA_TOUR_ON = False
camera_tour = [
    ('TRCAM1', 11, 40, 0),   # the Allied base at work
    ('TRCAM2', 13, 30, 1),   # sweep to the Yuri base
    ('TRCAM3', 0, 30, 0),    # down to the crossing
    ('TRCAM4', 12, 40, 0),   # the Soviet base
    ('TRCAM5', 14, 30, 1),   # sweep to the village
    ('TRCAM6', 0, 30, 0),    # back to the crossing
]

m.task_forces.update(task_forces)
m.scripts.update(scripts)
m.teams.update(teams)

# ---------------------------------------------------------------- triggers
# Opening: reveal the battlefield and centre the view on the fight, at the
# window's size as it is then (Jump camera, action 112, to waypoint 0).
m.trigger('TRSTART', 'Reveal the battlefield', '13,0,0',
          ['16,0,0,0,0,0,0,A', '112,0,0,0,0,0,0,A'], tag='TGSTART')
for tid, house, name, secs, acts in waves:
    m.trigger(tid, name, f'13,0,{secs}',
              [f'80,1,{team},0,0,0,0,{wp_letter(wp)}' for team, wp in acts],
              house=house, repeat=2)
# The first waves come early, all at once, while the opening fight is on.
m.trigger('TRFIRST', 'First waves', '13,0,12',
          [f'80,1,{team},0,0,0,0,{wp_letter(wp)}'
           for team, wp in (('TMAARM', 9), ('TMSARM', 10), ('TMYARM', 19),
                            ('TMAGRD', 9), ('TMSGRD', 10), ('TMYGRD', 19))])
m.chain([(tid, wait,
          ([f'73,0,{ambient},0,0,0,0,A'] if ambient is not None else [])
          + [f'{kind},0,{value},0,0,0,0,A' for kind, value in zip((142, 143, 144), rgb)])
         for tid, wait, ambient, rgb in light_cycle], 'Light')
if not CAMERA_TOUR_ON:
    camera_tour = [('TRCAM1', 0, 30, 0)]  # back to the crossing, again and again
m.chain([(tid, secs, [f'48,0,{speed},0,0,0,0,{wp_letter(wp)}'])
         for tid, wp, secs, speed in camera_tour], 'Camera tour')
# Start the battle afresh now and then (1200 game seconds, about ten
# minutes at the menu's game speed): the menu demo reloads a lost mission.
m.trigger('TRRESET', 'Start again', '13,0,1200', ['68,0,0,0,0,0,0,A'])

HOUSES = [
    (WATCHER, WATCHER, 'Grey', WATCHER, 'yes'),
    ('Americans', 'Americans', 'DarkBlue', 'Americans,Neutral', 'no'),
    ('Russians', 'Russians', 'DarkRed', 'Russians,Neutral', 'no'),
    ('YuriCountry', 'YuriCountry', 'Purple', 'YuriCountry,Neutral', 'no'),
    ('Neutral', 'Neutral', 'Grey', 'Neutral,Americans,Russians,YuriCountry', 'no'),
]
LIGHTING = (('Ambient', 0.80), ('Red', 1.00), ('Green', 0.97), ('Blue', 0.94),
            ('Ground', 0.0), ('Level', 0.012), ('IonAmbient', 0.87), ('IonRed', 0.3),
            ('IonGreen', 0.4), ('IonBlue', 0.75), ('IonGround', 0.0), ('IonLevel', 0.0))


# The bases' production and power stand longer than retail's, so a
# breakthrough does not end the show (a map's rules sections override
# RULESMD.INI's).
TOUGHER = {kind: 4000 for kind in (
    'GAWEAP', 'GAPILE', 'GAPOWR', 'GAAIRC', 'NAWEAP', 'NAHAND', 'NAPOWR', 'NARADR',
    'YAWEAP', 'YABRCK', 'YAPOWR')}


def write(path):
    return m.write(path, [
        '; VERA20k menu demo battle: two armies fighting over a crossing,',
        '; made for the battle behind the menus (docs/menu-demo.md).',
        "; An original layout from retail Yuri's Revenge tiles, objects and units.",
    ], 'Frontline', 'TEMPERATE', LIGHTING, HOUSES,
        rules=[(kind, [('Strength', str(value))]) for kind, value in TOUGHER.items()])

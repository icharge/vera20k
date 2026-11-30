"""Write src/map/bundled/vera-menu-frontline.map, VERA's menu battle.

    python tools/menu_frontline_map.py src/map/bundled/vera-menu-frontline.map

Frontline (docs/menu-demo.md) is a small temperate mission made only from
retail tiles, objects and units: an Allied and a Soviet outpost with a
contested crossing between them, armies already in contact, and repeating
triggers that send equal reinforcement waves to the crossing. Edit this
script and regenerate rather than editing the map. The terrain is flat base
LAT tiles (clear, rough, sand, pavement); the loader lays the transitions.
The packs are stored uncompressed (literal LZO1X and LCW runs), which every
reader takes; the file stays near 110 KB.

Layout coordinates are screen offsets from the camera row: sx = x - y (one
unit is 30 px across), sy = x + y - S0 (one unit is 15 px down).
"""
import base64
import math
import random
import struct
import sys

W, H = 60, 50
S0 = 110  # x + y of the centre row
LOCAL = (3, 5, 54, 40)

CLEAR, ROUGH, SAND, PAVE = 0, 418, 493, 534

rng = random.Random(20261130)


def cell(sx, sy):
    """Cell (x, y) nearest to screen offset (sx, sy) from the centre."""
    s = S0 + sy
    if (s + sx) % 2:
        s += 1
    return (s + sx) // 2, (s - sx) // 2


def in_map(x, y):
    return abs(x - y) <= W - 1 and W + 1 <= x + y <= W + 2 * H


# ---------------------------------------------------------------- terrain
tiles = {}
for x in range(1, W + H + 1):
    for y in range(1, W + H + 1):
        if in_map(x, y):
            tiles[(x, y)] = CLEAR


def blob(cx, cy, radius, tile, jitter=0.35):
    """A noisy round patch in cell space."""
    for (x, y) in list(tiles):
        d = math.hypot(x - cx, y - cy)
        r = radius * (1 + jitter * math.sin(3 * math.atan2(y - cy, x - cx) + cx))
        if d <= r:
            tiles[(x, y)] = tile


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


def cell_pack():
    out = bytearray()
    for (x, y), t in sorted(tiles.items(), key=lambda kv: (kv[0][1], kv[0][0])):
        out += struct.pack('<HHiBBB', x, y, t, 0, 0, 0)
    return bytes(out)


def lzo_literal(data):
    """An LZO1X stream that holds `data` as one literal run."""
    n = len(data)
    out = bytearray()
    if n <= 238:
        out.append(17 + n)
    elif n - 3 <= 15:
        out.append(n - 3)
    else:
        r = n - 18
        k = (r - 1) // 255
        out.append(0)
        out += bytes(k)
        out.append(r - 255 * k)
    out += data
    out += bytes([0x11, 0, 0])
    return bytes(out)


def lcw(data):
    """Format80: one fill command for a uniform block, else literal runs."""
    if len(set(data)) == 1:
        return bytes([0xFE]) + struct.pack('<H', len(data)) + data[:1] + bytes([0x80])
    out = bytearray()
    for i in range(0, len(data), 63):
        part = data[i:i + 63]
        out.append(0x80 | len(part))
        out += part
    out.append(0x80)
    return bytes(out)


def blocks(data, compress):
    out = bytearray()
    for i in range(0, len(data), 8192):
        part = data[i:i + 8192]
        c = compress(part)
        out += struct.pack('<HH', len(c), len(part)) + c
    return bytes(out)


def pack_section(name, raw):
    enc = base64.b64encode(raw).decode()
    lines = [f'[{name}]']
    for i in range(0, len(enc), 70):
        lines.append(f'{i // 70 + 1}={enc[i:i + 70]}')
    return '\n'.join(lines)


# ---------------------------------------------------------------- objects
occupied = set()


def free(cells):
    return all(c in tiles and c not in occupied for c in cells)


structures, units, infantry, terrain, smudges = [], [], [], {}, []


def building(house, kind, sx, sy, size, facing=0):
    x, y = cell(sx, sy)
    fw, fh = size
    cells = [(x + i, y + j) for i in range(fw) for j in range(fh)]
    if not free(cells):
        print('overlap', kind, sx, sy, file=sys.stderr)
    occupied.update(cells)
    structures.append(
        f'{house},{kind},256,{x},{y},{facing},None,0,0,1,0,0,None,None,None,0,0')


def unit(house, kind, sx, sy, facing, mission='Area Guard'):
    x, y = cell(sx, sy)
    while (x, y) in occupied:
        x += 1
    occupied.add((x, y))
    units.append(f'{house},{kind},256,{x},{y},{facing},{mission},None,0,-1,0,-1,0,0')


def squad(house, kinds, sx, sy, facing, mission='Area Guard'):
    x, y = cell(sx, sy)
    while (x, y) in occupied:
        x += 1
    occupied.add((x, y))
    for sub, kind in zip((1, 2, 3, 4), kinds):
        infantry.append(
            f'{house},{kind},256,{x},{y},{sub},{mission},{facing},None,0,-1,0,0,0')


def tree(x, y):
    if (x, y) in tiles and (x, y) not in occupied and tiles[(x, y)] != PAVE:
        occupied.add((x, y))
        terrain[y * 1000 + x] = 'TREE%02d' % rng.randint(1, 18)


EAST, WEST = 32, 160  # screen right / screen left

# Allied outpost (screen left).
A, S = 'Americans', 'Russians'
building(A, 'GAPOWR', -42, -14, (2, 2))
building(A, 'GAPOWR', -42, 18, (2, 2))
building(A, 'GAWEAP', -36, -4, (5, 3))
building(A, 'GAPILE', -34, 14, (3, 2))
building(A, 'NASAM', -28, -16, (1, 1))
building(A, 'ATESLA', -24, -6, (1, 1))
building(A, 'ATESLA', -24, 18, (1, 1))
building(A, 'GAPILL', -22, 2, (1, 1))
building(A, 'GAPILL', -22, 12, (1, 1))
# Soviet outpost (screen right).
building(S, 'NAPOWR', 40, -14, (3, 2))
building(S, 'NAPOWR', 40, 18, (3, 2))
building(S, 'NAWEAP', 32, -4, (5, 3))
building(S, 'NAHAND', 34, 14, (2, 2))
building(S, 'NAFLAK', 28, -16, (1, 1))
building(S, 'TESLA', 24, -6, (1, 1))
building(S, 'TESLA', 24, 18, (1, 1))
building(S, 'NALASR', 22, 2, (1, 1))
building(S, 'NALASR', 22, 12, (1, 1))
# A village caught between them.
N = 'Neutral'
building(N, 'CAHSE01', -6, -22, (3, 2))
building(N, 'CAHSE04', 8, -24, (3, 2))
building(N, 'CABARN02', 16, -18, (2, 2))
building(N, 'CAHSE06', -12, 22, (2, 1))
building(N, 'CAHSE05', 10, 24, (1, 2))
building(N, 'CAWT01', 2, 20, (1, 1))

# The armies, already in contact at the first frame.
for i, sy in enumerate((-10, -6, -2, 2, 6, 10, 14, 18)):
    unit(A, 'MTNK', -9 - (i % 2) * 2, sy, EAST)
    unit(S, 'HTNK', 9 + (i % 2) * 2, sy, WEST)
for sy in (-8, 0, 8, 16):
    unit(A, 'FV', -13, sy, EAST)
    unit(S, 'HTK', 13, sy, WEST)
for sy in (-4, 12):
    unit(A, 'MGTK', -15, sy, EAST)
    unit(S, 'TTNK', 15, sy, WEST)
for sy in (0, 8):
    unit(A, 'SREF', -18, sy, EAST)
    unit(S, 'APOC', 18, sy, WEST)
unit(S, 'HTNK', 12, -12, WEST)
unit(S, 'HTNK', 12, 20, WEST)
for sy in (-8, -4, 0, 4, 8, 12, 16):
    squad(A, ['E1', 'E1', 'E1', 'E1'], -6, sy, EAST)
    squad(S, ['E2', 'E2', 'SHK', 'SHK'], 6, sy, WEST)

# Craters on the front line.
for _ in range(14):
    x, y = cell(rng.randint(-12, 12), rng.randint(-16, 16))
    if (x, y) not in occupied:
        smudges.append(f'{rng.choice(["CR1", "CR2", "CR3", "CR4", "CR5", "CR6"])},{x},{y},0')

# Woods along the top and bottom of the screen and the far edges.
for _ in range(260):
    sx = rng.randint(-58, 58)
    band = rng.choice((-1, 1))
    sy = band * rng.randint(26, 42)
    tree(*cell(sx, sy))
for _ in range(60):
    sx = rng.choice((-1, 1)) * rng.randint(44, 58)
    tree(*cell(sx, rng.randint(-24, 24)))
for _ in range(14):
    tree(*cell(rng.randint(-18, 18), rng.choice((-1, 1)) * rng.randint(16, 24)))

# ---------------------------------------------------------------- waypoints
waypoints = {
    0: cell(0, 4),       # camera home: the middle of the fight
    1: cell(-4, 4),      # Allied hold point
    2: cell(4, 4),       # Soviet hold point
    3: cell(-40, 6),     # Allied armour arrives
    4: cell(-30, 20),    # Allied infantry arrives
    5: cell(40, 6),      # Soviet armour arrives
    6: cell(30, 20),     # Soviet infantry arrives
    7: cell(-56, -20),   # Allied air arrives
    8: cell(56, -20),    # Soviet air arrives
    9: cell(-54, 6),     # Allied rear, off screen
    10: cell(54, 6),     # Soviet rear, off screen
    11: cell(-16, 2),    # camera tour: the Allied line
    12: cell(16, 6),     # camera tour: the Soviet line
    13: cell(2, -8),     # camera tour: the village side of the crossing
}


def wp_letter(n):
    s = ''
    n += 1
    while n:
        n, r = divmod(n - 1, 26)
        s = chr(65 + r) + s
    return s


# ---------------------------------------------------------------- scripting
task_forces = {
    'TFAARM': ('Allied armour', [(5, 'MTNK'), (1, 'MGTK')]),
    'TFAINF': ('Allied infantry', [(8, 'E1'), (2, 'GGI'), (1, 'SNIPE')]),
    'TFAHVY': ('Allied heavy', [(3, 'SREF'), (2, 'TNKD'), (2, 'FV')]),
    'TFAAIR': ('Allied air', [(4, 'ORCA')]),
    'TFAEGL': ('Allied eagles', [(2, 'BEAG')]),
    'TFSARM': ('Soviet armour', [(5, 'HTNK'), (1, 'HTK')]),
    'TFSINF': ('Soviet infantry', [(10, 'E2'), (3, 'SHK'), (1, 'FLAKT')]),
    'TFSHVY': ('Soviet heavy', [(2, 'APOC'), (2, 'V3'), (1, 'TTNK'), (1, 'DTRUCK')]),
    'TFSAIR': ('Soviet air', [(1, 'ZEP')]),
    'TFSCHP': ('Soviet choppers', [(2, 'SCHP')]),
}
scripts = {
    # Hold the crossing for 75 seconds, then fall back off screen and
    # leave (self-destruct out of sight). Each side's strength is then its
    # last few waves, which arrive equally, so neither side snowballs.
    'SCAHOLD': ('Allied hold and rotate', [(3, 1), (5, 75), (3, 9), (31, 0)]),
    'SCSHOLD': ('Soviet hold and rotate', [(3, 2), (5, 75), (3, 10), (31, 0)]),
    # Aircraft and the Kirov go for anything near the crossing.
    'SCAAIR': ('Allied air strike', [(1, 2), (1, 2), (3, 7), (6, 1)]),
    'SCSAIR': ('Soviet airship', [(3, 1), (1, 1), (6, 2)]),
}
teams = {
    'TMAARM': ('Allied armour', A, 'TFAARM', 'SCAHOLD', 3),
    'TMAINF': ('Allied infantry', A, 'TFAINF', 'SCAHOLD', 4),
    'TMAHVY': ('Allied heavy', A, 'TFAHVY', 'SCAHOLD', 3),
    'TMAAIR': ('Allied air', A, 'TFAAIR', 'SCAAIR', 7),
    'TMSARM': ('Soviet armour', S, 'TFSARM', 'SCSHOLD', 5),
    'TMSINF': ('Soviet infantry', S, 'TFSINF', 'SCSHOLD', 6),
    'TMSHVY': ('Soviet heavy', S, 'TFSHVY', 'SCSHOLD', 5),
    'TMSAIR': ('Soviet air', S, 'TFSAIR', 'SCSAIR', 8),
    'TMAEGL': ('Allied eagles', A, 'TFAEGL', 'SCAAIR', 7),
    'TMSCHP': ('Soviet choppers', S, 'TFSCHP', 'SCSHOLD', 8),
}
# (id, house, name, seconds, actions); every one repeats.
waves = [
    ('TRAARM', A, 'Allied armour wave', 35, [('TMAARM', 3)]),
    ('TRAINF', A, 'Allied infantry wave', 35, [('TMAINF', 4)]),
    ('TRAHVY', A, 'Allied heavy wave', 70, [('TMAHVY', 3)]),
    ('TRAAIR', A, 'Allied air strike', 90, [('TMAAIR', 7)]),
    ('TRAEGL', A, 'Allied eagles', 130, [('TMAEGL', 7)]),
    ('TRSARM', S, 'Soviet armour wave', 35, [('TMSARM', 5)]),
    ('TRSINF', S, 'Soviet infantry wave', 35, [('TMSINF', 6)]),
    ('TRSHVY', S, 'Soviet heavy wave', 75, [('TMSHVY', 5)]),
    ('TRSAIR', S, 'Soviet airship', 150, [('TMSAIR', 8)]),
    ('TRSCHP', S, 'Soviet choppers', 100, [('TMSCHP', 8)]),
]
# A slow camera tour, a chain of triggers each enabled by the one before:
# (id, waypoint, game seconds before it pans). Pan speed 0 is the slowest
# of FocusOn's rates, about 20 seconds at the menu's game speed.
camera_tour = [
    ('TRCAM1', 11, 40),
    ('TRCAM2', 0, 40),
    ('TRCAM3', 12, 40),
    ('TRCAM4', 13, 40),
    ('TRCAM5', 0, 40),
]
CAMERA_PAN_SPEED = 0

# ---------------------------------------------------------------- write
L = []
w = L.append
w('; VERA20k menu demo battle: two armies fighting over a crossing,')
w('; made for the battle behind the menus (docs/menu-demo.md).')
w('; An original layout from retail Yuri\'s Revenge tiles, objects and units.')
w('[Basic]')
w('Name=Frontline')
w('Author=VERA20k')
w('Player=British')
w('HomeCell=0')
w('AltHomeCell=0')
w('NewINIFormat=4')
w('MultiplayerOnly=0')
w('Official=no')
w('Percent=0')
w('CarryOverCap=0')
w('EndOfGame=no')
w('SkipScore=yes')
w('OneTimeOnly=yes')
w('SkipMapSelect=yes')
w('IgnoreGlobalAITriggers=yes')
w('TruckCrate=no')
w('TrainCrate=no')
w('Intro=<none>')
w('Brief=<none>')
w('Win=<none>')
w('Lose=<none>')
w('Action=<none>')
w('PostScore=<none>')
w('PreMapSelect=<none>')
w('FreeRadar=no')
w('InitTime=10000')
w('')
w('[Map]')
w('Theater=TEMPERATE')
w(f'Size=0,0,{W},{H}')
w('LocalSize=' + ','.join(map(str, LOCAL)))
w('')
w('[Lighting]')
for k, v in (('Ambient', 0.92), ('Red', 1.06), ('Green', 0.98), ('Blue', 0.88),
             ('Ground', 0.0), ('Level', 0.012), ('IonAmbient', 0.87), ('IonRed', 0.3),
             ('IonGreen', 0.4), ('IonBlue', 0.75), ('IonGround', 0.0), ('IonLevel', 0.0)):
    w(f'{k}={v:.6f}')
w('')
w('[SpecialFlags]')
for k, v in (('TiberiumGrows', 'no'), ('TiberiumSpreads', 'no'), ('DestroyableBridges', 'yes'),
             ('MCVDeploy', 'no'), ('InitialVeteran', 'no'), ('FixedAlliance', 'yes'),
             ('HarvesterImmune', 'no'), ('FogOfWar', 'no'), ('Inert', 'no'),
             ('IonStorms', 'no'), ('Meteorites', 'no'), ('Visceroids', 'no')):
    w(f'{k}={v}')
w('')
w('[Header]')
w('NumberStartingPoints=0')
w('')
houses = [
    ('British', 'British', 'Grey', 'British,Americans,Russians,Neutral', 'yes'),
    ('Americans', 'Americans', 'DarkBlue', 'Americans,British,Neutral', 'no'),
    ('Russians', 'Russians', 'DarkRed', 'Russians,British,Neutral', 'no'),
    ('Neutral', 'Neutral', 'Grey', 'Neutral,British,Americans,Russians', 'no'),
]
w('[Houses]')
for i, h in enumerate(houses):
    w(f'{i}={h[0]}')
w('')
for name, country, color, allies, control in houses:
    w(f'[{name}]')
    w(f'Country={country}')
    w('TechLevel=10')
    w('Credits=0')
    w('IQ=0')
    w('Edge=North')
    w(f'PlayerControl={control}')
    w(f'Color={color}')
    w(f'Allies={allies}')
    w('PercentBuilt=100')
    w('NodeCount=0')
    w('')
w('[Waypoints]')
for n, (x, y) in sorted(waypoints.items()):
    w(f'{n}={y * 1000 + x}')
w('')
for sec, rows in (('Structures', structures), ('Units', units), ('Infantry', infantry),
                  ('Smudge', smudges)):
    w(f'[{sec}]')
    for i, r in enumerate(rows):
        w(f'{i}={r}')
    w('')
w('[Terrain]')
for k in sorted(terrain):
    w(f'{k}={terrain[k]}')
w('')
w('[TaskForces]')
for i, k in enumerate(task_forces):
    w(f'{i}={k}')
w('')
for k, (name, members) in task_forces.items():
    w(f'[{k}]')
    w(f'Name={name}')
    for i, (n, t) in enumerate(members):
        w(f'{i}={n},{t}')
    w('Group=-1')
    w('')
w('[ScriptTypes]')
for i, k in enumerate(scripts):
    w(f'{i}={k}')
w('')
for k, (name, lines) in scripts.items():
    w(f'[{k}]')
    w(f'Name={name}')
    for i, (a, v) in enumerate(lines):
        w(f'{i}={a},{v}')
    w('')
w('[TeamTypes]')
for i, k in enumerate(teams):
    w(f'{i}={k}')
w('')
for k, (name, house, tf, sc, wp) in teams.items():
    w(f'[{k}]')
    for kv in (f'Name={name}', 'VeteranLevel=1', 'MindControlDecision=0', 'Loadable=no',
               'Full=no', 'Annoyance=no', 'GuardSlower=no', f'House={house}', 'Recruiter=no',
               'Autocreate=no', 'Prebuild=no', 'Reinforce=no', 'Droppod=no',
               'UseTransportOrigin=no', 'Whiner=no', 'LooseRecruit=no', 'Aggressive=yes',
               'Suicide=no', 'Priority=5', 'Max=20', 'TechLevel=0', 'Group=-1',
               'OnTransOnly=no', 'AvoidThreats=no', 'IonImmune=no',
               'TransportsReturnOnUnload=no', 'AreTeamMembersRecruitable=no',
               'IsBaseDefense=no', 'OnlyTargetHouseEnemy=no', f'Waypoint={wp_letter(wp)}',
               f'Script={sc}', f'TaskForce={tf}'):
        w(kv)
    w('')

triggers, events, actions, tags = [], [], [], []
# Opening: reveal the battlefield and centre the view on the fight, at the
# window's size as it is then (Jump camera, action 112, to waypoint 0).
triggers.append('TRSTART=British,<none>,Reveal the battlefield,0,1,1,1,0')
events.append('TRSTART=1,13,0,0')
actions.append('TRSTART=2,16,0,0,0,0,0,0,A,112,0,0,0,0,0,0,A')
tags.append('TGSTART=0,Reveal the battlefield,TRSTART')
for tid, house, name, secs, acts in waves:
    triggers.append(f'{tid}={house},<none>,{name},0,1,1,1,0')
    events.append(f'{tid}=1,13,0,{secs}')
    body = ','.join(f'80,1,{team},0,0,0,0,{wp_letter(wp)}' for team, wp in acts)
    actions.append(f'{tid}={len(acts)},{body}')
    tags.append(f'TG{tid[2:]}=2,{name},{tid}')
# The first waves come early, both at once, while the opening fight is on.
triggers.append('TRFIRST=British,<none>,First waves,0,1,1,1,0')
events.append('TRFIRST=1,13,0,12')
actions.append('TRFIRST=2,80,1,TMAARM,0,0,0,0,D,80,1,TMSARM,0,0,0,0,F')
tags.append('TGFIRST=0,First waves,TRFIRST')
for i, (tid, wp, secs) in enumerate(camera_tour):
    after = camera_tour[(i + 1) % len(camera_tour)][0]
    disabled = 0 if i == 0 else 1
    triggers.append(f'{tid}=British,<none>,Camera tour {i + 1},{disabled},1,1,1,0')
    events.append(f'{tid}=1,13,0,{secs}')
    actions.append(
        f'{tid}=3,48,0,{CAMERA_PAN_SPEED},0,0,0,0,{wp_letter(wp)},'
        f'53,2,{after},0,0,0,0,A,54,2,{tid},0,0,0,0,A'
    )
    tags.append(f'TGCAM{i + 1}=2,Camera tour {i + 1},{tid}')
# Start the battle afresh now and then (1200 game seconds, about ten
# minutes at the menu's game speed): the menu demo reloads a lost mission.
triggers.append('TRRESET=British,<none>,Start again,0,1,1,1,0')
events.append('TRRESET=1,13,0,1200')
actions.append('TRRESET=1,68,0,0,0,0,0,0,A')
tags.append('TGRESET=0,Start again,TRRESET')
for sec, rows in (('Triggers', triggers), ('Events', events), ('Actions', actions),
                  ('Tags', tags)):
    w(f'[{sec}]')
    L.extend(rows)
    w('')

w(pack_section('OverlayPack', blocks(bytes([0xFF]) * 262144, lcw)))
w('')
w(pack_section('OverlayDataPack', blocks(bytes(262144), lcw)))
w('')
w(pack_section('IsoMapPack5', blocks(cell_pack(), lzo_literal)))
w('')

with open(sys.argv[1], 'w', newline='\n', encoding='ascii') as f:
    f.write('\n'.join(L) + '\n')
print(len(tiles), 'cells', len(structures), 'structures', len(units), 'units',
      len(infantry), 'infantry', len(terrain), 'trees', file=sys.stderr)

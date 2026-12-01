"""Invasion: a Soviet assault on an American city (docs/menu-demo.md).

    python -m tools.menu_maps invasion src/map/bundled/vera-menu-invasion.map

An original urban map: city blocks of offices, apartments and warehouses
round a central plaza, an American base holding the east of the city, Soviet
columns marching in from the west, Conscripts parachuting onto the plaza,
Kirovs overhead, and Hell March 2 playing from the first frame.
"""
from .common import MenuMap, WATCHER, wp_letter

GRASS, PAVE = 0, 534  # LAT grass and LAT pavement in URBAN

m = MenuMap(60, 50, 110, (2, 2, 56, 47), seed=19451945, base_tile=PAVE)
rng, cell = m.rng, m.cell

US, SU, N = 'Americans', 'Russians', 'Neutral'
EAST, WEST = 32, 160  # facing screen right / left

# ---------------------------------------------------------------- the city
# Parks: a few grass blocks with trees, and the plaza's lawns.
PARKS = ((-30, -20), (24, 22), (-6, 26), (40, -26))
for sx, sy in PARKS:
    x, y = cell(sx, sy)
    m.blob(x, y, 4.5, GRASS, jitter=0.15)
for sx, sy in ((-8, -6), (8, 12)):
    x, y = cell(sx, sy)
    m.blob(x, y, 2.5, GRASS, jitter=0.1)

# Ground kept open: the plaza where the armies meet, the boulevard the
# Soviets march along, and the American base's yard.
open_cells = set()


def keep_open(sx0, sx1, sy0, sy1):
    for sx in range(sx0, sx1 + 1):
        for sy in range(sy0, sy1 + 1):
            open_cells.add(cell(sx, sy))


keep_open(-18, 18, -10, 14)    # the plaza
keep_open(-60, -18, -1, 6)     # the boulevard in from the west
keep_open(18, 30, 0, 6)        # the boulevard on to the base
keep_open(28, 60, -24, 26)     # the American base
m.occupied.update(open_cells)  # nothing civil is built there

# The American base, east of the plaza (placed on the kept-open ground).
m.occupied.difference_update(open_cells)
doors = {}


def factory(kind, sx, sy, size, key):
    m.building(US, kind, sx, sy, size)
    x, y = cell(sx, sy)
    if kind.endswith('WEAP'):
        doors[key] = (x + size[0] // 2, y + size[1])
    else:
        doors[key] = (x - 1, y + size[1] // 2)


for sx, sy in ((48, -16), (50, 0), (48, 16)):
    m.building(US, 'GAPOWR', sx, sy, (2, 2))
m.building(US, 'GAAIRC', 44, -22, (3, 2))
factory('GAWEAP', 40, -6, (5, 3), 'ARM')
factory('GAPILE', 40, 12, (3, 2), 'INF')
for sx, sy in ((26, -12), (24, 2), (24, 14), (26, 24)):
    m.building(US, 'ATESLA', sx, sy, (1, 1))
for sx, sy in ((21, -6), (21, 8), (21, 20)):
    m.building(US, 'GAPILL', sx, sy, (1, 1))
for sx, sy in ((32, -18), (32, 22)):
    m.building(US, 'NASAM', sx, sy, (1, 1))
m.occupied.update(open_cells)

# City blocks everywhere else: buildings on a grid of blocks in cell space,
# which reads as diagonal streets on screen, as an RA2 city does.
OFFICES = [('CANEWY06', (3, 3)), ('CANEWY07', (3, 3)), ('CANEWY08', (3, 3)),
           ('CATEXS03', (3, 3)), ('CATEXS04', (3, 3)), ('CATEXS06', (3, 3)),
           ('CACHIG01', (3, 2)), ('CACHIG02', (2, 3)), ('CACHIG03', (3, 2)),
           ('CANEWY10', (3, 2)), ('CANEWY11', (3, 2)), ('CANEWY12', (2, 3)),
           ('CANEWY13', (3, 3)), ('CANEWY14', (3, 3)), ('CANEWY15', (3, 3)),
           ('CANEWY16', (2, 2)), ('CANEWY17', (2, 2)), ('CANEWY18', (2, 2)),
           ('CASTL01', (4, 4)), ('CASTL02', (4, 4)), ('CACITY03', (3, 3)),
           ('CANEWY20', (3, 5)), ('CANEWY21', (5, 3)), ('CAGAS01', (3, 3))]
BLOCK, STREET = 9, 3  # a block's side, and the street between blocks, in cells
xs = [x for x, _ in m.tiles]
ys = [y for _, y in m.tiles]
for bx in range(min(xs), max(xs), BLOCK + STREET):
    for by in range(min(ys), max(ys), BLOCK + STREET):
        for _ in range(6):
            kind, (fw, fh) = rng.choice(OFFICES)
            x = bx + rng.randint(0, BLOCK - fw)
            y = by + rng.randint(0, BLOCK - fh)
            cells = [(x + i, y + j) for i in range(fw) for j in range(fh)]
            if m.free(cells):
                m.occupied.update(cells)
                m.structures.append(
                    f'{N},{kind},256,{x},{y},0,None,0,0,1,0,0,None,None,None,0,0')
        # Street furniture on the block's corner.
        corner = (bx - 1, by - 1)
        if m.free([corner]) and rng.random() < 0.6:
            m.occupied.add(corner)
            kind = rng.choice(('CASTRT01', 'CASTRT02', 'CAURB01', 'CAURB02', 'CASTRT05'))
            m.structures.append(
                f'{N},{kind},256,{corner[0]},{corner[1]},0,None,0,0,1,0,0,None,None,None,0,0')
m.occupied.difference_update(open_cells)

# Trees in the parks and on the plaza's lawns.
for sx, sy in PARKS + ((-8, -6), (8, 12)):
    cx, cy = cell(sx, sy)
    for _ in range(14):
        x, y = cx + rng.randint(-4, 4), cy + rng.randint(-4, 4)
        if m.tiles.get((x, y)) == GRASS:
            m.tree(x, y)
# The plaza's furniture, and the scars of the fighting.
for sx, sy in ((-12, -2), (12, 6), (0, -8), (0, 12)):
    m.building(N, rng.choice(('CAURB01', 'CAURB02', 'CASTRT05')), sx, sy, (1, 1), warn=False)
m.craters(22, (-16, 16), (-8, 12))

# ---------------------------------------------------------------- armies
# The Americans hold the plaza's east side; the first Soviet column is
# already across the boulevard.
for i, sy in enumerate((-6, -2, 2, 6, 10)):
    m.unit(US, 'MTNK', 8 + (i % 2) * 2, sy, WEST)
for sy in (-4, 8):
    m.unit(US, 'FV', 12, sy, WEST)
m.unit(US, 'SREF', 15, 2, WEST)
for sy in (-4, 0, 4, 8):
    m.squad(US, ['E1', 'E1', 'GGI', 'E1'], 5, sy, WEST)
for i, sy in enumerate((-4, 0, 4, 8, 12)):
    m.unit(SU, 'HTNK', -9 - (i % 2) * 2, sy - 2, EAST)
for sy in (-6, 10):
    m.unit(SU, 'HTK', -13, sy, EAST)
m.unit(SU, 'APOC', -16, 3, EAST)
for sy in (-6, -2, 2, 6, 10):
    m.squad(SU, ['E2', 'E2', 'E2', 'E2'], -6, sy, EAST)

# ---------------------------------------------------------------- waypoints
m.waypoints.update({
    0: cell(0, 2),        # camera home: the plaza
    1: cell(6, 2),        # American hold point
    2: cell(-6, 2),       # Soviet hold point
    3: doors['ARM'],      # American war factory
    4: doors['INF'],      # American barracks
    5: cell(-56, 2),      # Soviet column on the boulevard
    6: cell(-50, -18),    # Soviet column through the northern streets
    7: cell(56, -24),     # American air arrives
    8: cell(-56, -30),    # Soviet air arrives
    9: cell(56, 4),       # American rear, off screen
    10: cell(-58, 4),     # Soviet rear, off screen
    11: cell(34, 2),      # camera tour: the American base
    12: cell(-34, 2),     # camera tour: the boulevard
    13: cell(-2, -2),     # paradrop zone: the plaza
    14: cell(14, 10),     # paradrop zone: in front of the American line
    15: cell(-58, -10),   # the transports fly in from the west
    16: cell(0, -22),     # camera tour: the northern streets
})

# ---------------------------------------------------------------- scripting
m.task_forces.update({
    'TFUARM': ('American armour', [(5, 'MTNK'), (1, 'FV')]),
    'TFUINF': ('American infantry', [(7, 'E1'), (2, 'GGI'), (1, 'SNIPE')]),
    'TFUHVY': ('American heavy', [(2, 'SREF'), (2, 'TNKD'), (1, 'MGTK')]),
    'TFUAIR': ('American air', [(4, 'ORCA')]),
    'TFUEGL': ('American eagles', [(2, 'BEAG')]),
    'TFSCOL': ('Soviet column', [(5, 'HTNK'), (1, 'HTK'), (6, 'E2')]),
    'TFSINF': ('Soviet infantry', [(10, 'E2'), (2, 'SHK'), (1, 'FLAKT')]),
    'TFSHVY': ('Soviet heavy', [(1, 'APOC'), (3, 'V3'), (1, 'TTNK'), (1, 'DTRUCK')]),
    'TFSDRP': ('Conscript paradrop', [(8, 'E2')]),
    'TFSAIR': ('Soviet Kirovs', [(2, 'ZEP')]),
    'TFUGRD': ('American guard', [(3, 'MTNK'), (4, 'E1'), (1, 'GGI')]),
})
m.scripts.update({
    # In from the rear to the plaza, then hunt (Attack, quarry 1:
    # anything) for as long as the team lives.
    'SCUHOLD': ('American hunt', [(3, 1), (0, 1), (6, 2)]),
    'SCSHOLD': ('Soviet hunt', [(3, 2), (0, 1), (6, 2)]),
    # Paratroopers hunt from where they land.
    'SCSDROP': ('Paratroopers hunt', [(0, 1), (6, 1)]),
    # The American base's guard: to the base, guard it, then hunt.
    'SCUGRD': ('American guard', [(3, 11), (5, 60), (0, 1), (6, 3)]),
    'SCUAIR': ('American air strike', [(1, 2), (1, 2), (3, 7), (6, 1)]),
    'SCSAIR': ('Soviet airships', [(3, 1), (1, 1), (1, 1), (3, 8), (31, 0)]),
})
m.teams.update({
    'TMUARM': ('American armour', US, 'TFUARM', 'SCUHOLD', 9),
    'TMUINF': ('American infantry', US, 'TFUINF', 'SCUHOLD', 9),
    'TMUHVY': ('American heavy', US, 'TFUHVY', 'SCUHOLD', 9),
    'TMUGRD': ('American guard', US, 'TFUGRD', 'SCUGRD', 9),
    'TMUAIR': ('American air', US, 'TFUAIR', 'SCUAIR', 7),
    'TMUEGL': ('American eagles', US, 'TFUEGL', 'SCUAIR', 7),
    'TMSCOL': ('Soviet column', SU, 'TFSCOL', 'SCSHOLD', 5),
    'TMSINF': ('Soviet infantry', SU, 'TFSINF', 'SCSHOLD', 6),
    'TMSHVY': ('Soviet heavy', SU, 'TFSHVY', 'SCSHOLD', 5),
    # Paradrops: the plane starts at waypoint 15 and drops at the team's
    # Reinforcement waypoint (Droppod=yes, UseTransportOrigin=yes).
    'TMSDRP': ('Conscript paradrop', SU, 'TFSDRP', 'SCSDROP', 13, 15),
    'TMSAIR': ('Soviet Kirovs', SU, 'TFSAIR', 'SCSAIR', 8),
})
# (id, house, name, game seconds, (team, waypoint) list); every one repeats.
WAVES = [
    ('TRUARM', US, 'American armour', 35, [('TMUARM', 9)]),
    ('TRUINF', US, 'American infantry', 30, [('TMUINF', 9)]),
    ('TRUHVY', US, 'American heavy', 70, [('TMUHVY', 9)]),
    ('TRUGRD', US, 'American base guard', 60, [('TMUGRD', 9)]),
    ('TRUAIR', US, 'American air strike', 80, [('TMUAIR', 7)]),
    ('TRUEGL', US, 'American eagles', 120, [('TMUEGL', 7)]),
    ('TRSCOL', SU, 'Soviet column', 35, [('TMSCOL', 5)]),
    ('TRSINF', SU, 'Soviet infantry', 40, [('TMSINF', 6)]),
    ('TRSHVY', SU, 'Soviet heavy', 70, [('TMSHVY', 5)]),
    ('TRSDRA', SU, 'Paradrop on the plaza', 45, [('TMSDRP', 13)]),
    ('TRSDRB', SU, 'Paradrop on the line', 65, [('TMSDRP', 14)]),
    ('TRSAIR', SU, 'Soviet Kirovs', 90, [('TMSAIR', 8)]),
]
# The tour is off for now (CAMERA_TOUR_ON): the camera only keeps easing
# back to the plaza.
CAMERA_TOUR_ON = False
CAMERA_TOUR = [  # (id, waypoint, game seconds before it pans, pan speed)
    ('TRCAM1', 12, 40, 0),   # the Soviet column on the boulevard
    ('TRCAM2', 0, 30, 0),    # into the plaza
    ('TRCAM3', 16, 30, 0),   # the northern streets
    ('TRCAM4', 11, 30, 1),   # sweep to the American base
    ('TRCAM5', 0, 30, 0),    # back to the plaza
]

# ---------------------------------------------------------------- triggers
# Opening: reveal the city, centre the view on the plaza, and strike up
# Hell March 2 (action 20, Theme by name; RA2's theme list is part of the
# playlist, docs/menu-demo.md).
m.trigger('TRSTART', 'Reveal the city', '13,0,0',
          ['16,0,0,0,0,0,0,A', '112,0,0,0,0,0,0,A', '20,8,HM2,0,0,0,0,A'], tag='TGSTART')
for tid, house, name, secs, acts in WAVES:
    m.trigger(tid, name, f'13,0,{secs}',
              [f'80,1,{team},0,0,0,0,{wp_letter(wp)}' for team, wp in acts],
              house=house, repeat=2)
# The first column and the first paradrop come at once.
m.trigger('TRFIRST', 'First waves', '13,0,10',
          [f'80,1,{team},0,0,0,0,{wp_letter(wp)}'
           for team, wp in (('TMSCOL', 5), ('TMSDRP', 13), ('TMUARM', 9), ('TMUGRD', 9))])
if not CAMERA_TOUR_ON:
    CAMERA_TOUR = [('TRCAM1', 0, 30, 0)]  # back to the plaza, again and again
m.chain([(tid, secs, [f'48,0,{speed},0,0,0,0,{wp_letter(wp)}'])
         for tid, wp, secs, speed in CAMERA_TOUR], 'Camera tour')
m.trigger('TRRESET', 'Start again', '13,0,1200', ['68,0,0,0,0,0,0,A'])

HOUSES = [
    (WATCHER, WATCHER, 'Grey', WATCHER, 'yes'),
    (US, US, 'DarkBlue', 'Americans,Neutral', 'no'),
    (SU, SU, 'DarkRed', 'Russians,Neutral', 'no'),
    (N, N, 'Grey', 'Neutral,Americans,Russians', 'no'),
]
# An overcast afternoon.
LIGHTING = (('Ambient', 0.86), ('Red', 0.96), ('Green', 0.98), ('Blue', 1.04),
            ('Ground', 0.0), ('Level', 0.012), ('IonAmbient', 0.87), ('IonRed', 0.3),
            ('IonGreen', 0.4), ('IonBlue', 0.75), ('IonGround', 0.0), ('IonLevel', 0.0))


def write(path):
    return m.write(path, [
        '; VERA20k menu demo battle: a Soviet invasion of an American city,',
        '; made for the battle behind the menus (docs/menu-demo.md).',
        "; An original layout from retail Yuri's Revenge tiles, objects and units.",
    ], 'Invasion', 'URBAN', LIGHTING, HOUSES)

"""The shared builder for VERA's menu battle maps (docs/menu-demo.md).

A map script lays out terrain, objects, waypoints, teams and triggers on a
`MenuMap`, then writes it. Layout coordinates are screen offsets from the
camera row: sx = x - y (one unit is 30 px across), sy = x + y - S0 (one unit
is 15 px down). The terrain is flat base LAT tiles; the loader lays the
transitions. The packs are stored uncompressed (literal LZO1X and LCW runs),
which every reader takes.
"""
import base64
import math
import random
import struct

# The watching player's house: it owns nothing and is allied to no army,
# so EVA never reports an ally under attack (the battle is revealed anyway).
WATCHER = 'British'


def wp_letter(n):
    """A waypoint number as a trigger writes it: A=0, ..., Z=25, AA=26."""
    s = ''
    n += 1
    while n:
        n, r = divmod(n - 1, 26)
        s = chr(65 + r) + s
    return s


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


class MenuMap:
    def __init__(self, width, height, centre_row, local_size, seed, base_tile=0):
        self.W, self.H, self.S0 = width, height, centre_row
        self.local = local_size
        self.rng = random.Random(seed)
        self.tiles = {}
        for x in range(1, width + height + 1):
            for y in range(1, width + height + 1):
                if self.in_map(x, y):
                    self.tiles[(x, y)] = base_tile
        self.occupied = set()
        self.structures, self.units, self.infantry, self.smudges = [], [], [], []
        self.terrain = {}
        self.waypoints = {}
        self.task_forces, self.scripts, self.teams = {}, {}, {}
        self.triggers, self.events, self.actions, self.tags = [], [], [], []

    # ------------------------------------------------------------ geometry
    def cell(self, sx, sy):
        """Cell (x, y) nearest to screen offset (sx, sy) from the centre."""
        s = self.S0 + sy
        if (s + sx) % 2:
            s += 1
        return (s + sx) // 2, (s - sx) // 2

    def in_map(self, x, y):
        return abs(x - y) <= self.W - 1 and self.W + 1 <= x + y <= self.W + 2 * self.H

    # ------------------------------------------------------------ terrain
    def blob(self, cx, cy, radius, tile, jitter=0.35):
        """A noisy round patch in cell space."""
        for (x, y) in list(self.tiles):
            d = math.hypot(x - cx, y - cy)
            r = radius * (1 + jitter * math.sin(3 * math.atan2(y - cy, x - cx) + cx))
            if d <= r:
                self.tiles[(x, y)] = tile

    def paint(self, cells, tile):
        for c in cells:
            if c in self.tiles:
                self.tiles[c] = tile

    # ------------------------------------------------------------ objects
    def free(self, cells):
        return all(c in self.tiles and c not in self.occupied for c in cells)

    def building(self, house, kind, sx, sy, size, facing=0, warn=True):
        """Place a structure; returns its top cell, or None when the ground
        is taken (and `warn` is off)."""
        x, y = self.cell(sx, sy)
        fw, fh = size
        cells = [(x + i, y + j) for i in range(fw) for j in range(fh)]
        if not self.free(cells):
            if not warn:
                return None
            import sys
            print('overlap', kind, sx, sy, file=sys.stderr)
        self.occupied.update(cells)
        # AI Repairable (field 15): the house repairs it when it is hit.
        self.structures.append(
            f'{house},{kind},256,{x},{y},{facing},None,0,0,1,0,0,None,None,None,1,0')
        return x, y

    def unit(self, house, kind, sx, sy, facing, mission='Hunt'):
        x, y = self.cell(sx, sy)
        while (x, y) in self.occupied:
            x += 1
        self.occupied.add((x, y))
        self.units.append(f'{house},{kind},256,{x},{y},{facing},{mission},None,0,-1,0,-1,0,0')

    def squad(self, house, kinds, sx, sy, facing, mission='Hunt'):
        x, y = self.cell(sx, sy)
        while (x, y) in self.occupied:
            x += 1
        self.occupied.add((x, y))
        for sub, kind in zip((1, 2, 3, 4), kinds):
            self.infantry.append(
                f'{house},{kind},256,{x},{y},{sub},{mission},{facing},None,0,-1,0,0,0')

    def tree(self, x, y, kinds=None, avoid=()):
        if (x, y) in self.tiles and (x, y) not in self.occupied and self.tiles[(x, y)] not in avoid:
            self.occupied.add((x, y))
            if kinds is None:
                self.terrain[y * 1000 + x] = 'TREE%02d' % self.rng.randint(1, 18)
            else:
                self.terrain[y * 1000 + x] = self.rng.choice(kinds)

    def craters(self, count, sx_range, sy_range):
        for _ in range(count):
            x, y = self.cell(self.rng.randint(*sx_range), self.rng.randint(*sy_range))
            if (x, y) not in self.occupied:
                kind = self.rng.choice(["CR1", "CR2", "CR3", "CR4", "CR5", "CR6"])
                self.smudges.append(f'{kind},{x},{y},0')

    # ------------------------------------------------------------ triggers
    def trigger(self, tid, name, event, actions, house=WATCHER, tag=None, repeat=0,
                disabled=False):
        """One trigger with one event (`event` is its 'type,param,value'),
        its action records, and its tag (`repeat` 0 once, 2 every time)."""
        self.triggers.append(f'{tid}={house},<none>,{name},{int(disabled)},1,1,1,0')
        self.events.append(f'{tid}=1,{event}')
        self.actions.append(f'{tid}={len(actions)},' + ','.join(actions))
        self.tags.append(f'{tag or "TG" + tid[2:]}={repeat},{name},{tid}')

    def chain(self, steps, name):
        """A loop of triggers each enabled by the one before: `steps` holds
        (id, game seconds before it fires, action records). A loop of one is
        a single repeating trigger."""
        if len(steps) == 1:
            tid, secs, acts = steps[0]
            self.trigger(tid, f'{name} 1', f'13,0,{secs}', list(acts), repeat=2)
            return
        for i, (tid, secs, acts) in enumerate(steps):
            after = steps[(i + 1) % len(steps)][0]
            self.trigger(
                tid, f'{name} {i + 1}', f'13,0,{secs}',
                list(acts) + [f'53,2,{after},0,0,0,0,A', f'54,2,{tid},0,0,0,0,A'],
                repeat=2, disabled=i > 0)

    # ------------------------------------------------------------ write
    def write(self, path, header_lines, name, theater, lighting, houses, basic=(), rules=()):
        """`rules` holds (section, [(key, value)]) the map overrides in the rules."""
        L = []
        w = L.append
        for line in header_lines:
            w(line)
        w('[Basic]')
        w(f'Name={name}')
        w('Author=VERA20k')
        w(f'Player={WATCHER}')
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
        for line in basic:
            w(line)
        w('')
        w('[Map]')
        w(f'Theater={theater}')
        w(f'Size=0,0,{self.W},{self.H}')
        w('LocalSize=' + ','.join(map(str, self.local)))
        w('')
        w('[Lighting]')
        for k, v in lighting:
            w(f'{k}={v:.6f}')
        w('')
        w('[SpecialFlags]')
        for k, v in (('TiberiumGrows', 'no'), ('TiberiumSpreads', 'no'),
                     ('DestroyableBridges', 'yes'), ('MCVDeploy', 'no'),
                     ('InitialVeteran', 'no'), ('FixedAlliance', 'yes'),
                     ('HarvesterImmune', 'no'), ('FogOfWar', 'no'), ('Inert', 'no'),
                     ('IonStorms', 'no'), ('Meteorites', 'no'), ('Visceroids', 'no')):
            w(f'{k}={v}')
        w('')
        w('[Header]')
        w('NumberStartingPoints=0')
        w('')
        for section, entries in rules:
            w(f'[{section}]')
            for k, v in entries:
                w(f'{k}={v}')
            w('')
        w('[Houses]')
        for i, h in enumerate(houses):
            w(f'{i}={h[0]}')
        w('')
        for hname, country, color, allies, control in houses:
            w(f'[{hname}]')
            w(f'Country={country}')
            w('TechLevel=10')
            # Money for repairs (the armies build nothing: IQ 0).
            w('Credits=100000')
            w('IQ=0')
            w('Edge=North')
            w(f'PlayerControl={control}')
            w(f'Color={color}')
            w(f'Allies={allies}')
            w('PercentBuilt=100')
            w('NodeCount=0')
            w('')
        w('[Waypoints]')
        for n, (x, y) in sorted(self.waypoints.items()):
            w(f'{n}={y * 1000 + x}')
        w('')
        for sec, rows in (('Structures', self.structures), ('Units', self.units),
                          ('Infantry', self.infantry), ('Smudge', self.smudges)):
            w(f'[{sec}]')
            for i, r in enumerate(rows):
                w(f'{i}={r}')
            w('')
        w('[Terrain]')
        for k in sorted(self.terrain):
            w(f'{k}={self.terrain[k]}')
        w('')
        w('[TaskForces]')
        for i, k in enumerate(self.task_forces):
            w(f'{i}={k}')
        w('')
        for k, (tf_name, members) in self.task_forces.items():
            w(f'[{k}]')
            w(f'Name={tf_name}')
            for i, (n, t) in enumerate(members):
                w(f'{i}={n},{t}')
            w('Group=-1')
            w('')
        w('[ScriptTypes]')
        for i, k in enumerate(self.scripts):
            w(f'{i}={k}')
        w('')
        for k, (sc_name, lines) in self.scripts.items():
            w(f'[{k}]')
            w(f'Name={sc_name}')
            for i, (a, v) in enumerate(lines):
                w(f'{i}={a},{v}')
            w('')
        w('[TeamTypes]')
        for i, k in enumerate(self.teams):
            w(f'{i}={k}')
        w('')
        for k, (tm_name, house, tf, sc, wp, *extra) in self.teams.items():
            drop = extra[0] if extra else None  # paradrop: the plane's start
            w(f'[{k}]')
            for kv in (f'Name={tm_name}', 'VeteranLevel=1', 'MindControlDecision=0',
                       'Loadable=no', 'Full=no', 'Annoyance=no', 'GuardSlower=no',
                       f'House={house}', 'Recruiter=no', 'Autocreate=no', 'Prebuild=no',
                       'Reinforce=no', f'Droppod={"yes" if drop is not None else "no"}',
                       f'UseTransportOrigin={"yes" if drop is not None else "no"}',
                       'Whiner=no', 'LooseRecruit=no', 'Aggressive=yes',
                       'Suicide=no', 'Priority=5', 'Max=20', 'TechLevel=0', 'Group=-1',
                       'OnTransOnly=no', 'AvoidThreats=no', 'IonImmune=no',
                       'TransportsReturnOnUnload=no', 'AreTeamMembersRecruitable=no',
                       'IsBaseDefense=no', 'OnlyTargetHouseEnemy=no',
                       f'Waypoint={wp_letter(wp)}', f'Script={sc}', f'TaskForce={tf}'):
                w(kv)
            if drop is not None:
                w(f'TransportWaypoint={wp_letter(drop)}')
            w('')
        for sec, rows in (('Triggers', self.triggers), ('Events', self.events),
                          ('Actions', self.actions), ('Tags', self.tags)):
            w(f'[{sec}]')
            L.extend(rows)
            w('')
        w(pack_section('OverlayPack', blocks(bytes([0xFF]) * 262144, lcw)))
        w('')
        w(pack_section('OverlayDataPack', blocks(bytes(262144), lcw)))
        w('')
        w(pack_section('IsoMapPack5', blocks(self.cell_pack(), lzo_literal)))
        w('')
        with open(path, 'w', newline='\n', encoding='ascii') as f:
            f.write('\n'.join(L) + '\n')
        return (f'{len(self.tiles)} cells, {len(self.structures)} structures, '
                f'{len(self.units)} units, {len(self.infantry)} infantry, '
                f'{len(self.terrain)} terrain objects')

    def cell_pack(self):
        out = bytearray()
        for (x, y), t in sorted(self.tiles.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            out += struct.pack('<HHiBBB', x, y, t, 0, 0, 0)
        return bytes(out)

"""Write a menu battle map: python -m tools.menu_maps <frontline|invasion|heartland> <out.map>"""
import importlib
import sys

MAPS = ('frontline', 'invasion', 'heartland')

if len(sys.argv) != 3 or sys.argv[1] not in MAPS:
    sys.exit(f'usage: python -m tools.menu_maps <{"|".join(MAPS)}> <out.map>')
module = importlib.import_module(f'{__package__}.{sys.argv[1]}')
print(module.write(sys.argv[2]), file=sys.stderr)

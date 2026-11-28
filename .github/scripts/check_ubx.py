"""Cross-check the rover app's u-blox configuration against pyubx2 (open-source UBX library).

Input: the dump written by CoreTest (UBX_DUMP=...): every configuration key the app uses, the key/value
sets of the rover / survey-in / fixed base / static presets, and the CFG-VALSET frames built from them.
Checks: each key name exists in pyubx2's configuration database with the same key id; every frame parses
(checksum, length) as UBX-CFG-VALSET and carries exactly the values of its preset.
"""
import sys
from pyubx2 import UBXReader, UBX_CONFIG_DATABASE, SET
from pyubx2.ubxhelpers import cfgname2key

path = sys.argv[1]
keys, sets, frames = {}, {}, {}
for line in open(path, encoding="utf-8"):
    p = line.split()
    if not p:
        continue
    if p[0] == "KEY":
        keys[p[1]] = int(p[2], 16)
    elif p[0] == "SET":
        sets.setdefault(p[1], {})[p[2]] = int(p[3])
    elif p[0] == "FRAME":
        frames.setdefault(p[1], []).append(bytes.fromhex(p[2]))

errors = 0
for name, kid in keys.items():
    if name not in UBX_CONFIG_DATABASE:
        print(f"FAIL key {name} not in pyubx2 database"); errors += 1; continue
    ref = cfgname2key(name)[0]
    if ref != kid:
        print(f"FAIL key {name}: app 0x{kid:08x}, u-blox 0x{ref:08x}"); errors += 1
print(f"{len(keys)} kunci dicek")

for preset, frs in frames.items():
    got = {}
    for f in frs:
        msg = UBXReader.parse(f, msgmode=SET)
        if msg.identity != "CFG-VALSET":
            print(f"FAIL {preset}: frame is {msg.identity}"); errors += 1; continue
        for k, v in msg.__dict__.items():
            if k.startswith("CFG_"):
                got[k] = v
    want = sets[preset]
    for k, v in want.items():
        g = got.get(k)
        if isinstance(g, bool):
            g = int(g)
        if g != v:
            print(f"FAIL {preset}: {k} app {v}, pyubx2 reads {g}"); errors += 1
    print(f"preset {preset}: {len(want)} nilai, {len(frs)} pesan CFG-VALSET terbaca pyubx2: {msg}"[:300])

print("SEMUA COCOK" if errors == 0 else f"{errors} KESALAHAN")
sys.exit(1 if errors else 0)

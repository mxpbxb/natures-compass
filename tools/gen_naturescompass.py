"""Writes the Nature's Compass content mod (item, art, recipe, names) from the original mod's jar.

    python3 tools/gen_naturescompass.py NaturesCompass-1.18.2-1.9.7-forge.jar content

The textures and item names come from the jar (CC BY-NC-SA 4.0, by ChaosTheDude). Nothing is read from
Minecraft itself: the needle's item model is computed here.
"""
import json
import os
import shutil
import sys
import zipfile

jar, C = sys.argv[1], sys.argv[2]
SRC = 'assets/naturescompass/'
VERSION = '1.9.7-horizon.1'
for sub in ('assets', 'data'):
    shutil.rmtree(os.path.join(C, sub), ignore_errors=True)


def w(rel, obj):
    p = os.path.join(C, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    mode = 'wb' if isinstance(obj, bytes) else 'w'
    with open(p, mode, **({} if mode == 'wb' else {'newline': '\n', 'encoding': 'utf-8'})) as f:
        if isinstance(obj, (str, bytes)):
            f.write(obj)
        else:
            json.dump(obj, f, indent=2, ensure_ascii=False)
            f.write('\n')


w('horizon-mod.toml', '''id = "naturescompass"
name = "Nature's Compass"
version = "%s"
description = "Horizon port of Nature's Compass by ChaosTheDude (CC BY-NC-SA 4.0): the compass item, its art and recipe. Needs naturescompass_native for the biome search."
authors = ["ChaosTheDude (original)", "mxpbxb (Horizon port)"]
api = "0.2"
side = "both"
capabilities = ["registries"]
''' % VERSION)
w('data/naturescompass/horizon/item/naturescompass.json', {'template': 'minecraft:compass', 'max_stack_size': 1})
w('data/naturescompass/recipe/naturescompass.json', {
    'type': 'minecraft:crafting_shaped', 'category': 'equipment', 'group': 'tools',
    'key': {'S': '#minecraft:saplings', 'L': '#minecraft:logs', 'C': 'minecraft:compass'},
    'pattern': ['SLS', 'LCL', 'SLS'], 'result': {'count': 1, 'id': 'naturescompass:naturescompass'}})
w('data/naturescompass/horizon/creative_tab/naturescompass.json', {
    'title': "Nature's Compass", 'icon': 'naturescompass:naturescompass', 'items': ['naturescompass:naturescompass']})

z = zipfile.ZipFile(jar)
for i in range(32):
    n = 'naturescompass_%02d' % i
    w('assets/naturescompass/textures/item/%s.png' % n, z.read(SRC + 'textures/item/%s.png' % n))
    w('assets/naturescompass/models/item/%s.json' % n, {'parent': 'minecraft:item/generated', 'textures': {'layer0': 'naturescompass:item/' + n}})


def needle(target):
    """32 needle frames over a full turn; frame 16 points straight ahead, half a frame either side."""
    entries = [{'model': {'type': 'minecraft:model', 'model': 'naturescompass:item/naturescompass_16'}, 'threshold': 0.0}]
    for k in range(32):
        entries.append({'model': {'type': 'minecraft:model', 'model': 'naturescompass:item/naturescompass_%02d' % ((17 + k) % 32)},
                        'threshold': k + 0.5})
    return {'type': 'minecraft:range_dispatch', 'entries': entries, 'property': 'minecraft:compass', 'scale': 32.0, 'target': target}


# Points at the found biome (stored as a lodestone target); spins while nothing is found.
w('assets/naturescompass/items/naturescompass.json', {'model': {
    'type': 'minecraft:condition', 'component': 'minecraft:lodestone_tracker',
    'on_false': needle('none'), 'on_true': needle('lodestone'), 'property': 'minecraft:has_component'}})

for name in z.namelist():
    if name.startswith(SRC + 'lang/') and name.endswith('.json'):
        try:
            src = json.loads(z.read(name).decode('utf-8'))
        except Exception:
            continue
        key = 'item.naturescompass.naturescompass'
        if key in src:
            w('assets/naturescompass/lang/' + os.path.basename(name).lower(), {key: src[key]})
print('wrote', C)

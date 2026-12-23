"""Exports one .blend file to .glb for the game. Run it through `nur models`, not by hand.

This runs inside Blender's own Python (`bpy` only exists there), so it needs no pip packages.
Blender is Z-up and glTF is Y-up; the exporter converts, so models come out upright in Bevy.
"""

import sys

import bpy

# Blender ignores everything after "--"; that part is ours.
out = sys.argv[sys.argv.index("--") + 1]
bpy.ops.export_scene.gltf(
    filepath=out,
    export_format="GLB",
    # Bake modifiers (bevels, mirrors...) into the exported mesh.
    export_apply=True,
    # Only models: no cameras, lights or animations.
    export_cameras=False,
    export_lights=False,
    export_animations=False,
)

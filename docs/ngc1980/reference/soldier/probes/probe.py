# Probe downloaded candidates with Blender (headless bpy). Args after "--" or argv: kind path
import bpy, sys, os, json
args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else sys.argv[1:]
kind, path = args[0], args[1]
bpy.ops.wm.read_factory_settings(use_empty=True)
out = {'kind': kind, 'file': os.path.basename(path), 'blender': bpy.app.version_string}
if kind == 'bvh':
    bpy.ops.import_anim.bvh(filepath=path, global_scale=0.01, use_fps_scale=False, update_scene_fps=True, update_scene_duration=True)
elif kind == 'glb':
    bpy.ops.import_scene.gltf(filepath=path)
elif kind == 'obj':
    bpy.ops.wm.obj_import(filepath=path)
elif kind == 'jp2':
    im = bpy.data.images.load(path); out['size'] = list(im.size); out['channels'] = im.channels
    sc = bpy.context.scene; sc.render.image_settings.file_format = 'PNG'
    im.scale(max(1, im.size[0] // 3), max(1, im.size[1] // 3)); im.save_render(args[2], scene=sc); out['saved'] = args[2]
for ob in bpy.data.objects:
    if ob.type == 'ARMATURE':
        b = ob.data.bones; out.setdefault('armatures', []).append({'name': ob.name, 'bones': len(b), 'roots': [x.name for x in b if not x.parent], 'scale': list(ob.scale), 'dims': [round(d, 3) for d in ob.dimensions]})
        heads = {x.name: [round(v, 3) for v in (ob.matrix_world @ x.head_local)] for x in b}
        out['some_heads'] = {k: heads[k] for k in list(heads)[:6]}
    if ob.type == 'MESH':
        me = ob.data; out.setdefault('meshes', []).append({'name': ob.name, 'verts': len(me.vertices), 'polys': len(me.polygons), 'tris': sum(len(p.vertices) - 2 for p in me.polygons), 'dims': [round(d, 3) for d in ob.dimensions], 'groups': len(ob.vertex_groups), 'shape_keys': len(me.shape_keys.key_blocks) if me.shape_keys else 0})
out['actions'] = [{'name': a.name, 'frames': [round(f, 1) for f in a.frame_range]} for a in bpy.data.actions][:8]
out['n_actions'] = len(bpy.data.actions); out['fps'] = bpy.context.scene.render.fps
print('PROBE ' + json.dumps(out))

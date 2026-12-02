//! A built model as data: what a unit's `build...()` returns in the JS (a `THREE.Group` of meshes with materials),
//! without a renderer. The model ports produce a [`Model`]; the program turns it into what its engine draws.
//!
//! - transforms and hierarchy: `ngc_core::three::Graph` (THREE.Object3D);
//! - meshes: [`crate::merge::Scene`] (a `BufferGeometry` and a material key per node), the same table
//!   `merge::merge_static` works on;
//! - materials: [`Material`], the parameters the JS material ended up with. `MeshPart::material` is a key into
//!   [`Model::materials`].
//!
//! A material here is a description, not a shader. It records what the JS asked for (the three class, the colour,
//! the RenderKit role from gamemats.js, flags); how that looks is the renderer's business.

use crate::BufferGeometry;
use crate::merge::{MeshPart, Scene};
use ngc_core::three::{Color, Graph, Matrix4, ObjId};

/// The three.js material class the JS built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MaterialKind {
    Basic,
    Lambert,
    Phong,
    #[default]
    Standard,
    Physical,
    Line,
    Points,
    Sprite,
    /// A `ShaderMaterial`: `Material::shader` names it.
    Shader,
}

/// `material.side`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Side {
    #[default]
    Front,
    Back,
    Double,
}

/// `material.blending`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Blending {
    None,
    #[default]
    Normal,
    Additive,
    Subtractive,
    Multiply,
    Custom,
}

/// The parameters of one material, with three's defaults. Colours are `THREE.Color` values (working space: linear).
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// The key meshes refer to (unique within a model). `Model::add_material` assigns `m0`, `m1`... when it is empty.
    pub key: String,
    /// `material.name`.
    pub name: String,
    pub kind: MaterialKind,
    /// The RenderKit role when the material came through gamemats.js (`paint`, `flat`, `armor`, `glass`...).
    pub role: Option<String>,
    pub color: Color,
    pub emissive: Color,
    pub emissive_intensity: f64,
    /// Standard / Physical only (the JS values; a Lambert or Phong keeps the defaults).
    pub roughness: f64,
    pub metalness: f64,
    pub env_map_intensity: f64,
    /// Phong only.
    pub specular: Color,
    pub shininess: f64,
    pub opacity: f64,
    pub transparent: bool,
    pub side: Side,
    pub flat_shading: bool,
    pub vertex_colors: bool,
    pub depth_write: bool,
    pub depth_test: bool,
    pub blending: Blending,
    pub visible: bool,
    pub fog: bool,
    pub wireframe: bool,
    pub tone_mapped: bool,
    /// `polygonOffset`, `polygonOffsetFactor`, `polygonOffsetUnits` when set (decals).
    pub polygon_offset: Option<(f64, f64)>,
    /// The texture in `map`, by name (painted panels, decals); the textures themselves come with the renderer port.
    pub map: Option<String>,
    /// The texture in `emissiveMap`, by name (a canvas face that glows: the colour times `emissive`).
    pub emissive_map: Option<String>,
    /// A `ShaderMaterial`'s name, for the renderer to match.
    pub shader: Option<String>,
    /// Anything else worth carrying to the renderer (`userData`, uniform values), as name / value text.
    pub extra: Vec<(String, String)>,
    /// `alphaTest` (0: off).
    pub alpha_test: f64,
    /// The texture in `bumpMap`, by name, and `bumpScale`.
    pub bump_map: Option<String>,
    pub bump_scale: f64,
    /// The textures in `roughnessMap` and `alphaMap`, by name.
    pub roughness_map: Option<String>,
    pub alpha_map: Option<String>,
    /// `envMap`, by name (gamemats.js gives glass, lamps and bare metal a fallback sky until the scene has an
    /// environment: `rk-fallback-env`; main.js then hands every one of them the scene's environment).
    pub env_map: Option<String>,
    /// `colorWrite`.
    pub color_write: bool,
    /// MeshPhysicalMaterial's own parameters (`kind == Physical`).
    pub physical: Option<Physical>,
    /// RenderKit's procedural unit detail (renderkit/detail.js `applyUnitDetail`) with the values it was given.
    pub detail: Option<UnitDetail>,
    /// Shader patches the JS chained onto the material, in order, by name with their parameters
    /// (`rkworld`, `rkworldD`, `hylod:n`, `hyfres:0.600,0.680,0.740`...): the renderer port matches these.
    pub patches: Vec<String>,
}

/// MeshPhysicalMaterial parameters beyond MeshStandardMaterial's (three r170 defaults by [`Default`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Physical {
    pub ior: f64,
    pub transmission: f64,
    pub thickness: f64,
    pub attenuation_color: Color,
    pub attenuation_distance: f64,
}

impl Default for Physical {
    fn default() -> Self {
        Physical {
            ior: 1.5,
            transmission: 0.0,
            thickness: 0.0,
            attenuation_color: Color::WHITE,
            attenuation_distance: f64::INFINITY,
        }
    }
}

/// The uniforms renderkit/detail.js `applyUnitDetail` puts on a unit material (its defaults filled in): noise scale per
/// model-local metre, dust, paint wear to bare metal, wetness, camouflage, panel-line size (m, 0 none), streaks, and
/// their colours. The shader itself is the renderer port's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitDetail {
    pub scale: f64,
    pub dust: f64,
    pub wear: f64,
    pub wetness: f64,
    pub camouflage: f64,
    pub panel: f64,
    pub streak: f64,
    pub dust_color: Color,
    pub bare_color: Color,
    pub camo_color: Color,
    pub streak_color: Color,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            key: String::new(),
            name: String::new(),
            kind: MaterialKind::Standard,
            role: None,
            color: Color::WHITE,
            emissive: Color::BLACK,
            emissive_intensity: 1.0,
            roughness: 1.0,
            metalness: 0.0,
            env_map_intensity: 1.0,
            specular: Color::from_hex(0x111111 as f64),
            shininess: 30.0,
            opacity: 1.0,
            transparent: false,
            side: Side::Front,
            flat_shading: false,
            vertex_colors: false,
            depth_write: true,
            depth_test: true,
            blending: Blending::Normal,
            visible: true,
            fog: true,
            wireframe: false,
            tone_mapped: true,
            polygon_offset: None,
            map: None,
            emissive_map: None,
            shader: None,
            extra: Vec::new(),
            alpha_test: 0.0,
            bump_map: None,
            bump_scale: 1.0,
            roughness_map: None,
            alpha_map: None,
            env_map: None,
            color_write: true,
            physical: None,
            detail: None,
            patches: Vec::new(),
        }
    }
}

/// `texture.wrapS` / `wrapT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Wrap {
    Repeat,
    #[default]
    ClampToEdge,
    MirroredRepeat,
}

/// `texture.magFilter` / `minFilter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Filter {
    Nearest,
    NearestMipmapNearest,
    NearestMipmapLinear,
    Linear,
    LinearMipmapNearest,
    #[default]
    LinearMipmapLinear,
}

/// A texture a model made itself (a `THREE.DataTexture` filled per texel in the JS): RGBA8 bytes with the sampler
/// settings the JS gave it. Materials name it (`Material::map`, `bump_map`...) by [`Texture::name`].
///
/// Orientation: `data` is row-major, row 0 first, exactly the array the JS handed to three. With `flip_y` false (a
/// `DataTexture`'s default) three uploads row 0 as texture row 0, so a mesh UV `(u, v)` samples texel
/// `(u * width, v * height)` with row 0 at `v = 0`: no flip anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// `colorSpace`: true = `SRGBColorSpace` (a colour map: decode to linear on sampling), false = `NoColorSpace`
    /// (data: bump height, roughness, an alpha mask).
    pub srgb: bool,
    /// RGBA, 8 bits per channel, `width * height * 4` bytes (shared: a model clone does not copy them).
    pub data: std::sync::Arc<[u8]>,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
    pub mag_filter: Filter,
    pub min_filter: Filter,
    pub generate_mipmaps: bool,
    pub flip_y: bool,
    pub anisotropy: u32,
}

impl Texture {
    /// A `DataTexture(data, width, height, RGBAFormat)` with three's defaults for one (clamp, linear magnification,
    /// trilinear minification, no mipmaps, no flip, anisotropy 1), not sRGB.
    pub fn data_texture(name: &str, width: u32, height: u32, data: Vec<u8>) -> Texture {
        assert_eq!(data.len(), (width * height * 4) as usize, "texture {name}: {width} x {height} RGBA");
        Texture {
            name: name.to_string(),
            width,
            height,
            srgb: false,
            data: data.into(),
            wrap_s: Wrap::ClampToEdge,
            wrap_t: Wrap::ClampToEdge,
            mag_filter: Filter::Linear,
            min_filter: Filter::LinearMipmapLinear,
            generate_mipmaps: false,
            flip_y: false,
            anisotropy: 1,
        }
    }
}

/// `THREE.Skeleton` and the SkinnedMesh's binding, as data. Bone matrices live on the same Model graph.
#[derive(Clone, Debug)]
pub struct SkinBinding {
    pub mesh: ObjId,
    pub bones: Vec<ObjId>,
    pub inverse_bind_matrices: Vec<Matrix4>,
    pub bind_matrix: Matrix4,
    pub bind_matrix_inverse: Matrix4,
    pub bind_mode: &'static str,
    pub bounding_sphere: crate::bounds::Sphere,
    pub bounding_box: crate::bounds::Box3,
    pub cast_shadow: bool,
    pub receive_shadow: bool,
}
/// Absolute or relative geometry morph attributes and per-mesh influences. Names map to the target index.
#[derive(Clone, Debug)]
pub struct MorphTargets {
    pub attributes: Vec<(String, Vec<crate::BufferAttribute>)>,
    pub names: Vec<String>,
    pub relative: bool,
    pub influences: Vec<f64>,
}
/// A model: a tree of objects, the meshes on some of them, and their materials.
#[derive(Clone, Debug)]
pub struct Model {
    pub graph: Graph,
    /// The object the JS function returned.
    pub root: ObjId,
    pub scene: Scene,
    pub materials: Vec<Material>,
    /// Meshes drawn with an array of materials (`new THREE.Mesh(geo, [a, b])`: each geometry group picks one by its
    /// `material_index`): the keys in order. `MeshPart::material` holds the first.
    pub material_arrays: Vec<(ObjId, Vec<String>)>,
    /// The textures the model made itself (baked per texel), by the names its materials use. A texture a material
    /// names that is not here is the renderer's to make (a canvas drawing, a shared environment map).
    pub textures: Vec<Texture>,
    /// `THREE.InstancedMesh`: the mesh on the object is drawn once per matrix (local to the object), in order.
    pub instances: Vec<(ObjId, Vec<Matrix4>)>,
    /// `InstancedMesh.instanceColor` (`setColorAt`): a colour per instance (linear, as three stores it), in the order of
    /// the object's `instances`; it multiplies the material colour.
    pub instance_colors: Vec<(ObjId, Vec<Color>)>,
    /// `InstancedMesh.count` where it is smaller than the allocated matrix/color buffers. Absent: draw every matrix.
    pub instance_counts: Vec<(ObjId, usize)>,
    /// Geometry attributes read once per instance (`InstancedBufferAttribute`, divisor 1), by attribute name.
    /// Their typed arrays stay on the mesh geometry; ordinary attributes remain per vertex.
    pub instance_attributes: Vec<(ObjId, Vec<String>)>,
    /// `THREE.LOD` objects: their levels in order, each a child object and the distance from which it is shown (three
    /// shows the last level whose distance the camera has passed; the levels are children of the LOD object).
    pub lods: Vec<(ObjId, Vec<(ObjId, f64)>)>,
    pub skins: Vec<SkinBinding>,
    pub morph_targets: Vec<(ObjId, MorphTargets)>,
}

impl Default for Model {
    fn default() -> Self {
        Model::new()
    }
}

impl Model {
    /// Source group.updateMatrixWorld(true), including SkinnedMesh's attached/detached bind-inverse update.
    pub fn update_matrix_world(&mut self) {
        self.graph.update_matrix_world(self.root, true);
        self.sync_skin_bindings();
    }
    pub fn sync_skin_bindings(&mut self) {
        for s in &mut self.skins {
            s.bind_matrix_inverse = if s.bind_mode == "attached" {
                self.graph[s.mesh].matrix_world.invert()
            } else {
                s.bind_matrix.invert()
            };
        }
    }
    /// An empty model: one root object (`new THREE.Group()`).
    pub fn new() -> Self {
        let mut graph = Graph::new();
        let root = graph.create();
        Model {
            graph,
            root,
            scene: Scene::default(),
            materials: Vec::new(),
            material_arrays: Vec::new(),
            textures: Vec::new(),
            instances: Vec::new(),
            instance_colors: Vec::new(),
            instance_counts: Vec::new(),
            instance_attributes: Vec::new(),
            lods: Vec::new(),
            skins: Vec::new(),
            morph_targets: Vec::new(),
        }
    }

    /// A texture the model made, by name.
    pub fn texture(&self, name: &str) -> Option<&Texture> {
        self.textures.iter().find(|t| t.name == name)
    }

    /// Registers a material and returns its key. The same `Material` object in the JS is one entry here: register it
    /// once and hand its key to every mesh that shares it (sharing matters to the merge).
    pub fn add_material(&mut self, mut material: Material) -> String {
        if material.key.is_empty() {
            material.key = format!("m{}", self.materials.len());
        }
        assert!(self.material(&material.key).is_none(), "material key {} is taken", material.key);
        let key = material.key.clone();
        self.materials.push(material);
        key
    }

    pub fn material(&self, key: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.key == key)
    }

    pub fn material_mut(&mut self, key: &str) -> Option<&mut Material> {
        self.materials.iter_mut().find(|m| m.key == key)
    }

    /// The material keys a mesh draws with: its array when it has one, else its one material.
    pub fn mesh_materials(&self, id: ObjId) -> Vec<&str> {
        if let Some((_, keys)) = self.material_arrays.iter().find(|(o, _)| *o == id) {
            return keys.iter().map(String::as_str).collect();
        }
        self.scene.meshes.get(&id).map(|p| vec![p.material.as_str()]).unwrap_or_default()
    }

    /// `new THREE.Mesh(geometry, [materials...])` under `parent`. Such a mesh is never merged (`eligible` false, as
    /// merge.js refuses multi-material meshes).
    pub fn add_mesh_multi(&mut self, parent: ObjId, name: &str, geometry: BufferGeometry, keys: &[&str]) -> ObjId {
        for k in keys {
            assert!(self.material(k).is_some(), "no material {k}");
        }
        let id = self.add_mesh(parent, name, geometry, keys[0]);
        self.scene.meshes.get_mut(&id).expect("mesh").eligible = false;
        self.material_arrays.push((id, keys.iter().map(|k| k.to_string()).collect()));
        id
    }

    /// `new THREE.Group()` under `parent`.
    pub fn add_group(&mut self, parent: ObjId, name: &str) -> ObjId {
        let id = self.graph.create();
        self.graph[id].name = name.to_string();
        self.graph.add(parent, id);
        id
    }

    /// `new THREE.Mesh(geometry, material)` under `parent`: an object carrying a mesh. Position, rotation and scale
    /// are set on `model.graph[id]` afterwards, as the JS sets them on the mesh.
    pub fn add_mesh(&mut self, parent: ObjId, name: &str, geometry: BufferGeometry, material_key: &str) -> ObjId {
        assert!(self.material(material_key).is_some(), "no material {material_key}");
        let id = self.add_group(parent, name);
        self.scene
            .meshes
            .insert(id, MeshPart { geometry, material: material_key.to_string(), render_order: 0.0, eligible: true });
        id
    }

    /// Every mesh with its object, in `traverse` order from the root (the order three would draw opaque parts in
    /// before sorting; stable, unlike the mesh table's own order).
    pub fn meshes(&self) -> Vec<(ObjId, &MeshPart)> {
        self.graph.subtree(self.root).into_iter().filter_map(|o| self.scene.meshes.get(&o).map(|p| (o, p))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_keeps_its_parts_in_tree_order() {
        let mut m = Model::new();
        let paint = m.add_material(Material {
            role: Some("flat".into()),
            color: Color::from_hex(0x4a5a3a as f64),
            ..Material::default()
        });
        let hull = m.add_group(m.root, "hull");
        let a = m.add_mesh(hull, "skin", BufferGeometry::default(), &paint);
        let b = m.add_mesh(m.root, "rotor", BufferGeometry::default(), &paint);
        m.graph[b].position.y = 2.0;
        let order: Vec<ObjId> = m.meshes().iter().map(|(o, _)| *o).collect();
        assert_eq!(order, vec![a, b]);
        assert_eq!(m.material(&paint).unwrap().role.as_deref(), Some("flat"));
        assert_eq!(m.graph.get_world_position(b).y, 2.0);
    }
}
